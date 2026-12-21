//! Commands are registered by the Rust application. Bundles supply bindings,
//! never executable code or a process to launch.
use crate::{
    Bridge, Checked, Edge, Graph, RowChange, Runtime,
    bridge::{Field, Fields, Handler, Kind, RowSchema, Schema},
    reactive::Value,
    valid_text,
};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
    thread,
};

const WORKING: &str = "Working…";
pub(crate) const BUSY: &str = "a host command is already running";
const MISMATCH: &str = "host command schema mismatch";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Binding {
    signal: String,
    kind: Kind,
    rows: Option<Arc<RowSchema>>,
}
type Bindings = BTreeMap<String, Binding>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Command {
    name: String,
    typed: bool,
    input: Bindings,
    output: Bindings,
    status: String,
    row: Option<(String, Arc<RowSchema>)>,
    insert: Option<(String, Arc<RowSchema>)>,
}

pub(crate) fn validate(name: &str) -> Checked<()> {
    if name.is_empty()
        || name.len() > 64
        || name.as_bytes()[0].is_ascii_digit()
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("invalid host command identifier");
    }
    Ok(())
}

fn matches_schema(fields: &Bindings, schema: Schema) -> bool {
    fields.len() == schema.fields.len()
        && schema.fields.iter().all(|&(key, kind)| {
            fields.get(key).is_some_and(|b| match (&b.rows, kind) {
                (Some(rows), Kind::Rows(expected)) => rows.matches(expected),
                (None, _) => b.kind == kind,
                _ => false,
            })
        })
}

fn bindings(
    graph: &Graph,
    raw: &str,
    typed: bool,
    output: bool,
    used: &mut HashSet<String>,
) -> Checked<Bindings> {
    let mut map = Bindings::new();
    for pair in raw.split(',') {
        let (key, signal) = if typed {
            pair.split_once(':').ok_or("expected field:signal")?
        } else {
            graph.string_index(raw)?;
            ("value", raw)
        };
        validate(key)?;
        if map.len() >= 16 || map.contains_key(key) {
            return Err("duplicate or excess command field");
        }
        if !used.insert(signal.to_string()) {
            return Err("host signals must be distinct");
        }
        let kind = graph.host_kind(signal, output)?;
        map.insert(
            key.into(),
            Binding {
                signal: signal.into(),
                rows: graph.row_schema(signal),
                kind,
            },
        );
    }
    Ok(map)
}

impl Command {
    pub fn parse_row(
        graph: &Graph,
        source: &str,
        name: &str,
        input: &str,
        status: &str,
    ) -> Checked<Self> {
        validate(name)?;
        if name.parse::<crate::ListAction>().is_ok() {
            return Err("reserved row command");
        }
        let schema = graph
            .row_schema(source)
            .ok_or("expected typed collection")?;
        graph.string_index(status)?;
        let mut used = HashSet::from([source.into(), status.into()]);
        Ok(Self {
            name: name.into(),
            typed: true,
            input: if input == "-" {
                Bindings::new()
            } else {
                bindings(graph, input, true, false, &mut used)?
            },
            output: Bindings::new(),
            status: status.into(),
            row: Some((source.into(), schema)),
            insert: None,
        })
    }

    pub fn parse(graph: &Graph, fields: &[&str], typed: bool, insert: bool) -> Checked<Self> {
        let &[name, input, output, status] = fields else {
            return Err("invalid host action");
        };
        validate(name)?;
        graph.string_index(status)?;
        let mut used = HashSet::from([status.to_string()]);
        let typed = typed || insert;
        let target = if insert {
            let schema = graph
                .row_schema(output)
                .ok_or("expected typed collection")?;
            used.insert(output.to_string());
            Some((output.into(), schema))
        } else {
            None
        };
        let input = bindings(graph, input, typed, false, &mut used)?;
        if typed && !insert {
            // Read the old snapshot once and allow one output per model member.
            used.retain(|signal| !graph.model_member(signal));
        }
        Ok(Self {
            name: name.into(),
            typed,
            input,
            output: if insert {
                Bindings::new()
            } else {
                bindings(graph, output, typed, true, &mut used)?
            },
            insert: target,
            row: None,
            status: status.into(),
        })
    }

    pub fn reads(&self, signal: &str) -> bool {
        self.input.values().any(|b| b.signal == signal)
    }
}

enum Reply {
    Outputs(Fields),
    Insert(Fields),
    Row(u64, RowChange<Fields>),
}

struct Pending {
    row: Option<(u64, Arc<Fields>)>,
    command: Command,
    snapshot: Vec<(String, Value)>,
    stale: bool,
    worker: thread::JoinHandle<Result<Reply, String>>,
}

#[derive(Default)]
pub(crate) struct Host {
    text: BTreeMap<String, Handler>,
    bridge: Bridge,
    pending: Option<Pending>,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host")
            .field("commands", &self.text.keys())
            .field("requests", &self.bridge.commands.keys())
            .field("row_commands", &self.bridge.actions.keys())
            .field("pending", &self.pending.is_some())
            .finish()
    }
}

impl Host {
    // Checking every commit invalidates a reply even if an edit is undone.
    pub fn observe(&mut self, graph: &Graph) {
        if let Some(job) = &mut self.pending {
            if let (Some((source, _)), Some((id, record))) = (&job.command.row, &job.row) {
                job.stale |= graph.row_record(source, *id) != Some(record.as_ref());
            }
            job.stale |= graph.text(&job.command.status) != Some(WORKING)
                || job
                    .snapshot
                    .iter()
                    .any(|(name, value)| graph.snapshot(name) != Some(value));
        }
    }

    pub fn reload(&mut self, next: &Runtime, old_store: Option<&crate::storage::Plan>) {
        if let Some(job) = &mut self.pending {
            if next.data_dir.is_some() && next.persistence.as_ref() != old_store {
                for name in old_store
                    .into_iter()
                    .chain(next.persistence.iter())
                    .flat_map(|p| &p.names)
                {
                    job.stale |= job.snapshot.iter().any(|(key, _)| key == name)
                        || job
                            .command
                            .row
                            .as_ref()
                            .is_some_and(|(source, _)| source == name)
                        || job
                            .command
                            .insert
                            .as_ref()
                            .is_some_and(|(target, _)| target == name);
                }
            }
            job.stale |= if job.command.row.is_some() {
                !next.graph.row_commands().any(|c| *c == job.command)
            } else {
                !next
                    .edges
                    .values()
                    .any(|edge| matches!(edge, Edge::Host(c) if *c == job.command))
            };
        }
    }

    pub fn validate_program(&self, ui: &Runtime) -> Checked<()> {
        self.bridge.check(ui)
    }
}

impl Bridge {
    fn check(&self, ui: &Runtime) -> Checked<()> {
        for cmd in ui.graph.row_commands() {
            let entry = self
                .actions
                .get(&cmd.name)
                .ok_or("unregistered row command")?;
            let (_, schema) = cmd.row.as_ref().ok_or(MISMATCH)?;
            if !schema.matches(entry.row)
                || !entry.input.map_or(cmd.input.is_empty(), |input| {
                    matches_schema(&cmd.input, input)
                })
            {
                return Err(MISMATCH);
            }
        }
        for edge in ui.edges.values() {
            if let Edge::Host(cmd) = edge
                && cmd.typed
            {
                if let Some((_, schema)) = &cmd.insert {
                    let entry = self
                        .inserts
                        .get(&cmd.name)
                        .ok_or("unregistered insert command")?;
                    if !schema.matches(entry.row) || !matches_schema(&cmd.input, entry.input) {
                        return Err(MISMATCH);
                    }
                    continue;
                }
                let entry = self
                    .commands
                    .get(&cmd.name)
                    .ok_or("unregistered typed command")?;
                if !matches_schema(&cmd.input, entry.input)
                    || !matches_schema(&cmd.output, entry.output)
                {
                    return Err(MISMATCH);
                }
            }
        }
        Ok(())
    }
}

impl Runtime {
    /// Install the registry used to generate the TSX declarations. Validate all
    /// typed edges before replacing the current handlers.
    pub fn install_bridge(&mut self, bridge: Bridge) -> Checked<()> {
        if self.host_pending() {
            return Err(BUSY);
        }
        bridge.check(self)?;
        self.host.bridge = bridge;
        Ok(())
    }

    /// Register an explicit text capability for this runtime and its future reloads.
    pub fn register_host(
        &mut self,
        name: &str,
        handler: impl Fn(&str) -> Result<String, String> + Send + Sync + 'static,
    ) -> Checked<()> {
        validate(name)?;
        if self.host.text.contains_key(name) {
            return Err("duplicate host command");
        }
        self.host.text.insert(
            name.into(),
            Arc::new(move |mut fields| {
                let Some(Field::Text(arg)) = fields.remove("value") else {
                    return Err(MISMATCH.into());
                };
                Ok(Fields::from([(
                    "value".into(),
                    Field::Text(handler(&arg)?),
                )]))
            }),
        );
        Ok(())
    }

    /// Dispatch a named command declared on the visible row in this list.
    pub fn request_row(&mut self, slot: usize, id: u64, name: &str) -> Checked<()> {
        self.require_scope(slot)?;
        self.list_view(slot)?;
        self.dispatch_row(slot, id, name)
    }

    pub(crate) fn dispatch_row(&mut self, slot: usize, id: u64, name: &str) -> Checked<()> {
        let view = self.graph.list_view(self.mounted[slot].id)?;
        let command = view
            .commands
            .get(name)
            .ok_or("row command not in template")?
            .clone();
        let row = view.snapshot(id)?;
        let input = row.clone();
        let handler = self
            .host
            .bridge
            .actions
            .get(name)
            .ok_or("unregistered row command")?
            .run
            .clone();
        self.start_job(command, Some((id, row)), move |args| {
            handler((*input).clone(), args).map(|change| Reply::Row(id, change))
        })?;
        self.committed()
    }

    pub(crate) fn start_host(&mut self, command: Command) -> Checked<()> {
        if let Some((name, _)) = &command.insert {
            let handler = self
                .host
                .bridge
                .inserts
                .get(&command.name)
                .ok_or("unregistered insert command")?
                .run
                .clone();
            if self.host_pending() {
                return Err(BUSY);
            }
            let id = match self.graph.next_id(name) {
                Ok(id) => id,
                Err(reason) => {
                    return self.graph.set_text(
                        &command.status,
                        &format!("Error: {reason}"),
                        &mut self.pool,
                    );
                }
            };
            return self.start_job(command, None, move |args| {
                handler(id, args).map(Reply::Insert)
            });
        }
        let handler = if command.typed {
            self.host
                .bridge
                .commands
                .get(&command.name)
                .map(|entry| &entry.run)
        } else {
            self.host.text.get(&command.name)
        }
        .ok_or("unregistered host command")?
        .clone();
        self.start_job(command, None, move |args| handler(args).map(Reply::Outputs))
    }

    fn start_job(
        &mut self,
        command: Command,
        row: Option<(u64, Arc<Fields>)>,
        handler: impl FnOnce(Fields) -> Result<Reply, String> + Send + 'static,
    ) -> Checked<()> {
        if self.host_pending() {
            return Err(BUSY);
        }
        // Keep cheap immutable snapshots here. Materialize Vec<String> on the
        // worker so capturing a large input list doesn't block event handling.
        let mut seen = HashSet::new();
        let snapshot = command
            .input
            .values()
            .chain(command.output.values())
            // Inputs are unique and come first, in the same order as args.
            .filter(|b| seen.insert(&b.signal))
            .map(|b| {
                (
                    b.signal.clone(),
                    self.graph.snapshot(&b.signal).unwrap().clone(),
                )
            })
            .collect::<Vec<_>>();
        let args = command
            .input
            .keys()
            .cloned()
            .zip(snapshot.iter().map(|(_, v)| v.clone()))
            .collect::<Vec<_>>();
        let worker = thread::Builder::new()
            .name(format!("rsh-{}", command.name))
            .spawn(move || handler(args.into_iter().map(|(k, v)| (k, v.field())).collect()))
            .map_err(|_| "could not start host worker")?;
        self.graph
            .set_text(&command.status, WORKING, &mut self.pool)?;
        self.host.pending = Some(Pending {
            row,
            command,
            snapshot,
            stale: false,
            worker,
        });
        Ok(())
    }

    /// At most one command may be outstanding on a runtime.
    pub fn host_pending(&self) -> bool {
        self.host.pending.is_some()
    }

    /// Apply a completed reply on the UI thread. Returns true if a job finished.
    pub fn poll_host(&mut self) -> Checked<bool> {
        if self
            .host
            .pending
            .as_ref()
            .is_some_and(|job| job.worker.is_finished())
        {
            self.wait_host()
        } else {
            Ok(false)
        }
    }

    fn publish_host(&mut self, cmd: &Command, reply: Reply) -> Checked<()> {
        let mut fields = match reply {
            Reply::Insert(row) => {
                let (name, _) = cmd.insert.as_ref().ok_or(MISMATCH)?;
                self.graph.publish_insert(
                    name,
                    row,
                    cmd.input.values().map(|b| b.signal.as_str()),
                    &cmd.status,
                    &mut self.pool,
                )?;
                return self.committed();
            }
            Reply::Row(id, change) => {
                let (name, _) = cmd.row.as_ref().ok_or(MISMATCH)?;
                self.graph
                    .publish_row(name, id, change, &cmd.status, &mut self.pool)?;
                return self.committed();
            }
            Reply::Outputs(fields) => fields,
        };
        if fields.len() != cmd.output.len() {
            return Err(MISMATCH);
        }
        let mut changes = Vec::new();
        for (key, binding) in &cmd.output {
            changes.push((binding.signal.as_str(), fields.remove(key).ok_or(MISMATCH)?));
        }
        changes.push((&cmd.status, Field::Text("Ready".into())));
        self.graph.publish(changes, &mut self.pool)?;
        self.committed()
    }

    /// Block for a reply and apply it. Intended for CLI use and tests.
    pub fn wait_host(&mut self) -> Checked<bool> {
        let Some(job) = self.host.pending.take() else {
            return Ok(false);
        };
        let cmd = job.command;
        let reply = job.worker.join();
        if job.stale {
            if self.text(&cmd.status) == Some(WORKING) {
                self.set_text(&cmd.status, "Discarded")?;
            }
            return Ok(true);
        }
        let result = reply
            .unwrap_or_else(|_| Err("host worker panicked".into()))
            .and_then(|fields| self.publish_host(&cmd, fields).map_err(String::from));
        if let Err(message) = result {
            let status = format!("Error: {message}");
            let text = if !message.trim().is_empty() && valid_text(&status) {
                &status
            } else {
                "Error: host command failed"
            };
            self.set_text(&cmd.status, text)?;
        }
        Ok(true)
    }
}
