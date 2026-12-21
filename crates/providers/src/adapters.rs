use crate::runner::{build_spec, CommandRunner};
use crate::{Capability, CommandSpec, Invocation, ProcessOutput, Provider, ProviderDescriptor, ProviderError, ProviderStatus, SystemCommandRunner};
use std::path::{Path, PathBuf};

const FFMPEG_CAPABILITIES: &[Capability] = &[
    Capability { id: "transcode", description: "Transcode audio and video" },
    Capability { id: "probe", description: "Inspect multimedia streams and metadata" },
    Capability { id: "extract-audio", description: "Extract an audio stream from media" },
];
const LIBREOFFICE_CAPABILITIES: &[Capability] = &[
    Capability { id: "document-convert", description: "Convert office documents through headless LibreOffice" },
    Capability { id: "document-export-pdf", description: "Export supported documents to PDF" },
];
const QPDF_CAPABILITIES: &[Capability] = &[
    Capability { id: "pdf-linearize", description: "Linearize PDF files" },
    Capability { id: "pdf-merge", description: "Merge PDF files" },
    Capability { id: "pdf-inspect", description: "Inspect PDF structure" },
];

#[derive(Debug, Clone)]
pub struct ExternalProvider<R> {
    descriptor: ProviderDescriptor,
    executable: PathBuf,
    runner: R,
}

impl<R> ExternalProvider<R> {
    pub fn new(descriptor: ProviderDescriptor, executable: impl Into<PathBuf>, runner: R) -> Self {
        Self { descriptor, executable: executable.into(), runner }
    }

    pub fn executable(&self) -> &Path { &self.executable }

    fn command(&self, args: &[String]) -> CommandSpec { build_spec(&self.executable, args) }
}

impl<R: CommandRunner> Provider for ExternalProvider<R> {
    fn descriptor(&self) -> ProviderDescriptor { self.descriptor }

    fn discover(&self) -> ProviderStatus {
        let probe = self.runner.run(&self.command(&["--version".into()]));
        match probe {
            Ok(output) if output.status == Some(0) => ProviderStatus {
                descriptor: self.descriptor,
                available: true,
                version: first_line(&output.stdout).or_else(|| first_line(&output.stderr)),
                detail: output.stdout.trim().to_owned(),
            },
            Ok(output) => ProviderStatus {
                descriptor: self.descriptor,
                available: false,
                version: None,
                detail: format!("version probe exited with {:?}: {}", output.status, output.stderr.trim()),
            },
            Err(error) => ProviderStatus {
                descriptor: self.descriptor,
                available: false,
                version: None,
                detail: error.to_string(),
            },
        }
    }

    fn execute(&self, invocation: &Invocation) -> Result<ProcessOutput, ProviderError> {
        let output = self.runner.run(&self.command(&invocation.args))?;
        if output.status != Some(0) {
            return Err(ProviderError::Failed {
                provider: self.descriptor.id,
                status: output.status,
                stderr: output.stderr.clone(),
            });
        }
        Ok(output)
    }
}

pub type FfmpegProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type LibreOfficeProvider<R = SystemCommandRunner> = ExternalProvider<R>;
pub type QpdfProvider<R = SystemCommandRunner> = ExternalProvider<R>;

pub fn ffmpeg<R>(executable: impl Into<PathBuf>, runner: R) -> FfmpegProvider<R> {
    ExternalProvider::new(ProviderDescriptor { id: "ffmpeg", display_name: "FFmpeg", executable: "ffmpeg", capabilities: FFMPEG_CAPABILITIES }, executable, runner)
}

pub fn libreoffice<R>(executable: impl Into<PathBuf>, runner: R) -> LibreOfficeProvider<R> {
    ExternalProvider::new(ProviderDescriptor { id: "libreoffice", display_name: "LibreOffice", executable: "libreoffice", capabilities: LIBREOFFICE_CAPABILITIES }, executable, runner)
}

pub fn qpdf<R>(executable: impl Into<PathBuf>, runner: R) -> QpdfProvider<R> {
    ExternalProvider::new(ProviderDescriptor { id: "qpdf", display_name: "QPDF", executable: "qpdf", capabilities: QPDF_CAPABILITIES }, executable, runner)
}

fn first_line(value: &str) -> Option<String> {
    value.lines().map(str::trim).find(|line| !line.is_empty()).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct FakeRunner {
        calls: Arc<Mutex<Vec<CommandSpec>>>,
        response: ProcessOutput,
    }

    impl FakeRunner {
        fn with(response: ProcessOutput) -> Self { Self { calls: Arc::new(Mutex::new(Vec::new())), response } }
        fn calls(&self) -> Vec<CommandSpec> { self.calls.lock().unwrap().clone() }
    }

    impl CommandRunner for FakeRunner {
        fn run(&self, spec: &CommandSpec) -> Result<ProcessOutput, ProviderError> {
            self.calls.lock().unwrap().push(spec.clone());
            Ok(self.response.clone())
        }
    }

    #[test]
    fn discovery_reports_version_and_passes_structured_args() {
        let fake = FakeRunner::with(ProcessOutput { status: Some(0), stdout: "ffmpeg version 7.0\n".into(), stderr: String::new() });
        let provider = ffmpeg("fake-ffmpeg", fake.clone());
        let status = provider.discover();
        assert!(status.available);
        assert_eq!(status.version.as_deref(), Some("ffmpeg version 7.0"));

        provider.execute(&Invocation::new(["-i", "input file.mp4", "output file.webm"])).unwrap();
        let calls = fake.calls();
        assert_eq!(calls[0].args, vec!["--version".into()]);
        assert_eq!(calls[1].args, vec!["-i".into(), "input file.mp4".into(), "output file.webm".into()]);
    }

    #[test]
    fn failed_process_is_returned_as_provider_error() {
        let fake = FakeRunner::with(ProcessOutput { status: Some(2), stdout: String::new(), stderr: "bad input".into() });
        let provider = qpdf("fake-qpdf", fake);
        let error = provider.execute(&Invocation::new(["--check", "bad.pdf"])).unwrap_err();
        assert!(error.to_string().contains("qpdf failed"));
        assert!(error.to_string().contains("bad input"));
    }

    #[test]
    fn unavailable_probe_is_reported_without_panicking() {
        let fake = FakeRunner::with(ProcessOutput { status: Some(127), stdout: String::new(), stderr: "not found".into() });
        let provider = libreoffice("fake-libreoffice", fake);
        let status = provider.discover();
        assert!(!status.available);
        assert!(status.detail.contains("not found"));
    }
}
