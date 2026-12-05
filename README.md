# agentowners

Resolve which agent skills apply to changed repository paths, using
`AGENTOWNERS` files kept in the repository's directories
([ADR 0001](docs/adrs/0001-agentowners-as-a-local-routing-policy.md),
[ADR 0002](docs/adrs/0002-per-directory-agentowners-files.md)).

The binary is deliberately small and offline: no Git, GitHub, daemon or model
SDK. The caller checks out the base branch's tree and passes the changed paths
as JSON. The resolver reads only `AGENTOWNERS` files from that tree, and never
checks that changed paths exist. Everything else is the caller's job; see
[Caller contract](#caller-contract).

## Status

This is a pilot. What is shown so far:

- Path routing works and is tested: the same policy tree and paths always
  give the same result.
- Two callers exist: the test script [tests/replay.py](tests/replay.py), and the
  optional [agent hook](#agent-hooks-optional) that gives Claude Code or Codex
  the routed skills before it edits a file.
- Routed skills reach the agent and get used. Over five cases and three
  repeats, an agent left to find skills itself followed 8 of 15 with
  `gpt-6.2-sol` and 2 of 15 with the cheaper `gpt-6-luna`; given the routed
  skills up front, both followed all 15. With `gpt-6-luna`, naming the routed
  skills without their text was also enough: 15 of 15.
- The agent hook helps Claude Code where a skill's description doesn't say
  which files it covers. On such cases Claude Code (Sonnet) followed 7 of 15
  routed skills on its own and 15 of 15 with the hook. Where descriptions name
  the paths, it found all 15 itself and the hook added nothing. Small cases;
  see [evaluation/](evaluation/README.md).

## Install

There are no prebuilt binaries yet. Install from source with a recent Rust
toolchain (tested with 1.93):

```sh
cargo install --locked --git https://github.com/sirmews/agentowners
```

This puts `agentowners` in `~/.cargo/bin`. From a clone, use
`cargo install --locked --path .`, or run `cargo build --release --locked`
and use `target/release/agentowners`.

## Example

A repository with four `AGENTOWNERS` files:

```text
# AGENTOWNERS: skills for every file
code-review
per-file **/Dockerfile container-review

# api/AGENTOWNERS
api-contract breaking-changes

# db/migrations/AGENTOWNERS
per-file *.sql migration-safety

# vendor/AGENTOWNERS: third-party code skips house review
set noparent
per-file **/*.c license-check
```

Check every file in the tree, then route four changed paths:

```sh
agentowners validate --root .
echo '["api/users.rs", "db/migrations/0007_add_index.sql", "vendor/zlib/inflate.c", "vendor/README.md"]' \
  | agentowners resolve --root .
```

`validate` prints `noparent: vendor/AGENTOWNERS`, so an opt-out is never
silent. `resolve` prints one line of JSON, shown here indented and with the
second path's sources left out:

```json
{
  "paths": [
    {"path": "api/users.rs",
     "skills": ["api-contract", "breaking-changes", "code-review"],
     "sources": [
       {"file": "AGENTOWNERS", "line": 2, "skills": ["code-review"]},
       {"file": "api/AGENTOWNERS", "line": 1, "skills": ["api-contract", "breaking-changes"]}
     ]},
    {"path": "db/migrations/0007_add_index.sql",
     "skills": ["code-review", "migration-safety"], "sources": ["..."]},
    {"path": "vendor/zlib/inflate.c",
     "skills": ["license-check"],
     "sources": [{"file": "vendor/AGENTOWNERS", "line": 3, "skills": ["license-check"]}]}
  ],
  "skills": ["api-contract", "breaking-changes", "code-review", "license-check", "migration-safety"],
  "unmatched_paths": ["vendor/README.md"],
  "policy_changes": []
}
```

Each path gets the skills of every `AGENTOWNERS` file from its directory up to
the root. `vendor/` sets `noparent`, so its paths get no `code-review`, and
`vendor/README.md` matches nothing. What a skill name means is up to the
caller: the tool only reports it.

## Commands

```sh
agentowners validate --root path/to/base-tree
agentowners resolve --root path/to/base-tree < changed-paths.json
```

- `validate`: parses every `AGENTOWNERS` file under the root, skipping `.git`.
  Exit 0 if all parse, printing one `noparent: <file>` line per file that sets
  `noparent`; exit 1 with a diagnostic on stderr otherwise. Errors include the
  file path and line.
- `resolve`: reads a JSON array of repository-relative path strings from
  stdin and writes one JSON object plus a newline to stdout. It reads only the
  `AGENTOWNERS` files on each changed path's way up, so a broken file elsewhere
  does not fail it. Invalid inputs, an unparsable policy file on the way up,
  and I/O failures exit 1 before any output is written. Usage errors exit 2
  via clap.

## Agent hooks (optional)

Built with the `hooks` feature, the binary can run as the `PreToolUse` hook
of Claude Code or Codex
([ADR 0004](docs/adrs/0004-agent-hooks-behind-a-cargo-feature.md)). Before the
agent edits a file, the hook resolves that file and gives the agent the full
`SKILL.md` of each routed skill. A default build has neither command.

```sh
cargo install --locked --features hooks --git https://github.com/sirmews/agentowners
agentowners init --agent claude              # adds the hook to .claude/settings.json
agentowners init --agent codex               # adds the hook to .codex/hooks.json
agentowners init --agent claude --uninstall  # removes only that entry
```

Skills are read from `.claude/skills/<id>/SKILL.md`, then
`.agents/skills/<id>/SKILL.md`. The hook:

- sends each routed skill once per session;
- names a routed skill that has no `SKILL.md`, without its text;
- says nothing for unmatched files and files outside the project;
- reports a failed resolve to Claude as a routing failure;
- always exits 0, so it never blocks an edit.

It reads the `AGENTOWNERS` files in the working tree, which suits hints while
you work. `init` keeps the rest of the config file, including key order, but
rewrites its formatting.

Codex differences:

- Codex edits files through `apply_patch`, so the hook routes every file the
  patch adds, updates, deletes or moves. An edit Codex makes with a shell
  command is not seen.
- Codex runs project hooks only in a trusted project, and only after you
  review and trust the hook with `/hooks`.
- Codex shows the model about 2,500 tokens of added context; beyond that it
  saves the full text to a file and shows a preview with the file's path.

## Caller contract

The binary only matches paths against a policy tree. The routing guarantee,
that a change cannot alter its own routing, depends on the caller
doing the following ([ADR 0003](docs/adrs/0003-caller-contract-and-evaluation-scope.md)).
[tests/replay.py](tests/replay.py) is the reference caller.

- **Policy source.** Pass a tree checked out or exported from the current tip
  of the branch the change targets, at the time routing runs. Do not use the
  candidate revision or the merge base: the author controls both. Every
  `AGENTOWNERS` file in that tree applies, and no file from the change does.
- **Changed paths.** Take the difference between the merge base and the
  candidate head. Include both the old and new path of a rename or copy, and
  the paths of deleted files.
- **Record both commits.** Report the policy commit and the candidate commit
  with every result. Routing for an open change can shift when the base
  branch moves.
- **Show unmatched paths.** Report `unmatched_paths` wherever skills are
  reported, and never present a change with unmatched paths as fully routed.
- **Flag policy changes.** Report every path in `policy_changes`: any changed
  path named `AGENTOWNERS`, added, edited or deleted. Each is routed by its
  base-branch copy, like any other file.
- **Treat failure as failure.** A nonzero exit from `resolve` means routing
  failed. Report it with the diagnostic from stderr, and do not continue as
  if no skills applied. One invalid path fails the whole resolve, so a result
  is never partial.

## Policy syntax

- Any directory may contain a file named `AGENTOWNERS`. It governs files in
  that directory and every directory below it.
- UTF-8; a leading byte-order mark is ignored. Blank lines and full-line `#`
  comments (leading spaces permitted) are ignored; newline or CRLF endings
  accepted. An empty file is valid.
- A **directory line** is `<skill> [<skill> ...]`, separated by ASCII
  whitespace. Its skills apply to every file the `AGENTOWNERS` file governs.
- A **per-file line** is `per-file <pattern> <skill> [<skill> ...]`. Its skills
  apply only to governed files whose path, relative to the `AGENTOWNERS`
  file's directory, matches the pattern.
- `set noparent` stops inheritance: files below this directory get nothing
  from `AGENTOWNERS` files further up. A path's skills are the union of
  everything collected from its directory up to the root, or up to the first
  `noparent`. Nothing removes a single inherited skill.
- Skill IDs follow the `name` rule of the
  [Agent Skills specification](https://agentskills.io/specification.md):
  1 to 64 characters of `a-z`, `0-9` and `-`, with no leading, trailing or
  doubled hyphen. `set` and `per-file` cannot start a directory line.
  Duplicate skills are deduplicated. IDs are references only: validation
  does not check that a skill exists. A caller finds skill `<id>` at
  `<skills dir>/<id>/SKILL.md`, in whichever skills directory it uses
  (`.agents/skills/` is the cross-client convention).
- Patterns are slash-delimited, nonempty segments of ASCII alphanumerics plus
  `.`, `_`, `-`, `*`, `?`. No leading `/`, `.` or `..` segments, escapes,
  inline comments, negation, character classes, or brace expansion.
- `*` matches any number of characters (including zero) within one path
  segment, so `*.sql` matches only the directory's own files; `?` matches
  exactly one non-slash byte; `**` is allowed only as an entire segment and
  matches across segments, so `**/*.sql` matches at any depth.
- Matching and directory lookup are case sensitive, as Git paths are, even
  on case-insensitive filesystems.
- A symlinked `AGENTOWNERS` file is an error. A symlinked directory is a leaf,
  as in Git: nothing below it is governed by a file inside it.
- A path that collects no skills is reported in `unmatched_paths`; that is a
  successful result, not an error.

Changed paths must be repository-relative, UTF-8 strings (tabs, spaces, and
newlines are preserved; NUL is rejected). Empty paths, empty segments, `.`
or `..` segments, backslashes, and colons are rejected. Paths are never
canonicalized; dotfiles are permitted.

## Resolve output

```json
{"paths":[{"path":"...","skills":["..."],"sources":[{"file":"...","line":1,"skills":["..."]}]}],"skills":["..."],"unmatched_paths":["..."],"policy_changes":["..."]}
```

- `paths`: each changed path that collected at least one skill, sorted, with
  its skills (sorted, deduplicated) and the lines they came from. `sources`
  are ordered from the root down, then by line (1-indexed; comments and
  blanks count).
- `skills`: the union of skills across the change.
- `unmatched_paths`: changed paths with no skills, sorted.
- `policy_changes`: changed paths named `AGENTOWNERS`, sorted.

Output is deterministic: input order and duplicate paths do not affect it.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --features hooks
cargo clippy --locked --all-targets --features hooks -- -D warnings
cargo build --release --locked
python3 tests/replay.py target/release/agentowners
python3 tests/timing.py target/release/agentowners
```

The same replay fixture runs in Docker with no network:

```sh
docker build -t agentowners-pilot .
docker run --rm --network none agentowners-pilot
```

Design decisions are in [docs/adrs/](docs/adrs/) and the current plan is
[docs/plans/0001](docs/plans/0001-agentowners-local-pilot.md).

## License

Licensed under the [MIT license](LICENSE).
