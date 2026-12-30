// Checks that the static demo engine (static/demo.js) behaves like the real server.
//
//   node tools/demo-parity.mjs http://127.0.0.1:3000
//
// WARNING: this replaces the workspace of the server it talks to. Point it at a throwaway database.
import fs from "node:fs";
import vm from "node:vm";

const base = process.argv[2];
if (!base) {
  console.error("usage: node tools/demo-parity.mjs <server url using a throwaway database>");
  process.exit(2);
}

const memory = new Map();
const context = {
  window: { location: { origin: "http://demo.local" }, crypto: globalThis.crypto },
  localStorage: { getItem: (k) => memory.get(k) ?? null, setItem: (k, v) => memory.set(k, v) },
  URL, Headers, Blob, console,
};
vm.createContext(context);
vm.runInContext(fs.readFileSync(new URL("../static/demo.js", import.meta.url), "utf8"), context);
const engine = context.window.BlueHatDemo;

async function server(method, path, body) {
  const res = await fetch(base + path, {
    method,
    headers: { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = text;
  }
  return res.ok ? data : { error: data?.error ?? `HTTP ${res.status}` };
}

async function demo(method, path, body) {
  try {
    const res = await engine.handleRequest(path, {
      method,
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    return res.data ?? null;
  } catch (err) {
    return { error: err.message };
  }
}

// Generated ids differ on both sides, so every unknown id is replaced by its order of appearance.
function normalize(value, knownIds) {
  const seen = new Map();
  const text = JSON.stringify(value, (key, v) => (key === "created_at" || key === "cards_json" ? undefined : v));
  const swapped = text.replace(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/g, (id) => {
    if (knownIds.has(id)) return id;
    if (!seen.has(id)) seen.set(id, `new-${seen.size + 1}`);
    return seen.get(id);
  });
  const sortKeys = (x) =>
    Array.isArray(x)
      ? x.map(sortKeys)
      : x && typeof x === "object"
        ? Object.fromEntries(Object.keys(x).sort().map((k) => [k, sortKeys(x[k])]))
        : x;
  return JSON.stringify(sortKeys(JSON.parse(swapped)));
}

engine.reset();
const backup = JSON.parse(await engine.exportBlob("/api/export/json").text());
backup.agent_messages = [];
const known = new Set([...backup.projects, ...backup.plans, ...backup.goals].map((x) => x.id));
const [hack, bsh] = backup.projects;
const firstPlan = backup.plans[0];
const firstGoal = backup.goals[0];

async function resetBoth() {
  const a = await server("POST", "/api/import/json?mode=replace", backup);
  const b = await demo("POST", "/api/import/json?mode=replace", backup);
  if (a?.error || b?.error) throw new Error(`reset failed: ${a?.error ?? ""} ${b?.error ?? ""}`);
}

let failed = 0;
let total = 0;
function compare(label, a, b) {
  total++;
  const [x, y] = [normalize(a, known), normalize(b, known)];
  if (x === y) return;
  failed++;
  let i = 0;
  while (i < x.length && x[i] === y[i]) i++;
  const cut = (s) => s.slice(Math.max(0, i - 60), i + 140);
  console.log(`DIFF ${label}\n   server …${cut(x)}\n   demo   …${cut(y)}`);
}

const STATE = ["/api/plans", "/api/goals", "/api/projects", "/api/2027/summary"];
async function compareState(label) {
  for (const path of STATE) compare(`${label} -> ${path}`, await server("GET", path), await demo("GET", path));
}

const prompts = fs
  .readFileSync(new URL("./demo-parity-prompts.txt", import.meta.url), "utf8")
  .split(/\r?\n/)
  .filter((line) => line && !line.startsWith("#"));

for (const [i, prompt] of prompts.entries()) {
  await resetBoth();
  const anchors = ["2026-12-31", "2027-01-20", "2027-06-15"];
  const body = {
    prompt,
    selected_date: anchors[i % anchors.length],
    calendar_month: 12,
    selected_project_id: hack.id,
  };
  const label = `"${prompt.slice(0, 80)}" @ ${body.selected_date}`;
  compare(label, await server("POST", "/api/agent/assist", body), await demo("POST", "/api/agent/assist", body));
  await compareState(label);
}

// One long conversation without resets, so later prompts act on what earlier ones changed.
await resetBoth();
for (const prompt of prompts) {
  const body = { prompt, selected_date: null, calendar_month: 3, selected_project_id: null };
  compare(`chain "${prompt.slice(0, 80)}"`, await server("POST", "/api/agent/assist", body), await demo("POST", "/api/agent/assist", body));
}
await compareState("chain end");

const long = "x".repeat(201);
const requests = [
  ["GET", "/api/calendar/2026/12"],
  ["GET", `/api/calendar/2027/1?project_id=${bsh.id}`],
  ["GET", "/api/calendar/2027/3?milestone_only=true"],
  ["GET", "/api/calendar/2027/13"],
  ["GET", "/api/calendar/2026/11"],
  ["GET", `/api/projects/${bsh.id}`],
  ["GET", "/api/projects/00000000-0000-4000-8000-000000000000"],
  ["POST", "/api/projects", { name: "  Side Quest ", code: "", color: "blue" }],
  ["POST", "/api/projects", { name: "Side", code: "toolongcode", color: "#abc", start_date: "2027-02-01", target_date: "2027-01-01" }],
  ["POST", "/api/projects", { name: " ", code: "X" }],
  ["POST", "/api/projects", { name: "Side", code: "sq", start_date: "2028-02-01" }],
  ["PUT", `/api/projects/${bsh.id}`, { name: "Renamed", code: "ren", color: "#123456", status: "Completed", target_date: null, description: "" }],
  ["PUT", `/api/projects/${bsh.id}`, { color: "nope" }],
  ["PUT", `/api/projects/${bsh.id}`, { code: "" }],
  ["DELETE", `/api/projects/${bsh.id}`],
  ["POST", "/api/plans", { date: "2027-01-31", title: "Pay rent", category: "", repeat: "Monthly" }],
  ["POST", "/api/plans", { date: "2027-12-20", title: "Late sync", category: "Work", repeat: "Weekly", repeat_count: 9, note: "  " }],
  ["POST", "/api/plans", { date: "2027-02-01", title: "x".repeat(200), category: "Work", repeat: "Biweekly", repeat_count: 24 }],
  ["POST", "/api/plans", { date: "2027-02-01", title: long, category: "Work" }],
  ["POST", "/api/plans", { date: "2028-01-01", title: "Too late", category: "Work" }],
  ["POST", "/api/plans", { date: "2027-02-01", title: " ", category: "Work" }],
  ["PUT", `/api/plans/${firstPlan.id}`, { title: "Edited", project_id: null, note: null, is_milestone: false }],
  ["PUT", `/api/plans/${firstPlan.id}`, { title: long }],
  ["PUT", `/api/plans/${firstPlan.id}`, { project_id: "00000000-0000-4000-8000-000000000000" }],
  ["PATCH", `/api/plans/${firstPlan.id}/status`, { status: "Planned" }],
  ["DELETE", `/api/plans/${firstPlan.id}`],
  ["DELETE", "/api/plans/00000000-0000-4000-8000-000000000000"],
  ["POST", "/api/goals", { quarter: 2, title: " Read more ", progress: 10 }],
  ["POST", "/api/goals", { quarter: 5, title: "Read more", progress: 10 }],
  ["PUT", `/api/goals/${firstGoal.id}`, { progress: 100, quarter: 0 }],
  ["PUT", `/api/goals/${firstGoal.id}`, { progress: 101 }],
  ["PUT", `/api/goals/${firstGoal.id}`, { title: "" }],
  ["DELETE", `/api/goals/${firstGoal.id}`],
  ["POST", "/api/agent/assist", { prompt: "y".repeat(1001) }],
  ["POST", "/api/import/json", { ...backup, plans: [{ ...firstPlan, date: "2028-01-01" }] }],
  ["POST", "/api/import/json", { ...backup, projects: [], plans: [{ ...firstPlan, title: "Merged" }], goals: [] }],
];
for (const [method, path, body] of requests) {
  await resetBoth();
  const label = `${method} ${path} ${body ? JSON.stringify(body).slice(0, 60) : ""}`;
  compare(label, await server(method, path, body), await demo(method, path, body));
  await compareState(label);
}

// Calendar files must match byte for byte apart from the timestamp.
await resetBoth();
await server("POST", "/api/plans", { date: "2027-05-05", title: "Escapes; commas, back\\slash and a long ★ title that must be folded somewhere 한글", category: "Work", note: "line one\nline two" });
await demo("POST", "/api/plans", { date: "2027-05-05", title: "Escapes; commas, back\\slash and a long ★ title that must be folded somewhere 한글", category: "Work", note: "line one\nline two" });
for (const qs of ["", "?milestone_only=true", `?project_id=${bsh.id}`]) {
  const strip = (s) => s.replace(/DTSTAMP:\S+/g, "DTSTAMP").replace(/UID:[0-9a-f-]{36}@/g, "UID@");
  const a = await server("GET", `/api/export/ics${qs}`);
  const b = await engine.exportBlob(`/api/export/ics${qs}`).text();
  compare(`ics${qs}`, strip(String(a)), strip(b));
}

console.log(`${total - failed} of ${total} comparisons match (${prompts.length} prompts, ${requests.length} requests).`);
process.exit(failed ? 1 : 0);
