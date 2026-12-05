---
type: adr
status: accepted
---

# ADR 0001: AGENTOWNERS as a local routing policy

## Context

[CODEOWNERS][codeowners] gives GitHub a path-based answer to who should review a change. An agent working on a change needs a different path-based answer: which skills apply to these files? Agents left to find skills themselves often skip relevant ones ([Research 0001](../research/0001-routing-precedent-and-skill-selection.md), R7). Path-scoped guidance exists in several agents (R8), but none resolves a change's paths against a pinned policy.

## Decision

Use repository-owned `AGENTOWNERS` files and a standalone Rust CLI. The caller supplies the policy tree and repository-relative changed paths; the resolver runs offline without Git, GitHub, a daemon, or a model SDK. The interface exposes policy diagnostics and a deterministic JSON routing result with skill IDs per path, the file and line each came from, and unmatched paths. Release a single installable binary; target prebuilt macOS and Linux binaries and a `cargo install` fallback. The off-by-default `hooks` feature adds agent hook commands ([ADR 0004](0004-agent-hooks-behind-a-cargo-feature.md)); without it the binary has only `validate` and `resolve`.

Any directory may hold an `AGENTOWNERS` file, and a path gets the skills of every file from its directory up to the root. [ADR 0002](0002-per-directory-agentowners-files.md) defines the format and resolution. Evaluate both paths of a rename. Specify a v1 glob subset rather than promising full CODEOWNERS compatibility.

Skills are references, not accounts, executable instructions for the CLI, or permission grants. What a skill does is up to its author. A caller chooses the runtime and supplies trusted skill content.

## Alternatives considered

- **Scoped repo guidance and automatic skill selection.** The baseline: both can be enough without a policy file, and the evaluation compares against automatic selection.
- **Native CODEOWNERS.** Useful for requesting reviews from users and teams, but it does not route skills to an agent.
- **A hosted service or GitHub App first.** Rejected: it couples routing to provider and GitHub integration costs.

## Consequences

Exercise the resolver locally in Docker first. Load the policy from the tip of the base branch, not the candidate revision ([ADR 0003](0003-caller-contract-and-evaluation-scope.md), decision 3), so a change cannot alter its own routing. Keep GitHub optional and advisory. The resolver grants no merge authority, approves nothing and edits no code. A hosted integration or required check needs a separate decision.

## Open questions

None.

## Verification

The [local pilot plan](../plans/0001-agentowners-local-pilot.md) owns the fixtures and checks: milestones 1 and 2 for routing and the trust boundary, milestone 3 for whether routed skills reach the agent.

[codeowners]: https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-code-owners
