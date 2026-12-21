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
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 4 || parts[0].trim().is_empty() || parts[1].trim().is_empty() {
                return Err(WorkflowError::InvalidJson("invalid schedule record".into()));
            }
            let interval_seconds = parts[2].parse::<u64>().map_err(|_| {
                WorkflowError::InvalidJson("schedule interval must be an integer".into())
            })?;
            let enabled = match parts[3] {
                "true" => true,
                "false" => false,
                _ => {
                    return Err(WorkflowError::InvalidJson(
                        "schedule enabled must be boolean".into(),
                    ))
                }
            };
            if interval_seconds == 0 {
                return Err(WorkflowError::InvalidJson(
                    "schedule interval must be > 0".into(),
                ));
            }
            out.push(ScheduleEntry {
                id: parts[0].to_string(),
                workflow_path: parts[1].to_string(),
                interval_seconds,
                enabled,
            });
        }
        let mut ids = std::collections::BTreeSet::new();
        for entry in &out {
            entry.validate()?;
            if !ids.insert(entry.id.clone()) {
                return Err(WorkflowError::DuplicateId(entry.id.clone()));
            }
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

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<bool, WorkflowError> {
        let mut list = self.load_all()?;
        let Some(entry) = list.iter_mut().find(|e| e.id == id) else {
            return Ok(false);
        };
        entry.enabled = enabled;
        self.save_all(&list)?;
        Ok(true)
    }

    /// Returns enabled schedules whose interval has elapsed. The last-run markers
    /// are separate from the definition file so upgrading the schema is lossless.
    pub fn due(&self, now: u64) -> Result<Vec<ScheduleEntry>, WorkflowError> {
        Ok(self
            .load_all()?
            .into_iter()
            .filter(|e| e.enabled && now.saturating_sub(self.last_run(&e.id)) >= e.interval_seconds)
            .collect())
    }
    pub fn mark_run(&self, id: &str, now: u64) -> Result<(), WorkflowError> {
        let p = self.path.with_file_name("schedule-runs.v1.tsv");
        let mut rows = fs::read_to_string(&p)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.starts_with(&format!("{}\t", id)))
            .map(str::to_string)
            .collect::<Vec<_>>();
        rows.push(format!("{}\t{}", id, now));
        atomic(&p, format!("{}\n", rows.join("\n")).as_bytes())
    }
    fn last_run(&self, id: &str) -> u64 {
        let p = self.path.with_file_name("schedule-runs.v1.tsv");
        fs::read_to_string(p)
            .unwrap_or_default()
            .lines()
            .find_map(|l| {
                let (a, b) = l.split_once('\t')?;
                if a == id {
                    b.parse().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0)
    }

    fn save_all(&self, list: &[ScheduleEntry]) -> Result<(), WorkflowError> {
        let mut out = String::from("# omniform schedule store version=2\n");
        for e in list {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\n",
                e.id.replace('\t', " "),
                e.workflow_path.replace('\t', " "),
                e.interval_seconds,
                e.enabled
            ));
        }
        atomic(&self.path, out.as_bytes())
    }
}

fn atomic(path: &Path, data: &[u8]) -> Result<(), WorkflowError> {
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&tmp, data).map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
    fs::rename(tmp, path).map_err(|e| WorkflowError::InvalidJson(e.to_string()))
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

    #[test]
    fn legacy_store_is_read_and_due_marker_prevents_repeat() {
        let dir =
            std::env::temp_dir().join(format!("omniform-sched-migrate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("schedules.tsv"), "legacy\twf.json\t5\ttrue\n").unwrap();
        let store = ScheduleStore::new(&dir).unwrap();
        assert_eq!(store.load_all().unwrap()[0].id, "legacy");
        assert_eq!(store.due(10).unwrap().len(), 1);
        store.mark_run("legacy", 10).unwrap();
        assert!(store.due(10).unwrap().is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn due_respects_interval_and_rejects_malformed_records() {
        let dir =
            std::env::temp_dir().join(format!("omniform-sched-invalid-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("schedules.tsv"), "x\twf.json\t10\ttrue\n").unwrap();
        let store = ScheduleStore::new(&dir).unwrap();
        store.mark_run("x", 100).unwrap();
        assert!(store.due(109).unwrap().is_empty());
        assert_eq!(store.due(110).unwrap().len(), 1);
        fs::write(
            dir.join("schedules.tsv"),
            "broken\twf.json\tnot-a-number\ttrue\n",
        )
        .unwrap();
        assert!(matches!(
            store.load_all(),
            Err(WorkflowError::InvalidJson(_))
        ));
        let _ = fs::remove_dir_all(dir);
    }
}
