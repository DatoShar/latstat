# Latstat

A dependency-free Rust CLI for inspecting request latency samples and checking a p95 latency budget. Useful after a benchmark or when comparing latency measurements across versions of a service.

## Quick start

Requires Rust 1.73 or later and Cargo.

```sh
cargo run --locked -- examples/latency.txt
cargo run --locked -- --json examples/latency.txt
printf '10\n20\n50\n' | cargo run --locked -- --p95-max 40
```

The example is synthetic, not a measurement of a real service. Its 20 samples include a few slow requests, making the distinction between typical and tail latency visible.

```text
Samples: 20
Min:     17 ms
Mean:    40.500 ms
Max:     240 ms
p50:     24 ms
p90:     43 ms
p95:     120 ms
p99:     240 ms
```

## Input and output

- One unsigned decimal integer in milliseconds per line. Zero is valid. Blank lines and lines starting with # are skipped.
- Read a file, or omit the file (or pass `-`) to read standard input.
- Use `--json` for machine-readable numeric statistics.
- `--p95-max MS` checks a latency budget. Exit 0 means success, 1 means the calculated p95 exceeds the limit, and 2 means malformed input, bad arguments or an I/O error.

## How it works

The library validates the input, sorts samples, and calculates exact nearest-rank percentiles. For percentile p among N sorted samples the rank is ceil(p × N / 100), counted from 1. An unsigned 128-bit accumulator prevents integer overflow when calculating the mean; the final reported mean is floating-point.

A sample count cap of one million prevents unbounded growth of the sample vector. Sorting takes O(N log N) time and storage is O(N). Very large files, arbitrary huge individual lines, fractional milliseconds, streaming approximation and HTTP probing are intentionally out of scope. Percentiles calculated on a very small sample set are descriptive, not a guarantee about future traffic.

## Tests

```sh
cargo test --locked
cargo build --release --locked
```

Unit tests cover input validation, limits and exact percentiles; integration tests exercise stdin, a fixture, JSON output, and command exit codes. Rust tests and the release build run in GitHub Actions.

Initial implementation and tests were prepared with AI assistance.
