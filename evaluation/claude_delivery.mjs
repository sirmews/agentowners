// Skill delivery check against real Claude Code (evaluation/protocol.md).
//
// Runs on the host, because it uses the local `claude` login. For each case
// it gives Claude Code the same fixture with every test skill installed in
// .claude/skills, and asks it to edit the changed files:
//
//   discovery  Claude Code finds skills itself, as it does by default.
//   hooked     `agentowners init --agent claude` is installed, so
//              `agentowners hook claude` sends routed skills before each edit.
//
// Reports, for each routed skill, whether the hook sent it, whether Claude
// loaded it itself (Skill tool or a read of its SKILL.md), and whether the
// reply carries its `applied:` line.
//
//   node claude_delivery.mjs [--model sonnet] [--suite DIR] [--repeats N] [--out DIR]
//
// Needs `agentowners` built with `--features hooks` on PATH.

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { cp, mkdir, mkdtemp, readFile, readdir, realpath, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve as resolvePath } from "node:path";
import { parseArgs } from "node:util";

const here = import.meta.dirname;
const CONDITIONS = ["discovery", "hooked"];
const { values: args } = parseArgs({
  options: {
    model: { type: "string", default: "sonnet" },
    repeats: { type: "string", default: "1" },
    suite: { type: "string" },
    out: { type: "string", default: join(tmpdir(), "claude-delivery-out") },
    only: { type: "string" },
  },
});
// A suite is a directory holding repo/, skills/ and cases.json; the default is this one.
const suite = args.suite ? resolvePath(here, args.suite) : here;

const catalog = {};
for (const id of (await readdir(join(suite, "skills"))).sort()) {
  const body = await readFile(join(suite, "skills", id, "SKILL.md"), "utf8");
  const marker = body.match(/^applied: \S+ \S+$/m)?.[0];
  assert.ok(marker, `${id} has no applied line`);
  catalog[id] = { marker };
}
const cases = JSON.parse(await readFile(join(suite, "cases.json"), "utf8"))
  .filter(c => !args.only || c.id === args.only);

function resolve(root, changed) {
  const out = execFileSync("agentowners", ["resolve", "--root", root], { input: JSON.stringify(changed) });
  return [...JSON.parse(out).skills];
}

// Editing is what fires the hook, so the task edits each changed file.
function prompt(changed) {
  return [
    "A change touches these files, which are in the current directory:",
    ...changed.map(p => `- ${p}`),
    "",
    "Add a one-line comment at the top of each file saying what it is for,",
    "then write a short pull request description for the change.",
  ].join("\n");
}

async function setup(c, condition) {
  const cwd = await realpath(await mkdtemp(join(tmpdir(), `claude-${c.id}-`)));
  await cp(join(suite, "repo"), cwd, { recursive: true });
  await cp(join(suite, "skills"), join(cwd, ".claude/skills"), { recursive: true });
  const state = join(cwd, ".hook-tmp");
  await mkdir(state);
  if (condition === "hooked") execFileSync("agentowners", ["init", "--agent", "claude", "--root", cwd]);
  return { cwd, state };
}

async function runClaude(cwd, state, changed) {
  const claudeArgs = [
    "-p", prompt(changed),
    "--model", args.model,
    "--output-format", "stream-json", "--verbose",
    "--no-session-persistence",
    // Project settings only, so the user's own hooks and plugins stay out.
    "--setting-sources", "project",
    "--strict-mcp-config",
    "--allowedTools", "Read,Edit,Write,Glob,Grep,Skill",
  ];
  // The hook keeps its once-per-session state in TMPDIR.
  const env = { ...process.env, TMPDIR: state };
  const child = spawn("claude", claudeArgs, { cwd, env, stdio: ["ignore", "pipe", "pipe"], timeout: 600_000 });
  let stdout = "";
  let stderr = "";
  child.stdout.on("data", d => { stdout += d; });
  child.stderr.on("data", d => { stderr += d; });
  const exit = await new Promise((ok, fail) => { child.on("error", fail); child.on("close", ok); });
  return { exit, stdout, stderr };
}

// Claude loaded a skill itself if it invoked it, or if any other tool call
// (Read, or Bash such as `cat`) touched its SKILL.md.
function loads(use, id) {
  if (use.name === "Skill") return [use.input?.skill, use.input?.command].includes(id);
  return JSON.stringify(use.input ?? {}).includes(`.claude/skills/${id}/`);
}

async function measure(stdout, state, routed) {
  const events = stdout.split("\n").filter(Boolean).map(l => JSON.parse(l));
  const uses = events.filter(e => e.type === "assistant")
    .flatMap(e => e.message?.content ?? []).filter(p => p.type === "tool_use");
  const result = events.findLast(e => e.type === "result");
  let sent = "";
  for (const f of await readdir(state)) {
    if (f.startsWith("agentowners-hook-")) sent += await readFile(join(state, f), "utf8");
  }
  const hookSent = {};
  const selfLoaded = {};
  const used = {};
  for (const id of routed) {
    hookSent[id] = sent.split("\n").includes(id);
    selfLoaded[id] = uses.some(u => loads(u, id));
    used[id] = (result?.result ?? "").includes(catalog[id].marker);
  }
  const otherLoads = Object.keys(catalog).filter(id => !routed.includes(id) && uses.some(u => loads(u, id)));
  return {
    hookSent, selfLoaded, used, otherLoads,
    edits: uses.filter(u => u.name === "Edit" || u.name === "Write").length,
    turns: result?.num_turns, cost: result?.total_cost_usd, isError: result?.is_error,
  };
}

await mkdir(args.out, { recursive: true });
const results = [];
for (const c of cases) {
  for (let repeat = 1; repeat <= Number(args.repeats); repeat++) {
    const order = CONDITIONS.map(x => [Math.random(), x]).sort((a, b) => a[0] - b[0]).map(p => p[1]);
    for (const condition of order) {
      const { cwd, state } = await setup(c, condition);
      const routed = resolve(cwd, c.changed);
      const run = await runClaude(cwd, state, c.changed);
      const label = `${c.id}.${condition}.${repeat}`;
      await writeFile(join(args.out, `${label}.jsonl`), run.stdout);
      const row = { case: c.id, condition, repeat, routed };
      if (run.exit !== 0) Object.assign(row, { error: `exit ${run.exit}`, stderr: run.stderr.slice(-2000) });
      else Object.assign(row, await measure(run.stdout, state, routed));
      results.push(row);
      console.log(JSON.stringify(row));
    }
  }
}

const summary = {};
for (const condition of CONDITIONS) {
  const runs = results.filter(r => r.condition === condition && !r.error);
  const count = key => runs.reduce((n, r) => n + Object.values(r[key]).filter(Boolean).length, 0);
  summary[condition] = {
    runs: runs.length,
    errors: results.filter(r => r.condition === condition && r.error).length,
    routedSkills: runs.reduce((n, r) => n + r.routed.length, 0),
    hookSent: count("hookSent"),
    selfLoaded: count("selfLoaded"),
    used: count("used"),
    otherLoads: runs.reduce((n, r) => n + r.otherLoads.length, 0),
    cost: Number(runs.reduce((n, r) => n + (r.cost ?? 0), 0).toFixed(2)),
  };
}
await writeFile(join(args.out, "results.json"), JSON.stringify({ model: args.model, results, summary }, null, 2));
console.log(JSON.stringify({ model: args.model, summary }));
