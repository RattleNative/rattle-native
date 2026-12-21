//! Single-flight rebuilds. Compare contents so renames and timestamp-preserving
//! saves work. Compile and read files only on the background thread.
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(feature = "desktop")]
pub const INTERVAL: Duration = Duration::from_millis(16);
const TSX_INPUTS: [&str; 4] = [
    "tsx/theme.css",
    "tsx/rsh.d.ts",
    "tsx/commands.d.ts",
    "tsconfig.json",
];
type Snapshot = Vec<Result<Vec<u8>, io::ErrorKind>>;
pub struct Update {
    pub bundle: Result<String, String>,
    pub elapsed: Duration,
}

pub struct Watcher {
    paths: Vec<PathBuf>,
    last: Option<Snapshot>,
    pending: bool,
    worker: Option<Worker>,
}

impl Watcher {
    pub fn new(source: PathBuf) -> Result<Self, &'static str> {
        let mut paths = vec![source];
        match paths[0].extension().and_then(|s| s.to_str()) {
            Some("tsx") => paths.extend(TSX_INPUTS.map(PathBuf::from)),
            Some("rsh") => {}
            _ => return Err("dev expects a .tsx or .rsh source file"),
        }
        Ok(Self {
            paths,
            last: None,
            pending: false,
            worker: None,
        })
    }

    pub fn source(&self) -> &Path {
        &self.paths[0]
    }

    fn snapshot(&self) -> Snapshot {
        self.paths
            .iter()
            .map(|path| {
                let mut bytes = Vec::new();
                File::open(path)
                    .and_then(|file| file.take(1024 * 1024 + 1).read_to_end(&mut bytes))
                    .map(|_| bytes)
                    .map_err(|e| e.kind())
            })
            .collect()
    }

    pub fn poll(&mut self) -> Option<Update> {
        self.poll_with(Self::build)
    }

    fn build(&mut self) -> Result<String, String> {
        if !self.source().extension().is_some_and(|ext| ext == "tsx") {
            return compile(self.source());
        }
        if self.worker.is_none() {
            self.worker = Some(Worker::start(self.source()).map_err(|e| e.to_string())?);
        }
        let worker = self.worker.as_mut().unwrap();
        match worker.build() {
            Ok((dependencies, result)) => {
                // Keep missing imports in the watch set even on a failed build.
                self.paths.truncate(1 + TSX_INPUTS.len());
                self.paths.extend(dependencies);
                result
            }
            Err(e) => {
                // Do not wait on a writer blocked on a rejected frame.
                let _ = worker.child.kill();
                self.worker = None;
                Err(format!("TSX worker stopped: {e}"))
            }
        }
    }

    fn poll_with(
        &mut self,
        build: impl FnOnce(&mut Self) -> Result<String, String>,
    ) -> Option<Update> {
        let current = self.snapshot();
        // Build immediately on startup. Then wait for one stable interval after a save.
        if let Some(last) = &self.last {
            if last != &current {
                self.last = Some(current);
                self.pending = true;
                return None;
            }
            if !self.pending {
                return None;
            }
        }
        let start = Instant::now();
        let paths = self.paths.clone();
        let bundle = build(self);
        let latest = self.snapshot();
        // New inputs were not sampled before the build. Run once more with
        // the complete set so edits during discovery cannot publish stale UI.
        self.pending = self.paths != paths || latest != current;
        self.last = Some(latest);
        if self.pending {
            return None;
        }
        Some(Update {
            bundle,
            elapsed: start.elapsed(),
        })
    }
}

const COMPILER: &str = "bazel-bin/compiler/rshc";

struct Worker {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl Worker {
    fn start(source: &Path) -> io::Result<Self> {
        let mut child = Command::new("node")
            .arg("tsx/cli.mjs")
            .arg(source)
            .args([COMPILER, "--worker"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let output = BufReader::new(child.stdout.take().unwrap());
        Ok(Self { child, output })
    }

    fn build(&mut self) -> io::Result<(Vec<PathBuf>, Result<String, String>)> {
        self.child.stdin.as_mut().unwrap().write_all(b"watch\n")?;
        let (tag, paths) = self.frame()?;
        if tag != "deps" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "missing dependency frame",
            ));
        }
        let dependencies = paths.split_terminator('\0').map(PathBuf::from).collect();
        let (status, body) = self.frame()?;
        let result = match status.as_str() {
            "ok" => Ok(body),
            "error" => Err(body),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "invalid build status",
                ));
            }
        };
        Ok((dependencies, result))
    }

    fn frame(&mut self) -> io::Result<(String, String)> {
        let mut header = String::new();
        self.output.by_ref().take(64).read_line(&mut header)?;
        let bad = || io::Error::new(io::ErrorKind::InvalidData, "invalid worker reply");
        let (status, len) = header.trim_end().split_once(' ').ok_or_else(bad)?;
        let len = len.parse::<usize>().map_err(|_| bad())?;
        if len > 5 * 1024 * 1024 {
            return Err(bad());
        }
        let mut bytes = vec![0; len];
        self.output.read_exact(&mut bytes)?;
        let text = String::from_utf8(bytes).map_err(|_| bad())?;
        Ok((status.to_owned(), text))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

fn compile(source: &Path) -> Result<String, String> {
    let input = File::open(source).map_err(|e| format!("{}: {e}", source.display()))?;
    let output = Command::new(COMPILER)
        .stdin(input)
        .output()
        .map_err(|e| format!("could not start compiler: {e}"))?;

    if !output.status.success() {
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        let message = diagnostic.trim();
        return Err(if message.is_empty() {
            format!("compiler exited with {}", output.status)
        } else {
            format!("{}: {message}", source.display())
        });
    }
    String::from_utf8(output.stdout).map_err(|_| "compiler returned invalid UTF-8".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn coalesces_saves_and_discards_a_build_if_inputs_changed() {
        let dir = std::env::temp_dir().join(format!("rsh-watch-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let source = dir.join("app.rsh");
        let mut watcher = Watcher::new(source.clone()).unwrap();
        let started = Instant::now();
        let missing = watcher.poll().unwrap();
        assert!(missing.bundle.unwrap_err().contains("app.rsh"));
        assert!(missing.elapsed <= started.elapsed());
        assert!(
            watcher
                .poll_with(|_| panic!("repeated missing file"))
                .is_none()
        );
        for text in ["first", "second"] {
            fs::write(&source, text).unwrap();
            assert!(watcher.poll_with(|_| panic!("still changing")).is_none());
        }
        let stale = watcher.poll_with(|watcher| {
            let path = watcher.source();
            assert_eq!(fs::read_to_string(path).unwrap(), "second");
            let replacement = dir.join("temp");
            fs::write(&replacement, "latest").unwrap();
            fs::rename(replacement, path).unwrap();
            Ok("stale".into())
        });
        assert!(stale.is_none());
        let update = watcher
            .poll_with(|w| Ok(fs::read_to_string(w.source()).unwrap()))
            .unwrap();
        assert_eq!(update.bundle.unwrap(), "latest");
        assert!(watcher.poll_with(|_| panic!("no edit")).is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn watches_new_imports_even_on_failure_and_drops_removed_paths() {
        let dir = std::env::temp_dir().join(format!("rsh-import-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let source = dir.join("main.tsx");
        let child = dir.join("Card.tsx");
        fs::write(&source, "import card").unwrap();
        let mut watcher = Watcher::new(source.clone()).unwrap();
        let discovery = watcher.poll_with(|w| {
            w.paths.push(child.clone());
            Err("missing".into())
        });
        assert!(discovery.is_none());
        let missing = watcher.poll_with(|_| Err("missing".into())).unwrap();
        assert_eq!(missing.bundle.unwrap_err(), "missing");
        fs::write(&child, "new card").unwrap();
        assert!(watcher.poll_with(|_| panic!("debounce")).is_none());
        let loaded = watcher.poll_with(|_| Ok("loaded".into())).unwrap();
        assert_eq!(loaded.bundle.unwrap(), "loaded");
        fs::write(&source, "no imports").unwrap();
        assert!(watcher.poll_with(|_| panic!("debounce")).is_none());
        let removed = watcher.poll_with(|w| {
            assert_eq!(w.paths.pop().unwrap(), child);
            Ok("stale".into())
        });
        assert!(removed.is_none());
        assert!(watcher.poll_with(|_| Ok("fresh".into())).is_some());
        fs::remove_file(&child).unwrap();
        for _ in 0..2 {
            assert!(watcher.poll_with(|_| panic!("unused import")).is_none());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn watches_theme_and_type_inputs_only_for_tsx() {
        assert!(Watcher::new("bundle.rshb".into()).is_err());
        let native = Watcher::new("app.rsh".into()).unwrap();
        assert_eq!(native.paths.len(), 1);
        let tsx = Watcher::new("app.tsx".into()).unwrap();
        assert_eq!(
            tsx.paths,
            [
                "app.tsx",
                "tsx/theme.css",
                "tsx/rsh.d.ts",
                "tsx/commands.d.ts",
                "tsconfig.json"
            ]
            .map(PathBuf::from)
        );
    }
}
