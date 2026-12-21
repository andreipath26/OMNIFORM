# Security fixtures

These fixtures describe the portable path and archive-member cases used by the
QA tests. They are data-only and intentionally do not contain executable
payloads, credentials, or real archive extraction targets.

The test suite creates ZIP and TAR archives in temporary directories, including
traversal members and a symlink member, so the repository remains safe to clone
on every supported platform.
