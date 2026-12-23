//! Platform-independent processing primitives used by OMNIFORM.
pub mod archive;
pub mod data;
pub mod graph;
pub mod store;

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
static JOB_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionSource {
    Magic,
    Extension,
    Unknown,
}
impl fmt::Display for DetectionSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Magic => "magic",
            Self::Extension => "extension",
            Self::Unknown => "unknown",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Image,
    Audio,
    Video,
    Document,
    Archive,
    Font,
    Data,
    Unknown,
}
impl fmt::Display for FileKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Image => "image",
            Self::Audio => "audio",
            Self::Video => "video",
            Self::Document => "document",
            Self::Archive => "archive",
            Self::Font => "font",
            Self::Data => "data",
            Self::Unknown => "unknown",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileInspection {
    pub path: PathBuf,
    pub file_name: String,
    pub size: u64,
    pub mime: String,
    pub kind: FileKind,
    pub extension: Option<String>,
    pub source: DetectionSource,
    pub readable: bool,
}

#[derive(Debug)]
pub enum CoreError {
    Io(io::Error),
    InvalidInput(String),
}
impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => e.fmt(f),
            Self::InvalidInput(m) => f.write_str(m),
        }
    }
}
impl std::error::Error for CoreError {}
impl From<io::Error> for CoreError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Inspect a regular file using a bounded magic-byte read and extension fallback.
pub fn inspect_file(path: impl AsRef<Path>) -> Result<FileInspection, CoreError> {
    let path = path.as_ref();
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(CoreError::InvalidInput(format!(
            "not a regular file: {}",
            path.display()
        )));
    }
    let mut file = File::open(path)?;
    let mut prefix = [0_u8; 512];
    let read = file.read(&mut prefix)?;
    let prefix = &prefix[..read];
    let extension = path
        .extension()
        .and_then(|v| v.to_str())
        .map(str::to_ascii_lowercase);
    let detected = detect_magic(prefix).or_else(|| extension.as_deref().and_then(detect_extension));
    let (mime, kind, source) = detected.map_or(
        (
            "application/octet-stream".to_string(),
            FileKind::Unknown,
            DetectionSource::Unknown,
        ),
        |(m, k, s)| (m.to_string(), k, s),
    );
    Ok(FileInspection {
        path: path.to_path_buf(),
        file_name: path
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_string(),
        size: metadata.len(),
        mime,
        kind,
        extension,
        source,
        readable: true,
    })
}

type Detection = (&'static str, FileKind, DetectionSource);
fn detect_magic(bytes: &[u8]) -> Option<Detection> {
    let starts = |s: &[u8]| bytes.starts_with(s);
    if starts(b"\x89PNG\r\n\x1a\n") {
        return Some(("image/png", FileKind::Image, DetectionSource::Magic));
    }
    if starts(b"\xff\xd8\xff") {
        return Some(("image/jpeg", FileKind::Image, DetectionSource::Magic));
    }
    if starts(b"GIF87a") || starts(b"GIF89a") {
        return Some(("image/gif", FileKind::Image, DetectionSource::Magic));
    }
    if starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return Some(("image/webp", FileKind::Image, DetectionSource::Magic));
    }
    if starts(b"%PDF-") {
        return Some((
            "application/pdf",
            FileKind::Document,
            DetectionSource::Magic,
        ));
    }
    if starts(b"PK\x03\x04") {
        return Some(("application/zip", FileKind::Archive, DetectionSource::Magic));
    }
    if starts(b"\x1f\x8b") {
        return Some((
            "application/gzip",
            FileKind::Archive,
            DetectionSource::Magic,
        ));
    }
    if starts(b"7z\xbc\xaf\x27\x1c") {
        return Some((
            "application/x-7z-compressed",
            FileKind::Archive,
            DetectionSource::Magic,
        ));
    }
    if starts(b"Rar!\x1a\x07") {
        return Some((
            "application/vnd.rar",
            FileKind::Archive,
            DetectionSource::Magic,
        ));
    }
    if starts(b"BZh") {
        return Some((
            "application/x-bzip2",
            FileKind::Archive,
            DetectionSource::Magic,
        ));
    }
    if starts(b"\xfd7zXZ\x00") {
        return Some((
            "application/x-xz",
            FileKind::Archive,
            DetectionSource::Magic,
        ));
    }
    if starts(b"\x28\xb5\x2f\xfd") {
        return Some((
            "application/zstd",
            FileKind::Archive,
            DetectionSource::Magic,
        ));
    }
    if starts(b"8BPS") {
        return Some((
            "image/vnd.adobe.photoshop",
            FileKind::Image,
            DetectionSource::Magic,
        ));
    }
    if starts(b"\x76\x2f\x31\x01") {
        return Some(("image/x-exr", FileKind::Image, DetectionSource::Magic));
    }
    if starts(b"\xff\x0a") || starts(b"\x00\x00\x00\x0cJXL \x0d\x0a\x87\x0a") {
        return Some(("image/jxl", FileKind::Image, DetectionSource::Magic));
    }
    if starts(b"\x00\x00\x01\x00") {
        return Some(("image/x-icon", FileKind::Image, DetectionSource::Magic));
    }
    if starts(b"icns") {
        return Some(("image/icns", FileKind::Image, DetectionSource::Magic));
    }
    if bytes.get(4..8) == Some(b"ftyp") {
        if let Some(brand) = bytes.get(8..12) {
            if brand == b"avif" || brand == b"avis" {
                return Some(("image/avif", FileKind::Image, DetectionSource::Magic));
            }
            if brand == b"heic" || brand == b"heix" || brand == b"mif1" {
                return Some(("image/heif", FileKind::Image, DetectionSource::Magic));
            }
        }
    }
    if starts(b"glTF") {
        return Some(("model/gltf-binary", FileKind::Data, DetectionSource::Magic));
    }
    if starts(b"OggS") {
        return Some(("application/ogg", FileKind::Audio, DetectionSource::Magic));
    }
    if starts(b"ID3") {
        return Some(("audio/mpeg", FileKind::Audio, DetectionSource::Magic));
    }
    if starts(b"fLaC") {
        return Some(("audio/flac", FileKind::Audio, DetectionSource::Magic));
    }
    if starts(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        return Some(("audio/wav", FileKind::Audio, DetectionSource::Magic));
    }
    if starts(b"\x00\x00\x00") && bytes.get(4..8).is_some_and(|tag| tag == b"ftyp") {
        return Some(("video/mp4", FileKind::Video, DetectionSource::Magic));
    }
    if starts(b"wOFF") {
        return Some(("font/woff", FileKind::Font, DetectionSource::Magic));
    }
    if starts(b"wOF2") {
        return Some(("font/woff2", FileKind::Font, DetectionSource::Magic));
    }
    if starts(b"OTTO") {
        return Some(("font/otf", FileKind::Font, DetectionSource::Magic));
    }
    if starts(b"\x00\x01\x00\x00") {
        return Some(("font/ttf", FileKind::Font, DetectionSource::Magic));
    }
    None
}
fn detect_extension(e: &str) -> Option<Detection> {
    let (mime, kind) = match e {
        "png" => ("image/png", FileKind::Image),
        "jpg" | "jpeg" => ("image/jpeg", FileKind::Image),
        "gif" => ("image/gif", FileKind::Image),
        "webp" => ("image/webp", FileKind::Image),
        "bmp" => ("image/bmp", FileKind::Image),
        "tif" | "tiff" => ("image/tiff", FileKind::Image),
        "avif" => ("image/avif", FileKind::Image),
        "heif" | "heic" => ("image/heif", FileKind::Image),
        "jxl" => ("image/jxl", FileKind::Image),
        "psd" => ("image/vnd.adobe.photoshop", FileKind::Image),
        "exr" => ("image/x-exr", FileKind::Image),
        "svg" => ("image/svg+xml", FileKind::Image),
        "ico" => ("image/x-icon", FileKind::Image),
        "icns" => ("image/icns", FileKind::Image),
        "raw" | "dng" | "cr2" | "nef" | "arw" => ("image/x-raw", FileKind::Image),
        "ppm" | "pgm" | "pbm" => ("image/x-portable-pixmap", FileKind::Image),
        "mp3" => ("audio/mpeg", FileKind::Audio),
        "wav" => ("audio/wav", FileKind::Audio),
        "flac" => ("audio/flac", FileKind::Audio),
        "ogg" => ("audio/ogg", FileKind::Audio),
        "mp4" => ("video/mp4", FileKind::Video),
        "mkv" => ("video/x-matroska", FileKind::Video),
        "mov" => ("video/quicktime", FileKind::Video),
        "webm" => ("video/webm", FileKind::Video),
        "pdf" => ("application/pdf", FileKind::Document),
        "doc" => ("application/msword", FileKind::Document),
        "docx" => (
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            FileKind::Document,
        ),
        "odt" => (
            "application/vnd.oasis.opendocument.text",
            FileKind::Document,
        ),
        "xls" => ("application/vnd.ms-excel", FileKind::Document),
        "xlsx" => (
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            FileKind::Document,
        ),
        "ods" => (
            "application/vnd.oasis.opendocument.spreadsheet",
            FileKind::Document,
        ),
        "ppt" => ("application/vnd.ms-powerpoint", FileKind::Document),
        "pptx" => (
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            FileKind::Document,
        ),
        "odp" => (
            "application/vnd.oasis.opendocument.presentation",
            FileKind::Document,
        ),
        "epub" => ("application/epub+zip", FileKind::Document),
        "tex" | "latex" => ("application/x-tex", FileKind::Document),
        "txt" | "md" | "rtf" => ("text/plain", FileKind::Document),
        "html" | "htm" => ("text/html", FileKind::Document),
        "json" => ("application/json", FileKind::Data),
        "jsonl" => ("application/x-ndjson", FileKind::Data),
        "yaml" | "yml" => ("application/yaml", FileKind::Data),
        "toml" => ("application/toml", FileKind::Data),
        "xml" => ("application/xml", FileKind::Data),
        "csv" => ("text/csv", FileKind::Data),
        "tsv" => ("text/tab-separated-values", FileKind::Data),
        "glb" => ("model/gltf-binary", FileKind::Data),
        "gltf" => ("model/gltf+json", FileKind::Data),
        "obj" | "stl" => ("model/mesh", FileKind::Data),
        "zip" => ("application/zip", FileKind::Archive),
        "tar" => ("application/x-tar", FileKind::Archive),
        "gz" => ("application/gzip", FileKind::Archive),
        "bz2" => ("application/x-bzip2", FileKind::Archive),
        "xz" => ("application/x-xz", FileKind::Archive),
        "zst" => ("application/zstd", FileKind::Archive),
        "7z" => ("application/x-7z-compressed", FileKind::Archive),
        "rar" => ("application/vnd.rar", FileKind::Archive),
        "ttf" => ("font/ttf", FileKind::Font),
        "otf" => ("font/otf", FileKind::Font),
        "woff" => ("font/woff", FileKind::Font),
        "woff2" => ("font/woff2", FileKind::Font),
        _ => return None,
    };
    Some((mime, kind, DetectionSource::Extension))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}
impl fmt::Display for JobState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        })
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: String,
    pub operation: String,
    pub inputs: Vec<PathBuf>,
    pub output: Option<PathBuf>,
    pub state: JobState,
    pub progress_percent: u8,
    pub error: Option<String>,
    pub created_at: u64,
    pub started_at: Option<u64>,
    pub finished_at: Option<u64>,
}
impl Job {
    pub fn new(
        operation: impl Into<String>,
        inputs: Vec<PathBuf>,
        output: Option<PathBuf>,
    ) -> Self {
        let now = unix_timestamp();
        let sequence = JOB_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        Self {
            id: format!("job-{now}-{}-{sequence}", std::process::id()),
            operation: operation.into(),
            inputs,
            output,
            state: JobState::Queued,
            progress_percent: 0,
            error: None,
            created_at: now,
            started_at: None,
            finished_at: None,
        }
    }
    pub fn start(&mut self) {
        if self.state == JobState::Queued {
            self.state = JobState::Running;
            self.started_at = Some(unix_timestamp());
        }
    }
    pub fn succeed(&mut self) {
        if self.state == JobState::Running {
            self.state = JobState::Succeeded;
            self.progress_percent = 100;
            self.finished_at = Some(unix_timestamp());
        }
    }
    pub fn fail(&mut self, error: impl Into<String>) {
        if matches!(self.state, JobState::Queued | JobState::Running) {
            self.state = JobState::Failed;
            self.error = Some(error.into());
            self.finished_at = Some(unix_timestamp());
        }
    }
    pub fn cancel(&mut self) {
        if matches!(self.state, JobState::Queued | JobState::Running) {
            self.state = JobState::Cancelled;
            self.finished_at = Some(unix_timestamp());
        }
    }
    pub fn set_progress(&mut self, percent: u8) {
        if self.state == JobState::Running {
            self.progress_percent = percent.min(100);
        }
    }
    pub fn retry(&mut self) -> bool {
        if matches!(self.state, JobState::Failed | JobState::Cancelled) {
            self.state = JobState::Queued;
            self.progress_percent = 0;
            self.error = None;
            self.started_at = None;
            self.finished_at = None;
            true
        } else {
            false
        }
    }
}

/// Return a collision-safe output path by appending ` (N)` before the extension if needed.
pub fn collision_safe_output(path: impl AsRef<Path>) -> PathBuf {
    let path = path.as_ref();
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let ext = path.extension().and_then(|e| e.to_str());
    for n in 1..10_000 {
        let candidate_name = match ext {
            Some(e) => format!("{stem} ({n}).{e}"),
            None => format!("{stem} ({n})"),
        };
        let candidate = parent.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}
fn unix_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// A same-directory temporary output, committed with rename only after flush/sync.
pub struct AtomicOutput {
    temp_path: PathBuf,
    final_path: PathBuf,
    file: Option<File>,
    committed: bool,
}
impl AtomicOutput {
    pub fn create(path: impl AsRef<Path>) -> Result<Self, CoreError> {
        let final_path = path.as_ref().to_path_buf();
        let parent = final_path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let name = final_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| CoreError::InvalidInput("output path has no file name".into()))?;
        let mut reserved = None;
        for attempt in 0..100 {
            let temp = parent.join(format!(
                ".{name}.omniform-{}.{}.tmp",
                std::process::id(),
                attempt
            ));
            match OpenOptions::new().write(true).create_new(true).open(&temp) {
                Ok(file) => {
                    reserved = Some((temp, file));
                    break;
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        let (temp_path, file) = reserved.ok_or_else(|| {
            CoreError::InvalidInput("could not reserve a temporary output path".into())
        })?;
        Ok(Self {
            temp_path,
            final_path,
            file: Some(file),
            committed: false,
        })
    }
    pub fn commit(mut self) -> Result<(), CoreError> {
        let mut file = self.file.take().expect("atomic output file present");
        file.flush()?;
        file.sync_all()?;
        if self.final_path.exists() {
            return Err(CoreError::Io(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("output already exists: {}", self.final_path.display()),
            )));
        }
        fs::rename(&self.temp_path, &self.final_path)?;
        self.committed = true;
        if let Ok(parent) = File::open(self.final_path.parent().unwrap_or_else(|| Path::new("."))) {
            let _ = parent.sync_all();
        }
        Ok(())
    }
    pub fn path(&self) -> &Path {
        &self.final_path
    }
}
impl Write for AtomicOutput {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.file.as_mut().expect("open").write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().expect("open").flush()
    }
}
impl Drop for AtomicOutput {
    fn drop(&mut self) {
        if !self.committed {
            let _ = self.file.take();
            let _ = fs::remove_file(&self.temp_path);
        }
    }
}
pub fn atomic_write(path: impl AsRef<Path>, contents: &[u8]) -> Result<(), CoreError> {
    let mut output = AtomicOutput::create(path)?;
    output.write_all(contents)?;
    output.commit()
}

/// Publish a completed same-filesystem staging file as the requested output.
/// The caller invokes this only after the full operation has succeeded.
pub fn publish_staged(staged: impl AsRef<Path>, output: impl AsRef<Path>) -> Result<(), CoreError> {
    let staged = staged.as_ref();
    let output = output.as_ref();
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::rename(staged, output) {
        Ok(()) => {}
        Err(error) if output.exists() && cfg!(windows) => {
            fs::remove_file(output)?;
            fs::rename(staged, output).map_err(|rename_error| {
                CoreError::Io(io::Error::new(
                    rename_error.kind(),
                    format!(
                        "could not publish {}: {rename_error}; original rename: {error}",
                        staged.display()
                    ),
                ))
            })?;
        }
        Err(error) => return Err(error.into()),
    }
    if let Ok(parent) = File::open(output.parent().unwrap_or_else(|| Path::new("."))) {
        let _ = parent.sync_all();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn version_is_present() {
        assert!(!VERSION.is_empty());
    }
    #[test]
    fn detects_png_by_magic_even_with_wrong_extension() {
        let dir = std::env::temp_dir().join(format!("omniform-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.bin");
        fs::write(&path, b"\x89PNG\r\n\x1a\nrest").unwrap();
        let info = inspect_file(&path).unwrap();
        assert_eq!(info.mime, "image/png");
        assert_eq!(info.source, DetectionSource::Magic);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn falls_back_to_extension() {
        let dir = std::env::temp_dir().join(format!("omniform-test-ext-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.json");
        fs::write(&path, b"not validated").unwrap();
        let info = inspect_file(&path).unwrap();
        assert_eq!(info.mime, "application/json");
        assert_eq!(info.source, DetectionSource::Extension);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn atomic_write_commits_and_cleans_temp() {
        let dir = std::env::temp_dir().join(format!("omniform-test-atomic-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("out.txt");
        atomic_write(&path, b"hello").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"hello");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn job_transitions_are_bounded() {
        let mut job = Job::new("inspect", vec![PathBuf::from("a")], None);
        job.set_progress(80);
        assert_eq!(job.progress_percent, 0);
        job.start();
        job.set_progress(120);
        assert_eq!(job.progress_percent, 100);
        job.succeed();
        assert_eq!(job.state, JobState::Succeeded);
        job.cancel();
        assert_eq!(job.state, JobState::Succeeded);
    }

    #[test]
    fn job_retry_resets_terminal_non_success_states() {
        let mut job = Job::new("convert", vec![PathBuf::from("a")], None);
        assert!(!job.retry());
        job.start();
        job.fail("boom");
        assert!(job.retry());
        assert_eq!(job.state, JobState::Queued);
        assert_eq!(job.progress_percent, 0);
        assert!(job.error.is_none());

        job.start();
        job.cancel();
        assert!(job.retry());
        assert_eq!(job.state, JobState::Queued);

        job.start();
        job.succeed();
        assert!(!job.retry());
    }

    #[test]
    fn collision_safe_output_increments_suffix() {
        let dir = std::env::temp_dir().join(format!("omniform-test-col-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("report.pdf");
        assert_eq!(collision_safe_output(&target), target);
        fs::write(&target, b"1").unwrap();
        let first = collision_safe_output(&target);
        assert_eq!(first, dir.join("report (1).pdf"));
        fs::write(&first, b"2").unwrap();
        assert_eq!(collision_safe_output(&target), dir.join("report (2).pdf"));
        let _ = fs::remove_dir_all(dir);
    }
}
