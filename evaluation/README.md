# Skill delivery check

One question: when `agentowners` routes a skill, does it reach the agent and get used? None of this is needed to build or use the tool.

| File | What it is |
| --- | --- |
| [protocol.md](protocol.md) | What is compared and measured. |
| [delivery.mjs](delivery.mjs) | Runs every case in Pi unrouted, hinted and routed, and counts routed skills loaded and used. |
| [claude_delivery.mjs](claude_delivery.mjs) | Runs every case in Claude Code with and without `agentowners hook claude`. |
| `skills/`, `repo/`, `cases.json` | The default suite: a skill catalog whose descriptions name the paths they cover, a fixture repository and the changes to run. |
| `opaque/` | A second suite whose skill descriptions don't say which files they cover; only the `AGENTOWNERS` files link them. |
| `Dockerfile`, `pi_smoke.mjs` | The image, and a smoke test that the Pi agent's logs show when a skill was loaded. |

Status is in [plan 0001](../docs/plans/0001-agentowners-local-pilot.md), milestones 3 and 7. The offline checks pass, and the real runs are recorded there.
