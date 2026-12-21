//! Typed Rust records and the corresponding TypeScript signal bindings.
use crate::{Checked, host::validate};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Number,
    List,
    Rows(Schema),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Text(String),
    Number(i64),
    List(Vec<String>),
    Rows(Vec<Fields>),
}

pub type Fields = BTreeMap<String, Field>;

#[doc(hidden)]
pub trait FieldType: Sized {
    const KIND: Kind;
    fn encode(self) -> Field;
    fn decode(field: Option<Field>) -> Result<Self, String>;
}

macro_rules! field_type {
    ($ty:ty, $kind:ident) => {
        impl FieldType for $ty {
            const KIND: Kind = Kind::$kind;
            fn encode(self) -> Field {
                Field::$kind(self)
            }
            fn decode(field: Option<Field>) -> Result<Self, String> {
                match field {
                    Some(Field::$kind(value)) => Ok(value),
                    _ => Err("command field type mismatch".into()),
                }
            }
        }
    };
}
field_type!(String, Text);
field_type!(i64, Number);
field_type!(Vec<String>, List);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schema {
    pub name: &'static str,
    pub fields: &'static [(&'static str, Kind)],
}

pub trait Record: Sized {
    const SCHEMA: Schema;
    fn from_fields(fields: Fields) -> Result<Self, String>;
    fn into_fields(self) -> Fields;
}

impl<T: Record> FieldType for Vec<T> {
    const KIND: Kind = Kind::Rows(T::SCHEMA);
    fn encode(self) -> Field {
        Field::Rows(self.into_iter().map(Record::into_fields).collect())
    }
    fn decode(field: Option<Field>) -> Result<Self, String> {
        match field {
            Some(Field::Rows(rows)) => rows.into_iter().map(T::from_fields).collect(),
            _ => Err("expected a record collection".into()),
        }
    }
}

/// The owned schema comes from a bundle. Compare it with the registered
/// static Rust schema without leaking user-provided names into static storage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RowSchema {
    pub name: String,
    pub columns: BTreeMap<String, Kind>,
}

impl RowSchema {
    fn new<'a>(
        name: &str,
        fields: impl Iterator<Item = Checked<(&'a str, Kind)>>,
    ) -> Checked<Self> {
        validate(name)?;
        let mut columns = BTreeMap::new();
        for field in fields {
            let (key, kind) = field?;
            validate(key)?;
            if matches!(key, "done" | "toggle" | "up" | "down" | "remove")
                || !matches!(kind, Kind::Text | Kind::Number)
                || columns.len() >= 16
                || columns.insert(key.into(), kind).is_some()
            {
                return Err("invalid collection column");
            }
        }
        if columns.get("id") != Some(&Kind::Number) {
            return Err("collection requires id:number");
        }
        Ok(Self {
            name: name.into(),
            columns,
        })
    }

    pub fn parse(name: &str, columns: &str) -> Checked<Self> {
        Self::new(
            name,
            columns.split(',').map(|pair| {
                let (key, ty) = pair.split_once(':').ok_or("expected field:type")?;
                Ok((
                    key,
                    match ty {
                        "number" => Kind::Number,
                        "string" => Kind::Text,
                        _ => return Err("invalid collection type"),
                    },
                ))
            }),
        )
    }

    pub fn matches(&self, schema: Schema) -> bool {
        self.name == schema.name
            && self.columns.len() == schema.fields.len()
            && schema
                .fields
                .iter()
                .all(|(k, ty)| self.columns.get(*k) == Some(ty))
    }
}

/// Declare a Rust struct and derive its signal mapping without a JS runtime.
/// Supported fields are String, i64, Vec<String> and Vec<Record> with scalar columns and an i64 id.
#[macro_export]
macro_rules! bridge_record {
    ($(#[$attr:meta])* $vis:vis struct $name:ident { $($field:ident : $ty:ty),+ $(,)? }) => {
        $(#[$attr])*
        $vis struct $name { $(pub $field: $ty),+ }
        impl $crate::bridge::Record for $name {
            const SCHEMA: $crate::bridge::Schema = $crate::bridge::Schema {
                name: stringify!($name),
                fields: &[$((stringify!($field), <$ty as $crate::bridge::FieldType>::KIND)),+],
            };
            fn from_fields(mut fields: $crate::bridge::Fields) -> ::std::result::Result<Self, ::std::string::String> {
                ::std::result::Result::Ok(Self {
                    $($field: <$ty as $crate::bridge::FieldType>::decode(fields.remove(stringify!($field)))?),+
                })
            }
            fn into_fields(self) -> $crate::bridge::Fields {
                $crate::bridge::Fields::from([$((stringify!($field).into(),
                    <$ty as $crate::bridge::FieldType>::encode(self.$field))),+])
            }
        }
    };
}

pub(crate) type Handler = Arc<dyn Fn(Fields) -> Result<Fields, String> + Send + Sync>;

pub(crate) struct Registration {
    pub input: Schema,
    pub output: Schema,
    pub run: Handler,
}

/// A row command can replace its own record or remove it from the collection.
#[derive(Debug)]
pub enum RowChange<T> {
    Update(T),
    Remove,
}

impl<T: Record> RowChange<T> {
    fn encode(self) -> RowChange<Fields> {
        match self {
            Self::Update(row) => RowChange::Update(row.into_fields()),
            Self::Remove => RowChange::Remove,
        }
    }
}

type RowHandler = Arc<dyn Fn(Fields, Fields) -> Result<RowChange<Fields>, String> + Send + Sync>;

pub(crate) struct InsertRegistration {
    pub row: Schema,
    pub input: Schema,
    pub run: Arc<dyn Fn(i64, Fields) -> Result<Fields, String> + Send + Sync>,
}

pub(crate) struct RowRegistration {
    pub row: Schema,
    pub input: Option<Schema>,
    pub run: RowHandler,
}

fn validate_record(schema: Schema) -> Checked<()> {
    validate(schema.name)?;
    if !(1..=16).contains(&schema.fields.len()) {
        return Err("expected 1..16 command fields");
    }
    for (index, &(key, kind)) in schema.fields.iter().enumerate() {
        if let Kind::Rows(row) = kind {
            RowSchema::new(row.name, row.fields.iter().copied().map(Ok))?;
        }
        validate(key)?;
        if schema.fields[..index].iter().any(|(name, _)| *name == key) {
            return Err("duplicate command field");
        }
    }
    Ok(())
}

/// Build one registry for both code generation and runtime installation.
#[derive(Default)]
pub struct Bridge {
    pub(crate) commands: BTreeMap<String, Registration>,
    pub(crate) actions: BTreeMap<String, RowRegistration>,
    pub(crate) inserts: BTreeMap<String, InsertRegistration>,
}

impl Bridge {
    fn contains(&self, name: &str) -> bool {
        self.commands.contains_key(name)
            || self.actions.contains_key(name)
            || self.inserts.contains_key(name)
    }

    /// Build one record using the next collection ID. The ID is consumed
    /// only when the runtime commits the validated reply.
    pub fn register_insert<I: Record, R: Record>(
        &mut self,
        name: &str,
        handler: impl Fn(i64, I) -> Result<R, String> + Send + Sync + 'static,
    ) -> Checked<()> {
        validate(name)?;
        if self.contains(name) {
            return Err("duplicate host command");
        }
        validate_record(I::SCHEMA)?;
        let row = R::SCHEMA;
        RowSchema::new(row.name, row.fields.iter().copied().map(Ok))?;
        self.inserts.insert(
            name.into(),
            InsertRegistration {
                row,
                input: I::SCHEMA,
                run: Arc::new(move |id, fields| {
                    handler(id, I::from_fields(fields)?).map(Record::into_fields)
                }),
            },
        );
        Ok(())
    }

    pub fn register<I: Record, O: Record>(
        &mut self,
        name: &str,
        handler: impl Fn(I) -> Result<O, String> + Send + Sync + 'static,
    ) -> Checked<()> {
        validate(name)?;
        if self.contains(name) {
            return Err("duplicate host command");
        }
        for schema in [I::SCHEMA, O::SCHEMA] {
            validate_record(schema)?;
        }
        self.commands.insert(
            name.into(),
            Registration {
                input: I::SCHEMA,
                output: O::SCHEMA,
                run: Arc::new(move |fields| {
                    handler(I::from_fields(fields)?).map(Record::into_fields)
                }),
            },
        );
        Ok(())
    }

    /// Register a command operating on a snapshot of the clicked record.
    pub fn register_row<R: Record>(
        &mut self,
        name: &str,
        handler: impl Fn(R) -> Result<RowChange<R>, String> + Send + Sync + 'static,
    ) -> Checked<()> {
        self.add_row(
            name,
            R::SCHEMA,
            None,
            Arc::new(move |row, _| handler(R::from_fields(row)?).map(RowChange::encode)),
        )
    }

    /// Bind additional named signal inputs alongside the clicked record.
    pub fn register_row_with<R: Record, I: Record>(
        &mut self,
        name: &str,
        handler: impl Fn(R, I) -> Result<RowChange<R>, String> + Send + Sync + 'static,
    ) -> Checked<()> {
        validate_record(I::SCHEMA)?;
        self.add_row(
            name,
            R::SCHEMA,
            Some(I::SCHEMA),
            Arc::new(move |row, inputs| {
                handler(R::from_fields(row)?, I::from_fields(inputs)?).map(RowChange::encode)
            }),
        )
    }

    fn add_row(
        &mut self,
        name: &str,
        row: Schema,
        input: Option<Schema>,
        run: RowHandler,
    ) -> Checked<()> {
        validate(name)?;
        if name.parse::<crate::ListAction>().is_ok() || self.contains(name) {
            return Err("reserved or duplicate row command");
        }
        RowSchema::new(row.name, row.fields.iter().copied().map(Ok))?;
        self.actions
            .insert(name.into(), RowRegistration { row, input, run });
        Ok(())
    }

    /// Deterministic ambient declarations for the Rattle Native TSX frontend.
    pub fn typescript(&self) -> Checked<String> {
        let mut schemas = BTreeMap::new();
        let mut rows = BTreeSet::new();
        let mut records: Vec<_> = self
            .commands
            .values()
            .flat_map(|cmd| [cmd.input, cmd.output])
            .collect();
        for action in self.actions.values() {
            rows.insert(action.row.name);
            records.push(action.row);
            records.extend(action.input);
        }
        for cmd in self.inserts.values() {
            rows.insert(cmd.row.name);
            records.extend([cmd.input, cmd.row]);
        }
        for record in records {
            let nested = record.fields.iter().filter_map(|(_, kind)| match kind {
                Kind::Rows(row) => {
                    rows.insert(row.name);
                    Some(*row)
                }
                _ => None,
            });
            for schema in std::iter::once(record).chain(nested) {
                if let Some(old) = schemas.insert(schema.name, schema)
                    && old != schema
                {
                    return Err("conflicting bridge record names");
                }
            }
        }
        let mut text = String::from(
            "// Generated by ./rattle-native bindings. Edit the Rust records to change these types.\ndeclare module \"rsh\" {\n  export namespace Records {\n",
        );
        for schema in schemas.values() {
            writeln!(text, "    export interface {} {{", schema.name).unwrap();
            for &(key, kind) in schema.fields {
                let ty = match kind {
                    Kind::Text => "string",
                    Kind::Number => "number",
                    Kind::List => "readonly string[]",
                    Kind::Rows(row) => {
                        writeln!(text, "      readonly {key}: readonly {}[];", row.name).unwrap();
                        continue;
                    }
                };
                writeln!(text, "      readonly {key}: {ty};").unwrap();
            }
            text.push_str("    }\n");
        }
        text.push_str("  }\n");
        for name in rows {
            writeln!(
                text,
                "  export function collection(name: \"{name}\"): CollectionSignal<Records.{name}>;"
            )
            .unwrap();
        }
        for (name, cmd) in &self.commands {
            writeln!(text, "  export function request(name: \"{name}\", input: Inputs<Records.{}>, output: Outputs<Records.{}>, status: StringSignal): void;", cmd.input.name, cmd.output.name).unwrap();
        }
        for (name, cmd) in &self.inserts {
            writeln!(text, "  export function requestInsert(name: \"{name}\", input: Inputs<Records.{}>, target: CollectionSignal<Records.{}>, status: StringSignal): void;", cmd.input.name, cmd.row.name).unwrap();
        }
        for (name, cmd) in &self.actions {
            let extra = cmd
                .input
                .map(|input| format!("input: Inputs<Records.{}>, ", input.name))
                .unwrap_or_default();
            writeln!(text, "  export function requestRow(name: \"{name}\", id: RowId<Records.{}>, {extra}status: StringSignal): void;", cmd.row.name).unwrap();
        }
        text.push_str("}\n");
        Ok(text)
    }
}
