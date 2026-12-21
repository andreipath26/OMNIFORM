//! Safe, provider-independent editor contracts and job planning.
//!
//! This crate deliberately does not decode or rewrite media formats.  It
//! provides the stable editor model, preview inspection, and execution safety
//! boundary that concrete providers can implement later.  The only operation
//! executable without an external library is a byte-preserving, atomic copy.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub enum EditorError {
    Io(io::Error),
    InvalidInput(String),
    UnsafeOperation(String),
}

impl fmt::Display for EditorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(f),
            Self::InvalidInput(message) | Self::UnsafeOperation(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for EditorError {}
impl From<io::Error> for EditorError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorKind {
    Image,
    Pdf,
    Audio,
    Video,
    Document,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageOperation {
    Crop,
    Resize,
    Rotate,
    Compress,
    Convert,
    Annotate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfOperation {
    Merge,
    Split,
    Rotate,
    Annotate,
    Redact,
    Compress,
    ExtractPages,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioOperation {
    Trim,
    Merge,
    Normalize,
    Convert,
    ExtractMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoOperation {
    Trim,
    Merge,
    Resize,
    Convert,
    ExtractAudio,
    ExtractFrame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentOperation {
    Convert,
    ExtractText,
    Merge,
    Split,
    Compress,
    Annotate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorOperation {
    Image(ImageOperation),
    Pdf(PdfOperation),
    Audio(AudioOperation),
    Video(VideoOperation),
    Document(DocumentOperation),
    /// A lossless operation usable in this crate without an external provider.
    Copy,
}

impl EditorOperation {
    pub fn kind(&self) -> Option<EditorKind> {
        match self {
            Self::Image(_) => Some(EditorKind::Image),
            Self::Pdf(_) => Some(EditorKind::Pdf),
            Self::Audio(_) => Some(EditorKind::Audio),
            Self::Video(_) => Some(EditorKind::Video),
            Self::Document(_) => Some(EditorKind::Document),
            Self::Copy => None,
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Self::Image(ImageOperation::Crop) => "image.crop",
            Self::Image(ImageOperation::Resize) => "image.resize",
            Self::Image(ImageOperation::Rotate) => "image.rotate",
            Self::Image(ImageOperation::Compress) => "image.compress",
            Self::Image(ImageOperation::Convert) => "image.convert",
            Self::Image(ImageOperation::Annotate) => "image.annotate",
            Self::Pdf(PdfOperation::Merge) => "pdf.merge",
            Self::Pdf(PdfOperation::Split) => "pdf.split",
            Self::Pdf(PdfOperation::Rotate) => "pdf.rotate",
            Self::Pdf(PdfOperation::Annotate) => "pdf.annotate",
            Self::Pdf(PdfOperation::Redact) => "pdf.redact",
            Self::Pdf(PdfOperation::Compress) => "pdf.compress",
            Self::Pdf(PdfOperation::ExtractPages) => "pdf.extract_pages",
            Self::Audio(AudioOperation::Trim) => "audio.trim",
            Self::Audio(AudioOperation::Merge) => "audio.merge",
            Self::Audio(AudioOperation::Normalize) => "audio.normalize",
            Self::Audio(AudioOperation::Convert) => "audio.convert",
            Self::Audio(AudioOperation::ExtractMetadata) => "audio.extract_metadata",
            Self::Video(VideoOperation::Trim) => "video.trim",
            Self::Video(VideoOperation::Merge) => "video.merge",
            Self::Video(VideoOperation::Resize) => "video.resize",
            Self::Video(VideoOperation::Convert) => "video.convert",
            Self::Video(VideoOperation::ExtractAudio) => "video.extract_audio",
            Self::Video(VideoOperation::ExtractFrame) => "video.extract_frame",
            Self::Document(DocumentOperation::Convert) => "document.convert",
            Self::Document(DocumentOperation::ExtractText) => "document.extract_text",
            Self::Document(DocumentOperation::Merge) => "document.merge",
            Self::Document(DocumentOperation::Split) => "document.split",
            Self::Document(DocumentOperation::Compress) => "document.compress",
            Self::Document(DocumentOperation::Annotate) => "document.annotate",
            Self::Copy => "copy",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewMetadata {
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub kind: Option<EditorKind>,
    pub mime: String,
    pub extension: Option<String>,
    pub sha256_like_fingerprint: String,
    pub readable: bool,
}

impl PreviewMetadata {
    pub fn inspect(path: impl AsRef<Path>) -> Result<Self, EditorError> {
        let path = path.as_ref();
        let metadata = fs::metadata(path)?;
        if !metadata.is_file() {
            return Err(EditorError::InvalidInput(format!(
                "not a regular file: {}",
                path.display()
            )));
        }
        let mut file = File::open(path)?;
        let mut buffer = [0_u8; 8192];
        let mut fingerprint: u64 = 14695981039346656037;
        let mut first = Vec::new();
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            if first.len() < 512 {
                first.extend_from_slice(&buffer[..count.min(512 - first.len())]);
            }
            for byte in &buffer[..count] {
                fingerprint = fingerprint.wrapping_mul(1099511628211) ^ u64::from(*byte);
            }
        }
        let extension = path
            .extension()
            .and_then(|v| v.to_str())
            .map(str::to_ascii_lowercase);
        let (kind, mime) = detect(&first, extension.as_deref());
        Ok(Self {
            path: path.to_path_buf(),
            file_name: path
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or_default()
                .to_string(),
            size_bytes: metadata.len(),
            kind,
            mime: mime.to_string(),
            extension,
            sha256_like_fingerprint: format!("{fingerprint:016x}-{}", metadata.len()),
            readable: true,
        })
    }
}

fn detect(bytes: &[u8], extension: Option<&str>) -> (Option<EditorKind>, &'static str) {
    if bytes.starts_with(b"%PDF-") {
        return (Some(EditorKind::Pdf), "application/pdf");
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return (Some(EditorKind::Image), "image/png");
    }
    if bytes.starts_with(b"\xff\xd8\xff") {
        return (Some(EditorKind::Image), "image/jpeg");
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        return (Some(EditorKind::Audio), "audio/wav");
    }
    let (kind, mime) = match extension.unwrap_or_default() {
        "png" => (Some(EditorKind::Image), "image/png"),
        "jpg" | "jpeg" => (Some(EditorKind::Image), "image/jpeg"),
        "gif" | "webp" | "bmp" | "tif" | "tiff" => (Some(EditorKind::Image), "image/*"),
        "pdf" => (Some(EditorKind::Pdf), "application/pdf"),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" => (Some(EditorKind::Audio), "audio/*"),
        "mp4" | "mkv" | "mov" | "webm" | "avi" => (Some(EditorKind::Video), "video/*"),
        "doc" | "docx" | "odt" | "rtf" | "txt" | "md" | "html" => {
            (Some(EditorKind::Document), "text/document")
        }
        _ => (None, "application/octet-stream"),
    };
    (kind, mime)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwritePolicy {
    Never,
    BackupThenReplace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoPlan {
    pub original: PathBuf,
    pub backup: PathBuf,
    pub original_fingerprint: String,
    pub reversible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobPlan {
    pub input: PathBuf,
    pub output: PathBuf,
    pub operation: EditorOperation,
    pub preview: PreviewMetadata,
    pub overwrite: OverwritePolicy,
    pub undo: UndoPlan,
}

impl JobPlan {
    pub fn build(
        input: impl AsRef<Path>,
        output: impl AsRef<Path>,
        operation: EditorOperation,
        overwrite: OverwritePolicy,
    ) -> Result<Self, EditorError> {
        let preview = PreviewMetadata::inspect(&input)?;
        let input = preview.path.clone();
        let output = output.as_ref().to_path_buf();
        if input == output {
            return Err(EditorError::UnsafeOperation(
                "input and output must be different paths".into(),
            ));
        }
        if operation.kind().is_some() && operation.kind() != preview.kind {
            return Err(EditorError::InvalidInput(format!(
                "{} is incompatible with {}",
                operation.id(),
                input.display()
            )));
        }
        if output.exists() && matches!(overwrite, OverwritePolicy::Never) {
            return Err(EditorError::UnsafeOperation(
                "refusing to overwrite an existing output".into(),
            ));
        }
        if let Some(parent) = output.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                return Err(EditorError::InvalidInput(format!(
                    "output directory does not exist: {}",
                    parent.display()
                )));
            }
        }
        let backup = output.with_extension(format!(
            "{}omniform-backup",
            output
                .extension()
                .and_then(|v| v.to_str())
                .map(|v| format!("{v}."))
                .unwrap_or_default()
        ));
        if backup == input || backup == output {
            return Err(EditorError::UnsafeOperation(
                "backup path collides with input or output".into(),
            ));
        }
        Ok(Self {
            input,
            output,
            operation,
            preview: preview.clone(),
            overwrite,
            undo: UndoPlan {
                original: preview.path,
                backup,
                original_fingerprint: preview.sha256_like_fingerprint,
                reversible: true,
            },
        })
    }

    /// Execute the only provider-independent operation: a lossless atomic copy.
    pub fn execute_copy(&self) -> Result<(), EditorError> {
        if self.operation != EditorOperation::Copy {
            return Err(EditorError::InvalidInput(
                "execute_copy only accepts the Copy operation".into(),
            ));
        }
        if self.output.exists() && matches!(self.overwrite, OverwritePolicy::Never) {
            return Err(EditorError::UnsafeOperation(
                "refusing to overwrite an existing output".into(),
            ));
        }
        if self.output.exists() && matches!(self.overwrite, OverwritePolicy::BackupThenReplace) {
            atomic_copy(&self.output, &self.undo.backup)?;
        }
        atomic_copy(&self.input, &self.output)
    }
}

fn atomic_copy(input: &Path, output: &Path) -> Result<(), EditorError> {
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    let name = output
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or_else(|| EditorError::InvalidInput("output path has no file name".into()))?;
    let temp = parent.join(format!(".{name}.omniform-copy-{}.tmp", std::process::id()));
    let result = (|| {
        let mut source = File::open(input)?;
        let mut target = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        io::copy(&mut source, &mut target)?;
        target.flush()?;
        target.sync_all()?;
        if output.exists() {
            fs::remove_file(output)?;
        }
        fs::rename(&temp, output)?;
        Ok::<(), io::Error>(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(EditorError::Io)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageBounds {
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RedactionRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RedactionTarget {
    pub page: u32,
    pub bounds: PageBounds,
    pub rect: RedactionRect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PermanentRedactionRequest {
    pub targets: Vec<RedactionTarget>,
    pub confirmed: bool,
    pub flattened_output: bool,
    pub allow_annotation_only: bool,
}

pub fn validate_permanent_redaction(
    request: &PermanentRedactionRequest,
) -> Result<(), EditorError> {
    if request.targets.is_empty() {
        return Err(EditorError::InvalidInput(
            "at least one redaction target is required".into(),
        ));
    }
    if !request.confirmed {
        return Err(EditorError::UnsafeOperation(
            "permanent redaction requires explicit confirmation".into(),
        ));
    }
    if !request.flattened_output {
        return Err(EditorError::UnsafeOperation(
            "permanent redaction requires flattened output".into(),
        ));
    }
    if request.allow_annotation_only {
        return Err(EditorError::UnsafeOperation(
            "annotation-only marks are not permanent redactions".into(),
        ));
    }
    for target in &request.targets {
        if target.page == 0 {
            return Err(EditorError::InvalidInput("PDF pages are one-based".into()));
        }
        let b = target.bounds;
        let r = target.rect;
        if !b.width.is_finite() || !b.height.is_finite() || b.width <= 0.0 || b.height <= 0.0 {
            return Err(EditorError::InvalidInput(
                "page bounds must be finite and positive".into(),
            ));
        }
        if !r.x.is_finite()
            || !r.y.is_finite()
            || !r.width.is_finite()
            || !r.height.is_finite()
            || r.width <= 0.0
            || r.height <= 0.0
        {
            return Err(EditorError::InvalidInput(
                "redaction rectangle must be finite and positive".into(),
            ));
        }
        if r.x < 0.0 || r.y < 0.0 || r.x + r.width > b.width || r.y + r.height > b.height {
            return Err(EditorError::InvalidInput(
                "redaction rectangle lies outside page bounds".into(),
            ));
        }
    }
    Ok(())
}

pub fn unix_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Bounded undo/redo stack for editor session states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoStack<T> {
    past: Vec<T>,
    present: T,
    future: Vec<T>,
    limit: usize,
}

/// A bounded, provider-neutral image editing session.  Providers consume the
/// resulting state; the desktop can safely edit and preview it without
/// decoding pixels in the core crate.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageEditState {
    pub width: u32,
    pub height: u32,
    pub crop: Option<RedactionRect>,
    pub redactions: Vec<RedactionRect>,
}

impl ImageEditState {
    pub fn new(width: u32, height: u32) -> Result<Self, EditorError> {
        if width == 0 || height == 0 {
            return Err(EditorError::InvalidInput(
                "image dimensions must be positive".into(),
            ));
        }
        Ok(Self {
            width,
            height,
            crop: None,
            redactions: Vec::new(),
        })
    }

    pub fn set_crop(&mut self, rect: RedactionRect) -> Result<(), EditorError> {
        validate_rect(rect, f64::from(self.width), f64::from(self.height), "crop")?;
        self.crop = Some(rect);
        Ok(())
    }

    pub fn add_redaction(&mut self, rect: RedactionRect) -> Result<(), EditorError> {
        validate_rect(
            rect,
            f64::from(self.width),
            f64::from(self.height),
            "redaction",
        )?;
        self.redactions.push(rect);
        Ok(())
    }
}

fn validate_rect(
    rect: RedactionRect,
    width: f64,
    height: f64,
    label: &str,
) -> Result<(), EditorError> {
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width <= 0.0
        || rect.height <= 0.0
        || rect.x < 0.0
        || rect.y < 0.0
        || rect.x + rect.width > width
        || rect.y + rect.height > height
    {
        return Err(EditorError::InvalidInput(format!(
            "{label} rectangle is outside image bounds"
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaClip {
    pub id: String,
    pub start: f64,
    pub end: f64,
    pub source: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Waveform {
    pub sample_rate: u32,
    pub peaks: Vec<f32>,
}

impl Waveform {
    pub fn new(sample_rate: u32, peaks: Vec<f32>) -> Result<Self, EditorError> {
        if sample_rate == 0
            || peaks.is_empty()
            || peaks.iter().any(|v| !v.is_finite() || *v < 0.0 || *v > 1.0)
        {
            return Err(EditorError::InvalidInput(
                "waveform requires normalized finite peaks".into(),
            ));
        }
        Ok(Self { sample_rate, peaks })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaTimeline {
    pub duration: f64,
    pub playhead: f64,
    pub clips: Vec<MediaClip>,
    pub waveform: Option<Waveform>,
}

impl MediaTimeline {
    pub fn new(duration: f64) -> Result<Self, EditorError> {
        if !duration.is_finite() || duration <= 0.0 {
            return Err(EditorError::InvalidInput(
                "duration must be positive".into(),
            ));
        }
        Ok(Self {
            duration,
            playhead: 0.0,
            clips: Vec::new(),
            waveform: None,
        })
    }
    pub fn set_playhead(&mut self, seconds: f64) -> Result<(), EditorError> {
        if !seconds.is_finite() || seconds < 0.0 || seconds > self.duration {
            return Err(EditorError::InvalidInput(
                "playhead outside timeline".into(),
            ));
        }
        self.playhead = seconds;
        Ok(())
    }

    pub fn set_waveform(&mut self, waveform: Waveform) -> Result<(), EditorError> {
        self.waveform = Some(waveform);
        Ok(())
    }
    pub fn add_clip(&mut self, clip: MediaClip) -> Result<(), EditorError> {
        if !clip.start.is_finite()
            || !clip.end.is_finite()
            || clip.start < 0.0
            || clip.end <= clip.start
            || clip.end > self.duration
            || clip.id.trim().is_empty()
        {
            return Err(EditorError::InvalidInput(
                "clip outside timeline or missing id".into(),
            ));
        }
        if self.clips.iter().any(|existing| existing.id == clip.id) {
            return Err(EditorError::InvalidInput("duplicate clip id".into()));
        }
        self.clips.push(clip);
        self.clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        Ok(())
    }
    pub fn trim_clip(&mut self, id: &str, start: f64, end: f64) -> Result<(), EditorError> {
        let clip = self
            .clips
            .iter_mut()
            .find(|clip| clip.id == id)
            .ok_or_else(|| EditorError::InvalidInput("clip not found".into()))?;
        if start < clip.start || end > clip.end || end <= start {
            return Err(EditorError::InvalidInput(
                "trim range must remain inside clip".into(),
            ));
        }
        clip.start = start;
        clip.end = end;
        Ok(())
    }

    /// Trim the clip containing the current playhead, preserving the portion
    /// before the playhead. Rendering remains delegated to a provider.
    pub fn trim_at_playhead(&mut self, id: &str) -> Result<(), EditorError> {
        let playhead = self.playhead;
        let clip = self
            .clips
            .iter()
            .find(|clip| clip.id == id)
            .ok_or_else(|| EditorError::InvalidInput("clip not found".into()))?;
        if playhead <= clip.start || playhead >= clip.end {
            return Err(EditorError::InvalidInput(
                "playhead must be inside clip to trim".into(),
            ));
        }
        self.trim_clip(id, clip.start, playhead)
    }

    /// Append a source clip to the timeline, rejecting overlaps and invalid
    /// ranges before a provider is asked to render the result.
    pub fn merge_clip(&mut self, clip: MediaClip) -> Result<(), EditorError> {
        if self
            .clips
            .iter()
            .any(|existing| existing.end > clip.start && clip.end > existing.start)
        {
            return Err(EditorError::InvalidInput(
                "merged clip overlaps an existing clip".into(),
            ));
        }
        self.add_clip(clip)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewPage {
    pub number: u32,
    pub label: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiPagePreview {
    pub title: String,
    pub pages: Vec<PreviewPage>,
    pub current_page: u32,
}

impl MultiPagePreview {
    pub fn new(
        title: impl Into<String>,
        page_count: u32,
        width: u32,
        height: u32,
    ) -> Result<Self, EditorError> {
        if page_count == 0 || width == 0 || height == 0 {
            return Err(EditorError::InvalidInput(
                "preview must contain valid pages".into(),
            ));
        }
        let pages = (1..=page_count)
            .map(|number| PreviewPage {
                number,
                label: format!("Page {number}"),
                width,
                height,
            })
            .collect();
        Ok(Self {
            title: title.into(),
            pages,
            current_page: 1,
        })
    }
    pub fn select_page(&mut self, page: u32) -> Result<(), EditorError> {
        if self.pages.iter().any(|candidate| candidate.number == page) {
            self.current_page = page;
            Ok(())
        } else {
            Err(EditorError::InvalidInput("page does not exist".into()))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataEntry {
    pub key: String,
    pub value: String,
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MetadataDocument {
    pub entries: Vec<MetadataEntry>,
}

impl MetadataDocument {
    pub fn set(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), EditorError> {
        let key = key.into();
        if key.trim().is_empty() {
            return Err(EditorError::InvalidInput(
                "metadata key cannot be empty".into(),
            ));
        }
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.key == key) {
            if !entry.editable {
                return Err(EditorError::UnsafeOperation(
                    "metadata entry is read-only".into(),
                ));
            }
            entry.value = value.into();
        } else {
            self.entries.push(MetadataEntry {
                key,
                value: value.into(),
                editable: true,
            });
        }
        Ok(())
    }
    pub fn remove(&mut self, key: &str) -> Result<(), EditorError> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.key == key)
            .ok_or_else(|| EditorError::InvalidInput("metadata key not found".into()))?;
        if !self.entries[index].editable {
            return Err(EditorError::UnsafeOperation(
                "metadata entry is read-only".into(),
            ));
        }
        self.entries.remove(index);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowNode {
    pub id: String,
    pub operation: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowEdge {
    pub from: String,
    pub to: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkflowDag {
    pub version: u32,
    pub nodes: Vec<WorkflowNode>,
    pub edges: Vec<WorkflowEdge>,
}

impl WorkflowDag {
    pub fn validate(&self) -> Result<(), EditorError> {
        if self.version == 0 {
            return Err(EditorError::InvalidInput(
                "workflow schema version is required".into(),
            ));
        }
        for node in &self.nodes {
            if node.id.trim().is_empty() || node.operation.trim().is_empty() {
                return Err(EditorError::InvalidInput(
                    "workflow nodes require id and operation".into(),
                ));
            }
        }
        for edge in &self.edges {
            if !self.nodes.iter().any(|n| n.id == edge.from)
                || !self.nodes.iter().any(|n| n.id == edge.to)
            {
                return Err(EditorError::InvalidInput(
                    "workflow edge references an unknown node".into(),
                ));
            }
            if edge.from == edge.to {
                return Err(EditorError::InvalidInput(
                    "workflow cannot contain self-cycles".into(),
                ));
            }
        }
        for node in &self.nodes {
            let mut seen = Vec::new();
            self.visit(&node.id, &mut seen)?;
        }
        Ok(())
    }
    fn visit(&self, id: &str, path: &mut Vec<String>) -> Result<(), EditorError> {
        if path.iter().any(|candidate| candidate == id) {
            return Err(EditorError::InvalidInput(
                "workflow graph contains a cycle".into(),
            ));
        }
        path.push(id.to_string());
        for edge in self.edges.iter().filter(|edge| edge.from == id) {
            self.visit(&edge.to, path)?;
        }
        path.pop();
        Ok(())
    }
    pub fn add_node(&mut self, node: WorkflowNode) -> Result<(), EditorError> {
        if self.nodes.iter().any(|n| n.id == node.id) {
            return Err(EditorError::InvalidInput("duplicate workflow node".into()));
        }
        self.nodes.push(node);
        self.validate()
    }
    pub fn connect(
        &mut self,
        from: impl Into<String>,
        to: impl Into<String>,
    ) -> Result<(), EditorError> {
        self.edges.push(WorkflowEdge {
            from: from.into(),
            to: to.into(),
        });
        if let Err(error) = self.validate() {
            self.edges.pop();
            return Err(error);
        }
        Ok(())
    }

    /// Return a deterministic execution order after validating the graph.
    pub fn execution_order(&self) -> Result<Vec<String>, EditorError> {
        self.validate()?;
        let mut remaining = self.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        let mut order = Vec::with_capacity(remaining.len());
        while !remaining.is_empty() {
            let next = remaining
                .iter()
                .find(|candidate| {
                    !self.edges.iter().any(|edge| {
                        edge.to == **candidate && remaining.iter().any(|n| n == &edge.from)
                    })
                })
                .cloned()
                .ok_or_else(|| {
                    EditorError::InvalidInput("workflow graph contains a cycle".into())
                })?;
            remaining.retain(|node| node != &next);
            order.push(next);
        }
        Ok(order)
    }
}

impl<T: Clone> UndoStack<T> {
    pub fn new(initial: T) -> Self {
        Self::with_limit(initial, 100)
    }

    /// Create an undo stack with an explicit memory bound. Older history
    /// entries are evicted first while the current state remains available.
    pub fn with_limit(initial: T, limit: usize) -> Self {
        assert!(limit > 0, "undo stack limit must be positive");
        Self {
            past: Vec::new(),
            present: initial,
            future: Vec::new(),
            limit,
        }
    }

    pub fn current(&self) -> &T {
        &self.present
    }

    pub fn push(&mut self, next: T) {
        self.past.push(self.present.clone());
        if self.past.len() > self.limit {
            self.past.remove(0);
        }
        self.present = next;
        self.future.clear();
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    pub fn undo(&mut self) -> Option<&T> {
        let prev = self.past.pop()?;
        self.future.push(self.present.clone());
        self.present = prev;
        Some(&self.present)
    }

    pub fn redo(&mut self) -> Option<&T> {
        let next = self.future.pop()?;
        self.past.push(self.present.clone());
        self.present = next;
        Some(&self.present)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_stack_supports_push_undo_redo_and_branch_reset() {
        let mut stack = UndoStack::new("v0");
        assert!(!stack.can_undo());
        assert!(!stack.can_redo());
        stack.push("v1");
        stack.push("v2");
        assert_eq!(*stack.current(), "v2");
        assert_eq!(stack.undo(), Some(&"v1"));
        assert!(stack.can_redo());
        assert_eq!(stack.redo(), Some(&"v2"));
        assert_eq!(stack.undo(), Some(&"v1"));
        stack.push("v3");
        assert!(!stack.can_redo());
        assert_eq!(*stack.current(), "v3");
    }

    #[test]
    fn undo_stack_evicts_oldest_states_at_limit() {
        let mut stack = UndoStack::with_limit(0, 2);
        stack.push(1);
        stack.push(2);
        stack.push(3);
        assert_eq!(stack.limit(), 2);
        assert_eq!(*stack.undo().unwrap(), 2);
        assert_eq!(*stack.undo().unwrap(), 1);
        assert!(stack.undo().is_none());
    }

    #[test]
    fn media_timeline_trims_at_playhead() {
        let mut timeline = MediaTimeline::new(30.0).unwrap();
        timeline
            .add_clip(MediaClip {
                id: "clip".into(),
                start: 0.0,
                end: 20.0,
                source: PathBuf::from("input.wav"),
            })
            .unwrap();
        timeline.set_playhead(8.0).unwrap();
        timeline.trim_at_playhead("clip").unwrap();
        assert_eq!(timeline.clips[0].end, 8.0);
    }
}
