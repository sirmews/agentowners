# Skill delivery check

One question: when `agentowners` routes a skill, does it reach the agent and get used? None of this is needed to build or use the tool.

| File | What it is |
| --- | --- |
| [protocol.md](protocol.md) | What is compared and measured. |
| [delivery.mjs](delivery.mjs) | Runs every case with and without routing and counts routed skills loaded and used. |
| `skills/`, `repo/`, `cases.json` | The test skill catalog, a fixture repository and the changes to run. |
| `Dockerfile`, `pi_smoke.mjs` | The image, and a smoke test that the Pi agent's logs show when a skill was loaded. |

Status is in [plan 0001](../docs/plans/0001-agentowners-local-pilot.md), milestone 3. The offline checks pass, and the real runs are recorded there.
