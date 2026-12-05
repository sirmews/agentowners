---
type: adr
status: accepted
date: 2026-12-05
---

# ADR 0002: Put an AGENTOWNERS file in any directory and combine skills up the tree

## Context

[ADR 0001](0001-agentowners-as-a-local-routing-policy.md) decides that repository-owned `AGENTOWNERS` files route skills. This decides where those files live and how they combine.

Chromium and Kubernetes run per-directory owners files at scale ([Research 0002](../research/0002-per-directory-owners-in-chromium-and-kubernetes.md); O numbers below refer to its rows). Each directory may have an owners file. It governs its directory and everything below. Parent entries add to the child's, with an opt-out. Per-file rules target file types within a directory.

## Decision

### 1. Files

Any directory, including the repository root, may contain a file named `AGENTOWNERS`. It governs files in that directory and all directories below it.

A line is one of:

- **A directory line:** `<skill> [<skill> ...]`. The skills apply to every file the `AGENTOWNERS` file governs.
- **A per-file line:** `per-file <pattern> <skill> [<skill> ...]`. The skills apply only to governed files whose path, relative to this file's directory, matches the pattern. Patterns use the glob subset already in the README: `*.sql` matches direct children only, and `**/*.sql` matches at any depth.
- **`set noparent`:** stops inheritance; see decision 2.
- **A blank line or a full-line `#` comment.**

A file may mix any of these. The encoding rules are unchanged from the README. There are no roles; see decision 4.

A skill ID follows the `name` rule of the Agent Skills specification: 1 to 64 characters of `a-z`, `0-9` and `-`, with no leading, trailing or doubled hyphen ([Research 0003](../research/0003-what-defines-an-agent-skill.md), S2). Any ID that validates can then be a real skill directory, and a caller finds the skill at `<skills dir>/<id>/SKILL.md`. Which skills directory to use is the caller's choice.

### 2. Resolution

For a changed path, the resolver visits its directory and then each ancestor up to the root. In each directory that has an `AGENTOWNERS` file, it adds the skills from the file's directory lines and from every per-file line that matches the path. If the file contains `set noparent`, the resolver stops after that directory.

The path's skills are the union of everything added, deduplicated and sorted. Nothing removes a skill except `noparent`, which removes everything inherited from above.

A path with no skills is unmatched.

Why union: both Chromium and Kubernetes combine inherited owners rather than replacing them (O2), and skills add up in a way reviewers do not ([Research 0001](../research/0001-routing-precedent-and-skill-selection.md), R9). Why `noparent` is the only way to remove skills: every skill for a path is then explained by the files on the way up, which keeps routing auditable.

### 3. Input, output and the caller contract

- **Policy source.** `resolve --root DIR` and `validate --root DIR`, where `DIR` holds the tree of the base-branch tip. [ADR 0003](0003-caller-contract-and-evaluation-scope.md) decision 3 applies to every `AGENTOWNERS` file. The resolver reads only the `AGENTOWNERS` files on each changed path's way up. It never reads files from the candidate revision.
- **Policy changes.** A changed path whose last segment is `AGENTOWNERS` is a policy change. The resolver lists these as `policy_changes` in its output, and the caller must report them, as ADR 0003 decision 1 requires. A policy file edited in a change is routed by its base-branch copy, like any other file (O1).
- **Output.** For each path: its skills, and the source of each skill (`AGENTOWNERS` file and line). Also the union of skills across the change, `unmatched_paths` and `policy_changes`. The output is deterministic.
- **Validation.** `validate` parses every `AGENTOWNERS` file under `DIR` and reports errors with the file path and line. On success it lists the files that contain `set noparent`, so that an opt-out is never silent. It does not check skill IDs against a catalogue, because the resolver has none.
- **Failure.** Any `AGENTOWNERS` file the resolver must read fails to parse: the whole resolve fails. A symlinked `AGENTOWNERS` file is an error. ADR 0003 decision 2 applies.

### 4. No roles

Lines carry skills only, and the output gives skills per path, not roles.

Why: a role is a label. It would matter only to a caller that runs a separate reviewer per role, and no caller does: `tests/replay.py` ignores roles, and the evaluation uses one agent. The pilot gives roles no prompt, model or tools, so it cannot show they help. Adding them would cost syntax and an output field that nothing reads.

Inheritance does not rule roles out. A role could label each line's group of skills, and a path would then belong to several roles. They are left out because nothing would use them, not because they cannot work.

If a caller that runs one reviewer per area appears, roles could be added as an optional prefix on a line. That would be a format change and needs its own decision.

### 5. Root file guidance

This is guidance, not enforced. The root file should hold only skills that apply to every file, plus per-file rules for file types that occur anywhere, such as `per-file **/Dockerfile container-review`. Every root skill loads on every change, and added context has a cost. Use `noparent` where the parent's skills would be wrong, as for vendored or generated code, and not to save context.

## Alternatives considered

- **One root file,** as GitHub reads one CODEOWNERS file. Rejected: it puts every team's routing in one file that every team must edit.
- **Nearest file wins,** as with `AGENTS.md`. Rejected: a general skill would have to be repeated in every file. It also matches neither precedent (O2).
- **Last match wins across files.** Rejected: there is no natural order across files.
- **A way to remove one inherited skill.** Rejected: a path's skills could then not be read straight off the files on its way up. `noparent` covers the cases seen in Research 0002.
- **Kubernetes-style YAML with regex filters.** Rejected: it adds a format and a regex dialect for no case that globs cannot express. Kubernetes also forbids mixing filters with plain entries, which `db/migrations`-style directories would need.
- **Let the agent read the files itself.** Rejected: nesting, `noparent` and per-file rules are where separate implementations drift. Gerrit tells tools to use one implementation rather than parse owners files themselves (O12).
- **Includes and shared lists,** like Chromium `file:` or Kubernetes `OWNERS_ALIASES`. Deferred until a repository needs them (O10).
- **Roles, one per path.** Rejected: under inheritance a path draws skills from several files, so a single role per path is not defined.
- **Roles, one per line.** Workable, since a path can belong to several roles, but rejected under decision 4 because no caller uses them.

## Consequences

- **More files to keep current.** Kubernetes and Chromium both spend ongoing effort on stale owners files (O14).
- **Routing for a change is no longer visible in one file.** The resolver's per-skill sources are the way to see it.
- **Context cost.** Union means inherited skills always load. A large root file costs every change.
- **Out of scope:** includes, aliases, a skill catalogue, and naming people in `AGENTOWNERS` files.

## Open questions

- **Who maintains an `AGENTOWNERS` file.** Both precedents name people in their files; these files do not. One option is to let CODEOWNERS govern `AGENTOWNERS` files. Not decided here.
- **Validating skill IDs against a catalogue.** Gerrit rejects owner files that name unknown accounts (O11). The equivalent here needs a catalogue the resolver does not have.

## Verification

- **CLI tests:** union up the tree, `noparent`, per-file lines at one depth and at any depth, `policy_changes`, an unmatched path, and a parse failure in an ancestor file.
- **Replay fixture:** a change that edits a nested `AGENTOWNERS` file, or adds a new one, is routed by the base branch's files.
- **Output:** every skill in a result names its source file and line.

Checked on 2026-12-05: all three pass. `tests/cli.rs` covers the CLI items, `tests/replay.py` the fixture, and the output check is asserted in `skills_combine_up_the_tree_with_sources`.
