//! Persistent local job store with crash recovery via atomic writes.

use crate::{CoreError, Job, JobState};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct JobStore {
    dir: PathBuf,
}

impl JobStore {
    pub fn new(dir: impl AsRef<Path>) -> Result<Self, CoreError> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    pub fn save(&self, job: &Job) -> Result<(), CoreError> {
        let path = self.dir.join(format!("{}.job", job.id));
        let mut content = String::new();
        content.push_str(&format!("id={}\n", job.id));
        content.push_str(&format!("operation={}\n", job.operation));
        content.push_str(&format!("state={}\n", job.state));
        content.push_str(&format!("progress={}\n", job.progress_percent));
        content.push_str(&format!("created_at={}\n", job.created_at));
        if let Some(started) = job.started_at {
            content.push_str(&format!("started_at={started}\n"));
        }
        if let Some(finished) = job.finished_at {
            content.push_str(&format!("finished_at={finished}\n"));
        }
        if let Some(output) = &job.output {
            content.push_str(&format!("output={}\n", output.display()));
        }
        if let Some(error) = &job.error {
            content.push_str(&format!("error={}\n", error.replace('\n', " ")));
        }
        for input in &job.inputs {
            content.push_str(&format!("input={}\n", input.display()));
        }
        atomic_replace(path, content.as_bytes())
    }

    pub fn load_all(&self) -> Result<Vec<Job>, CoreError> {
        let mut jobs = Vec::new();
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("job") {
                continue;
            }
            let text = fs::read_to_string(&path)?;
            if let Some(job) = parse_job(&text) {
                jobs.push(job);
            }
        }
        jobs.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(jobs)
    }

    /// Recover jobs left in `Running` state after an unexpected process exit.
    pub fn recover_interrupted(&self) -> Result<usize, CoreError> {
        let mut recovered = 0;
        for mut job in self.load_all()? {
            if job.state == JobState::Running {
                remove_temporary_output(&job)?;
                job.fail("interrupted before completion; temporary outputs cleaned");
                self.save(&job)?;
                recovered += 1;
            }
        }
        Ok(recovered)
    }
}

/// Persist job state without deleting the previous record before the new
/// record is safely written. On Unix, rename replaces the old record
/// atomically; on Windows the completed temporary file is prepared first and
/// then the old record is removed only immediately before the rename.
fn atomic_replace(path: PathBuf, data: &[u8]) -> Result<(), CoreError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| CoreError::InvalidInput("job path has no file name".into()))?;
    let mut temporary = None;
    for attempt in 0..100 {
        let candidate = parent.join(format!(
            ".{file_name}.omniform-{}.{}.tmp",
            std::process::id(),
            attempt
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                if let Err(error) = file
                    .write_all(data)
                    .and_then(|_| file.flush())
                    .and_then(|_| file.sync_all())
                {
                    let _ = fs::remove_file(&candidate);
                    return Err(error.into());
                }
                temporary = Some(candidate);
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    }
    let temporary = temporary
        .ok_or_else(|| CoreError::InvalidInput("could not reserve a job state path".into()))?;
    #[cfg(windows)]
    if path.exists() {
        fs::remove_file(&path)?;
    }
    if let Err(error) = fs::rename(&temporary, &path) {
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    Ok(())
}

fn remove_temporary_output(job: &Job) -> Result<(), CoreError> {
    let Some(output) = &job.output else {
        return Ok(());
    };
    let Some(name) = output.file_name().and_then(|value| value.to_str()) else {
        return Ok(());
    };
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    let prefix = format!(".{name}.omniform-");
    for entry in fs::read_dir(parent)? {
        let path = entry?.path();
        let Some(file_name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if file_name.starts_with(&prefix) && file_name.ends_with(".tmp") {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn parse_job(text: &str) -> Option<Job> {
    let mut id = None;
    let mut operation = None;
    let mut state = JobState::Queued;
    let mut progress_percent = 0u8;
    let mut created_at = 0u64;
    let mut started_at = None;
    let mut finished_at = None;
    let mut output = None;
    let mut error = None;
    let mut inputs = Vec::new();

    for line in text.lines() {
        let (k, v) = line.split_once('=')?;
        match k {
            "id" => id = Some(v.to_owned()),
            "operation" => operation = Some(v.to_owned()),
            "state" => {
                state = match v {
                    "queued" => JobState::Queued,
                    "running" => JobState::Running,
                    "succeeded" => JobState::Succeeded,
                    "failed" => JobState::Failed,
                    "cancelled" => JobState::Cancelled,
                    _ => return None,
                };
            }
            "progress" => progress_percent = v.parse().ok()?,
            "created_at" => created_at = v.parse().ok()?,
            "started_at" => started_at = v.parse().ok(),
            "finished_at" => finished_at = v.parse().ok(),
            "output" => output = Some(PathBuf::from(v)),
            "error" => error = Some(v.to_owned()),
            "input" => inputs.push(PathBuf::from(v)),
            _ => {}
        }
    }

    Some(Job {
        id: id?,
        operation: operation?,
        inputs,
        output,
        state,
        progress_percent,
        error,
        created_at,
        started_at,
        finished_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_and_recovers_interrupted_jobs() {
        let dir = std::env::temp_dir().join(format!("omniform-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = JobStore::new(&dir).unwrap();
        let mut job = Job::new(
            "convert",
            vec![PathBuf::from("in.bmp")],
            Some(PathBuf::from("out.ppm")),
        );
        job.start();
        store.save(&job).unwrap();

        assert_eq!(store.recover_interrupted().unwrap(), 1);
        let loaded = store.load_all().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].state, JobState::Failed);
        let _ = fs::remove_dir_all(dir);
    }
}
