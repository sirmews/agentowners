# Agent instructions

- To write an ADR, start from [the ADR template](docs/ADR.template.md) and put the record in `docs/adrs/`.
- To write a plan, start from [the plan template](docs/PLAN.template.md) and put the plan in `docs/plans/`.
- To write a retro, start from [the retro template](docs/RETRO.template.md) and put the record in `docs/retros/`.
- To record research, start from [the research template](docs/RESEARCH.template.md) and put the record in `docs/research/`.
- Write an ADR only for a decision that is expensive to reverse or that other work depends on. Smaller choices go in the plan as a sentence with the reason.
- An ADR describes the current decision. When a decision changes, edit its ADR; when it no longer applies, delete it. Do either to an accepted ADR only when a person tells you to.
- Write new ADRs as `proposed` and new plans as `draft`. Only a person accepts an ADR or starts a plan; change the status only when they tell you to.
- If a template is missing, report it rather than copying an existing document.
- When reviewing a plan, open each ADR in its `adrs` field, check its status, and flag conflicts. A plan cannot override an accepted ADR, and a proposed ADR is not approval to implement.
