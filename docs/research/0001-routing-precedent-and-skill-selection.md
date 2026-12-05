---
type: research
status: current
checked: 2026-12-04
adrs:
  - ../adrs/0001-agentowners-as-a-local-routing-policy.md
  - ../adrs/0003-caller-contract-and-evaluation-scope.md
---

# Research 0001: Routing precedent and skill selection

## Question

ADR 0001 borrows its model from CODEOWNERS, relies on globset for matching, and names automatic skill selection and scoped guidance as the baseline. Do outside sources support those assumptions?

## Findings

| # | Claim checked | Result | What the source says | Source |
| --- | --- | --- | --- | --- |
| R1 | CODEOWNERS fails open and is case sensitive | confirmed | Files without an owner need none, a line with invalid syntax is skipped, and paths are case sensitive. GitHub says to define an owner for the CODEOWNERS file itself to protect it fully. | [GitHub: About code owners][gh-co] |
| R2 | CODEOWNERS patterns differ from this tool's | confirmed | Last matching pattern wins. `*.js` matches at any depth; `/build/logs/` and `apps/` are valid directory patterns. Cursor documents `*.ts` as matching root files only, as this tool does. | [GitHub][gh-co], [Cursor rules][cursor] |
| R3 | Git allows `:` and `\` in filenames | confirmed | Local experiment on macOS, git as installed: a throwaway repository committed `docs/a:b.md` and `back\slash.txt`, and `git ls-files -z` listed both. | local `git` |
| R4 | "Base" has more than one meaning | confirmed | GitHub takes CODEOWNERS from the base branch of the pull request. Its pull request diff is a three-dot comparison against the merge base. The two differ whenever the base branch has moved. | [GitHub][gh-co], [GitHub: comparing branches][gh-diff] |
| R5 | `**` zero-segment behaviour | confirmed | `foo/**` matches `foo/a` and `foo/a/b` "but not `foo`"; `**/foo` matches `foo`; `/**/` matches zero or more directories. | [globset docs][globset] |
| R6 | `?` matches one byte | contradicted by docs, observed in practice | The docs say `?` "matches any single character". With the locked globset 0.4.22, `?.rs` does not match `é.rs`. The README states the observed behaviour and `tests/cli.rs` now pins it. | [globset docs][globset], `tests/cli.rs` |
| R7 | Automatic skill selection is a reliable baseline | contradicted | Vercel reports the skill was never invoked in 56% of eval cases and scored the same as no docs (53%). An explicit instruction raised triggering to 95%+ and the pass rate to 79%, with results swinging on wording. Always-present context scored 100%. Pi's docs say a model "might fail to load a relevant skill". | [Vercel][vercel], [Pi skills docs][pi] |
| R8 | Path-scoped guidance already exists | confirmed | Claude Code path-scoped rules, Cursor `globs`, Copilot path-specific instructions and nested AGENTS.md all attach guidance by path while an agent works on matching files. None was shown to resolve a pull request diff against a pinned policy. | [Claude Code][cc], [Cursor][cursor], [Copilot][copilot], [AGENTS.md][agentsmd] |
| R9 | Override is the only precedent for overlapping rules | mixed | CODEOWNERS uses last match wins and nested AGENTS.md uses nearest wins. Copilot combines path-specific and repository-wide instructions. | [GitHub][gh-co], [Copilot][copilot], [AGENTS.md][agentsmd] |
| R10 | The pinned Pi version exists | confirmed | `npm view @earendil-works/pi-coding-agent version` printed `1.8.0`. The old `@mariozechner` package is deprecated in its favour. | npm |
| R11 | An AGENTOWNERS project already exists | not verified | One web search found none, only adjacent posts on CODEOWNERS for agent-authored changes. | web search |

## Implications

- **Routing is worth checking.** Automatic selection often skips relevant skills (R7). [ADR 0003](../adrs/0003-caller-contract-and-evaluation-scope.md) decision 4 measures whether routed skills reach the agent.
- **Scoped guidance is a real alternative** (R8). What has no existing equivalent is resolving a change's paths against a pinned policy.
- **"Base" needs a definition** (R4). ADR 0003 chooses the base-branch tip.
- **Failing open has precedent** (R1), and a rejected path can appear in an honest change (R3). ADR 0003 turns both into caller duties.
- **Overlapping rules can override or combine** (R2, R9). [ADR 0002](../adrs/0002-per-directory-agentowners-files.md) combines them.
- **The glob subset differs from CODEOWNERS on common patterns** (R2, R5). [ADR 0001](../adrs/0001-agentowners-as-a-local-routing-policy.md) does not promise compatibility.

## Limits

- R7 is one vendor's eval of its own framework, plus one line of Pi documentation.
- The Pi skills page read was the main branch, not version 1.8.0.
- R11 is a single search and does not show absence.
- Whether Copilot code review applies path-specific instructions was not checked.
- R3 was run on macOS only.
- Stale if globset moves past 0.4.22, the pinned Pi version changes, or GitHub changes CODEOWNERS behaviour.

[gh-co]: https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners
[gh-diff]: https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/proposing-changes-to-your-work-with-pull-requests/about-comparing-branches-in-pull-requests
[globset]: https://docs.rs/globset/latest/globset/
[cursor]: https://cursor.com/docs/context/rules
[cc]: https://code.claude.com/docs/en/memory
[copilot]: https://docs.github.com/en/copilot/concepts/prompting/response-customization
[agentsmd]: https://agents.md/
[vercel]: https://vercel.com/blog/agents-md-outperforms-skills-in-our-agent-evals
[pi]: https://github.com/badlogic/pi-mono/blob/main/packages/coding-agent/docs/skills.md
[cargo]: https://doc.rust-lang.org/cargo/reference/publishing.html
