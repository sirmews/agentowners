---
type: plan
status: in_progress
date: 2026-12-05
adrs:
  - ../adrs/0001-agentowners-as-a-local-routing-policy.md
  - ../adrs/0002-per-directory-agentowners-files.md
  - ../adrs/0003-caller-contract-and-evaluation-scope.md
---

# Plan 0001: AGENTOWNERS routing proven locally and skill delivery checked

## Scope

**In:** the offline Rust resolver ([ADR 0001](../adrs/0001-agentowners-as-a-local-routing-policy.md)); a local fixture showing a caller follows the caller contract ([ADR 0003](../adrs/0003-caller-contract-and-evaluation-scope.md)); a check that routed skills reach the agent and get used (ADR 0003 decision 4).

**Out:** a model runtime in the binary, a public Action, a hosted integration, automatic code changes, a required merge check, an authoring-time cohort, and shipping an adapter.

## Status

As of 2026-12-05, on macOS arm64 with rustc 1.93.0 and Docker 29.8.2:

| Milestone | State | Note |
| --- | --- | --- |
| 1. Contract | verified | 19 CLI tests pass, covering each item in ADR 0002's Verification section. |
| 2. Resolver and caller contract | verified | Every command below passed on the host and in Docker. Startup median 3.3 ms; routing 10,000 paths against 20 `AGENTOWNERS` files median 38.2 ms, on an Apple M4 Pro. |
| 3. Skill delivery | verified | Both offline checks pass in Docker. Real run on 2026-12-05, Pi 1.8.0, `openai/gpt-6.2-sol`, 3 repeats, 0 errors: unrouted loaded 15 of 15 routed skills and used 8; routed loaded 15 and used 15. Unrouted, the agent read each skill from the catalog but often did not follow it; the gap is in use, not discovery. Same run with `openai/gpt-6-luna`: unrouted loaded 2 of 15 and used 2; routed loaded and used 15 of 15; the gap is in discovery. |
| 4. Version control | verified | Repository on `main`, pushed to `github.com/sirmews/agentowners`. |
| 5. Release metadata | verified | Licence (`MIT`), description and `repository` present; the dry run exits 0 with no metadata warning. Nothing has been published to crates.io. |
| 6. Pinned image digests | verified | All three `FROM` lines pinned; both images rebuilt and run. |

Not shown by these checks: delivery was run on two models and five small cases; only one caller, `tests/replay.py`, is proven; Docker was run on linux/arm64 only; no binary has been built for distribution.

## Milestones and verification

### 1. Specify the v1 contract

**Deliverable:** [README.md](../../README.md) states the per-directory policy syntax, the two commands, the input, the exit codes, the JSON result and the caller contract, as ADR 0002 defines them, and every statement has a test.

**Verification:** `cargo test --locked`

**Expected result:** Exit 0, and each behaviour the README states is asserted in `tests/cli.rs`, including each item in ADR 0002's Verification section.

**Depends on:** ADR 0001, ADR 0002, ADR 0003.

### 2. Prove the resolver and the caller contract

**Deliverable:** One Rust binary tested through its CLI, a replay fixture in which a reference caller follows the caller contract, and a recorded startup and batch routing time.

**Verification:**

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
python3 tests/replay.py target/release/agentowners
python3 tests/timing.py target/release/agentowners
docker build -t agentowners-pilot .
docker run --rm --network none agentowners-pilot
docker run --rm --entrypoint sh agentowners-pilot -c 'command -v cargo rustc || echo no-rust-in-image'
```

**Expected result:** Every command exits 0. Both replay runs print `replay fixture passed`. The last command prints `no-rust-in-image`. The fixture run needs no network, token or reviewer. The timing script prints two medians, which are recorded in Status; there is no pass mark.

**Depends on:** Milestone 1.

### 3. Check that routed skills reach the agent

**Deliverable:** For a few cases, the saved agent logs and a count of routed skills loaded and used, with and without routing, as the [protocol](../../evaluation/protocol.md) describes.

**Verification:** The two offline checks, then the real run, all as given in the [protocol](../../evaluation/protocol.md#running).

**Expected result:** Both offline checks exit 0 and print `"status":"passed"`. The real run prints a summary of routed skills loaded and used in each condition and saves its logs. Any result completes the milestone.

**Depends on:** Milestone 2, and a model provider key for the real run.

### 4. Put the repository under version control

**Deliverable:** A Git repository containing the current tree.

**Verification:** `git log --oneline | head -1`

**Expected result:** Exit 0 and one commit line.

**Depends on:** Nothing.

### 5. Add release metadata

**Deliverable:** `license`, `description` and `repository` in `Cargo.toml`, and the licence files.

**Verification:** `cargo publish --dry-run`

**Expected result:** Exit 0 with no warning about missing metadata.

**Depends on:** Milestone 4 and a GitHub repository, for the `repository` URL. Needed before a release.

### 6. Pin base images by digest

**Deliverable:** Every `FROM` line in `Dockerfile` and `evaluation/Dockerfile` carries a digest.

**Verification:** `grep -h '^FROM' Dockerfile evaluation/Dockerfile | grep -vc '@sha256:'`

**Expected result:** Prints `0`.

**Depends on:** Nothing.
