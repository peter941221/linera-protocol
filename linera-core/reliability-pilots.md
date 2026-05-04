# Reliability Pilots

This document records the bounded reliability pilots for `linera-6112`.

Both pilots are gated to relevant pull requests and intentionally remain non-blocking in CI while
the reliability surface is still being calibrated.

## Miri on `linera-cache`

These pilots intentionally target a fixed nightly toolchain:

```bash
rustup toolchain install nightly-2025-04-03 --profile minimal --component rust-src --component miri
cargo +nightly-2025-04-03 miri setup
cargo +nightly-2025-04-03 miri test --locked -p linera-cache --features test miri_focused_
```

The focused Miri tests only exercise `ValueCache` invariants that matter for this issue:

- repeated inserts deduplicate to the same `Arc`
- eviction still reuses the held allocation via the weak index
- removing from the bounded cache does not break weak-index lookup while another holder exists

The pilot deliberately does not run the entire `linera-cache` suite under Miri. If future work
expands coverage, add tests incrementally rather than broadening the command line first.

The CI gate for this pilot watches changes to `linera-cache`, the workspace lockfile, the
workspace toolchain pointer, the pinned nightly toolchain file, and the shared workflow/action
definitions that affect the Miri job.

## Loom on `linera-core`

The chain-worker pilot focuses on the dual-channel topology used by
`ServiceRuntimeActor::spawn`: a synchronous runtime-request channel plus a separate
execution-request channel that feeds callbacks into the execution state. The loom model
reuses the same channel-topology builder as the production `chain-worker` seam and swaps in
loom channels only at construction time.

Run the pilot locally with:

```bash
# `linera-core --features test` pulls in `linera-storage-service/test`, so `protoc`
# must be available on PATH or provided via the `PROTOC` environment variable.
PROTOC=/path/to/protoc cargo +stable test --locked -p linera-core --features test loom_service_runtime_
```

Current coverage is intentionally narrow:

- a modeled query sends an execution request before reporting completion

The CI gate for this pilot watches the `chain_worker` seam, the corresponding
`linera-execution` dual-channel query loop, the workspace lockfile, the workspace toolchain
pointer, both stable/nightly toolchain definitions, and the shared workflow/action definitions
that affect the loom job.

## Current Limitations

- The loom tests model the service-runtime channel topology instead of swapping loom channels
  directly into the production `futures::mpsc` / `std::sync::mpsc` pair. That larger generic
  refactor is out of scope for this pilot.
- The Miri pilot is focused on `ValueCache` invariants only. It is not a workspace-wide Miri job
  and should not be treated as one.

## Expansion Path

- If the channel model starts finding real ordering bugs, the next step is to extract a smaller
  production seam around the service-runtime mailbox and move the loom test closer to the concrete
  channel implementation.
- If the focused Miri tests stay stable, additional `linera-cache` invariants can be promoted into
  the same `miri_focused_` bucket before considering broader coverage.
