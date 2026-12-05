---
type: adr
status: accepted
---

# ADR 0003: Caller contract and evaluation scope for the pilot

## Context

[ADR 0001](0001-agentowners-as-a-local-routing-policy.md) leaves everything except matching to the caller: the caller pins the policy, extracts the changed paths and acts on the result. Unless that contract is written down, "a change cannot alter its own routing" depends on choices no record makes.

[Research 0001](../research/0001-routing-precedent-and-skill-selection.md) checked the outside assumptions; R numbers below refer to its rows.

## Decision

### 1. Unmatched paths are a successful result, and the caller must show them

The resolver exits 0 and lists `unmatched_paths`. A caller must report them wherever it reports skills, and must not present such a change as fully routed. A caller must also flag any change that touches an `AGENTOWNERS` file.

Why: CODEOWNERS treats unowned files the same way (R1), and failing would force every repository to write a catch-all rule first. An implicit fallback rule was rejected because a hidden default makes the policy harder to inspect.

### 2. A failed resolve means routing failed, not that nothing was routed

On a nonzero exit, a caller must report the failure and the diagnostic, and must not continue as if no skills applied. The resolver rejects the whole input when any path is invalid, so a result is never silently partial.

Returning rejected paths in a separate field and routing the rest was rejected for now: it changes the stable JSON result, and a partial result is easier to misread than an error. Revisit if real repositories hit the rejection; git allows `:` and `\` in filenames (R3).

### 3. The policy comes from the base-branch tip; changed paths come from the merge base

The policy is read from the current tip of the branch the change targets. Changed paths are the difference between the merge base and the candidate head. The caller records both commits with every result.

Why: this is how GitHub handles CODEOWNERS and pull request diffs (R4). Reading the policy from the merge base was rejected because the author chooses the fork point, so a change branched before a policy tightening would be routed under the old policy. The cost is that routing for an open change can shift when the base branch moves.

### 4. The evaluation measures delivery, not outcome

The pilot checks one thing: when `agentowners` routes a skill, does the skill's content reach the agent and get used, compared with leaving the agent to find the skill itself?

- **Conditions.** Without routing, the agent has the skill catalog and its own discovery. With routing, the agent is given the skills `agentowners resolve` chose.
- **Measure.** Whether each routed skill's body reached the agent's context, read from the agent's logs, and whether the agent followed it.

Why: `agentowners` decides which skill applies; what the skill does is up to its author. An outcome such as defects caught depends on the skill's content, so it would measure the skill, not the routing. Agents left to choose often skip relevant skills (R7), which is what routing is meant to fix.

## Consequences

- The caller contract is in the [README](../../README.md#caller-contract), and `tests/replay.py` follows it. It is the only caller that exists.
- Every other caller must implement the contract itself. Whether to ship an adapter is open until there is a second caller.
- Routing for an open change can shift when the base branch moves.

## Verification

- A change cannot alter its own routing by editing the policy or by choosing an older fork point: checked by `tests/replay.py`.
- A result with unmatched paths or a failed resolve is never reported as fully routed: checked by `tests/replay.py`.
- Milestone 3 reports, for each routed skill, whether its body reached the agent and was used, with and without routing: checked by reading its saved logs. Checked on 2026-12-05 with `gpt-6.2-sol` and `gpt-6-luna`; plan 0001 records the counts.
