//! Built-in catalog of optional offline-first local AI model profiles.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelTier {
    Recommended,
    Optional,
    Experimental,
}

impl ModelTier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Recommended => "recommended",
            Self::Optional => "optional",
            Self::Experimental => "experimental",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeType {
    LlamaCppGguf,
    OnnxRuntime,
    WhisperCpp,
}

impl RuntimeType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LlamaCppGguf => "llama.cpp/gguf",
            Self::OnnxRuntime => "onnxruntime",
            Self::WhisperCpp => "whisper.cpp",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelProfile {
    pub id: &'static str,
    pub display_name: &'static str,
    pub family: &'static str,
    pub role: &'static str,
    pub runtime: RuntimeType,
    pub supported_tasks: &'static [&'static str],
    pub input_types: &'static [&'static str],
    pub output_types: &'static [&'static str],
    pub source_url: &'static str,
    pub license: &'static str,
    pub sha256: Option<&'static str>,
    pub min_memory_mb: u32,
    pub cpu_requirements: &'static str,
    pub gpu_requirements: &'static str,
    pub context_limit: Option<u32>,
    pub offline_policy: &'static str,
    pub tier: ModelTier,
    pub default_filename: &'static str,
}

pub fn builtin_catalog() -> Vec<ModelProfile> {
    vec![
        ModelProfile {
            id: "qwen3-0.6b",
            display_name: "Qwen3-0.6B",
            family: "Qwen3",
            role: "Fast command router",
            runtime: RuntimeType::LlamaCppGguf,
            supported_tasks: &["command-routing", "action-planning"],
            input_types: &["text/plain"],
            output_types: &["application/json"],
            source_url: "https://huggingface.co/Qwen/Qwen3-0.6B-GGUF",
            license: "Apache-2.0",
            sha256: None,
            min_memory_mb: 768,
            cpu_requirements: "2+ cores (AVX2/NEON recommended)",
            gpu_requirements: "Optional (CPU capable)",
            context_limit: Some(32_768),
            offline_policy: "offline-first; explicit user install only",
            tier: ModelTier::Recommended,
            default_filename: "qwen3-0.6b-q4_k_m.gguf",
        },
        ModelProfile {
            id: "qwen3-1.7b",
            display_name: "Qwen3-1.7B",
            family: "Qwen3",
            role: "Multi-step workflow planner",
            runtime: RuntimeType::LlamaCppGguf,
            supported_tasks: &["workflow-planning", "action-planning"],
            input_types: &["text/plain"],
            output_types: &["application/json"],
            source_url: "https://huggingface.co/Qwen/Qwen3-1.7B-GGUF",
            license: "Apache-2.0",
            sha256: None,
            min_memory_mb: 2048,
            cpu_requirements: "4+ cores (AVX2/NEON recommended)",
            gpu_requirements: "Optional 2GB+ VRAM",
            context_limit: Some(32_768),
            offline_policy: "offline-first; explicit user install only",
            tier: ModelTier::Recommended,
            default_filename: "qwen3-1.7b-q4_k_m.gguf",
        },
        ModelProfile {
            id: "functiongemma-270m",
            display_name: "FunctionGemma 270M",
            family: "Gemma",
            role: "Specialized OMNIFORM action router",
            runtime: RuntimeType::LlamaCppGguf,
            supported_tasks: &["function-calling", "action-planning"],
            input_types: &["text/plain"],
            output_types: &["application/json"],
            source_url: "https://huggingface.co/google/functiongemma-270m-it",
            license: "Gemma-Terms-of-Use",
            sha256: None,
            min_memory_mb: 512,
            cpu_requirements: "2+ cores",
            gpu_requirements: "Optional (CPU capable)",
            context_limit: Some(8_192),
            offline_policy: "offline-first; explicit user install only",
            tier: ModelTier::Recommended,
            default_filename: "functiongemma-270m.gguf",
        },
        ModelProfile {
            id: "pp-ocrv5-mobile",
            display_name: "PP-OCRv5 Mobile",
            family: "PaddleOCR",
            role: "OCR and document layout extraction",
            runtime: RuntimeType::OnnxRuntime,
            supported_tasks: &["ocr", "layout-analysis"],
            input_types: &["image/png", "image/jpeg", "application/pdf"],
            output_types: &["text/plain", "application/json"],
            source_url: "https://github.com/PaddlePaddle/PaddleOCR",
            license: "Apache-2.0",
            sha256: None,
            min_memory_mb: 512,
            cpu_requirements: "2+ cores",
            gpu_requirements: "Optional",
            context_limit: None,
            offline_policy: "offline-first; explicit user install only",
            tier: ModelTier::Recommended,
            default_filename: "pp-ocrv5-mobile.onnx",
        },
        ModelProfile {
            id: "whisper-tiny",
            display_name: "whisper.cpp tiny",
            family: "Whisper",
            role: "Fast offline transcription and voice commands",
            runtime: RuntimeType::WhisperCpp,
            supported_tasks: &["transcription", "voice-commands"],
            input_types: &["audio/wav", "audio/mpeg", "audio/flac"],
            output_types: &["text/plain", "text/vtt", "application/x-subrip"],
            source_url: "https://huggingface.co/ggerganov/whisper.cpp",
            license: "MIT",
            sha256: None,
            min_memory_mb: 256,
            cpu_requirements: "2+ cores",
            gpu_requirements: "Optional",
            context_limit: None,
            offline_policy: "offline-first; explicit user install only",
            tier: ModelTier::Recommended,
            default_filename: "ggml-tiny.bin",
        },
        ModelProfile {
            id: "whisper-base",
            display_name: "whisper.cpp base",
            family: "Whisper",
            role: "Balanced offline transcription and voice commands",
            runtime: RuntimeType::WhisperCpp,
            supported_tasks: &["transcription", "voice-commands"],
            input_types: &["audio/wav", "audio/mpeg", "audio/flac"],
            output_types: &["text/plain", "text/vtt", "application/x-subrip"],
            source_url: "https://huggingface.co/ggerganov/whisper.cpp",
            license: "MIT",
            sha256: None,
            min_memory_mb: 512,
            cpu_requirements: "2+ cores",
            gpu_requirements: "Optional",
            context_limit: None,
            offline_policy: "offline-first; explicit user install only",
            tier: ModelTier::Optional,
            default_filename: "ggml-base.bin",
        },
        ModelProfile {
            id: "multilingual-e5-small",
            display_name: "multilingual-e5-small",
            family: "E5",
            role: "Multilingual semantic embeddings",
            runtime: RuntimeType::OnnxRuntime,
            supported_tasks: &["embeddings", "semantic-search"],
            input_types: &["text/plain"],
            output_types: &["application/octet-stream"],
            source_url: "https://huggingface.co/intfloat/multilingual-e5-small",
            license: "MIT",
            sha256: None,
            min_memory_mb: 512,
            cpu_requirements: "2+ cores",
            gpu_requirements: "Optional",
            context_limit: Some(512),
            offline_policy: "offline-first; explicit user install only",
            tier: ModelTier::Optional,
            default_filename: "multilingual-e5-small.onnx",
        },
        ModelProfile {
            id: "mobileclip-s0",
            display_name: "MobileCLIP-S0",
            family: "MobileCLIP",
            role: "Visual embeddings and image tagging",
            runtime: RuntimeType::OnnxRuntime,
            supported_tasks: &["image-embeddings", "tagging", "semantic-search"],
            input_types: &["image/png", "image/jpeg", "image/webp"],
            output_types: &["application/json"],
            source_url: "https://huggingface.co/apple/MobileCLIP-S0",
            license: "Apple-Sample-Code-License",
            sha256: None,
            min_memory_mb: 512,
            cpu_requirements: "2+ cores",
            gpu_requirements: "Optional",
            context_limit: Some(77),
            offline_policy: "offline-first; explicit user install only",
            tier: ModelTier::Optional,
            default_filename: "mobileclip-s0.onnx",
        },
        ModelProfile {
            id: "florence-2-base",
            display_name: "Florence-2-base",
            family: "Florence-2",
            role: "Optional document and image understanding",
            runtime: RuntimeType::OnnxRuntime,
            supported_tasks: &["ocr", "captioning", "document-understanding"],
            input_types: &["image/png", "image/jpeg"],
            output_types: &["text/plain", "application/json"],
            source_url: "https://huggingface.co/microsoft/Florence-2-base",
            license: "MIT",
            sha256: None,
            min_memory_mb: 1536,
            cpu_requirements: "4+ cores",
            gpu_requirements: "Recommended 4GB+ VRAM",
            context_limit: Some(1024),
            offline_policy: "offline-first; explicit user install only",
            tier: ModelTier::Experimental,
            default_filename: "florence-2-base.onnx",
        },
    ]
}

pub fn find_model(id: &str) -> Option<ModelProfile> {
    builtin_catalog().into_iter().find(|m| m.id == id)
}

pub fn is_model_installed(profile: &ModelProfile, models_dir: &Path) -> bool {
    models_dir.join(profile.default_filename).is_file()
}
