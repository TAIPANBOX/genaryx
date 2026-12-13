// The "meridian-bank" demo scenario: one bank, one month, one agent's life.
//
// Selected with `VITE_GENARYX_SCENARIO=meridian-bank` on top of the mock build
// (`npm run dev:mock:bank`). Without that variable nothing here runs: every
// entry point below is reached only through `isMeridianBank()`, which Vite
// folds to `false` in the default mock and the published demo build
// (`vite.config.ts` pins the variable and marks this module side-effect free).
//
// SOURCE OF TRUTH. `meridian-bank.scenario.json` beside this file is a verbatim
// copy of the shared scenario file (`.meridian-scenario/scenario.json`,
// produced by its `gen.py`, `scale.py` and `finops.py`), the same file the
// CostCrew and TokenFuse consoles read for the same story, with one edit:
// the outside party of the injection case is on the reserved `.example`
// domain (`lendfast-partners.example`), so the demo names no real domain.
// Ids, people,
// budgets, month-to-date figures, the lifecycle of the hero agent, the
// incidents and Felyx's sessions all come from it. Refresh the copy, never
// retype it. What the file does not list (per-run rows, bus events, policy
// rules, identities, approvals, quality samples, memories, notifications) is
// DERIVED below, deterministically, so that every tab agrees with every other:
// an agent's spend is its file figure wherever it appears, a unit's spend is
// the sum of its agents, and the people are the file's people.
//
// TIME. The file is dated `as_of` 2026-12-13. Every timestamp in it is shifted
// by whole days so that `as_of` is today: on 2026-12-13 the dates read exactly
// as written, and on any later day the relative times ("4 days ago") still
// tell the same story.

import raw from "./meridian-bank.scenario.json";

// ---------------------------------------------------------------------------
// Scenario shape (only the fields read here).
// ---------------------------------------------------------------------------

export interface ScenarioUnit {
  id: string;
  label: string;
  cost_centre: string;
  monthly_ai_budget_usd: number;
  agent_budgets_sum_usd: number;
  mtd_spend_usd: number;
  agents: number;
  teams: string[];
}

export interface ScenarioPerson {
  handle: string;
  name: string;
  role: string;
  team: string;
  unit: string;
}

export interface ScenarioAgent {
  id: string;
  team: string;
  unit: string;
  name: string;
  model: string;
  description: string;
  owner: string;
  monthly_budget_usd: number;
  per_run_cap_usd: number;
  allowed: string[];
  held_or_denied: string[];
  mtd_spend_usd: number;
  runs_mtd: number;
  calls_mtd: number;
  avg_run_cost_usd: number;
  onboarded_days_ago: number;
  status: string;
  first_pass_quality: number;
  cache_hit_rate?: number;
  input_tokens_mtd?: number;
  cache_read_tokens_mtd?: number;
  cache_write_tokens_mtd?: number;
  output_tokens_mtd?: number;
  cost_without_cache_usd?: number;
  cache_saved_usd?: number;
}

export interface ScenarioLifecycleEvent {
  ts: string;
  kind: string;
  detail: string;
  actor: string;
  source: string;
}

export interface BehaviourIncident {
  id: string;
  at: string;
  agent: string;
  kind: string;
  source: string;
  what: string;
  caught_by: string[];
  response: string;
  outcome: string;
  severity: string;
}

export interface FelyxSession {
  at: string;
  user: string;
  question: string;
  answer: string;
  proposal: string | null;
  outcome: string;
}

interface ShowbackRow {
  unit: string;
  cost_centre: string;
  ai_spend_usd: number;
  budget_usd: number;
  shared_platform_allocation_usd: number;
  chargeback_usd?: number;
  forecast_month_end_usd?: number;
  showback_only?: boolean;
}

export interface Scenario {
  org: string;
  org_name: string;
  as_of: string;
  currency: string;
  units: ScenarioUnit[];
  people: ScenarioPerson[];
  agents: ScenarioAgent[];
  hero: { id: string; lifecycle: ScenarioLifecycleEvent[] };
  injection: {
    incident: string;
    severity: string;
    at: string;
    agent: string;
    run: string;
    document: string;
    hidden_text: string;
    steps: { source: string; kind: string; detail: string }[];
    cost_of_run_usd: number;
  };
  anomaly: {
    id: string;
    team: string;
    unit: string;
    desk: string;
    service: string;
    day: string;
    shape: string;
    factor: number;
    excess_usd_month: number;
    caused_by: string;
    analyst: string;
    explanation: string;
  };
  cloud_monthly_spend_usd: Record<string, number>;
  finops: {
    chargeback_showback: { month: string; status: string; rows: ShowbackRow[] }[];
    unit_economics: {
      unit: string;
      outcome: string;
      outcomes_mtd: number;
      ai_cost_per_outcome_usd: number;
      human_cost_per_outcome_usd: number;
    }[];
    recurring_tasks: {
      task: string;
      agent: string;
      cadence: string;
      last_run: string;
      cost_per_run_usd: number;
      findings: string;
    }[];
    model_mix_note: string;
  };
  felyx: { model_policy: string; powers: string; sessions: FelyxSession[] };
  behaviour_incidents: BehaviourIncident[];
  behaviour_explainer: string[];
  caching_and_logging?: {
    fleet: { cache_saved_mtd_usd: number; spend_mtd_usd: number; avg_hit_rate: number };
    cache_incident: {
      id: string;
      agent: string;
      day: string;
      what: string;
      caught_by: string[];
      fix: string;
      cost_usd: number;
    };
    rules: string[];
    logging: string[];
    measured_basis?: string[];
  };
}

export const SCENARIO: Scenario = raw as unknown as Scenario;
export const BANK_SCENARIO_ID = "meridian-bank";

/** True only in the mock build with the bank scenario selected. */
export function isMeridianBank(): boolean {
  return import.meta.env.VITE_GENARYX_MOCK === "1" && import.meta.env.VITE_GENARYX_SCENARIO === BANK_SCENARIO_ID;
}

// ---------------------------------------------------------------------------
// Time.
// ---------------------------------------------------------------------------

const DAY = 86_400_000;
const MIN = 60_000;

/** Whole days between the scenario's `as_of` and today (0 on 2026-12-13). */
export function shiftDaysFor(nowMs: number, asOf: string = SCENARIO.as_of): number {
  const asOfNoon = Date.parse(`${asOf}T12:00:00Z`);
  return Math.round((nowMs - asOfNoon) / DAY);
}

let SHIFT_MS = shiftDaysFor(Date.now()) * DAY;

/** Re-anchor (tests only). */
export function anchorScenarioAt(nowMs: number): void {
  SHIFT_MS = shiftDaysFor(nowMs) * DAY;
}

/** A scenario timestamp, moved by the whole-day shift. */
export function at(iso: string): string {
  const ms = Date.parse(iso.length === 10 ? `${iso}T00:00:00Z` : iso);
  return new Date(ms + SHIFT_MS).toISOString();
}
export function atMs(iso: string): number {
  return Date.parse(at(iso));
}
/** Midnight UTC of the scenario's month, shifted. */
export function monthStartIso(): string {
  return at(`${SCENARIO.as_of.slice(0, 7)}-01T00:00:00Z`);
}
/** The month the scenario's month-to-date figures belong to, e.g. "2026-12". */
export function scenarioMonth(): string {
  return at(`${SCENARIO.as_of}T12:00:00Z`).slice(0, 7);
}
/** Days of the month the month-to-date figures cover (13 on 2026-12-13). */
export const MTD_DAYS = Number(SCENARIO.as_of.slice(8, 10));

// ---------------------------------------------------------------------------
// Lookups.
// ---------------------------------------------------------------------------

export const ORG = SCENARIO.org;
const PEOPLE = new Map(SCENARIO.people.map((p) => [p.handle, p]));
const UNITS = new Map(SCENARIO.units.map((u) => [u.id, u]));
const AGENTS = new Map(SCENARIO.agents.map((a) => [a.id, a]));
export const HERO_ID = SCENARIO.hero.id;

export function person(handle: string): ScenarioPerson | undefined {
  return PEOPLE.get(handle.replace(/^user:\/\/[^/]+\//, ""));
}
export function personName(handle: string): string {
  return person(handle)?.name ?? handle;
}
export function unitOf(id: string): ScenarioUnit | undefined {
  return UNITS.get(id);
}
export function scenarioAgent(id: string): ScenarioAgent | undefined {
  return AGENTS.get(id);
}
export function userUri(handle: string): string {
  return `user://${ORG}/${handle}`;
}
const round2 = (n: number) => Math.round(n * 100) / 100;

/** The unit head: the person in the unit whose role starts with "Head" or
 * "Chief", or the first person listed for it. */
export function unitHead(unit: string): ScenarioPerson | undefined {
  const inUnit = SCENARIO.people.filter((p) => p.unit === unit);
  return inUnit.find((p) => /^(Head|Chief|CISO)/.test(p.role)) ?? inUnit[0];
}

/** A recurring task can name an agent id the fleet does not carry under that
 * exact name; it resolves to the fleet agent of the same team and name stem. */
export function resolveAgentId(id: string): string {
  if (AGENTS.has(id)) return id;
  const stem = SCENARIO.agents.find((a) => a.id.startsWith(`${id}-`));
  return stem ? stem.id : id;
}

/** Deterministic 0..1 from a string (same FNV mix the mock uses). */
export function pseudo(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return (h >>> 0) / 4294967296;
}

// ---------------------------------------------------------------------------
// The fleet.
// ---------------------------------------------------------------------------

/** What the bank scenario adds to an agent's record. Optional on the wire
 * type: only this scenario sets it, and the card shows its rows only then. */
export interface BankAgentFacts {
  unit: string;
  unitLabel: string;
  costCentre: string;
  monthlyBudgetUsd: number;
  perRunCapUsd: number;
  denied: string[];
  description: string;
  ownerName: string;
  ownerRole: string;
  status: string;
  firstPassQuality: number;
  runsMtd: number;
  avgRunCostUsd: number;
  onboardedDaysAgo: number;
  cacheHitRate: number | null;
  inputTokensMtd: number | null;
  cacheReadTokensMtd: number | null;
  cacheWriteTokensMtd: number | null;
  outputTokensMtd: number | null;
  costWithoutCacheUsd: number | null;
  cacheSavedUsd: number | null;
  /** Ids of the behaviour incidents and anomalies that name this agent. */
  incidents: string[];
}

export interface BankLifecycleEntry {
  ts: string;
  kind: string;
  detail: string;
  actor: string;
  source?: string;
}

export interface BankFleetAgent {
  id: string;
  team: string;
  name: string;
  model: string;
  owner: string;
  budgetUsd: number;
  allowed: string[];
  spentUsd: number;
  calls: number;
  segments: { owner: string; team: string; spentUsd: number; from: string; to: string | null }[];
  history: BankLifecycleEntry[];
  bank: BankAgentFacts;
}

const FINOPS_HEAD = SCENARIO.people.find((p) => p.team === "finops" && /^Head/.test(p.role))?.handle ?? "n.foster";

function incidentsFor(id: string): string[] {
  const out = SCENARIO.behaviour_incidents.filter((i) => i.agent === id).map((i) => i.id);
  if (SCENARIO.anomaly.caused_by === id) out.push(SCENARIO.anomaly.id);
  const cache = SCENARIO.caching_and_logging?.cache_incident;
  if (cache && cache.agent === id) out.push(cache.id);
  return out;
}

function historyFor(a: ScenarioAgent, nowMs: number): BankLifecycleEntry[] {
  if (a.id === HERO_ID) {
    return SCENARIO.hero.lifecycle.map((e) => ({ ts: at(e.ts), kind: e.kind, detail: e.detail, actor: e.actor, source: e.source }));
  }
  const unit = unitOf(a.unit);
  const asOfMs = atMs(`${SCENARIO.as_of}T09:00:00Z`);
  const born = asOfMs - a.onboarded_days_ago * DAY + Math.floor(pseudo(a.id + "born") * 6 * 60) * MIN;
  const iso = (ms: number) => new Date(ms).toISOString();
  const head = unitHead(a.unit);
  const h: BankLifecycleEntry[] = [
    { ts: iso(born), kind: "registered", detail: `Agent Passport issued: ${a.id}, model ${a.model} via the gateway`, actor: a.owner, source: "genaryx" },
    {
      ts: iso(born + DAY),
      kind: "onboarded",
      detail: `Unit ${unit?.label ?? a.unit}, cost centre ${unit?.cost_centre ?? "-"}, owner ${personName(a.owner)}`,
      actor: a.owner,
      source: "genaryx",
    },
    {
      ts: iso(born + 2 * DAY),
      kind: "job_description",
      detail: `May ${a.allowed.join(", ")}. ${a.held_or_denied.length ? `Held or denied: ${a.held_or_denied.join(", ")}` : "Nothing held"}`,
      actor: head?.handle ?? a.owner,
      source: "wardryx",
    },
    {
      ts: iso(born + 3 * DAY),
      kind: "budget_set",
      detail: `Monthly budget ${a.monthly_budget_usd.toLocaleString("en-US")} USD, per-run cap ${a.per_run_cap_usd.toFixed(2)} USD`,
      actor: FINOPS_HEAD,
      source: "tokenfuse",
    },
    { ts: iso(born + 7 * DAY), kind: "shadow", detail: "Shadow week: every call priced and checked, nothing blocked", actor: a.owner, source: "tokenfuse" },
  ];
  if (a.status !== "shadow") {
    h.push({ ts: iso(born + 14 * DAY), kind: "live", detail: "Enforce mode: budget and policy decide before the model", actor: a.owner, source: "tokenfuse" });
  }
  if (a.status === "restricted") {
    h.push({
      ts: iso(asOfMs - (3 + Math.floor(pseudo(a.id + "rs") * 12)) * DAY),
      kind: "policy",
      detail: `Restricted to its job description while ${a.held_or_denied[0] ?? "its scope"} is reviewed`,
      actor: head?.handle ?? a.owner,
      source: "wardryx",
    });
  }
  for (const inc of SCENARIO.behaviour_incidents.filter((i) => i.agent === a.id)) {
    h.push({ ts: at(inc.at), kind: inc.kind, detail: `${inc.id}: ${inc.what}. ${inc.response}`, actor: "system", source: inc.caught_by[0]?.split(":")[0].split(" ")[0] ?? "genaryx" });
  }
  const cache = SCENARIO.caching_and_logging?.cache_incident;
  if (cache && cache.agent === a.id) {
    h.push({ ts: at(`${cache.day}T07:30:00Z`), kind: "anomaly", detail: `${cache.id}: ${cache.what}`, actor: "system", source: "tokenfuse" });
    h.push({ ts: new Date(atMs(`${cache.day}T07:30:00Z`) + DAY).toISOString(), kind: "fixed", detail: cache.fix, actor: a.owner, source: "genaryx" });
  }
  return h.filter((e) => Date.parse(e.ts) <= nowMs).sort((x, y) => x.ts.localeCompare(y.ts));
}

export function bankFleet(nowMs: number = Date.now()): BankFleetAgent[] {
  const from = monthStartIso();
  return SCENARIO.agents.map((a) => {
    const unit = unitOf(a.unit);
    const owner = person(a.owner);
    return {
      id: a.id,
      team: a.team,
      name: a.name,
      model: a.model,
      owner: a.owner,
      budgetUsd: a.per_run_cap_usd,
      allowed: [...a.allowed],
      spentUsd: a.mtd_spend_usd,
      calls: a.calls_mtd,
      segments: [{ owner: a.owner, team: a.team, spentUsd: a.mtd_spend_usd, from, to: null }],
      history: historyFor(a, nowMs),
      bank: {
        unit: a.unit,
        unitLabel: unit?.label ?? a.unit,
        costCentre: unit?.cost_centre ?? "",
        monthlyBudgetUsd: a.monthly_budget_usd,
        perRunCapUsd: a.per_run_cap_usd,
        denied: [...a.held_or_denied],
        description: a.description,
        ownerName: owner?.name ?? a.owner,
        ownerRole: owner?.role ?? "",
        status: a.status,
        firstPassQuality: a.first_pass_quality,
        runsMtd: a.runs_mtd,
        avgRunCostUsd: a.avg_run_cost_usd,
        onboardedDaysAgo: a.onboarded_days_ago,
        cacheHitRate: a.cache_hit_rate ?? null,
        inputTokensMtd: a.input_tokens_mtd ?? null,
        cacheReadTokensMtd: a.cache_read_tokens_mtd ?? null,
        cacheWriteTokensMtd: a.cache_write_tokens_mtd ?? null,
        outputTokensMtd: a.output_tokens_mtd ?? null,
        costWithoutCacheUsd: a.cost_without_cache_usd ?? null,
        cacheSavedUsd: a.cache_saved_usd ?? null,
        incidents: incidentsFor(a.id),
      },
    };
  });
}

/** The org directory: teams with their labels, and every person. */
export function bankUnitDefs(): { team: string; label: string; users: string[] }[] {
  const teams = [...new Set(SCENARIO.agents.map((a) => a.team))].sort();
  return teams.map((team) => ({
    team,
    label: team === "kyc-aml" ? "KYC/AML" : team.charAt(0).toUpperCase() + team.slice(1),
    users: SCENARIO.people.filter((p) => p.team === team).map((p) => p.handle),
  }));
}

// ---------------------------------------------------------------------------
// Runs. One month-to-date row per agent, its scenario figure exactly; the
// three agents whose story names a run are split so the parts still sum to
// the agent's figure.
// ---------------------------------------------------------------------------

export interface BankRunSpec {
  run_id: string;
  agent_id: string;
  spent_usd: number;
  budget_usd: number;
  calls: number;
  last_seen: string;
  killed: boolean;
  blocked: number;
  last_decision: string;
  aggregate: boolean;
}

/** Named runs the scenario's story talks about, keyed by agent. */
export function namedRuns(): BankRunSpec[] {
  const inj = SCENARIO.injection;
  const rca = `agent://${ORG}/sre/rca-copilot`;
  const loop = SCENARIO.behaviour_incidents.find((i) => i.kind === "loop");
  const killSession = SCENARIO.felyx.sessions.find((s) => /kill/i.test(s.question));
  const out: BankRunSpec[] = [
    {
      run_id: inj.run,
      agent_id: inj.agent,
      spent_usd: inj.cost_of_run_usd,
      budget_usd: scenarioAgent(inj.agent)?.per_run_cap_usd ?? 0,
      calls: 7,
      last_seen: new Date(atMs(inj.at) + 3_000).toISOString(),
      killed: false,
      blocked: 2,
      last_decision: "taint_blocked",
      aggregate: false,
    },
  ];
  if (loop && AGENTS.has(loop.agent)) {
    out.push({
      run_id: `${loop.agent.split("/").pop()}-run-${loop.id.slice(4)}`,
      agent_id: loop.agent,
      spent_usd: 4.1,
      budget_usd: scenarioAgent(loop.agent)?.per_run_cap_usd ?? 4.9,
      calls: 46,
      last_seen: at(loop.at),
      killed: true,
      blocked: 1,
      last_decision: "loop_detected",
      aggregate: false,
    });
  }
  if (killSession && AGENTS.has(rca)) {
    out.push({
      run_id: "rca-copilot-run-2291",
      agent_id: rca,
      spent_usd: 4.1,
      budget_usd: scenarioAgent(rca)?.per_run_cap_usd ?? 4.9,
      calls: 38,
      last_seen: new Date(atMs(killSession.at) + 30_000).toISOString(),
      killed: true,
      blocked: 1,
      last_decision: "killed",
      aggregate: false,
    });
  }
  return out;
}

export function bankRunSpecs(nowMs: number = Date.now()): BankRunSpec[] {
  const named = namedRuns();
  const out: BankRunSpec[] = [];
  for (const a of SCENARIO.agents) {
    const parts = named.filter((r) => r.agent_id === a.id);
    const partSpend = parts.reduce((s, r) => s + r.spent_usd, 0);
    const partCalls = parts.reduce((s, r) => s + r.calls, 0);
    const quiet = a.status === "shadow" ? 30 : 6;
    out.push({
      run_id: `${a.name}-${scenarioMonth()}`,
      agent_id: a.id,
      spent_usd: round2(a.mtd_spend_usd - partSpend),
      budget_usd: a.monthly_budget_usd,
      calls: a.calls_mtd - partCalls,
      last_seen: new Date(nowMs - Math.floor(pseudo(a.id + "seen") * quiet * MIN)).toISOString(),
      killed: false,
      blocked: 0,
      last_decision: "allow",
      aggregate: true,
    });
    out.push(...parts);
  }
  return out;
}

// ---------------------------------------------------------------------------
// Totals.
// ---------------------------------------------------------------------------

export function unitTotals(): { unit: string; label: string; costCentre: string; spentUsd: number; calls: number; budgetUsd: number }[] {
  return SCENARIO.units.map((u) => {
    const agents = SCENARIO.agents.filter((a) => a.unit === u.id);
    return {
      unit: u.id,
      label: u.label,
      costCentre: u.cost_centre,
      spentUsd: round2(agents.reduce((s, a) => s + a.mtd_spend_usd, 0)),
      calls: agents.reduce((s, a) => s + a.calls_mtd, 0),
      budgetUsd: u.monthly_ai_budget_usd,
    };
  });
}

export function fleetTotals() {
  const spent = round2(SCENARIO.agents.reduce((s, a) => s + a.mtd_spend_usd, 0));
  const calls = SCENARIO.agents.reduce((s, a) => s + a.calls_mtd, 0);
  const runs = SCENARIO.agents.reduce((s, a) => s + a.runs_mtd, 0);
  const budget = SCENARIO.units.reduce((s, u) => s + u.monthly_ai_budget_usd, 0);
  const cacheSaved = round2(SCENARIO.agents.reduce((s, a) => s + (a.cache_saved_usd ?? 0), 0));
  return { spent, calls, runs, budget, cacheSaved, agents: SCENARIO.agents.length, people: SCENARIO.people.length, units: SCENARIO.units.length };
}

export function spendByModel(): { model: string; spentUsd: number; calls: number; agents: number }[] {
  const m = new Map<string, { spentUsd: number; calls: number; agents: number }>();
  for (const a of SCENARIO.agents) {
    const e = m.get(a.model) ?? { spentUsd: 0, calls: 0, agents: 0 };
    e.spentUsd += a.mtd_spend_usd;
    e.calls += a.calls_mtd;
    e.agents += 1;
    m.set(a.model, e);
  }
  return [...m.entries()].map(([model, e]) => ({ model, ...e, spentUsd: round2(e.spentUsd) })).sort((x, y) => y.spentUsd - x.spentUsd);
}

export function spendByTeam(): { team: string; unit: string; spentUsd: number; calls: number; agents: number }[] {
  const m = new Map<string, { unit: string; spentUsd: number; calls: number; agents: number }>();
  for (const a of SCENARIO.agents) {
    const e = m.get(a.team) ?? { unit: a.unit, spentUsd: 0, calls: 0, agents: 0 };
    e.spentUsd += a.mtd_spend_usd;
    e.calls += a.calls_mtd;
    e.agents += 1;
    m.set(a.team, e);
  }
  return [...m.entries()].map(([team, e]) => ({ team, ...e, spentUsd: round2(e.spentUsd) })).sort((x, y) => y.spentUsd - x.spentUsd);
}

// ---------------------------------------------------------------------------
// Bus events.
// ---------------------------------------------------------------------------

export interface BankEvent {
  id: number;
  env: string;
  ts: string;
  source: string;
  type: string;
  agent_id: string;
  run_id: string | null;
  severity: string | null;
  schema: string;
  on_behalf_of: string[];
  data: unknown | null;
  prev_hash: string | null;
  raw: string;
  file: string | null;
  off: number | null;
}

const SEV: Record<string, string> = { sev1: "critical", sev2: "high", sev3: "medium", sev4: "medium" };

function ev(id: number, ts: string, source: string, type: string, agent: string, run: string | null, severity: string, data: Record<string, unknown>): BankEvent {
  const a = scenarioAgent(agent);
  return {
    id,
    env: "live",
    ts,
    source,
    type,
    agent_id: agent,
    run_id: run,
    severity,
    schema: "taipanbox.dev/agent-event/v0.2",
    on_behalf_of: a ? [userUri(a.owner)] : [],
    data,
    prev_hash: null,
    raw: "",
    file: `/root/.stack-up/events/${source}.ndjson`,
    off: id,
  };
}

/** Planes that write nothing to the shared bus: the record plane reads it,
 * Felyx and the console view only. Their steps stay in the incident text. */
const NO_BUS_SOURCE = new Set(["trailryx", "felyx", "genaryx"]);

/** The bus type a caught-by line maps to, from what the line says. Every
 * type returned is one its source writes per agent-passport SPEC 6.2; a line
 * whose plane writes nothing to the bus (trailryx, the broker) maps to null
 * and stays in the incident's text only. */
export function caughtType(service: string, text: string): string | null {
  const t = text.toLowerCase();
  if (service === "trailryx") return null;
  if (service === "engram") return "memory_written";
  if (service === "mockryx") return "sim_run";
  if (service === "verdryx") return "quality_drift";
  if (service === "vouchryx") return t.includes("dpop") ? "delegation_denied" : "delegation_revoked";
  if (service === "idryx") return "identity_finding";
  if (service === "scopyx") return /allowed|logged/.test(t) ? "web_fetch" : "web_blocked";
  if (service === "wardryx") return /hold|held|needs a person/.test(t) ? "approval_requested" : "policy_deny";
  if (service === "costcrew") return "spend_spike";
  if (/radar|drift/.test(t)) return "mcp_drift";
  if (/broker|secret/.test(t)) return null;
  if (t.includes("loop")) return "sustained_loop";
  if (t.includes("cap")) return "breaker_tripped";
  if (t.includes("dlp")) return "dlp_block";
  if (t.includes("taint_blocked") || t.includes("refused after tainted")) return "taint_block";
  if (/taint|labelled/.test(t)) return "taint_raised";
  return null;
}

/** The idryx detector behind an identity line (idryx README, detector table). */
export function idryxDetector(text: string): string {
  const t = text.toLowerCase();
  if (t.includes("owner gone")) return "orphaned_nhi";
  if (t.includes("permission")) return "least_privilege";
  if (t.includes("tainted_agent")) return "tainted_agent";
  return "shared_credential";
}

export function runIdForIncident(inc: BehaviourIncident): string {
  if (inc.id === SCENARIO.injection.incident) return SCENARIO.injection.run;
  const named = namedRuns().find((r) => r.agent_id === inc.agent && r.run_id.endsWith(inc.id.slice(4)));
  return named ? named.run_id : `run-${inc.id.toLowerCase()}`;
}

/** Every behaviour incident as bus events: one per service that caught it,
 * then the incident the console opened, carrying the response and outcome. */
export function incidentEvents(): BankEvent[] {
  const out: BankEvent[] = [];
  SCENARIO.behaviour_incidents.forEach((inc, i) => {
    const base = 923_000 + i * 20;
    const sev = SEV[inc.severity] ?? "medium";
    const run = runIdForIncident(inc);
    const t0 = atMs(inc.at);
    const steps =
      inc.id === SCENARIO.injection.incident
        ? SCENARIO.injection.steps
            .filter((s) => !NO_BUS_SOURCE.has(s.source))
            .map((s) => ({ service: s.source, type: s.kind as string | null, text: s.detail }))
        : inc.caught_by.map((line) => {
            const service = line.split(":")[0].split(" ")[0].trim();
            return { service, type: caughtType(service, line), text: line.slice(line.indexOf(":") + 1).trim() };
          });
    steps.forEach((s, k) => {
      if (!s.type) return;
      const severity = s.type === "alert_sent" ? "info" : sev;
      const offset = k * 1_100;
      out.push(
        ev(base + k, new Date(t0 + offset).toISOString(), s.service, s.type, inc.agent, run, severity, {
          incident: inc.id,
          kind: inc.kind,
          input_from: inc.source,
          detail: s.text,
          ...(inc.id === SCENARIO.injection.incident && s.service === "tokenfuse" ? { document: SCENARIO.injection.document, labels: ["customer_document"] } : {}),
          ...(s.type === "taint_block" ? { tool: "send_email", capability: "network_egress", rule: "no-exec-after-untrusted", http_status: 403, error: "taint_blocked" } : {}),
          ...(s.type === "identity_finding" ? { detector: idryxDetector(s.text) } : {}),
          ...(s.type === "approval_requested" ? { tool: "loan_decision_write" } : {}),
          unit: scenarioAgent(inc.agent)?.unit ?? null,
        }),
      );
    });
  });
  return out;
}

/** The rest of the story on the bus: the anomaly, the cache incident, the
 * weekly report, the delegation and its narrowing, the operator kill, and the
 * two quality readings around the model update. */
export function storyEvents(): BankEvent[] {
  const an = SCENARIO.anomaly;
  const hero = HERO_ID;
  const out: BankEvent[] = [
    ev(924_001, at(`${an.day}T06:00:00Z`), "costcrew", "spend_spike", an.caused_by, null, "medium", {
      costcrew_type: "anomaly_detected",
      anomaly: an.id,
      desk: an.desk,
      service: an.service,
      factor: an.factor,
      excess_usd_month: an.excess_usd_month,
      unit: an.unit,
      detail: an.explanation,
    }),
  ];
  const lc = SCENARIO.hero.lifecycle;
  const rep = lc.find((e) => e.kind === "report");
  if (rep) out.push(ev(924_002, at(rep.ts), "verdryx", "eval_run", hero, null, "info", { detail: rep.detail, cases: 4420, mean_score: 0.941 }));
  const del = lc.find((e) => e.kind === "delegated");
  if (del) out.push(ev(924_003, at(del.ts), "vouchryx", "delegation_issued", hero, null, "low", { from: userUri(del.actor), detail: del.detail, ttl_seconds: 300 }));
  const rev = lc.find((e) => e.kind === "reviewed");
  if (rev) out.push(ev(924_004, at(rev.ts), "wardryx", "policy_updated", hero, null, "medium", { actor: userUri(rev.actor), detail: rev.detail, policy: "lending-guardrail", change: "deny_tool += send_email", incident: SCENARIO.injection.incident }));
  const pol = lc.find((e) => e.kind === "policy");
  if (pol) out.push(ev(924_005, at(pol.ts), "wardryx", "policy_updated", hero, null, "low", { detail: pol.detail, actor: userUri(pol.actor) }));
  const kill = SCENARIO.felyx.sessions.find((s) => /kill/i.test(s.question));
  if (kill) {
    out.push(
      ev(924_006, new Date(atMs(kill.at) + 30_000).toISOString(), "console", "console_command", `agent://${ORG}/sre/rca-copilot`, "rca-copilot-run-2291", "high", {
        action: "console.kill_run",
        target: "rca-copilot-run-2291",
        decision: "break_glass",
        sig_alg: "es256",
        sig_fpr: "passkey",
        http_status: 200,
        verify_result: "killed:true",
        operator: userUri(kill.user),
      }),
    );
  }
  const cache = SCENARIO.caching_and_logging?.cache_incident;
  if (cache) {
    out.push(
      ev(924_008, at(`${cache.day}T08:10:00Z`), "costcrew", "spend_spike", cache.agent, null, "medium", {
        costcrew_type: "anomaly_detected",
        anomaly: cache.id,
        detail: cache.what,
        hit_rate_before: 0.81,
        hit_rate_now: 0.03,
        cost_usd: cache.cost_usd,
      }),
      ev(924_009, new Date(atMs(`${cache.day}T07:30:00Z`) + DAY).toISOString(), "costcrew", "anomaly_explained", cache.agent, null, "low", { anomaly: cache.id, detail: cache.fix }),
    );
  }
  const drift = SCENARIO.behaviour_incidents.find((i) => i.kind === "quality_drift");
  if (drift) {
    out.push(
      ev(924_010, new Date(atMs(drift.at) + 2 * MIN).toISOString(), "verdryx", "quality_drift", drift.agent, null, "high", {
        baseline_id: "base-pinned-model",
        window: "eval-support-1121",
        mean_score: 0.81,
        delta: -0.12,
        verdict: "regressed",
        baseline_n: 400,
        t_statistic: -6.4,
        ci_low: -0.15,
        ci_high: -0.09,
        incident: drift.id,
      }),
      ev(924_011, new Date(atMs(drift.at) + 7 * 60 * MIN).toISOString(), "verdryx", "quality_drift", drift.agent, null, "low", {
        baseline_id: "base-pinned-model",
        window: "eval-support-1121b",
        mean_score: 0.93,
        delta: 0,
        verdict: "on-track",
        baseline_n: 400,
        t_statistic: 0.1,
        ci_low: -0.02,
        ci_high: 0.02,
        incident: drift.id,
      }),
    );
  }
  return out;
}

/** The two other agents behind Felyx's "2 agents, 6 attempts" this week. */
export function egressAttemptAgents(): { agent: string; attempts: number }[] {
  const picks = SCENARIO.agents
    .filter((a) => a.id !== HERO_ID && a.held_or_denied.some((d) => /external|outside|send/.test(d)))
    .sort((x, y) => pseudo(x.id + "egr") - pseudo(y.id + "egr"))
    .slice(0, 2);
  return picks.map((a, i) => ({ agent: a.id, attempts: i === 0 ? 4 : 2 }));
}

export function egressEvents(): BankEvent[] {
  const out: BankEvent[] = [];
  const asOf = atMs(`${SCENARIO.as_of}T12:00:00Z`);
  egressAttemptAgents().forEach(({ agent, attempts }, i) => {
    for (let k = 0; k < attempts; k++) {
      const ts = new Date(asOf - (1 + pseudo(`${agent}:${k}`) * 4.5) * DAY).toISOString();
      out.push(
        ev(924_100 + i * 10 + k, ts, "scopyx", "web_blocked", agent, null, "high", {
          origin: i === 0 ? "https://paste.external-notes.example" : "https://upload.file-share.example",
          verdict: "deny_policy",
          detail: "destination is not on the allowlist for this agent",
        }),
      );
    }
  });
  return out;
}

export function allStoryEvents(): BankEvent[] {
  return [...incidentEvents(), ...storyEvents(), ...egressEvents()].sort((x, y) => (x.ts < y.ts ? 1 : -1));
}

// ---------------------------------------------------------------------------
// Money incidents.
// ---------------------------------------------------------------------------

export interface BankIncident {
  id: string;
  run_id: string | null;
  agent_id: string | null;
  kind: string;
  severity: string;
  first_seen: string;
  last_seen: string;
  occurrences: number;
  acknowledged: boolean;
}

export function bankIncidents(nowMs: number = Date.now()): BankIncident[] {
  const out: BankIncident[] = SCENARIO.behaviour_incidents.map((inc) => ({
    id: inc.id,
    run_id: runIdForIncident(inc),
    agent_id: inc.agent,
    kind: inc.kind,
    severity: SEV[inc.severity] ?? "medium",
    first_seen: at(inc.at),
    last_seen: new Date(atMs(inc.at) + 5_000).toISOString(),
    occurrences: inc.kind === "loop" ? 46 : 1,
    acknowledged: true,
  }));
  const an = SCENARIO.anomaly;
  out.push({
    id: an.id,
    run_id: null,
    agent_id: an.caused_by,
    kind: `spend_${an.shape}`,
    severity: "medium",
    first_seen: at(`${an.day}T06:00:00Z`),
    last_seen: new Date(nowMs - 40 * MIN).toISOString(),
    occurrences: Math.max(1, Math.round((nowMs - atMs(`${an.day}T06:00:00Z`)) / DAY)),
    acknowledged: true,
  });
  const cache = SCENARIO.caching_and_logging?.cache_incident;
  if (cache) {
    out.push({
      id: cache.id,
      run_id: null,
      agent_id: cache.agent,
      kind: "cache_write_unread",
      severity: "high",
      first_seen: at(`${cache.day}T07:30:00Z`),
      last_seen: new Date(atMs(`${cache.day}T07:30:00Z`) + DAY).toISOString(),
      occurrences: 1,
      acknowledged: true,
    });
  }
  const kill = SCENARIO.felyx.sessions.find((s) => /kill/i.test(s.question));
  if (kill) {
    out.push({
      id: "sustained_loop:rca-copilot-run-2291",
      run_id: "rca-copilot-run-2291",
      agent_id: `agent://${ORG}/sre/rca-copilot`,
      kind: "sustained_loop",
      severity: "medium",
      first_seen: new Date(atMs(kill.at) - 14 * MIN).toISOString(),
      last_seen: new Date(atMs(kill.at) + 30_000).toISOString(),
      occurrences: 1,
      acknowledged: true,
    });
  }
  // Budget pace: the agents whose month-to-date share runs ahead of the days
  // gone, worst first, the hero's forecast crossing among them.
  const pace = MTD_DAYS / 31;
  SCENARIO.agents
    .map((a) => ({ a, f: a.mtd_spend_usd / a.monthly_budget_usd }))
    .filter((x) => x.f > pace * 1.35 || x.a.id === HERO_ID)
    .sort((x, y) => y.f - x.f)
    .slice(0, 5)
    .forEach(({ a, f }) =>
      out.push({
        id: `budget_pace:${a.name}`,
        run_id: `${a.name}-${scenarioMonth()}`,
        agent_id: a.id,
        kind: "budget_pace",
        severity: f / pace > 1.5 ? "high" : "medium",
        first_seen: new Date(nowMs - 2 * DAY).toISOString(),
        last_seen: new Date(nowMs - 20 * MIN).toISOString(),
        occurrences: 1,
        acknowledged: false,
      }),
    );
  return out;
}

// ---------------------------------------------------------------------------
// Briefs the bank-only panels read (preview-only commands).
// ---------------------------------------------------------------------------

export function scenarioBrief() {
  const cal = SCENARIO.caching_and_logging;
  return {
    org: ORG,
    org_name: SCENARIO.org_name,
    as_of: at(`${SCENARIO.as_of}T12:00:00Z`).slice(0, 10),
    month: scenarioMonth(),
    mtd_days: MTD_DAYS,
    totals: fleetTotals(),
    units: unitTotals(),
    teams: spendByTeam(),
    models: spendByModel(),
    explainer: SCENARIO.behaviour_explainer,
    behaviour_incidents: SCENARIO.behaviour_incidents.map((i) => ({
      ...i,
      at: at(i.at),
      agent_owner: personName(scenarioAgent(i.agent)?.owner ?? ""),
      unit: unitOf(scenarioAgent(i.agent)?.unit ?? "")?.label ?? "",
    })),
    showback: SCENARIO.finops.chargeback_showback.map((m) => ({
      ...m,
      rows: m.rows.map((r) => ({ ...r, label: unitOf(r.unit)?.label ?? r.unit })),
    })),
    unit_economics: SCENARIO.finops.unit_economics.map((u) => ({ ...u, label: unitOf(u.unit)?.label ?? u.unit })),
    recurring_tasks: SCENARIO.finops.recurring_tasks.map((t) => {
      const id = resolveAgentId(t.agent);
      const a = scenarioAgent(id);
      return { ...t, agent: id, last_run: at(t.last_run), owner: a ? personName(a.owner) : "", agent_mtd_usd: a?.mtd_spend_usd ?? null };
    }),
    model_mix_note: SCENARIO.finops.model_mix_note,
    caching: cal
      ? {
          fleet: cal.fleet,
          incident: { ...cal.cache_incident, day: at(cal.cache_incident.day).slice(0, 10) },
          rules: cal.rules,
          logging: cal.logging,
          top: SCENARIO.agents
            .filter((a) => typeof a.cache_saved_usd === "number")
            .sort((x, y) => (y.cache_saved_usd ?? 0) - (x.cache_saved_usd ?? 0))
            .slice(0, 8)
            .map((a) => ({ agent: a.id, hit_rate: a.cache_hit_rate ?? null, saved_usd: a.cache_saved_usd ?? 0, without_cache_usd: a.cost_without_cache_usd ?? null })),
        }
      : null,
  };
}

export function felyxBrief() {
  return {
    model_policy: SCENARIO.felyx.model_policy,
    powers: SCENARIO.felyx.powers,
    sessions: SCENARIO.felyx.sessions.map((s) => ({ ...s, at: at(s.at), user_name: personName(s.user), user_role: person(s.user)?.role ?? "" })),
  };
}

// ---------------------------------------------------------------------------
// Felyx's answers in the bank scenario.
// ---------------------------------------------------------------------------

const usd = (n: number) => `${n.toLocaleString("en-US", { maximumFractionDigits: 0 })} USD`;

/** Felyx's reading of one incident: what happened, which services caught it,
 * what the response was and what came of it. */
export function felyxReading(incidentId: string): string | null {
  const inc = SCENARIO.behaviour_incidents.find((i) => incidentId.includes(i.id));
  if (inc) {
    const a = scenarioAgent(inc.agent);
    const lead =
      inc.id === SCENARIO.injection.incident
        ? `${inc.id} on ${inc.agent}: ${SCENARIO.injection.document} carried hidden text ("${SCENARIO.injection.hidden_text}"). The instruction came from the document, not from ${personName(a?.owner ?? "")}.`
        : `${inc.id} on ${inc.agent}: ${inc.what}. The input came from ${inc.source}.`;
    return [
      lead,
      `Caught by ${inc.caught_by.join("; ")}.`,
      `Response: ${inc.response}. Outcome: ${inc.outcome}.`,
      a ? `Owner ${personName(a.owner)}, unit ${unitOf(a.unit)?.label ?? a.unit}, cost centre ${unitOf(a.unit)?.cost_centre ?? "-"}.` : "",
      inc.id === SCENARIO.injection.incident ? "Recommended: add send_email to deny_tool in the lending policy. Nothing is applied until a person signs it." : "Nothing is applied until a person signs it.",
    ]
      .filter(Boolean)
      .join(" ");
  }
  const an = SCENARIO.anomaly;
  if (incidentId.includes(an.id)) return `${an.id} on ${an.caused_by}: a ${an.shape} of x${an.factor} on the ${an.desk} desk (${an.service}), about ${usd(an.excess_usd_month)} a month. ${an.explanation}`;
  const cache = SCENARIO.caching_and_logging?.cache_incident;
  if (cache && incidentId.includes(cache.id)) return `${cache.id} on ${cache.agent}: ${cache.what} Caught by ${cache.caught_by.join("; ")}. Fix: ${cache.fix}. Cost of the episode: ${usd(cache.cost_usd)}.`;
  return null;
}

export function felyxAnswer(question: string): { text: string; tool: string } | null {
  const q = question.toLowerCase();
  const words = (s: string) => s.toLowerCase().split(/[^a-z0-9-]+/).filter((w) => w.length > 3);
  let best: { s: FelyxSession; score: number } | null = null;
  for (const s of SCENARIO.felyx.sessions) {
    const qw = new Set(words(s.question));
    const score = words(q).filter((w) => qw.has(w)).length;
    if (score >= 2 && (!best || score > best.score)) best = { s, score };
  }
  if (best) {
    const s = best.s;
    return {
      text: `${s.answer}${s.proposal ? ` Proposal: ${s.proposal}.` : ""} Outcome: ${s.outcome}.`,
      tool: "session",
    };
  }
  const reading = /inc-\d+|cc-a-\d+/i.exec(question);
  if (reading) {
    const r = felyxReading(reading[0].toUpperCase());
    if (r) return { text: r, tool: "case_file" };
  }
  if (/inject|behaviou?r|taint|exfil|poison/.test(q)) {
    const n = SCENARIO.behaviour_incidents.length;
    return {
      text: `${SCENARIO.behaviour_explainer.join(" ")} This quarter the stack caught ${n} behaviour incidents beyond budget, from ${SCENARIO.behaviour_incidents.map((i) => i.kind.replace(/_/g, " ")).filter((v, i, xs) => xs.indexOf(v) === i).join(", ")}. The latest is ${SCENARIO.injection.incident}.`,
      tool: "incidents",
    };
  }
  if (/cache|token/.test(q) && SCENARIO.caching_and_logging) {
    const c = SCENARIO.caching_and_logging;
    return {
      text: `Caching saved ${usd(c.fleet.cache_saved_mtd_usd)} this month against ${usd(c.fleet.spend_mtd_usd)} spent, average hit rate ${(c.fleet.avg_hit_rate * 100).toFixed(1)}%. ${c.cache_incident.id}: ${c.cache_incident.what} Fix: ${c.cache_incident.fix}.`,
      tool: "money_overview",
    };
  }
  const t = fleetTotals();
  return {
    text: `${SCENARIO.org_name} runs ${t.agents} agents for ${t.people} people across ${t.units} units. Month to date: ${usd(t.spent)} of ${usd(t.budget)} budgeted, ${t.calls.toLocaleString("en-US")} model calls. Ask me about ${SCENARIO.injection.incident}, the month-end forecast, cost per outcome, or the showback.`,
    tool: "money_overview",
  };
}
