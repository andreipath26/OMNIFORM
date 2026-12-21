# Workflows, Watches, Schedules, and Plugins

Workflow documents are versioned. The current canonical format is schema version 2 and stores `arguments`, `depends_on`, `condition`, and `max_retries` on every step. `WorkflowDocument::from_json` accepts the original version-1 fixture shape and migrates `inputs[0]` to `arguments.input` and `config` entries to step arguments.

```bash
omniform workflow migrate old-workflow.json workflow-v2.json
omniform workflow workflow-v2.json
```

Every CLI execution is recorded atomically in `workflow-runs.v1.tsv` under `OMNIFORM_WORKFLOW_STATE` (or the platform temporary state directory). Running and completed states make interrupted executions visible instead of silently disappearing.

Schedules and folder watches use atomic stores, reject duplicate IDs and malformed booleans, preserve state across restart, and expose enable/disable operations in the Rust API. The worker daemon uses a bounded loopback protocol, read/write timeouts, rejects newline injection and oversized commands, and writes its discovered endpoint to `worker.address` in the daemon state directory.

Plugins are installed into a staging directory and renamed into place only after the manifest, entrypoint, and approved permissions are written. Reinstalling the same ID replaces the previous version as one lifecycle operation. `plugin run` requires the manifest to declare `execute_processes`, requires a discovered `wasmtime` runtime, clears the child environment, bounds output to 8 MiB, and kills timed-out modules. No WASM runtime is bundled; absence is reported as an explicit capability failure.
