# OMNIFORM Local AI & User-Owned Models

OMNIFORM is **offline-first**: AI assists the deterministic Rust conversion engine and never replaces or bypasses it. No models are downloaded silently, and no network requests or file uploads occur without explicit user configuration and consent.

## Local Model Catalog

Built-in profiles in `omniform-local-ai::catalog`:

- `qwen3-0.6b` — Fast command router (`llama.cpp/gguf`, recommended)
- `qwen3-1.7b` — Multi-step workflow planner (`llama.cpp/gguf`, recommended)
- `functiongemma-270m` — Specialized OMNIFORM action router (`llama.cpp/gguf`, recommended)
- `pp-ocrv5-mobile` — OCR and document layout extraction (`onnxruntime`, recommended)
- `whisper-tiny` / `whisper-base` — Offline transcription and voice commands (`whisper.cpp`)
- `multilingual-e5-small` — Multilingual semantic embeddings (`onnxruntime`, optional)
- `mobileclip-s0` — Visual embeddings and image tagging (`onnxruntime`, optional)
- `florence-2-base` — Document/image understanding (`onnxruntime`, experimental)

## Strict AI Action-Plan Contract

Models propose JSON action plans; only the Rust core validates and executes them (`omniform-local-ai::plan`):

- Allowlisted operations only (`inspect`, `convert`, `batch_convert`, `resize`, `crop`, `rotate`, `compress`, `extract`, `merge`, `split`, `transcribe`, `ocr`, `metadata_inspect`, `metadata_strip`, `archive_create`, `archive_extract`, `workflow_create`, `search`).
- Rejects shell metacharacters, `..` path traversal, out-of-scope paths, unapproved `network_required: true`, destructive operations without `requires_confirmation: true`, and oversized plans (> 64 KiB).

## User-Owned Remote Providers & API-Key Security

Supported compatibility types: `openai-compatible`, `openrouter`, `anthropic`, `google-gemini`, `ollama`, `lm-studio`, `custom`.

- **No plaintext secrets on disk**: `ai-providers.json` stores only non-secret credential references (e.g. `omniform/provider/openai-compatible/my-openai`).
- **Native credential stores**: Linux `secret-tool` (libsecret), macOS `security` (Keychain), Windows `cmdkey` (Credential Manager). If unavailable, OMNIFORM fails clearly without falling back to plaintext files.
- **No CLI-arg secrets**: `--api-key` is rejected on the CLI. Use `OMNIFORM_AI_API_KEY` or `--stdin`.
- **Explicit network & data consent**: Remote access is disabled by default and requires explicit enablement and consent, revocable via `omniform ai provider revoke <ID>`.

## CLI Usage

```bash
omniform ai models
omniform ai models --installed
omniform ai models inspect qwen3-0.6b
omniform ai runtimes
omniform ai check /path/to/model.onnx --sha256 <64-hex-chars>
omniform ai plan validate plan.json
omniform ai plan explain plan.json
omniform ai plan run --model /path/to/model.gguf --prompt "convert the input" --root /path/to/workspace
omniform ai providers
OMNIFORM_AI_API_KEY=... omniform ai provider add --id my-openai --endpoint https://api.openai.com/v1 --model gpt-4o-mini --api-type openai-compatible --network-permitted
omniform ai provider status my-openai
omniform ai provider test my-openai
omniform ai provider revoke my-openai
omniform ai provider remove my-openai
```

## Missing Runtime Behavior

Runtime adapters (`onnxruntime`, `whisper.cpp`, `llama.cpp`) now execute the
installed vendor binaries directly when present. Probes require a successful
`--version` or `--help` response; model and input paths must be non-empty regular
files; output is bounded and execution has a timeout. Missing, unhealthy, or
over-budget capabilities return an explicit error. OMNIFORM never simulates or
fakes AI inference.

The optional executable paths may be pinned with `OMNIFORM_ONNXRUNTIME`,
`OMNIFORM_WHISPER_CPP`, and `OMNIFORM_LLAMA_CPP`. Use the runtime functions from
the Rust crate for execution: `run_onnxruntime`, `run_whisper_cpp`, and
`run_llama_cpp_plan`. The concrete `LlamaCppPlanner` adapter performs offline
artifact and resource checks, then extracts and validates an `ActionPlan`
before it can be consumed by the application.

Runtime adapters are capability-gated and shell-free. `BinaryRuntimeAdapter`
exposes a common contract (`RuntimeKind`, status, bounded stdout, timeout, and
non-zero exit handling) for integrations and tests. OMNIFORM does not bundle
these runtimes or model files: ONNX execution requires `onnxruntime_perf_test`
(or `OMNIFORM_ONNXRUNTIME`), GGUF plans require a compatible
`llama-cli`/`llama-server`/`main`, and transcription requires
`whisper-cli`/`whisper`. The adapter tests use a temporary executable only to
verify process boundaries; they are not model-inference tests. Real inference
evidence remains dependent on installing the vendor runtime and a compatible,
user-owned artifact.
