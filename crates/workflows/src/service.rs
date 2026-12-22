//! Small, dependency-free worker IPC service over loopback TCP.
use crate::WorkflowError;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

const MAX_IPC_LINE: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowRun {
    pub id: String,
    pub workflow_id: String,
    pub started_at: u64,
    pub finished_at: Option<u64>,
    pub state: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct RunStore {
    path: PathBuf,
}

impl RunStore {
    pub fn new(dir: impl AsRef<Path>) -> Result<Self, WorkflowError> {
        let dir = dir.as_ref();
        std::fs::create_dir_all(dir).map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        Ok(Self {
            path: dir.join("workflow-runs.v1.tsv"),
        })
    }
    pub fn load_all(&self) -> Result<Vec<WorkflowRun>, WorkflowError> {
        let raw = match std::fs::read_to_string(&self.path) {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(WorkflowError::InvalidJson(e.to_string())),
        };
        raw.lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|line| {
                let p: Vec<_> = line.split('\t').collect();
                if p.len() != 6 {
                    return Err(WorkflowError::InvalidJson(
                        "invalid workflow run record".into(),
                    ));
                }
                Ok(WorkflowRun {
                    id: p[0].into(),
                    workflow_id: p[1].into(),
                    started_at: p[2]
                        .parse()
                        .map_err(|_| WorkflowError::InvalidJson("invalid run start time".into()))?,
                    finished_at: if p[3] == "-" {
                        None
                    } else {
                        Some(p[3].parse().map_err(|_| {
                            WorkflowError::InvalidJson("invalid run finish time".into())
                        })?)
                    },
                    state: p[4].into(),
                    detail: p[5].into(),
                })
            })
            .collect()
    }
    pub fn begin(&self, id: &str, workflow_id: &str, started_at: u64) -> Result<(), WorkflowError> {
        if id.is_empty() || workflow_id.is_empty() {
            return Err(WorkflowError::EmptyId("workflow run"));
        }
        if clean(id).trim().is_empty() || clean(workflow_id).trim().is_empty() {
            return Err(WorkflowError::EmptyId("workflow run"));
        }
        let mut rows = self.load_all()?;
        rows.retain(|r| r.id != id);
        rows.push(WorkflowRun {
            id: clean(id),
            workflow_id: clean(workflow_id),
            started_at,
            finished_at: None,
            state: "running".into(),
            detail: String::new(),
        });
        self.save(&rows)
    }
    pub fn finish(
        &self,
        id: &str,
        finished_at: u64,
        state: &str,
        detail: &str,
    ) -> Result<(), WorkflowError> {
        let mut rows = self.load_all()?;
        let Some(run) = rows.iter_mut().find(|r| r.id == id) else {
            return Err(WorkflowError::InvalidJson(format!(
                "unknown workflow run: {id}"
            )));
        };
        run.finished_at = Some(finished_at);
        run.state = clean(state);
        run.detail = clean(detail);
        self.save(&rows)
    }
    fn save(&self, rows: &[WorkflowRun]) -> Result<(), WorkflowError> {
        let mut out = String::from("# omniform workflow runs version=1\n");
        for r in rows {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                clean(&r.id),
                clean(&r.workflow_id),
                r.started_at,
                r.finished_at
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".into()),
                clean(&r.state),
                clean(&r.detail)
            ));
        }
        let tmp = self
            .path
            .with_extension(format!("tmp-{}", std::process::id()));
        std::fs::write(&tmp, out).map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        std::fs::rename(tmp, &self.path).map_err(|e| WorkflowError::InvalidJson(e.to_string()))
    }
}

fn clean(value: &str) -> String {
    value.replace(['\t', '\n', '\r'], " ")
}

#[derive(Debug, Clone)]
pub struct WorkerClient {
    pub address: String,
}
impl WorkerClient {
    pub fn request(&self, command: &str) -> Result<String, WorkflowError> {
        if command.is_empty() || command.len() > MAX_IPC_LINE || command.contains(['\n', '\r']) {
            return Err(WorkflowError::InvalidJson("invalid worker command".into()));
        }
        let mut s = TcpStream::connect(&self.address)
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        s.set_read_timeout(Some(Duration::from_secs(30)))
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        s.set_write_timeout(Some(Duration::from_secs(30)))
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        s.write_all(format!("{}\n", command).as_bytes())
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        let mut r = String::new();
        BufReader::new(s)
            .read_line(&mut r)
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        if r.len() > MAX_IPC_LINE {
            return Err(WorkflowError::InvalidJson(
                "worker response exceeds limit".into(),
            ));
        }
        Ok(r.trim_end().into())
    }
}
pub struct WorkerServer {
    pub address: String,
    pub state_dir: PathBuf,
}
impl WorkerServer {
    pub fn run<F>(&self, mut handler: F) -> Result<(), WorkflowError>
    where
        F: FnMut(&str) -> String,
    {
        let listener = TcpListener::bind(&self.address)
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        let running = Arc::new(AtomicBool::new(true));
        while running.load(Ordering::Relaxed) {
            let (mut stream, _) = listener
                .accept()
                .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
            let mut line = String::new();
            BufReader::new(&stream)
                .read_line(&mut line)
                .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
            let cmd = line.trim();
            if line.len() > MAX_IPC_LINE {
                stream
                    .write_all(b"error: command too large\n")
                    .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
                continue;
            }
            let response = if cmd == "shutdown" {
                running.store(false, Ordering::Relaxed);
                "stopping".into()
            } else {
                handler(cmd)
            };
            stream
                .write_all(format!("{}\n", response).as_bytes())
                .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        }
        Ok(())
    }

    pub fn run_with_tick<F, T>(&self, mut handler: F, mut tick: T) -> Result<(), WorkflowError>
    where
        F: FnMut(&str) -> String,
        T: FnMut(),
    {
        let listener = TcpListener::bind(&self.address)
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        let running = Arc::new(AtomicBool::new(true));
        while running.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut line = String::new();
                    BufReader::new(&stream)
                        .read_line(&mut line)
                        .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
                    let cmd = line.trim();
                    if line.len() > MAX_IPC_LINE {
                        stream
                            .write_all(b"error: command too large\n")
                            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
                        continue;
                    }
                    let response = if cmd == "shutdown" {
                        running.store(false, Ordering::Relaxed);
                        "stopping".to_string()
                    } else {
                        handler(cmd)
                    };
                    stream
                        .write_all(format!("{}\n", response).as_bytes())
                        .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    tick();
                    std::thread::sleep(Duration::from_millis(250));
                }
                Err(e) => return Err(WorkflowError::InvalidJson(e.to_string())),
            }
        }
        Ok(())
    }
}
pub fn state_socket(dir: impl AsRef<Path>) -> PathBuf {
    dir.as_ref().join("worker.address")
}

impl WorkerServer {
    /// Writes the selected endpoint so a desktop client can discover the
    /// worker without sharing a hard-coded port.
    pub fn write_endpoint(&self) -> Result<(), WorkflowError> {
        std::fs::create_dir_all(&self.state_dir)
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        std::fs::write(state_socket(&self.state_dir), format!("{}\n", self.address))
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn client_and_server_exchange_ping() {
        let address = format!("127.0.0.1:{}", 39000 + (std::process::id() % 1000));
        let server = WorkerServer {
            address: address.clone(),
            state_dir: std::env::temp_dir(),
        };
        let thread = std::thread::spawn(move || {
            server
                .run(|x| {
                    if x == "ping" {
                        "pong".into()
                    } else {
                        "unknown".into()
                    }
                })
                .unwrap()
        });
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(
            WorkerClient {
                address: address.clone()
            }
            .request("ping")
            .unwrap(),
            "pong"
        );
        assert_eq!(
            WorkerClient { address }.request("shutdown").unwrap(),
            "stopping"
        );
        thread.join().unwrap();
    }

    #[test]
    fn run_store_recovers_and_finishes_a_run_atomically() {
        let dir = std::env::temp_dir().join(format!("omniform-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = RunStore::new(&dir).unwrap();
        store.begin("r1", "wf", 10).unwrap();
        assert_eq!(store.load_all().unwrap()[0].state, "running");
        store.finish("r1", 11, "succeeded", "2 steps").unwrap();
        let run = store.load_all().unwrap().pop().unwrap();
        assert_eq!(run.finished_at, Some(11));
        assert_eq!(run.state, "succeeded");
        let _ = std::fs::remove_dir_all(dir);
    }
}
