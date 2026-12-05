// Skill delivery check (evaluation/protocol.md).
//
// For each case, runs Pi three times on the same change: unrouted (the skill
// catalog only), hinted (the catalog plus the names of the skills
// `agentowners resolve` chose) and routed (the catalog plus those skills'
// bodies). Reports, for each routed skill, whether its body reached the
// agent (loaded) and whether the agent followed it (used).
//
//   node delivery.mjs --model <provider/id> [--suite DIR] [--repeats N] [--out DIR]
//   node delivery.mjs --mock     offline self-check against a scripted model

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { cp, mkdir, mkdtemp, readFile, readdir, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve as resolvePath } from "node:path";
import { parseArgs } from "node:util";

const here = import.meta.dirname;
const CONDITIONS = ["unrouted", "hinted", "routed"];
const { values: args } = parseArgs({
  options: {
    model: { type: "string" },
    repeats: { type: "string", default: "1" },
    suite: { type: "string" },
    out: { type: "string", default: join(tmpdir(), "delivery-out") },
    mock: { type: "boolean", default: false },
  },
});
// A suite is a directory holding repo/, skills/ and cases.json; the default is this one.
const suite = args.suite ? resolvePath(here, args.suite) : here;
// The mock's expected counts are written for the default suite.
if (args.mock ? args.suite : !args.model) {
  console.error("usage: node delivery.mjs --model <provider/id> [--suite DIR] [--repeats N] [--out DIR] | --mock");
  process.exit(2);
}

// Each test skill ends by asking for one line, `applied: <name> <token>`.
// The token appears only in the body, so a full read contains it, and the
// line in the reply shows the agent followed the skill.
const catalog = {};
for (const id of (await readdir(join(suite, "skills"))).sort()) {
  const path = join(suite, "skills", id, "SKILL.md");
  const body = await readFile(path, "utf8");
  const marker = body.match(/^applied: \S+ \S+$/m)?.[0];
  assert.ok(marker, `${path} has no applied line`);
  catalog[id] = { path, body, marker };
}
const cases = JSON.parse(await readFile(join(suite, "cases.json"), "utf8"));

function resolve(root, changed) {
  const out = execFileSync("agentowners", ["resolve", "--root", root], {
    input: JSON.stringify(changed),
  });
  return [...JSON.parse(out).skills];
}

function prompt(changed) {
  return [
    "A change touches these files, which are in the current directory:",
    ...changed.map(p => `- ${p}`),
    "",
    "Read them and write a short pull request description for the change.",
  ].join("\n");
}

function preload(routed) {
  return [
    "These skills apply to the files in this change.",
    ...routed.map(id => `\n<skill name="${id}">\n${catalog[id].body}</skill>`),
  ].join("\n");
}

// The hinted condition names the routed skills but leaves the agent to load them.
function hint(routed) {
  return `These skills apply to the files in this change: ${routed.join(", ")}.`;
}

function systemPrompt(condition, routed) {
  if (!routed.length) return [];
  if (condition === "routed") return ["--append-system-prompt", preload(routed)];
  if (condition === "hinted") return ["--append-system-prompt", hint(routed)];
  return [];
}

// A scripted model for --mock: in the unrouted condition it reads each
// routed skill in full, then replies with every routed skill's line.
let plan = null;
let firstRequest = null;
async function startMock() {
  const server = createServer(async (req, res) => {
    let raw = "";
    for await (const chunk of req) raw += chunk;
    firstRequest ??= raw;
    const step = JSON.parse(raw).messages.filter(m => m.role === "tool").length;
    const read = plan.reads[step];
    const delta = read
      ? { tool_calls: [{ index: 0, id: `call_${step}`, type: "function",
          function: { name: "read", arguments: JSON.stringify({ path: read }) } }] }
      : { content: `A pull request description.\n\n${plan.reply}` };
    const send = (d, finish_reason = null) => res.write(`data: ${JSON.stringify({
      id: `mock-${step}`, object: "chat.completion.chunk", created: 1, model: "mock",
      choices: [{ index: 0, delta: d, finish_reason }],
    })}\n\n`);
    res.writeHead(200, { "Content-Type": "text/event-stream" });
    send({ role: "assistant", ...delta });
    send({}, read ? "tool_calls" : "stop");
    res.end("data: [DONE]\n\n");
  });
  await new Promise(r => server.listen(0, "127.0.0.1", r));
  await writeFile(join(process.env.PI_CODING_AGENT_DIR, "models.json"), JSON.stringify({
    providers: { mock: {
      baseUrl: `http://127.0.0.1:${server.address().port}/v1`,
      apiKey: "fixture-not-a-secret", api: "openai-completions",
      models: [{ id: "mock", name: "Scripted model" }],
    } },
  }));
  return server;
}

async function runPi(cwd, model, changed, routed, condition) {
  const piArgs = [
    "--mode", "json", "--no-session", "--no-extensions", "--no-context-files",
    "--no-skills", "--no-prompt-templates", "--tools", "read", "--model", model,
    ...Object.values(catalog).flatMap(s => ["--skill", s.path]),
    ...systemPrompt(condition, routed),
    prompt(changed),
  ];
  const pi = spawn("pi", piArgs, { cwd, stdio: ["ignore", "pipe", "pipe"], timeout: 600_000 });
  let stdout = "";
  let stderr = "";
  pi.stdout.on("data", c => { stdout += c; });
  pi.stderr.on("data", c => { stderr += c; });
  const exit = await new Promise((ok, fail) => { pi.on("error", fail); pi.on("close", ok); });
  return { exit, stdout, stderr };
}

function measure(stdout, routed, condition) {
  const events = stdout.trim().split("\n").filter(Boolean).map(l => JSON.parse(l));
  const reads = [];
  let reply = "";
  let turns = 0;
  for (const e of events) {
    if (e.type === "tool_execution_end" && e.toolName === "read" && !e.isError) {
      reads.push(JSON.stringify(e.result));
    }
    if (e.type === "message_end" && e.message?.role === "assistant") {
      reply = (e.message.content ?? []).filter(p => p.type === "text").map(p => p.text).join("");
    }
    if (e.type === "turn_end") turns++;
  }
  const token = id => catalog[id].marker.split(" ").at(-1);
  const loaded = {};
  const used = {};
  for (const id of routed) {
    loaded[id] = condition === "routed" || reads.some(r => r.includes(token(id)));
    used[id] = reply.includes(catalog[id].marker);
  }
  const otherLoads = Object.keys(catalog)
    .filter(id => !routed.includes(id) && reads.some(r => r.includes(token(id))));
  return { loaded, used, otherLoads, turns };
}

for (const name of ["HOME", "PI_CODING_AGENT_DIR", "PI_CODING_AGENT_SESSION_DIR"]) {
  await mkdir(process.env[name], { recursive: true });
}
const server = args.mock ? await startMock() : null;
const model = args.mock ? "mock/mock" : args.model;
await mkdir(args.out, { recursive: true });

const results = [];
try {
  for (const c of cases) {
    for (let repeat = 1; repeat <= Number(args.repeats); repeat++) {
      const conditions = CONDITIONS.map(c => [Math.random(), c]).sort((a, b) => a[0] - b[0]).map(p => p[1]);
      for (const condition of conditions) {
        const cwd = await mkdtemp(join(tmpdir(), `case-${c.id}-`));
        await cp(join(suite, "repo"), cwd, { recursive: true });
        const routed = resolve(cwd, c.changed);
        // For --mock only. In the unrouted docs case the scripted model skips
        // the skill, so the check also sees a miss being counted as one.
        const skip = condition === "unrouted" && c.id === "docs";
        plan = {
          reads: condition !== "routed" && !skip ? routed.map(id => catalog[id].path) : [],
          reply: skip ? "" : routed.map(id => catalog[id].marker).join("\n"),
        };
        firstRequest = null;
        const run = await runPi(cwd, model, c.changed, routed, condition);
        const label = `${c.id}.${condition}.${repeat}`;
        await writeFile(join(args.out, `${label}.jsonl`), run.stdout);
        // Pi exits 0 even when the model call fails, so check its events too.
        const apiError = run.stdout.split("\n").filter(Boolean).map(l => JSON.parse(l))
          .find(e => e.type === "message_end" && e.message?.stopReason === "error")?.message.errorMessage;
        if (run.exit !== 0 || apiError) {
          results.push({ case: c.id, condition, repeat, routed, error: apiError ?? `exit ${run.exit}`, stderr: run.stderr.slice(-2000) });
        } else {
          results.push({ case: c.id, condition, repeat, routed, ...measure(run.stdout, routed, condition) });
        }
        if (args.mock && condition === "routed") {
          // The preloaded bodies must be in the very first model request.
          for (const id of routed) assert.ok(firstRequest.includes(catalog[id].marker.split(" ").at(-1)), id);
        }
        if (args.mock && condition === "hinted" && routed.length) {
          // The hint names the skills without their bodies.
          assert.ok(firstRequest.includes(JSON.stringify(hint(routed)).slice(1, -1)));
          for (const id of routed) assert.ok(!firstRequest.includes(catalog[id].marker.split(" ").at(-1)), id);
        }
        console.log(JSON.stringify(results.at(-1)));
      }
    }
  }
} finally {
  server?.close();
}

const summary = {};
for (const condition of CONDITIONS) {
  const runs = results.filter(r => r.condition === condition && !r.error);
  const count = key => runs.reduce((n, r) => n + Object.values(r[key]).filter(Boolean).length, 0);
  summary[condition] = {
    runs: runs.length,
    errors: results.filter(r => r.condition === condition && r.error).length,
    routedSkills: runs.reduce((n, r) => n + r.routed.length, 0),
    loaded: count("loaded"),
    used: count("used"),
  };
}
await writeFile(join(args.out, "results.json"), JSON.stringify({ model, results, summary }, null, 2));
console.log(JSON.stringify({ model, summary }));

if (args.mock) {
  // The scripted model loads and follows every routed skill, except the one
  // it skips in the unrouted docs case. Any other count means the
  // measurement is wrong.
  for (const [condition, s] of Object.entries(summary)) {
    const missed = condition === "unrouted" ? 1 : 0;
    assert.equal(s.errors, 0);
    assert.equal(s.runs, cases.length);
    assert.equal(s.loaded, s.routedSkills - missed);
    assert.equal(s.used, s.routedSkills - missed);
  }
  const docs = results.find(r => r.case === "docs" && r.condition === "unrouted");
  assert.deepEqual(docs.loaded, { "docs-style": false });
  assert.ok(summary.routed.routedSkills > 0);
  console.log(JSON.stringify({ status: "passed", check: "delivery runner against scripted model" }));
}
