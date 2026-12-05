# Skill delivery protocol

**Status: run.** Results are in [plan 0001](../docs/plans/0001-agentowners-local-pilot.md), milestones 3 and 7.

## Question

When `agentowners` routes a skill, does the skill reach the agent and get used, compared with leaving the agent to find it? [ADR 0003](../docs/adrs/0003-caller-contract-and-evaluation-scope.md) decision 4 fixes this as the question. What the skill does is not measured: that depends on the skill, not the routing.

## Conditions

| Condition | What the agent gets |
| --- | --- |
| **Unrouted** | The skill catalog, with the agent's own skill discovery. |
| **Hinted** | The catalog, plus the names of the skills `agentowners resolve` chose, without their text. |
| **Routed** | The skills `agentowners resolve` chose, supplied in full before the first turn. |

The agent, model, prompt, tools and catalog are the same in all three. A skill named `<id>` is at `<catalog>/<id>/SKILL.md` ([Research 0003](../docs/research/0003-what-defines-an-agent-skill.md)).

## Cases

A case is a repository snapshot, its `AGENTOWNERS` files, and a change that touches paths with routed skills. Cases can be written for the purpose; they need no known defect.

The current set is small and written for the purpose:

- [`repo/`](repo/): one fixture repository, with `AGENTOWNERS` files routing `migration-safety`, `api-contract` and `docs-style`.
- [`cases.json`](cases.json): five changes against it. Four touch routed paths, one of them two; one touches no routed path.
- [`skills/`](skills/): the catalog. The three routed skills plus two that no path routes (`release-notes`, `frontend-a11y`), so the unrouted agent has to choose.

In these skills' descriptions, the paths they cover are named ("files under a migrations directory"), so an agent can match them by reading.

[`opaque/`](opaque/) is a second suite with the same layout, for the case `agentowners` is meant for: a skill's description says what it is about but not which files it covers, and only the `AGENTOWNERS` files link the two. It routes `vendored-compat` to `lib/`, `incident-0412` to `jobs/cleanup.py` and `legal-review` to `config/regions.yaml`, with `perf-budget` and `on-call-handoff` as distractors. Pass `--suite opaque` to either runner.

The Pi task is the same in every case: read the changed files and write a short pull request description.

## Measure

For each case and condition:

- **Loaded:** whether each routed skill's full body reached the agent's context, read from the agent's logs. Names, descriptions and partial reads do not count.
- **Used:** whether the agent followed it. Each test skill ends by asking for one line, such as `applied: migration-safety K7Q2`. The token appears only in the skill's body, so its presence in a read shows a full read, and the line in the reply counts as use.

Report the count of routed skills loaded and used per condition and suite. Loads of skills no path routed are listed as `otherLoads`.

## Running

Build from the repository root. The image holds Pi 1.8.0 (`@earendil-works/pi-coding-agent`), the `agentowners` binary, the catalog and the cases.

```sh
docker build -f evaluation/Dockerfile -t agentowners-eval .
```

Two offline checks, with no network or credentials. The first shows Pi's logs reveal when a skill's body was fully read. The second runs [`delivery.mjs`](delivery.mjs) over every case against a scripted model and checks that it counts loads, uses and one deliberate miss correctly. Neither says anything about how a real model behaves.

```sh
docker run --rm --network none --read-only --tmpfs /tmp:rw,nosuid,nodev \
  --cap-drop ALL --security-opt no-new-privileges agentowners-eval
docker run --rm --network none --read-only --tmpfs /tmp:rw,nosuid,nodev \
  --cap-drop ALL --security-opt no-new-privileges agentowners-eval /opt/eval/delivery.mjs --mock
```

The real check needs a model and its key. Keep the key in an untracked `.env` (`OPENAI_API_KEY=...`), pass it at run time, and pick a model from `pi --list-models`:

```sh
docker run --rm --env-file .env -v "$PWD/delivery-out:/out" \
  agentowners-eval /opt/eval/delivery.mjs --model openai/gpt-6-luna --repeats 3 --out /out
```

It prints one line per run and a summary, and writes the agent's raw logs and `results.json` to the output directory. Each case runs once per condition per repeat, so `--repeats 3` makes 45 model sessions.

### Claude Code

[`claude_delivery.mjs`](claude_delivery.mjs) runs on the host with your `claude` login and `agentowners` built with `--features hooks` on `PATH`. Each case gets the fixture with every skill in `.claude/skills`, and a task that edits the changed files so the hook fires. Two conditions: **discovery** (Claude Code's own skill discovery) and **hooked** (`agentowners init --agent claude` installed). It reports, per routed skill, whether the hook sent it, whether Claude loaded it itself (Skill tool or a read of its `SKILL.md`), and whether the reply has its `applied:` line. It loads project settings only, so your own hooks and plugins stay out. `--allowedTools` pre-approves tools but does not stop Claude from running read-only shell commands, so a `SKILL.md` read through `cat` also counts as a load.

```sh
cargo build --release --features hooks
PATH="$PWD/target/release:$PATH" node evaluation/claude_delivery.mjs --model sonnet --repeats 3 --out claude-out
```
