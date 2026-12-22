//! A single list or a model shares one storage boundary. The sibling lock
//! remains held across renames, including while the data file does not exist.
#[cfg(feature = "sqlite")]
use crate::tasks::Change;
use crate::{Checked, Task, tasks::Tasks, valid_text};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, ErrorKind, Read, Write};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

/// Indices in a relation refer to the sorted member list, independent of
/// signal declaration order. This also fixes table identity across reloads.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Relation {
    pub child: usize,
    pub field: String,
    pub parent: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub namespace: String,
    pub names: Vec<String>,
    pub relations: Vec<Relation>,
    pub model: bool,
}

impl Plan {
    pub fn parse(line: &str, graph: &crate::Graph, typed: bool) -> Checked<Self> {
        let model = line.starts_with("M ");
        let (first, rest) = line[2..].split_once(' ').ok_or("invalid persist record")?;
        let namespace = if model { first } else { rest };
        if namespace.is_empty()
            || namespace.len() > 64
            || !namespace
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err("invalid storage namespace");
        }
        let mut plan = Self {
            namespace: namespace.into(),
            names: Vec::new(),
            relations: Vec::new(),
            model,
        };
        if !model {
            if typed {
                graph.list_index(first)?;
            } else {
                graph.plain_list_index(first)?;
            }
            plan.names.push(first.into());
            return Ok(plan);
        }
        let mut words = rest.split_whitespace();
        for name in words.next().ok_or("missing model collections")?.split(',') {
            if plan.names.len() >= 16
                || graph.row_schema(name).is_none()
                || plan.names.iter().any(|n| n == name)
            {
                return Err("expected distinct typed model collections (up to 16)");
            }
            plan.names.push(name.into());
        }
        plan.names.sort();
        let member = |name| {
            plan.names
                .iter()
                .position(|n| n == name)
                .ok_or("unknown model collection")
        };
        for spec in words {
            let (key, target) = spec.split_once('=').ok_or("expected source.field=target")?;
            let (source, field) = key.split_once('.').ok_or("expected source.field=target")?;
            let child = member(source)?;
            let parent = member(target)?;
            if field == "id"
                || graph.row_schema(source).unwrap().columns.get(field)
                    != Some(&crate::bridge::Kind::Number)
            {
                return Err("relation requires a numeric column other than id");
            }
            if plan
                .relations
                .iter()
                .any(|r| r.child == child && r.field == field)
            {
                return Err("duplicate model relation");
            }
            plan.relations.push(Relation {
                child,
                field: field.into(),
                parent,
            });
        }
        plan.relations.sort();
        Ok(plan)
    }
}

pub(crate) struct CollectionWrite<'a> {
    pub member: usize,
    pub tasks: &'a Arc<Tasks>,
    #[cfg(feature = "sqlite")]
    pub edit: Option<Change>,
}

// Header plus a 20-digit ID, two tabs, flag, 512 UTF-8 bytes and newline.
const MAX_ROW_BYTES: u64 = 536;
const INVALID: &str = "invalid Rattle Native list data, original file left untouched";

#[derive(Debug)]
pub(crate) struct Store {
    path: PathBuf,
    lock: File,
}

impl Drop for Store {
    fn drop(&mut self) {
        // A concurrently spawned child can briefly hold a duplicate file
        // descriptor until exec. Release ownership before closing our copy.
        let _ = self.lock.unlock();
    }
}

fn private_file() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    options.mode(0o600);
    options
}

fn decode(data: &str, limit: usize) -> Checked<(u64, Vec<Task>)> {
    let mut lines = data.strip_suffix('\n').ok_or(INVALID)?.split('\n');
    let header = lines
        .next()
        .and_then(|s| s.strip_prefix("RSH-LIST-1 "))
        .ok_or(INVALID)?;
    let (last, count) = header.split_once(' ').ok_or(INVALID)?;
    let last: u64 = last.parse().map_err(|_| INVALID)?;
    let count: usize = count.parse().map_err(|_| INVALID)?;
    if count > limit {
        return Err("saved list exceeds configured list limit, original file left untouched");
    }
    let mut tasks = Vec::with_capacity(count);
    let mut ids = HashSet::new();
    for line in lines {
        let (id, rest) = line.split_once('\t').ok_or(INVALID)?;
        let id: u64 = id.parse().map_err(|_| INVALID)?;
        let (done, text) = rest.split_once('\t').ok_or(INVALID)?;
        if tasks.len() >= count
            || id == 0
            || id > last
            || !ids.insert(id)
            || text.is_empty()
            || text.trim() != text
            || !valid_text(text)
        {
            return Err(INVALID);
        }
        let done = match done {
            "0" => false,
            "1" => true,
            _ => return Err(INVALID),
        };
        tasks.push(Task {
            id,
            done,
            text: text.into(),
        });
    }
    if tasks.len() != count {
        return Err(INVALID);
    }
    Ok((last, tasks))
}

impl Store {
    fn acquire(root: &Path, namespace: &str, name: &str, extension: &str) -> Checked<Self> {
        let dir = root.join(namespace);
        fs::create_dir_all(&dir).map_err(|_| "cannot create Rattle Native data directory")?;
        let lock = private_file()
            .create(true)
            .truncate(false)
            .open(dir.join(format!("{name}.lock")))
            .map_err(|_| "cannot open list lock")?;
        lock.try_lock()
            .map_err(|_| "cannot lock list, it may already be open")?;
        Ok(Self {
            path: dir.join(format!("{name}.{extension}")),
            lock,
        })
    }

    pub fn open(
        root: &Path,
        namespace: &str,
        name: &str,
        limit: usize,
    ) -> Checked<(Self, u64, Vec<Task>)> {
        let store = Self::acquire(root, namespace, name, "rshdata")?;
        let (last, tasks) = match File::open(&store.path) {
            Ok(file) => {
                let mut data = String::new();
                let max_file = 64 + MAX_ROW_BYTES * limit as u64;
                file.take(max_file + 1)
                    .read_to_string(&mut data)
                    .map_err(|_| "cannot read Rattle Native list")?;
                if data.len() as u64 > max_file {
                    return Err(
                        "saved list exceeds configured size limit, original file left untouched",
                    );
                }
                decode(&data, limit)?
            }
            Err(e) if e.kind() == ErrorKind::NotFound => (0, Vec::new()),
            Err(_) => return Err("cannot open Rattle Native list"),
        };
        Ok((store, last, tasks))
    }

    pub fn save(&self, last: u64, tasks: &Tasks) -> Checked<()> {
        let temp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let file = private_file()
            .create_new(true)
            .open(&temp)
            .map_err(|_| "cannot create list snapshot")?;
        let write = || -> std::io::Result<()> {
            let mut writer = BufWriter::new(file);
            writeln!(writer, "RSH-LIST-1 {last} {}", tasks.len())?;
            for task in tasks.iter() {
                writeln!(
                    writer,
                    "{}\t{}\t{}",
                    task.id,
                    u8::from(task.done),
                    task.text
                )?;
            }
            writer.flush()?;
            writer.get_ref().sync_all()?;
            drop(writer);
            fs::rename(&temp, &self.path)
        };
        if write().is_err() {
            let _ = fs::remove_file(&temp);
            return Err("cannot save list, change cancelled");
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
#[test]
fn dropping_the_store_releases_the_lock_even_with_a_duplicate_descriptor() {
    let root = std::env::temp_dir().join(format!("rsh-store-lock-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let open = || Store::open(&root, "sample", "tasks", crate::DEFAULT_LIST_LIMIT);
    let (store, _, _) = open().unwrap();
    let duplicate = store.lock.try_clone().unwrap();
    assert!(open().is_err());
    drop(store);
    let reopened = open();
    drop(duplicate);
    fs::remove_dir_all(root).unwrap();
    assert!(reopened.is_ok());
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SaveMode {
    #[default]
    Synchronous,
    Background,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SaveStatus {
    #[default]
    Saved,
    Pending,
    Failed,
}

#[derive(Debug)]
pub(crate) enum Persistence {
    Sync(Store),
    #[cfg(feature = "sqlite")]
    Sqlite(Box<sqlite::Database>),
    Background(Writer),
}

impl Persistence {
    pub fn new(store: Store, mode: SaveMode) -> Checked<Self> {
        match mode {
            SaveMode::Synchronous => Ok(Self::Sync(store)),
            SaveMode::Background => Ok(Self::Background(Writer::new(store)?)),
        }
    }
    pub fn save(&mut self, last: u64, writes: &[CollectionWrite<'_>]) -> Checked<()> {
        let single = || match writes {
            [write] if write.member == 0 => Ok(write.tasks),
            _ => Err("expected one stored list"),
        };
        match self {
            Self::Sync(store) => store.save(last, single()?),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(db) => db.save(writes),
            Self::Background(writer) => {
                let tasks = single()?;
                let (lock, wake) = &*writer.shared;
                let mut state = lock.lock().unwrap();
                state.next = Some((last, Arc::clone(tasks)));
                state.status = SaveStatus::Pending;
                wake.notify_one();
                Ok(())
            }
        }
    }
    pub fn status(&self) -> SaveStatus {
        match self {
            #[cfg(feature = "sqlite")]
            Self::Sqlite(_) => SaveStatus::Saved,
            Self::Sync(_) => SaveStatus::Saved,
            Self::Background(writer) => writer.shared.0.lock().unwrap().status,
        }
    }
    pub fn flush(&self) -> Checked<()> {
        let Self::Background(writer) = self else {
            return Ok(());
        };
        let (lock, wake) = &*writer.shared;
        let mut state = lock.lock().unwrap();
        if state.status == SaveStatus::Failed {
            state.status = SaveStatus::Pending;
            wake.notify_one();
        }
        while state.status == SaveStatus::Pending {
            state = wake.wait(state).unwrap();
        }
        if state.status == SaveStatus::Failed {
            return Err("cannot save list, changes are still in memory");
        }
        Ok(())
    }
}

// One writer owns the file lock. At most one immutable snapshot waits behind
// the write in progress. A newer snapshot subsumes all earlier edits.
#[derive(Debug, Default)]
struct Queue {
    next: Option<(u64, Arc<Tasks>)>,
    status: SaveStatus,
    closing: bool,
}

#[derive(Debug)]
pub(crate) struct Writer {
    shared: Arc<(Mutex<Queue>, Condvar)>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Writer {
    fn new(store: Store) -> Checked<Self> {
        let shared = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let work = shared.clone();
        let thread = std::thread::Builder::new()
            .name("rsh-save".into())
            .spawn(move || {
                let (lock, wake) = &*work;
                let mut state = lock.lock().unwrap();
                loop {
                    while state.status != SaveStatus::Pending {
                        if state.closing {
                            return;
                        }
                        state = wake.wait(state).unwrap();
                    }
                    let (last, tasks) = state.next.take().unwrap();
                    drop(state);
                    let result = store.save(last, &tasks);
                    state = lock.lock().unwrap();
                    if state.next.is_none() {
                        if result.is_ok() {
                            state.status = SaveStatus::Saved;
                        } else {
                            state.next = Some((last, tasks));
                            state.status = SaveStatus::Failed;
                        }
                        wake.notify_all();
                    }
                }
            })
            .map_err(|_| "cannot start background save worker")?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        lock.lock().unwrap().closing = true;
        wake.notify_one();
        if let Some(worker) = self.thread.take()
            && (worker.join().is_err() || lock.lock().unwrap().status == SaveStatus::Failed)
        {
            eprintln!("rattle-native: could not save pending list changes before exit");
        }
    }
}

#[cfg(feature = "sqlite")]
#[path = "sqlite.rs"]
pub(crate) mod sqlite;
