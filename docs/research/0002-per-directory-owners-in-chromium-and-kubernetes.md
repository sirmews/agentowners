---
type: research
status: draft
checked: 2026-12-05
adrs:
  - ../adrs/0002-per-directory-agentowners-files.md
  - ../adrs/0003-caller-contract-and-evaluation-scope.md
---

# Research 0002: How Chromium and Kubernetes run per-directory OWNERS files

## Question

GitHub reads one CODEOWNERS file per branch, from `.github/`, the root or `docs/`, whichever it finds first ([GitHub][gh]). Chromium and Kubernetes instead put an owners file in any directory, governing that directory. How do their files and tools work, and what carries over to [ADR 0002](../adrs/0002-per-directory-agentowners-files.md) and [ADR 0003](../adrs/0003-caller-contract-and-evaluation-scope.md)?

## Findings

Chromium's file format is defined by Gerrit's code-owners plugin, so Gerrit's pages are cited for syntax. Kubernetes' tooling is Prow.

| # | Claim checked | Result | What the source says | Source |
| --- | --- | --- | --- | --- |
| O1 | An OWNERS file governs its directory and everything below it | confirmed, both | Chromium: owners files are recursive and apply to subdirectories. Kubernetes: a file applies to its directory, sibling files, child directories and the OWNERS file itself. | [Chromium][cr], [Kubernetes][k8s] |
| O2 | Parent owners are replaced by the nearest file | contradicted, both | Inheritance is additive. Chromium's examples list a directory's owners "in addition to" the parent's; Gerrit says a directory inherits its parent's owners. Kubernetes accepts approvers from the leaf, parents and root, and draws reviewers from current and parent directories. Neither page uses the word "union"; this reading comes from their examples. | [Chromium][cr], [Gerrit syntax][bfo], [Prow][prow] |
| O3 | A directory can opt out of inheritance | confirmed, both | Chromium `set noparent`, described as rarely used, with approved uses listed in one central file. Kubernetes `options: no_parent_owners`. | [Chromium][cr], [Kubernetes][k8s] |
| O4 | Rules can target some files within a directory | confirmed, both | Chromium `per-file <globs>=<owners>` adds owners for matching files, only within the directory and below; with `set noparent` it can make them exclusive. Kubernetes `filters` maps Go regexes, relative to the OWNERS file, to owner lists; a file using filters cannot also have top-level entries. | [Gerrit syntax][bfo], [Kubernetes][k8s] |
| O5 | Every touched file must be covered | confirmed, both | Gerrit: a change is submittable only when every touched file has a code-owner approval, and one approval can cover many files. Prow: every modified file must be approved by an approver from its OWNERS chain. | [Gerrit guide][ug], [Prow][prow] |
| O6 | Files with no owner fall back somewhere | confirmed, both | Gerrit: a fallback code owner or an override. Kubernetes: the root OWNERS, and its guide names directories without OWNERS files, so that too much reaches the root, as a bad pattern. | [Gerrit guide][ug], [Kubernetes][k8s] |
| O7 | Tools rank or choose owners rather than taking all | confirmed, both | Gerrit ranks suggestions by a score that includes how far the defining file is from the path. Prow picks a small set of approvers covering all files by approximate set cover, avoiding root owners, and picks two reviewers at random, weighted by lines changed. | [Gerrit guide][ug], [Prow][prow] |
| O8 | Ownership is read from the target branch | mixed | Gerrit implies the destination branch: owned files can change if OWNERS files on the destination branch change after approval. Kubernetes and Prow pages do not say. | [Gerrit guide][ug] |
| O9 | A renamed file needs approval for both paths | confirmed, Gerrit | Gerrit requires approval for the old and the new path. Matches ADR 0001. | [Gerrit guide][ug] |
| O10 | Shared lists are supported | confirmed, both | Chromium includes other owner files with `file:` or `include`; Gerrit does not support groups. Kubernetes has one root `OWNERS_ALIASES` file, used instead of GitHub Teams because team changes are not publicly auditable. | [Gerrit syntax][bfo], [Kubernetes][k8s] |
| O11 | Changes to OWNERS files are validated | confirmed, Gerrit | Gerrit validates modified owner files and rejects only new issues: unparseable files, unresolvable emails, unresolvable imports. It does not detect import cycles or configurations that leave files with no possible owner. | [Gerrit validation][val] |
| O12 | Tools parse OWNERS files themselves | contradicted, Gerrit | Gerrit tells tools not to parse OWNERS files and to ask its REST API, so there is one implementation of the rules. | [Gerrit syntax][bfo] |
| O13 | Who approves a change to an OWNERS file | not verified | Chromium: new owners are added by consensus of existing owners, and such changes cc the other owners. Kubernetes encourages people to add or remove themselves by PR. Neither states an approval rule specific to OWNERS edits. | [Chromium][cr], [Kubernetes][k8s] |
| O14 | Keeping files healthy takes ongoing work | confirmed, both | Chromium prefers many directories with few specific owners, and removes owners inactive for about a quarter. Kubernetes flags files untouched for six months, single-person files and too much reaching the root, and moves inactive approvers to `emeritus_approvers`. | [Chromium][cr], [Kubernetes][k8s] |

## Implications

For [ADR 0002](../adrs/0002-per-directory-agentowners-files.md):

- **One file or many.** Both projects use a file per directory (O1).
- **Precedence.** Neither uses last-match-wins across files. Parent entries add to the child's, with an explicit opt-out (O2, O3). That union fits skills, which add up.
- **Per-file rules.** Both need a way to target file types inside a directory (O4). Without one, `db/migrations/*.sql` cannot be expressed in a per-directory file.
- **One resolver.** Gerrit's rule that tools must not parse the files themselves (O12) is an argument for a single resolver rather than asking each agent to apply the rules.
- **People.** Both files name people. AGENTOWNERS names skills only; whether a file should also name who maintains it is open.

For [ADR 0003](../adrs/0003-caller-contract-and-evaluation-scope.md):

- **Revision.** Reading ownership from the target branch (decision 3) matches Gerrit (O8).
- **Policy edits.** Each file governs itself (O1), so a change to `api/AGENTOWNERS` is routed by the base branch's `api/AGENTOWNERS`. Flagging policy changes covers every AGENTOWNERS file.
- **Unmatched paths.** Both projects fall back to a root or fallback owner (O6); AGENTOWNERS can do the same with a root file. Kubernetes treats heavy reliance on the root as a smell.

Not carried over: approver and reviewer selection (O5, O7). Those ration scarce people; an agent can load every applicable skill. The nearest analogue is context cost, since every inherited skill loads.

## Limits

- Kubernetes' blunderbuss page returned 404; Prow's reviewer algorithm comes from its approvers page. Prow source code was not read.
- Chromium's own presubmit and `git cl owners` tooling were not read; only Gerrit's plugin docs and Chromium's review guide.
- The additive reading of inheritance (O2) comes from examples, not a stated rule.
- Neither project routes agent skills. They govern human approval, where coverage and scarcity matter in ways they may not for agents.
- Stale when either project changes its OWNERS format or tooling.

[gh]: https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners
[cr]: https://chromium.googlesource.com/chromium/src/+/HEAD/docs/code_reviews.md
[bfo]: https://gerrit.googlesource.com/plugins/code-owners/+/HEAD/resources/Documentation/backend-find-owners.md
[ug]: https://gerrit.googlesource.com/plugins/code-owners/+/HEAD/resources/Documentation/user-guide.md
[val]: https://gerrit.googlesource.com/plugins/code-owners/+/HEAD/resources/Documentation/validation.md
[k8s]: https://www.kubernetes.dev/docs/guide/owners/
[prow]: https://docs.prow.k8s.io/docs/components/plugins/approve/approvers/
