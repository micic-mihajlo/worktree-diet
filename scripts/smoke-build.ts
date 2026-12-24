// Runs the executable from an unrelated directory over a real socket and checks what unit tests can't: the
// page is embedded and self-contained, its own view logic understands the API, and moves need the token.
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { stateTotals, verdict } from "../src/public/model.ts";
import { type MoveResponse, MUTATION_TOKEN_HEADER, type ReportResponse } from "../src/public/report.ts";

const binary = resolve(import.meta.dir, "../build/worktree-diet");
const child = Bun.spawn([binary, "--demo", "--no-open"], { cwd: tmpdir(), stdout: "pipe", stderr: "inherit" });
const fail = (message: string): never => {
  child.kill();
  console.error(`smoke test failed: ${message}`);
  process.exit(1);
};

const reader = child.stdout.getReader();
let output = "";
const deadline = Date.now() + 10_000;
while (!/http:\/\/\S+/.test(output)) {
  if (Date.now() > deadline) fail("the server did not print its address within 10s");
  const { value, done } = await reader.read();
  if (done) fail(`the server exited early:\n${output}`);
  output += new TextDecoder().decode(value);
}
const url = output.match(/http:\/\/\S+/)?.[0] ?? fail("no address");

const page = await fetch(url);
if (!page.ok) fail(`GET / returned ${page.status}`);
const html = await page.text();
if (!html.includes("<script") || !html.includes("<style")) fail("the page has no inlined script or styles");
const external = [...html.matchAll(/<(?:script|link)[^>]+(?:src|href)="(?!data:)([^"]+)"/g)].map((match) => match[1]);
if (external.length > 0) fail(`the page still references ${external.join(", ")}`);

const response = await fetch(new URL("/api/report", url));
if (!response.ok) fail(`GET /api/report returned ${response.status}`);
const { report, mutationToken } = (await response.json()) as ReportResponse;
const totals = stateTotals(report); // throws on a state the page doesn't know
const counted = Object.values(totals).reduce((sum, { count }) => sum + count, 0);
if (counted === 0 || counted !== report.worktrees.length) fail("the page and the API disagree about worktrees");
if (!report.worktrees.every((record) => typeof verdict(record) === "string")) fail("a worktree has no verdict");

const target = report.worktrees[0] ?? fail("the demo has no worktrees");
const move = (token: string): Promise<Response> =>
  fetch(new URL("/api/move-to-trash", url), {
    method: "POST",
    headers: { "content-type": "application/json", [MUTATION_TOKEN_HEADER]: token },
    body: JSON.stringify({ worktreePath: target.path }),
  });
if ((await move("wrong")).status !== 403) fail("a move without the token was not refused");
const moved = (await (await move(mutationToken)).json()) as MoveResponse;
if (moved.report.generatedAllocatedBytes !== report.generatedAllocatedBytes - target.generatedAllocatedBytes)
  fail("a move did not free that worktree's storage");

child.kill();
console.log(`smoke test passed: page (${(html.length / 1024).toFixed(0)} KB) and API work from ${tmpdir()}`);
