---
type: adr
status: accepted
date: 2026-12-06
---

# ADR 0004: Agent hooks ship in the binary behind an off-by-default `hooks` feature

## Context

The delivery check showed that supplying routed skills before the agent's first turn makes the agent use them: 15 of 15 routed skills used, against 1 to 8 of 15 when the agent was left to find them ([plan 0001](../plans/0001-agentowners-local-pilot.md), milestone 3). For that to happen in everyday use, something has to run `resolve` when an agent is about to edit a file and pass the result to the agent. Agents such as Claude Code and Codex offer a pre-tool hook that can add context before an edit.

[ADR 0001](0001-agentowners-as-a-local-routing-policy.md) keeps the binary small and agent-neutral, with two commands, `validate` and `resolve`. Each agent's hook input, output and config file differ, and they change as the agents change. That knowledge shouldn't burden users who only want `resolve`.

## Decision

We will add agent hook support to the `agentowners` crate behind a Cargo feature named `hooks`, off by default.

- **Default build unchanged.** Without the feature, the binary has exactly the commands ADR 0001 defines, and none of the feature's code or dependencies are compiled.
- **Commands with the feature:**
  - `agentowners hook <agent>` reads that agent's pre-tool hook input on stdin. If the tool is about to edit a file, it resolves that file in-process and writes the agent's "add context" response containing the full `SKILL.md` of each routed skill. Skills are looked up at `.claude/skills/<id>/SKILL.md`, then `.agents/skills/<id>/SKILL.md`.
  - `agentowners init --agent <agent>` adds the hook entry to that agent's project config file, and `--uninstall` removes only that entry.
- **Behaviour,** the same for every agent:
  - Each skill is sent once per session. The skills sent are recorded in a file in the temp directory named after the session ID. With no session ID, or a symlink at that path, skills are re-sent rather than recorded.
  - A routed skill with no `SKILL.md` is named without its text.
  - Unmatched files and files outside the project produce nothing.
  - A failed resolve is reported to the agent as a routing failure, not as "no skills" ([ADR 0003](0003-caller-contract-and-evaluation-scope.md), decision 2).
  - The hook always exits 0 and never blocks an edit.
- **Policy source.** The hook reads the `AGENTOWNERS` files in the working tree, because it gives hints to the person editing. Routing that decides how someone else's change is reviewed still follows ADR 0003 decision 3.
- **Agents.** Claude Code first, then Codex. An agent is supported only after its hook has been checked against the real agent and its pre-tool hook is confirmed to accept added context. Where an agent cannot add context, `init` refuses with that reason rather than installing a hook that does nothing.
- **Reference data.** The capability table and recorded agent inputs in [agenthooks](https://github.com/speakeasy-api/agenthooks) (MIT), pinned to a commit, serve as the reference and as test fixtures. No code is linked from it.

## Alternatives considered

- **A separate Go program on agenthooks, calling `agentowners resolve`.** It gets ten agents' formats for little code, but adds a second toolchain and binary, and inherits a young library whose capability table disagrees with another project's.
- **Linking agenthooks into the binary through cgo or WebAssembly.** Rejected: it brings Go's runtime and toolchain into every build.
- **A full Rust port of agenthooks.** Rejected: maintaining every event and agent is a separate product.
- **A standalone shell script hook only.** It works for Claude Code, but needs `jq`, a second process per edit, and a separate copy for each agent.
- **A separate workspace crate instead of a feature.** It's cleaner, but needs the resolver split into a library first. The feature gives the same isolation for less change.

## Consequences

- ADR 0001 notes that the `hooks` feature adds commands.
- agentowners takes on knowledge of each supported agent's hook format and must follow their changes.
- The earlier shell hook is replaced; its test cases are now tests of `agentowners hook claude`.
- `init` writes to agents' config files, so it must change only its own entry and leave the rest of the file as it was.
- The hook sees only edits made through the agent's edit tools (Claude Code's `Edit` and `Write`, Codex's `apply_patch`). An edit made through a shell command gets no skills.
- Out of scope: other hook events, blocking or approving edits, user-level (global) install, and agents not yet checked.

## Open questions

None.

## Verification

- `cargo build` without the feature has no `hook` or `init` command: checked by a CLI test.
- `cargo test --features hooks` runs each supported agent's recorded inputs through `hook` and checks the output shape, plus the behaviour list above.
- For each supported agent, one edit in a live session shows the routed skill's text in the agent's context before the edit. Claude Code and Codex checked on 2026-12-06.
