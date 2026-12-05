import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdir, mkdtemp, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

const label = "Catalog marker for smoke testing.";
const first = "SMOKE_SKILL_BODY_START_71ADF";
const last = "SMOKE_SKILL_BODY_END_71ADF";
const repo = await mkdtemp(join(tmpdir(), "skill-smoke-"));
const dir = join(repo, "skills", "smoke");
const skill = join(dir, "SKILL.md");
await mkdir(dir, { recursive: true });
await writeFile(skill, [
  "---", "name: smoke", `description: ${label}`, "---",
  first, "A fixture for distinguishing discovery from delivery.", last, "",
].join("\n"));
for (const name of ["HOME", "PI_CODING_AGENT_DIR", "PI_CODING_AGENT_SESSION_DIR"]) {
  await mkdir(process.env[name]);
}

const requests = [];
const server = createServer(async (req, res) => {
  let raw = "";
  for await (const chunk of req) raw += chunk;
  assert.equal(req.url, "/v1/chat/completions");
  const request = JSON.parse(raw);
  requests.push(request);
  const step = requests.length;
  assert.ok(step <= 3, "unexpected additional model request");
  const delta = step === 3 ? { content: "Smoke complete." } : {
    tool_calls: [{
      index: 0, id: `call_smoke_${step}`, type: "function",
      function: {
        name: "read",
        arguments: JSON.stringify({ path: skill, ...(step === 1 ? { limit: 5 } : {}) }),
      },
    }],
  };
  const send = (delta, finish_reason = null) => res.write(`data: ${JSON.stringify({
    id: `smoke-${step}`, object: "chat.completion.chunk", created: 1,
    model: "smoke-model", choices: [{ index: 0, delta, finish_reason }],
  })}\n\n`);
  res.writeHead(200, { "Content-Type": "text/event-stream" });
  send({ role: "assistant", ...delta });
  send({}, step === 3 ? "stop" : "tool_calls");
  res.end("data: [DONE]\n\n");
});
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));

try {
  await writeFile(join(process.env.PI_CODING_AGENT_DIR, "models.json"), JSON.stringify({
    providers: {
      smoke: {
        baseUrl: `http://127.0.0.1:${server.address().port}/v1`,
        apiKey: "fixture-not-a-secret", api: "openai-completions",
        models: [{ id: "smoke-model", name: "Local smoke model" }],
      },
    },
  }));
  const pi = spawn("pi", [
    "--mode", "json", "--no-session", "--no-extensions", "--no-context-files",
    "--tools", "read", "--skill", skill, "--model", "smoke/smoke-model",
    "Run the fixture.",
  ], { cwd: repo, stdio: ["ignore", "pipe", "pipe"], timeout: 30_000 });
  let stdout = "";
  let stderr = "";
  pi.stdout.on("data", chunk => { stdout += chunk; });
  pi.stderr.on("data", chunk => { stderr += chunk; });
  const [exit, signal] = await new Promise((resolve, reject) => {
    pi.on("error", reject);
    pi.on("close", (...args) => resolve(args));
  });
  assert.equal(exit, 0, `Pi failed (${signal ?? exit}): ${stderr}\n${stdout}`);
  assert.equal(requests.length, 3, stdout);

  // The request is the ground truth for context delivery. A read event alone
  // is not enough: the deliberately limited first read omits the end marker.
  const texts = requests.map(r => JSON.stringify(r.messages));
  assert.ok(texts[0].includes(label));
  assert.ok(!texts[0].includes(first) && !texts[0].includes(last));
  assert.ok(texts[1].includes(first) && !texts[1].includes(last));
  assert.ok(texts[2].includes(first) && texts[2].includes(last));
  const events = stdout.trim().split("\n").map(line => JSON.parse(line));
  let turns = 0;
  const readComplete = [];
  for (const event of events) {
    if (event.type === "tool_execution_end" && event.toolName === "read") {
      assert.equal(event.isError, false);
      const body = JSON.stringify(event.result);
      assert.ok(body.includes(first));
      readComplete.push({ turn: turns + 1, complete: body.includes(last) });
    }
    if (event.type === "turn_end") turns++;
  }
  assert.deepEqual(readComplete, [{ turn: 1, complete: false }, { turn: 2, complete: true }]);
  assert.equal(turns, 3);
  console.log(JSON.stringify({
    status: "passed", pi: "0.73.1", provider: "loopback-mock",
    catalogOnlyAtTurnZero: true, readComplete, firstFullBodyRequest: 3, turns,
  }));
} finally {
  server.close();
}
