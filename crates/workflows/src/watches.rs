//! Durable folder-watch definitions and polling snapshots.
//! The snapshot is persisted so a daemon restart does not re-submit unchanged files.

use crate::WorkflowError;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchEntry {
    pub id: String,
    pub folder: String,
    pub workflow_path: String,
    pub recursive: bool,
    pub enabled: bool,
}

impl WatchEntry {
    pub fn validate(&self) -> Result<(), WorkflowError> {
        if self.id.trim().is_empty() {
            return Err(WorkflowError::EmptyId("watch"));
        }
        if self.folder.trim().is_empty() || self.workflow_path.trim().is_empty() {
            return Err(WorkflowError::InvalidCondition(
                "watch folder and workflow_path are required".into(),
            ));
        }
        if !Path::new(&self.folder).is_dir() {
            return Err(WorkflowError::InvalidCondition(format!(
                "watch folder is not a directory: {}",
                self.folder
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct WatchStore {
    dir: PathBuf,
}

impl WatchStore {
    pub fn new(dir: impl AsRef<Path>) -> Result<Self, WorkflowError> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir).map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
        Ok(Self { dir })
    }
    fn config(&self) -> PathBuf {
        self.dir.join("watches.v2.tsv")
    }
    fn snapshot(&self, id: &str) -> PathBuf {
        self.dir
            .join(format!("watch-{}-snapshot.v1.tsv", clean(id)))
    }
    pub fn load_all(&self) -> Result<Vec<WatchEntry>, WorkflowError> {
        let raw = match fs::read_to_string(self.config()) {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(WorkflowError::InvalidJson(e.to_string())),
        };
        raw.lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with("#"))
            .map(|line| {
                let p: Vec<_> = line.split('\t').collect();
                if p.len() != 5 {
                    return Err(WorkflowError::InvalidJson("invalid watch record".into()));
                }
                let recursive = match p[3] {
                    "true" => true,
                    "false" => false,
                    _ => {
                        return Err(WorkflowError::InvalidJson(
                            "watch recursive must be boolean".into(),
                        ))
                    }
                };
                let enabled = match p[4] {
                    "true" => true,
                    "false" => false,
                    _ => {
                        return Err(WorkflowError::InvalidJson(
                            "watch enabled must be boolean".into(),
                        ))
                    }
                };
                Ok(WatchEntry {
                    id: p[0].into(),
                    folder: p[1].into(),
                    workflow_path: p[2].into(),
                    recursive,
                    enabled,
                })
            })
            .collect::<Result<Vec<_>, _>>()
    }
    pub fn upsert(&self, entry: WatchEntry) -> Result<(), WorkflowError> {
        entry.validate()?;
        let mut all = self.load_all()?;
        if let Some(x) = all.iter_mut().find(|x| x.id == entry.id) {
            *x = entry
        } else {
            all.push(entry)
        };
        self.save(&all)
    }
    pub fn remove(&self, id: &str) -> Result<bool, WorkflowError> {
        let mut all = self.load_all()?;
        let n = all.len();
        all.retain(|x| x.id != id);
        if n == all.len() {
            return Ok(false);
        }
        self.save(&all)?;
        Ok(true)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<bool, WorkflowError> {
        let mut all = self.load_all()?;
        let Some(entry) = all.iter_mut().find(|x| x.id == id) else {
            return Ok(false);
        };
        entry.enabled = enabled;
        self.save(&all)?;
        Ok(true)
    }
    fn save(&self, all: &[WatchEntry]) -> Result<(), WorkflowError> {
        let mut s = "# omniform watch store version=2\n".to_string();
        for x in all {
            s.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                clean(&x.id),
                clean(&x.folder),
                clean(&x.workflow_path),
                x.recursive,
                x.enabled
            ));
        }
        atomic(&self.config(), s.as_bytes())
    }
    /// Returns newly changed regular files and records their size/mtime fingerprint.
    pub fn poll(&self, entry: &WatchEntry) -> Result<Vec<PathBuf>, WorkflowError> {
        // A caller can hold an entry loaded before a daemon restart or before
        // another client disabled the watch. Consult persisted state so that a
        // stale enabled clone cannot continue submitting files.
        let Some(stored) = self
            .load_all()?
            .into_iter()
            .find(|stored| stored.id == entry.id)
        else {
            return Ok(Vec::new());
        };
        if !stored.enabled {
            return Ok(Vec::new());
        }
        entry.validate()?;
        let mut old = read_snapshot(&self.snapshot(&entry.id))?;
        let mut current = BTreeMap::new();
        let mut files = Vec::new();
        collect(Path::new(&entry.folder), entry.recursive, &mut files)?;
        let mut changed = Vec::new();
        for p in files {
            let meta = fs::metadata(&p).map_err(|e| WorkflowError::InvalidJson(e.to_string()))?;
            let m = meta
                .modified()
                .ok()
                .and_then(|x| x.duration_since(UNIX_EPOCH).ok())
                .map(|x| x.as_nanos())
                .unwrap_or(0);
            let key = p.to_string_lossy().to_string();
            let fp = format!("{}:{}", meta.len(), m);
            current.insert(key.clone(), fp.clone());
            if old.get(&key) != Some(&fp) {
                changed.push(p)
            }
        }
        old = current;
        let mut out = String::new();
        for (k, v) in old {
            out.push_str(&format!("{}\t{}\n", k, v));
        }
        atomic(&self.snapshot(&entry.id), out.as_bytes())?;
        Ok(changed)
    }
}
fn collect(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) -> Result<(), WorkflowError> {
    for e in fs::read_dir(dir).map_err(|e| WorkflowError::InvalidJson(e.to_string()))? {
        let p = e
            .map_err(|e| WorkflowError::InvalidJson(e.to_string()))?
            .path();
        if p.is_file() {
            out.push(p)
        } else if recursive && p.is_dir() {
            collect(&p, true, out)?
        }
    }
    Ok(())
}
fn read_snapshot(path: &Path) -> Result<BTreeMap<String, String>, WorkflowError> {
    let mut m = BTreeMap::new();
    let raw = match fs::read_to_string(path) {
        Ok(x) => x,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(m),
        Err(e) => return Err(WorkflowError::InvalidJson(e.to_string())),
    };
    for l in raw.lines() {
        if let Some((a, b)) = l.split_once('\t') {
            m.insert(a.into(), b.into());
        }
    }
    Ok(m)
}
fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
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
    fn persists_and_only_reports_new_files() {
        let d = std::env::temp_dir().join(format!("of-watch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let input = d.join("in");
        fs::create_dir_all(&input).unwrap();
        let s = WatchStore::new(d.join("state")).unwrap();
        let w = WatchEntry {
            id: "w".into(),
            folder: input.display().to_string(),
            workflow_path: "wf".into(),
            recursive: false,
            enabled: true,
        };
        s.upsert(w.clone()).unwrap();
        fs::write(input.join("a.txt"), b"x").unwrap();
        assert_eq!(s.poll(&w).unwrap().len(), 1);
        assert!(s.poll(&w).unwrap().is_empty());
        let _ = fs::remove_dir_all(d);
    }
}
