//! One database per typed collection or application model. Only validated
//! column names enter SQL. Record data always travels as bound parameters.
use super::{CollectionWrite, Plan, Store, private_file};
use crate::{
    Checked,
    bridge::{Field, Fields, Kind, RowSchema},
    tasks::{Change, Tasks},
};
use rusqlite::{
    Connection, TransactionBehavior, params, params_from_iter,
    types::{Value, ValueRef},
};
use std::{collections::HashSet, path::Path, sync::Arc, time::Duration};

#[path = "sqlite_fts.rs"]
mod fts;
#[path = "sqlite_page.rs"]
mod paging;
pub(crate) use paging::Selection;

const CHANGED: &str = "SQLite collection changed externally, reopen the application";
const OPEN: &str = "cannot open SQLite collection";
const INVALID: &str = "invalid SQLite collection or incompatible schema";
const WRITE: &str = "cannot commit SQLite collection, change cancelled";

#[derive(Debug)]
pub(crate) struct Database {
    db: Connection,
    rebuild: Option<fts::Rebuild>,
    lock: Arc<Store>,
    version: i64,
    tables: Vec<Table>,
}

#[derive(Clone, Debug)]
struct Table {
    indexed: bool,
    name: String,
    metadata_key: String,
    columns: Vec<(String, Kind)>,
    last_id: i64,
    insert: String,
    update: String,
}

fn data_version(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row("PRAGMA data_version", [], |r| r.get(0))
}

fn register_search(db: &Connection) -> Checked<()> {
    use rusqlite::functions::FunctionFlags;
    db.create_scalar_function(
        "rsh_contains",
        2,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let text = ctx.get_raw(0).as_str()?;
            let term = ctx.get_raw(1).as_str()?;
            Ok(text.to_lowercase().contains(term))
        },
    )
    .map_err(|_| OPEN)?;
    Ok(())
}

impl Database {
    // Open on the worker. The original connection checks its own data_version
    // at publication, since SQLite version numbers are local to a connection.
    pub(crate) fn reader(
        &self,
    ) -> impl FnOnce(Arc<std::sync::atomic::AtomicBool>) -> Checked<Self> + Send + use<> {
        let rebuild = self.rebuild.as_ref().map(fts::Rebuild::observer);
        let lock = self.lock.clone();
        let tables = self.tables.clone();
        move |cancel| {
            let db =
                Connection::open_with_flags(&lock.path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                    .map_err(|_| OPEN)?;
            db.busy_timeout(Duration::from_millis(50))
                .map_err(|_| OPEN)?;
            db.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA query_only=ON;")
                .map_err(|_| OPEN)?;
            register_search(&db)?;
            db.progress_handler(
                1000,
                Some(move || cancel.load(std::sync::atomic::Ordering::Relaxed)),
            )
            .map_err(|_| OPEN)?;
            let version = data_version(&db).map_err(|_| OPEN)?;
            Ok(Self {
                db,
                rebuild,
                lock,
                version,
                tables,
            })
        }
    }

    pub fn open(
        root: &Path,
        plan: &Plan,
        schemas: Vec<Arc<RowSchema>>,
        limit: usize,
        paged: bool,
    ) -> Checked<(Self, Vec<Tasks>)> {
        let file = if plan.model {
            "app.model"
        } else {
            &plan.names[0]
        };
        let lock = Store::acquire(root, &plan.namespace, file, "sqlite3")?;
        private_file()
            .create(true)
            .truncate(false)
            .open(&lock.path)
            .map_err(|_| OPEN)?;
        let mut db = Connection::open(&lock.path).map_err(|_| OPEN)?;
        if paged {
            register_search(&db)?;
        }
        db.busy_timeout(Duration::from_millis(100))
            .map_err(|_| OPEN)?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF; PRAGMA synchronous=FULL;",
        )
        .map_err(|_| OPEN)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| OPEN)?;
        let version = data_version(&tx).map_err(|_| OPEN)?;
        let empty: bool = tx
            .query_row("SELECT NOT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
                r.get(0)
            })
            .map_err(|_| INVALID)?;
        if empty {
            let key = if plan.model {
                "member INTEGER PRIMARY KEY"
            } else {
                "singleton INTEGER PRIMARY KEY CHECK(singleton=1)"
            };
            tx.execute_batch(&format!("CREATE TABLE metadata ({key}, schema_key TEXT NOT NULL, last_id INTEGER NOT NULL CHECK(last_id>=0)) STRICT;")).map_err(|_| OPEN)?;
        } else {
            let count: i64 = tx
                .query_row("SELECT count(*) FROM metadata", [], |r| r.get(0))
                .map_err(|_| INVALID)?;
            if count != schemas.len() as i64 {
                return Err(INVALID);
            }
        }
        let mut tables = Vec::new();
        let mut rows = Vec::new();
        for (member, schema) in schemas.into_iter().enumerate() {
            let (mut table, tasks) =
                Table::load(&tx, plan, member, schema, (!paged).then_some(limit), empty)?;
            table.indexed = table.has_index(&tx);
            tables.push(table);
            rows.push(tasks);
        }
        if paged
            && tx
                .prepare("PRAGMA foreign_key_check")
                .map_err(|_| INVALID)?
                .exists([])
                .map_err(|_| INVALID)?
        {
            return Err(INVALID);
        }
        tx.commit().map_err(|_| OPEN)?;
        if paged {
            db.execute_batch("PRAGMA query_only=ON;")
                .map_err(|_| OPEN)?;
        } else if tables.iter().any(|table| table.indexed) {
            fts::register_lower(&db)?;
            for table in tables.iter().filter(|table| table.indexed) {
                table.track_writes(&db)?;
            }
        }
        Ok((
            Self {
                db,
                rebuild: None,
                lock: Arc::new(lock),
                version,
                tables,
            },
            rows,
        ))
    }

    // Stage the new windows and derived counts on this same connection.
    // A failed query, constraint, or commit rolls back the row and FTS together.
    pub(crate) fn edit_cells<T>(
        &self,
        member: usize,
        changes: &[crate::table_edit::Change],
        undo: bool,
        stage: impl FnOnce() -> Checked<T>,
    ) -> Checked<T> {
        if self.rebuild.is_some() {
            return Err("search index rebuild in progress, retry saving shortly");
        }
        let table = self.tables.get(member).ok_or(INVALID)?;
        self.db
            .execute_batch("PRAGMA query_only=OFF")
            .map_err(|_| WRITE)?;
        let result = (|| {
            let tx = rusqlite::Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)
                .map_err(|_| WRITE)?;
            self.check_version()?;
            if table.indexed {
                fts::register_lower(&tx)?;
                table.track_writes(&tx)?;
            }
            let mut statements = std::collections::HashMap::new();
            for change in changes {
                let stmt = match statements.entry(change.key.as_str()) {
                    std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::hash_map::Entry::Vacant(e) => {
                        let (i, (key, _)) = table
                            .columns
                            .iter()
                            .enumerate()
                            .find(|(_, (name, _))| *name == change.key)
                            .ok_or(INVALID)?;
                        // Undo may target an offscreen row. Check the expected value
                        // as well as the ID before applying a saved delta.
                        let sql = format!(
                            "UPDATE {} SET f{i}_{key}=?1 WHERE id=?2 AND f{i}_{key}=?3",
                            table.name
                        );
                        e.insert(tx.prepare(&sql).map_err(|_| WRITE)?)
                    }
                };
                let (expected, value) = if undo {
                    (&change.after, &change.before)
                } else {
                    (&change.before, &change.after)
                };
                if stmt
                    .execute(params![value, change.id as i64, expected])
                    .map_err(|_| WRITE)?
                    != 1
                {
                    return Err(CHANGED);
                }
            }
            drop(statements);
            if table.indexed {
                table.mark_ready(&tx).map_err(|_| WRITE)?;
            }
            let frame = stage()?;
            tx.commit().map_err(|_| WRITE)?;
            Ok(frame)
        })();
        // FTS5 flushes postings during commit, so restore the read guard
        // afterwards. Never discard a frame once its write has committed.
        let _ = self.db.execute_batch("PRAGMA query_only=ON");
        result
    }

    pub fn save(&mut self, writes: &[CollectionWrite<'_>]) -> Checked<()> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| WRITE)?;
        if data_version(&tx).map_err(|_| WRITE)? != self.version {
            return Err(CHANGED);
        }
        for write in writes {
            let table = &self.tables[write.member];
            table.save(&tx, write.tasks, write.edit)?;
            // The persistent invalidation trigger also runs for our own writes.
            // Restore readiness only after the row and its postings both succeed.
            if table.indexed {
                table.mark_ready(&tx).map_err(|_| WRITE)?;
            }
        }
        tx.commit().map_err(|_| WRITE)
    }
}

impl Table {
    fn load(
        tx: &Connection,
        plan: &Plan,
        member: usize,
        schema: Arc<RowSchema>,
        limit: Option<usize>,
        empty: bool,
    ) -> Checked<(Self, Tasks)> {
        let table = |i: usize| format!("c{i}_{}", plan.names[i]);
        let name = if plan.model {
            table(member)
        } else {
            "records".into()
        };
        let slot = member + 1;
        let metadata_key = if plan.model {
            format!("member={slot}")
        } else {
            "singleton=1".into()
        };
        let columns: Vec<_> = schema
            .columns
            .iter()
            .filter(|(k, _)| k.as_str() != "id")
            .map(|(k, ty)| (k.clone(), *ty))
            .collect();
        let mut definition = String::from(
            "id INTEGER PRIMARY KEY CHECK(id>0), position INTEGER NOT NULL CHECK(position>=0), done INTEGER NOT NULL CHECK(done IN (0,1))",
        );
        let mut names = String::from("id,position,done");
        let mut values = String::from("?1,?2,?3");
        let mut assignments = String::from("position=?2,done=?3");
        // Prefix with a column index since SQLite folds ASCII identifiers.
        for (i, (name, kind)) in columns.iter().enumerate() {
            let column = format!("f{i}_{name}");
            let ty = match kind {
                Kind::Number => "INTEGER",
                Kind::Text => "TEXT",
                _ => return Err(INVALID),
            };
            let param = i + 4;
            definition.push_str(&format!(", {column} {ty} NOT NULL"));
            if let Some(r) = plan
                .relations
                .iter()
                .find(|r| r.child == member && r.field == *name)
            {
                definition.push_str(&format!(
                    " REFERENCES {}(id) DEFERRABLE INITIALLY DEFERRED",
                    table(r.parent)
                ));
            }
            names.push_str(&format!(",{column}"));
            values.push_str(&format!(",?{param}"));
            assignments.push_str(&format!(",{column}=?{param}"));
        }
        let signature = if plan.model {
            format!("model-1 {name} {} {definition}", schema.name)
        } else {
            format!("rsh-1 {} {definition}", schema.name)
        };
        if empty {
            tx.execute_batch(&format!(
                "CREATE TABLE {name} ({definition}) STRICT;
                CREATE INDEX {name}_position ON {name}(position);"
            ))
            .map_err(|_| OPEN)?;
            tx.execute(
                "INSERT INTO metadata VALUES(?1,?2,0)",
                params![slot as i64, signature],
            )
            .map_err(|_| OPEN)?;
        }
        let last_id: i64 = tx.query_row(
            &format!("SELECT last_id FROM metadata WHERE {metadata_key} AND schema_key=?1 AND last_id>=0"),
            [&signature], |r| r.get(0)
        ).map_err(|_| INVALID)?;
        let mut tasks = Tasks::collection((*schema).clone());
        tasks.last_id = last_id;
        if let Some(limit) = limit {
            let mut stmt = tx
                .prepare(&format!(
                    "SELECT {names} FROM {name} ORDER BY position LIMIT ?1"
                ))
                .map_err(|_| INVALID)?;
            let mut seen = HashSet::new();
            let mut rows = stmt.query([limit as i64 + 1]).map_err(|_| INVALID)?;
            while let Some(row) = rows.next().map_err(|_| INVALID)? {
                if tasks.len() == limit {
                    return Err("saved collection exceeds configured list limit");
                }
                let pos: i64 = row.get(1).map_err(|_| INVALID)?;
                if pos != tasks.len() as i64 {
                    return Err(INVALID);
                }
                let done = match row.get::<_, i64>(2).map_err(|_| INVALID)? {
                    0 => false,
                    1 => true,
                    _ => return Err(INVALID),
                };
                let id: i64 = row.get(0).map_err(|_| INVALID)?;
                if !seen.insert(id) {
                    return Err(INVALID);
                }
                let mut fields = Fields::from([("id".into(), Field::Number(id))]);
                for (i, (key, kind)) in columns.iter().enumerate() {
                    let field = match (kind, row.get_ref(i + 3).map_err(|_| INVALID)?) {
                        (Kind::Number, ValueRef::Integer(n)) => Field::Number(n),
                        (Kind::Text, ValueRef::Text(bytes)) if bytes.len() <= 512 => {
                            Field::Text(std::str::from_utf8(bytes).map_err(|_| INVALID)?.into())
                        }
                        _ => return Err(INVALID),
                    };
                    fields.insert(key.clone(), field);
                }
                tasks.restore(fields, done)?;
            }
        } else {
            // Check the source order without building Rust tasks or an ID set.
            let valid: bool = tx
                .query_row(
                    &format!(
                        "SELECT count(*)=0 OR (min(position)=0 AND max(position)=count(*)-1
                 AND count(DISTINCT position)=count(*) AND min(id)>0 AND max(id)<=?1) FROM {name}"
                    ),
                    [last_id],
                    |row| row.get(0),
                )
                .map_err(|_| INVALID)?;
            if !valid {
                return Err(INVALID);
            }
        }
        let insert = format!("INSERT INTO {name}({names}) VALUES({values})");
        let update = format!("UPDATE {name} SET {assignments} WHERE id=?1");
        Ok((
            Self {
                name,
                indexed: false,
                metadata_key,
                last_id,
                columns,
                insert,
                update,
            },
            tasks,
        ))
    }

    fn save(&self, tx: &Connection, tasks: &Tasks, edit: Option<Change>) -> Checked<()> {
        let name = &self.name;
        let write_row = |stmt: &mut rusqlite::Statement<'_>, pos: usize| -> Checked<()> {
            let record = tasks.record(pos).ok_or(INVALID)?;
            let task = tasks.get(pos);
            let mut args = vec![
                Value::Integer(task.id as i64),
                Value::Integer(pos as i64),
                Value::Integer(task.done.into()),
            ];
            for (name, _) in &self.columns {
                args.push(match record.get(name) {
                    Some(Field::Text(s)) => Value::Text(s.clone()),
                    Some(Field::Number(n)) => Value::Integer(*n),
                    _ => return Err(INVALID),
                });
            }
            if stmt.execute(params_from_iter(args)).map_err(|_| WRITE)? != 1 {
                return Err(WRITE);
            }
            Ok(())
        };
        match edit {
            Some(Change::Append) => write_row(
                &mut tx.prepare(&self.insert).map_err(|_| WRITE)?,
                tasks.len() - 1,
            )?,
            Some(Change::Update(pos) | Change::Toggle(pos)) => {
                write_row(&mut tx.prepare(&self.update).map_err(|_| WRITE)?, pos)?
            }
            Some(Change::Swap(a, b)) => {
                for pos in [a, b] {
                    if tx
                        .execute(
                            &format!("UPDATE {name} SET position=?1 WHERE id=?2"),
                            params![pos as i64, tasks.get(pos).id as i64],
                        )
                        .map_err(|_| WRITE)?
                        != 1
                    {
                        return Err(WRITE);
                    }
                }
            }
            Some(Change::Remove(pos)) => {
                if tx
                    .execute(
                        &format!("DELETE FROM {name} WHERE position=?1"),
                        [pos as i64],
                    )
                    .map_err(|_| WRITE)?
                    != 1
                {
                    return Err(WRITE);
                }
                tx.execute(
                    &format!("UPDATE {name} SET position=position-1 WHERE position>?1"),
                    [pos as i64],
                )
                .map_err(|_| WRITE)?;
            }
            None => {
                tx.execute(&format!("DELETE FROM {name}"), [])
                    .map_err(|_| WRITE)?;
                let mut stmt = tx.prepare(&self.insert).map_err(|_| WRITE)?;
                for pos in 0..tasks.len() {
                    write_row(&mut stmt, pos)?;
                }
            }
        }
        if tx
            .execute(
                &format!("UPDATE metadata SET last_id=?1 WHERE {}", self.metadata_key),
                [tasks.last_id],
            )
            .map_err(|_| WRITE)?
            != 1
        {
            return Err(WRITE);
        }
        Ok(())
    }
}
