# OMNIFORM security benchmarks

`security_benchmarks.json` is the stable scenario definition for P08 policy
microbenchmarks. It intentionally has no benchmark-framework dependency: a
future runner may use Criterion, a platform profiler, or a small standalone
binary while retaining the same scenario names and input/failure cases.

Required measurements are operations per second, p50 and p95 latency in
microseconds, allocation count, and policy failures. The harness must exercise
policy validation only; it must not spawn providers, touch user files, or
extract archives.
