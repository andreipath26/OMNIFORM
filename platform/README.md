# P04 platform scaffolding

This directory is the platform boundary for Linux, Windows and macOS. It is
dependency-free and deliberately does not implement file processing, CLI
commands, desktop widgets, or CI configuration.

`src/lib.rs` selects one target module with Rust `cfg` attributes. Each target
module returns a capability report. At this stage all target capabilities are
reported as `Fallback`, not `Available`: callers must use the portable command
path or the integration scripts until native OS adapters are implemented.

Compile and run the standalone contract tests from this directory:

```sh
rustc --edition=2021 --test src/lib.rs -o /tmp/omniform-platform-tests
/tmp/omniform-platform-tests
```

Future native implementations must preserve the capability contract and keep
unsupported desktop environments on the documented fallback path.
