---
type: plan
status: in_progress
date: 2026-12-05
adrs:
  - ../adrs/0001-agentowners-as-a-local-routing-policy.md
  - ../adrs/0002-per-directory-agentowners-files.md
  - ../adrs/0003-caller-contract-and-evaluation-scope.md
  - ../adrs/0004-agent-hooks-behind-a-cargo-feature.md
---

# Plan 0001: AGENTOWNERS routing proven locally and skill delivery checked

## Scope

**In:** the offline Rust resolver ([ADR 0001](../adrs/0001-agentowners-as-a-local-routing-policy.md)); a local fixture showing a caller follows the caller contract ([ADR 0003](../adrs/0003-caller-contract-and-evaluation-scope.md)); a check that routed skills reach the agent and get used (ADR 0003 decision 4).

**Out:** a model runtime in the binary, a public Action, a hosted integration, automatic code changes, a required merge check, and an authoring-time cohort. Agent hooks behind the off-by-default `hooks` feature (milestone 7, [ADR 0004](../adrs/0004-agent-hooks-behind-a-cargo-feature.md)) are in; the default build is unchanged.

## Status

As of 2026-12-05, on macOS arm64 with rustc 1.93.0 and Docker 29.8.2:

| Milestone | State | Note |
| --- | --- | --- |
| 1. Contract | verified | 19 CLI tests pass, covering each item in ADR 0002's Verification section. |
| 2. Resolver and caller contract | verified | Every command below passed on the host and in Docker. Startup median 3.3 ms; routing 10,000 paths against 20 `AGENTOWNERS` files median 38.2 ms, on an Apple M4 Pro. |
| 3. Skill delivery | verified | Both offline checks pass in Docker. Real run on 2026-12-05, Pi 1.8.0, `openai/gpt-6.2-sol`, 3 repeats, 0 errors: unrouted loaded 15 of 15 routed skills and used 8; routed loaded 15 and used 15. Unrouted, the agent read each skill from the catalog but often did not follow it; the gap is in use, not discovery. Same run with `openai/gpt-6-luna`: unrouted loaded 2 of 15 and used 2; routed loaded and used 15 of 15; the gap is in discovery. Rerun on 2026-12-06 with the routed preload saying only "These skills apply to the files in this change." and no instruction to follow them: unrouted used 1 of 15, routed 15 of 15. Added a hinted condition on 2026-12-06 (the routed skills' names, no text), `gpt-6-luna`, 3 repeats, 0 errors: unrouted used 3 of 15, hinted 15 of 15, routed 15 of 15. Same run on the `opaque` suite, where skill descriptions don't name the files they cover: unrouted 8 of 15, hinted 15 of 15, routed 15 of 15. |
| 4. Version control | verified | Repository on `main`, pushed to `github.com/sirmews/agentowners`. |
| 5. Release metadata | verified | Licence (`MIT`), description and `repository` present; the dry run exits 0 with no metadata warning. Nothing has been published to crates.io. |
| 6. Pinned image digests | verified | All three `FROM` lines pinned; both images rebuilt and run. |
| 7. Agent hooks | in progress | Claude Code verified on 2026-12-06: both test runs pass (20 tests default, 7 with `hooks`), and one live `claude -p` edit, Claude Code 2.1.332, with the hook installed by `init` received the routed skill and ended with its marker line. Discovery against hook on 2026-12-06 ([`claude_delivery.mjs`](../../evaluation/claude_delivery.mjs), Sonnet, an editing task, 5 cases, 3 repeats, 0 errors, $1.68): without the hook Claude Code loaded and used 15 of 15 routed skills through its own Skill tool; with it, the hook sent all 15 and Claude still loaded them itself first, so the hook changed nothing here. Both conditions also loaded `docs-style` for `README.md`, which no path routes it to. Same run on the `opaque` suite ($1.72): without the hook Claude Code loaded and used 7 of 15 routed skills, never `legal-review` for `config/regions.yaml`; with it the hook sent 15, Claude loaded 9 itself, and it used all 15. Codex verified on 2026-12-06: both test runs pass (20 tests default, 13 with `hooks`), and one live `codex exec` edit, Codex 0.174.0 with `gpt-6-luna`, with the hook installed by `init` received the routed skill through `apply_patch` and ended with its marker line without reading the skill itself. In an earlier probe Codex edited through a shell `python3` script instead, which no edit hook sees. |

Not shown by these checks: delivery was run on three models and two suites of five small cases written for the purpose; only one caller, `tests/replay.py`, is proven; Docker was run on linux/arm64 only; no binary has been built for distribution.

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

### 7. Agent hooks behind the `hooks` feature

**Deliverable:** `agentowners hook <agent>` and `agentowners init --agent <agent>` behind the `hooks` feature, as ADR 0004 defines, for Claude Code and then Codex.

**Verification:** `cargo test --locked` (no `hook` command without the feature), `cargo test --locked --features hooks`, then one edit in a live session per supported agent.

**Expected result:** Both test runs exit 0. In each live session, the agent's context shows the routed skill's text before the edit.

**Depends on:** Milestone 2, and ADR 0004 being accepted.
