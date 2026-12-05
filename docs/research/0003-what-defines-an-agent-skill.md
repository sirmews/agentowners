---
type: research
status: draft
checked: 2026-12-05
adrs:
  - ../adrs/0002-per-directory-agentowners-files.md
---

# Research 0003: What defines an agent skill

## Question

An `AGENTOWNERS` file names skills, but the resolver treats a skill name as an opaque string and never opens a skill file. Two things needed checking:

- Is there a shared definition of what a skill is, and of what a valid skill name looks like, that the resolver's name rule should match?
- How does a caller get from a skill name to the skill's content, so that the evaluation's runner can load routed skills?

## Findings

S1 to S4 were read directly from the specification and the client implementation guide on agentskills.io. S5 rests on secondary sources only.

| # | Claim checked | Result | What the source says | Source |
| --- | --- | --- | --- | --- |
| S1 | There is a published format for skills | Confirmed | The Agent Skills specification: a skill is a directory containing at minimum a file named `SKILL.md`, made of YAML frontmatter followed by Markdown instructions. Optional `scripts/`, `references/` and `assets/` directories. Anthropic developed it and released it as an open standard. | [Specification](https://agentskills.io/specification.md), [repository](https://github.com/agentskills/agentskills) |
| S2 | The spec constrains skill names | Confirmed | `name` is required: 1 to 64 characters, lowercase `a-z`, digits and `-` only, no leading or trailing hyphen, no consecutive hyphens, and it must match the parent directory name. `description` is required: 1 to 1024 characters, saying what the skill does and when to use it. `license`, `compatibility`, `metadata` and `allowed-tools` are optional. | [Specification](https://agentskills.io/specification.md) |
| S3 | The spec says where skills are stored | Contradicted | The spec defines only what goes inside a skill directory. The client guide recommends scanning a project-level and a user-level location, each with a client-specific directory (`.<client>/skills/`) and the cross-client `.agents/skills/` convention. Some clients also scan `.claude/skills/`. When names collide, project-level skills should win over user-level ones. | [Client guide](https://agentskills.io/client-implementation/adding-skills-support.md) |
| S4 | Clients agree on what is not a skill | Confirmed, with lenience | A directory without a file named exactly `SKILL.md` is not a skill, and other files such as `README.md` are ignored. The guide recommends that clients skip a skill with a missing description or unparseable YAML, but only warn and still load one whose name does not match its directory, for compatibility with skills written for other clients. | [Client guide](https://agentskills.io/client-implementation/adding-skills-support.md) |
| S5 | The format is widely adopted | Not verified | Blog posts count 16 to more than 30 tools reading `SKILL.md`, and disagree on which directory each tool scans. No vendor page was read. | [noqta.tn](https://www.noqta.tn/en/news/skill-md-open-standard-30-ai-coding-tools-adoption-2026) |

Agents load skills progressively: at startup, only each skill's name and description (about 100 tokens); the whole `SKILL.md` when the skill is activated (under 5,000 tokens and 500 lines recommended); bundled files only when the instructions call for them. The `skills-ref` library validates frontmatter and naming.

## Implications

- **ADR 0002, skill names.** The resolver's name rule matches S2 exactly, so any name `validate` accepts can be a real skill directory.
- **Name to file.** Because a skill's name must match its directory (S2), a caller can map a routed name to `<skills dir>/<name>/SKILL.md` without a catalogue. Which skills directory to use is the caller's choice (S3); `.agents/skills/` is the cross-client default. The resolver outputs names only.
- **Unknown skills.** S4 gives a clear test for whether a named skill exists: a directory of that name containing a `SKILL.md` with a description. Checking it still needs a list of skill directories, which ADR 0002 leaves as an open question.

## Limits

- The spec and client guide were read on 2026-12-05. The spec is young, and `allowed-tools` is marked experimental. Recheck before relying on the optional fields.
- Which directory each named tool scans was not verified (S5).
- The `skills-ref` validator was not run.
