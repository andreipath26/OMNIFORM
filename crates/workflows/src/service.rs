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

#[derive(Debug, Clone)]
pub struct WorkerClient {
    pub address: String,
}
impl WorkerClient {
    pub fn request(&self, command: &str) -> Result<String, WorkflowError> {
        let mut s = TcpStream::connect(&self.address)
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        s.write_all(format!("{}\n", command).as_bytes())
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        let mut r = String::new();
        BufReader::new(s)
            .read_line(&mut r)
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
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
}
