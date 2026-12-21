//! Persistent workflow schedule storage for OMNIFORM P06.

use crate::WorkflowError;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleEntry {
    pub id: String,
    pub workflow_path: String,
    pub interval_seconds: u64,
    pub enabled: bool,
}

impl ScheduleEntry {
    pub fn validate(&self) -> Result<(), WorkflowError> {
        if self.id.trim().is_empty() {
            return Err(WorkflowError::EmptyId("schedule"));
        }
        if self.workflow_path.trim().is_empty() {
            return Err(WorkflowError::InvalidCondition(
                "schedule workflow_path must not be empty".into(),
            ));
        }
        if self.interval_seconds == 0 {
            return Err(WorkflowError::InvalidCondition(
                "schedule interval_seconds must be > 0".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ScheduleStore {
    path: PathBuf,
}

impl ScheduleStore {
    pub fn new(dir: impl AsRef<Path>) -> Result<Self, WorkflowError> {
        let dir = dir.as_ref();
        fs::create_dir_all(dir).map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        Ok(Self {
            path: dir.join("schedules.tsv"),
        })
    }

    pub fn load_all(&self) -> Result<Vec<ScheduleEntry>, WorkflowError> {
        let raw = match fs::read_to_string(&self.path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(WorkflowError::InvalidJson(e.to_string())),
        };
        let mut out = Vec::new();
        for line in raw.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 4 {
                continue;
            }
            let interval_seconds = parts[2].parse::<u64>().unwrap_or(60).max(1);
            let enabled = parts[3] == "true";
            out.push(ScheduleEntry {
                id: parts[0].to_string(),
                workflow_path: parts[1].to_string(),
                interval_seconds,
                enabled,
            });
        }
        Ok(out)
    }

    pub fn upsert(&self, entry: ScheduleEntry) -> Result<(), WorkflowError> {
        entry.validate()?;
        let mut list = self.load_all()?;
        if let Some(slot) = list.iter_mut().find(|e| e.id == entry.id) {
            *slot = entry;
        } else {
            list.push(entry);
        }
        self.save_all(&list)
    }

    pub fn remove(&self, id: &str) -> Result<bool, WorkflowError> {
        let mut list = self.load_all()?;
        let before = list.len();
        list.retain(|e| e.id != id);
        if list.len() == before {
            return Ok(false);
        }
        self.save_all(&list)?;
        Ok(true)
    }

    fn save_all(&self, list: &[ScheduleEntry]) -> Result<(), WorkflowError> {
        let mut out = String::new();
        for e in list {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\n",
                e.id.replace('\t', " "),
                e.workflow_path.replace('\t', " "),
                e.interval_seconds,
                e.enabled
            ));
        }
        fs::write(&self.path, out).map_err(|e| WorkflowError::InvalidJson(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_store_persists_and_removes_entries() {
        let dir = std::env::temp_dir().join(format!("omniform-sched-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = ScheduleStore::new(&dir).unwrap();
        store
            .upsert(ScheduleEntry {
                id: "nightly".into(),
                workflow_path: "wf.json".into(),
                interval_seconds: 3600,
                enabled: true,
            })
            .unwrap();
        let all = store.load_all().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "nightly");
        assert!(store.remove("nightly").unwrap());
        assert!(store.load_all().unwrap().is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
