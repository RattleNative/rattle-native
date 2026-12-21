//! Evaluate summaries against the proposed graph, before saving or publishing.
//! A transaction shares one selection across aggregates with identical inputs.
use crate::{
    Checked, Graph,
    bridge::{Field, Fields, Kind, RowSchema},
    query::Query,
    reactive::Value,
    tasks::Tasks,
};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

#[derive(Debug, PartialEq, Eq, Hash, Clone)]
struct Input {
    source: usize,
    filter: Option<usize>,
    projections: String,
}

struct Selection {
    query: Query,
    rows: Vec<usize>,
    completed: usize,
}

#[derive(Default)]
pub(crate) struct Selections {
    rows: HashMap<Input, Selection>,
    // A table and its matching count label share one SQL count per commit.
    #[cfg(feature = "sqlite")]
    pub counts: HashMap<(String, String), usize>,
    #[cfg(feature = "sqlite")]
    pub pages: HashMap<usize, crate::list::Page>,
}

#[derive(Debug)]
enum Op {
    Count(Option<bool>),
    Sum(String, Option<bool>),
    Group(String, Option<String>, RowSchema),
}

#[derive(Debug)]
pub(crate) struct Aggregate {
    input: Input,
    query: Query,
    op: Op,
}

fn status(value: &str) -> Checked<Option<bool>> {
    match value {
        "all" => Ok(None),
        "open" => Ok(Some(false)),
        "done" => Ok(Some(true)),
        _ => Err("invalid aggregate status"),
    }
}

fn total(sum: i128) -> Checked<i64> {
    sum.try_into()
        .map_err(|_| "aggregate sum exceeds signed 64-bit range")
}

impl Aggregate {
    pub fn parse(graph: &Graph, fields: &[&str]) -> Checked<Self> {
        let &[op, source, filter, projections, key, option] = fields else {
            return Err("invalid aggregate definition");
        };
        let mut schema = graph.row_schema(source);
        let source = graph.list_index(source)?;
        if graph.grouped(source) {
            return Err("cannot aggregate a grouped list");
        }
        let filter = (filter != "-")
            .then(|| graph.string_index(filter))
            .transpose()?;
        let query = if projections == "-" {
            Query::default()
        } else {
            let schema = schema.as_mut().ok_or("lookups require a collection")?;
            Query::parse(
                graph,
                source,
                &format!("{projections} - -"),
                Arc::make_mut(schema),
            )?
        };
        let kind = |field: &str| schema.as_ref().and_then(|s| s.columns.get(field)).copied();
        let numeric = |field: &str| {
            if kind(field) == Some(Kind::Number) {
                Ok(field.to_owned())
            } else {
                Err("sum requires a numeric field")
            }
        };
        let op = match op {
            "count" if key == "-" => Op::Count(status(option)?),
            "sum" => Op::Sum(numeric(key)?, status(option)?),
            "groupBy" => {
                let key_type = match kind(key) {
                    Some(Kind::Text) => "string",
                    Some(Kind::Number) => "number",
                    _ => return Err("unknown grouping field"),
                };
                let sum = (option != "-").then(|| numeric(option)).transpose()?;
                let extra = if sum.is_some() { ",sum:number" } else { "" };
                let columns = format!(
                    "id:number,key:{key_type},count:number,open:number,completed:number,percent:number{extra}"
                );
                Op::Group(key.into(), sum, RowSchema::parse("Group", &columns)?)
            }
            _ => return Err("invalid aggregate operation"),
        };
        Ok(Self {
            input: Input {
                source,
                filter,
                projections: projections.into(),
            },
            query,
            op,
        })
    }

    #[cfg(feature = "sqlite")]
    pub(crate) fn filtered_count(&self, filter: usize) -> Option<(usize, &Query, Option<bool>)> {
        let Op::Count(status) = self.op else {
            return None;
        };
        (self.input.filter == Some(filter)).then_some((self.input.source, &self.query, status))
    }

    #[cfg(feature = "sqlite")]
    pub fn sqlite_count(
        &self,
        db: &crate::storage::sqlite::Database,
        members: &[usize],
        values: &[Value],
        cache: &mut Selections,
    ) -> Checked<Option<Value>> {
        if !members.contains(&self.input.source) {
            return Ok(None);
        }
        let Op::Count(status) = self.op else {
            return Err("paged collections support only count()");
        };
        let text = self
            .input
            .filter
            .map(|i| values[i].text())
            .transpose()?
            .unwrap_or("");
        let matches = db
            .selection(members, self.input.source, &self.query, text)?
            .count(status, cache)?;
        Ok(Some(Value::Number(matches as i64)))
    }

    pub fn initial(&self) -> Value {
        match &self.op {
            Op::Group(_, _, schema) => Value::List(Arc::new(Tasks::collection(schema.clone()))),
            _ => Value::Number(0),
        }
    }

    pub fn changed(&self, dirty: &[bool]) -> bool {
        dirty[self.input.source]
            || self.input.filter.is_some_and(|i| dirty[i])
            || self.query.changed(dirty)
    }

    pub fn eval(&self, values: &[Value], cache: &mut Selections) -> Checked<Value> {
        let tasks = values[self.input.source].list()?;
        let search = match self.input.filter {
            Some(i) => values[i].text()?.trim().to_lowercase(),
            None => String::new(),
        };
        if search.is_empty()
            && let Op::Count(status) = self.op
        {
            return Ok(Value::Number(
                status.map_or(tasks.len(), |done| tasks.count(done)) as i64,
            ));
        }
        let selection = cache.rows.entry(self.input.clone()).or_insert_with(|| {
            let query = self.query.snapshot(values);
            let mut rows = Vec::new();
            let mut completed = 0;
            for (i, task) in tasks.iter().enumerate() {
                if search.is_empty()
                    || query
                        .searchable(&task.text, tasks.record(i))
                        .contains(&search)
                {
                    rows.push(i);
                    completed += usize::from(task.done);
                }
            }
            Selection {
                query,
                rows,
                completed,
            }
        });
        let field = |pos, key: &str| {
            selection
                .query
                .field(tasks.record(pos).unwrap(), key)
                .unwrap()
        };
        let number = |pos, key: &str| match field(pos, key) {
            Field::Number(n) => i128::from(*n),
            _ => unreachable!("validated sum field"),
        };
        match &self.op {
            Op::Count(status) => Ok(Value::Number(match status {
                None => selection.rows.len(),
                Some(true) => selection.completed,
                Some(false) => selection.rows.len() - selection.completed,
            } as i64)),
            Op::Sum(column, status) => {
                let mut sum = 0;
                for &i in &selection.rows {
                    if status.is_none_or(|done| tasks.get(i).done == done) {
                        sum += number(i, column);
                    }
                }
                Ok(Value::Number(total(sum)?))
            }
            Op::Group(column, sum, schema) => {
                let mut groups = BTreeMap::<Key, Bucket>::new();
                for &i in &selection.rows {
                    let key = match field(i, column) {
                        Field::Text(text) => Key::Text(text),
                        Field::Number(n) => Key::Number(*n),
                        _ => unreachable!("validated grouping field"),
                    };
                    let task = tasks.get(i);
                    let bucket = groups.entry(key).or_insert_with(|| Bucket {
                        id: task.id,
                        ..Bucket::default()
                    });
                    bucket.id = bucket.id.min(task.id);
                    bucket.count += 1;
                    bucket.completed += i64::from(task.done);
                    if let Some(key) = sum {
                        bucket.sum += number(i, key);
                    }
                }
                let rows = groups
                    .into_iter()
                    .map(|(key, bucket)| bucket.fields(key, sum.is_some()))
                    .collect::<Checked<_>>()?;
                let tasks = Tasks::collection(schema.clone()).reconcile(rows)?;
                Ok(Value::List(Arc::new(tasks)))
            }
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key<'a> {
    Text(&'a str),
    Number(i64),
}

#[derive(Default)]
struct Bucket {
    id: u64,
    count: i64,
    completed: i64,
    sum: i128,
}

impl Bucket {
    fn fields(self, key: Key, summed: bool) -> Checked<Fields> {
        let key = match key {
            Key::Text(text) => Field::Text(text.into()),
            Key::Number(n) => Field::Number(n),
        };
        let mut row = Fields::from([
            ("id".into(), Field::Number(self.id as i64)),
            ("key".into(), key),
            ("count".into(), Field::Number(self.count)),
            ("open".into(), Field::Number(self.count - self.completed)),
            ("completed".into(), Field::Number(self.completed)),
            (
                "percent".into(),
                Field::Number(self.completed * 100 / self.count),
            ),
        ]);
        if summed {
            row.insert("sum".into(), Field::Number(total(self.sum)?));
        }
        Ok(row)
    }
}
