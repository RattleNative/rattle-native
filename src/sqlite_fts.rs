//! Optional persistent indexes for literal substring search. An ordinary
//! trigger invalidates the index even when a writer has no FTS5 support.
use super::{Database, INVALID, OPEN, Table, WRITE};
use crate::{Checked, Runtime, bridge::Kind};
use rusqlite::{Connection, TransactionBehavior, functions::FunctionFlags};
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const BUILD: &str = "cannot build the SQLite search index";
const UNSUPPORTED: &str = "SQLite with FTS5 trigram support is required";
const PERSIST: &str = "index requires a SQLite-paged bundle";

fn format_version() -> String {
    format!("trigram-1-{:?}", char::UNICODE_VERSION)
}

pub(super) fn register_lower(db: &Connection) -> Checked<()> {
    db.create_scalar_function(
        "rsh_lower",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| Ok(ctx.get_raw(0).as_str()?.to_lowercase()),
    )
    .map_err(|_| OPEN)
}

impl Table {
    pub(super) fn text_fields(&self) -> Option<String> {
        let fields: Vec<_> = self
            .columns
            .iter()
            .enumerate()
            .filter(|(_, (_, ty))| *ty == Kind::Text)
            .map(|(i, (name, _))| format!("r.f{i}_{name}"))
            .collect();
        (!fields.is_empty()).then(|| fields.join(" || ' ' || "))
    }

    pub(super) fn search_index(&self) -> String {
        format!("rsh_fts_{}", self.name)
    }

    pub(super) fn has_index(&self, db: &Connection) -> bool {
        // Preparing the MATCH also checks module and tokenizer availability.
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM rsh_fts_ready WHERE source=?1 AND format=?2)",
            [&self.name, &format_version()],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(false)
            && self.has_fts_table(db)
    }

    fn has_fts_table(&self, db: &Connection) -> bool {
        let name = self.search_index();
        db.prepare(&format!("SELECT rowid FROM {name} WHERE {name} MATCH ?1"))
            .is_ok()
    }

    // TEMP triggers belong only to this validated writer connection. External
    // tools can still write without rsh_lower or FTS5 and invalidate the index.
    pub(super) fn track_writes(&self, db: &Connection) -> Checked<()> {
        let source = &self.name;
        let name = self.search_index();
        let fields = self.text_fields().ok_or(INVALID)?;
        let old = fields.replace("r.", "old.");
        let new = fields.replace("r.", "new.");
        let remove = format!(
            "INSERT INTO {name}({name},rowid,body) VALUES('delete',old.id,rsh_lower({old}));"
        );
        let add = format!("INSERT INTO {name}(rowid,body) VALUES(new.id,rsh_lower({new}));");
        db.execute_batch(&format!(
            "CREATE TEMP TRIGGER IF NOT EXISTS {name}_add AFTER INSERT ON main.{source}
               BEGIN {add} END;
             CREATE TEMP TRIGGER IF NOT EXISTS {name}_remove AFTER DELETE ON main.{source}
               BEGIN {remove} END;
             CREATE TEMP TRIGGER IF NOT EXISTS {name}_edit AFTER UPDATE ON main.{source}
               WHEN old.id != new.id OR ({old}) != ({new})
               BEGIN {remove} {add} END;"
        ))
        .map_err(|_| WRITE)
    }

    pub(super) fn mark_ready(&self, db: &Connection) -> rusqlite::Result<()> {
        db.execute(
            "INSERT OR REPLACE INTO rsh_fts_ready(source,format) VALUES(?1,?2)",
            [&self.name, &format_version()],
        )?;
        Ok(())
    }

    fn index(&self, db: &Connection, fields: &str) -> rusqlite::Result<usize> {
        let source = &self.name;
        let name = self.search_index();
        // A contentless index stores postings without duplicating the source text.
        db.execute_batch(&format!(
            "CREATE VIRTUAL TABLE IF NOT EXISTS {name}
                USING fts5(body,content='',tokenize='trigram case_sensitive 1');
             INSERT INTO {name}({name}) VALUES('delete-all');"
        ))?;
        let rows = db.execute(
            &format!(
                "INSERT INTO {name}(rowid,body)
             SELECT r.id,rsh_lower({fields}) FROM {source} AS r"
            ),
            [],
        )?;
        for event in ["INSERT", "UPDATE", "DELETE"] {
            // All identifiers derive from the validated physical schema.
            db.execute_batch(&format!(
                "CREATE TRIGGER IF NOT EXISTS {name}_{event} AFTER {event} ON {source}
                 BEGIN DELETE FROM rsh_fts_ready WHERE source='{source}'; END;"
            ))?;
        }
        self.mark_ready(db)?;
        Ok(rows)
    }
}

impl Runtime {
    /// Opt a closed paged store into FTS5, or rebuild all of its indexes.
    pub fn rebuild_search_indexes(bundle: &str, root: &Path) -> Checked<usize> {
        let ui = Self::load(bundle)?;
        let plan = ui
            .persistence
            .as_ref()
            .filter(|_| ui.graph.paged)
            .ok_or(PERSIST)?;
        let schemas = plan
            .names
            .iter()
            .map(|name| ui.graph.row_schema(name).ok_or(INVALID))
            .collect::<Checked<Vec<_>>>()?;
        let (mut store, _) = Database::open(root, plan, schemas, 0, true)?;
        let db = &mut store.db;
        db.execute_batch("PRAGMA query_only=OFF;")
            .map_err(|_| OPEN)?;
        let (tx, count) = build(db, store.version, &store.tables)?;
        tx.commit().map_err(|_| BUILD)?;
        Ok(count)
    }

    /// Start a repair of previously indexed, invalidated collections. A new
    /// store is never opted in implicitly. Returns false if there is no work.
    pub fn start_search_rebuild(&mut self) -> Checked<bool> {
        let Some(db) = self.graph.page_db_mut() else {
            return Ok(false);
        };
        if db.rebuild.is_some() {
            return Ok(false);
        }
        let stale: Vec<_> = db
            .tables
            .iter()
            .filter(|t| !t.indexed && t.has_fts_table(&db.db))
            .cloned()
            .collect();
        if stale.is_empty() {
            return Ok(false);
        }
        db.rebuild = Some(Rebuild::start(db, stale)?);
        Ok(true)
    }

    pub fn search_rebuild_pending(&self) -> bool {
        self.graph.page_db().is_some_and(|db| db.rebuild.is_some())
    }

    /// Poll without waiting for indexing. The current rows remain valid.
    /// On success, subsequent queries can use the repaired indexes.
    pub fn poll_search_rebuild(&mut self) -> Checked<Option<usize>> {
        let Some(db) = self.graph.page_db_mut() else {
            return Ok(None);
        };
        if !db.rebuild.as_ref().is_some_and(Rebuild::finished) {
            return Ok(None);
        }
        let mut job = db.rebuild.take().unwrap();
        let count = job.handle.take().unwrap().join().map_err(|_| BUILD)??;
        // Sample the reader FIRST. Any third-party commit before this sample
        // must also be visible on the writer. Later ones trip check_version.
        let version = super::data_version(&db.db).map_err(|_| INVALID)?;
        if !job.own_commit() {
            return Err(super::CHANGED);
        }
        db.version = version;
        for table in &mut db.tables {
            table.indexed = table.has_index(&db.db);
        }
        db.check_version()?;
        // An in-flight draft may have cached counts for the scan path.
        self.graph.label_updates = None;
        self.committed()?;
        Ok(Some(count))
    }
}

fn build<'a>(
    db: &'a mut Connection,
    version: i64,
    tables: &[Table],
) -> Checked<(rusqlite::Transaction<'a>, usize)> {
    register_lower(db)?;
    db.execute_batch(
        "CREATE VIRTUAL TABLE temp.rsh_fts_probe
             USING fts5(body,content='',tokenize='trigram case_sensitive 1');",
    )
    .map_err(|_| UNSUPPORTED)?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| OPEN)?;
    if super::data_version(&tx).map_err(|_| INVALID)? != version {
        return Err(INVALID);
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS rsh_fts_ready(
                source TEXT PRIMARY KEY, format TEXT NOT NULL
             ) STRICT;",
    )
    .map_err(|_| BUILD)?;
    let mut count = 0;
    for table in tables {
        if let Some(fields) = table.text_fields() {
            count += table.index(&tx, &fields).map_err(|_| BUILD)?;
        }
    }
    Ok((tx, count))
}

// SQLite data_version ignores a connection's own commits. Keep the writer
// until handoff so that readers can distinguish our index-only commit from
// unrelated writes. The mutex is held for publication, never for the scan.
#[derive(Debug)]
pub(super) struct Rebuild {
    version: i64,
    published: Arc<Mutex<Option<Connection>>>,
    cancel: Arc<AtomicBool>,
    handle: Option<JoinHandle<Checked<usize>>>,
}

impl Rebuild {
    fn start(store: &Database, stale: Vec<Table>) -> Checked<Self> {
        let mut db = Connection::open_with_flags(
            &store.lock.path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )
        .map_err(|_| OPEN)?;
        db.busy_timeout(Duration::from_secs(2)).map_err(|_| OPEN)?;
        // Avoid an exclusive rollback-journal lock during the bulk insert.
        db.execute_batch(
            "PRAGMA trusted_schema=OFF; PRAGMA cache_spill=OFF; PRAGMA synchronous=FULL;",
        )
        .map_err(|_| OPEN)?;
        let version = super::data_version(&db).map_err(|_| OPEN)?;
        store.check_version()?;
        let published = Arc::new(Mutex::new(None));
        let result = published.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let stopped = cancel.clone();
        db.progress_handler(1000, Some(move || stopped.load(Ordering::Relaxed)))
            .map_err(|_| OPEN)?;
        let handle = thread::Builder::new()
            .name("rsh-index".into())
            .spawn(move || {
                let (tx, count) = build(&mut db, version, &stale)?;
                let mut slot = result.lock().map_err(|_| BUILD)?;
                tx.commit().map_err(|_| BUILD)?;
                *slot = Some(db);
                Ok(count)
            })
            .map_err(|_| BUILD)?;
        Ok(Self {
            version,
            published,
            cancel,
            handle: Some(handle),
        })
    }

    // Background filters can overlap publication but never own the worker.
    pub(super) fn observer(&self) -> Self {
        Self {
            version: self.version,
            published: self.published.clone(),
            cancel: self.cancel.clone(),
            handle: None,
        }
    }

    fn finished(&self) -> bool {
        self.handle.as_ref().is_some_and(JoinHandle::is_finished)
    }

    pub(super) fn own_commit(&self) -> bool {
        self.published.lock().is_ok_and(|slot| {
            slot.as_ref()
                .is_some_and(|db| super::data_version(db).ok() == Some(self.version))
        })
    }
}

impl Drop for Rebuild {
    fn drop(&mut self) {
        if let Some(worker) = self.handle.take() {
            self.cancel.store(true, Ordering::Relaxed);
            let _ = worker.join();
        }
    }
}
