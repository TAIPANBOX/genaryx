import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

import scenario from "../demo/meridian-bank.scenario.json";

// The bank scenario is chosen by build-time env, read once when the mock
// module loads, so every case here loads a fresh copy of the module with the
// variable set (and the last case one without it).

type Mock = typeof import("./mockPreview");
type Run = { run_id: string; agent_id: string; unit: string; spent_usd: number; budget_usd: number | null; calls: number; killed: boolean };

const S = scenario as unknown as {
  as_of: string;
  units: { id: string; label: string; cost_centre: string; monthly_ai_budget_usd: number; mtd_spend_usd: number }[];
  people: { handle: string; name: string }[];
  agents: { id: string; unit: string; owner: string; mtd_spend_usd: number; calls_mtd: number; monthly_budget_usd: number; per_run_cap_usd: number }[];
  hero: { id: string; lifecycle: { ts: string }[] };
  injection: { incident: string; run: string; steps: { source: string }[] };
  anomaly: { id: string };
  behaviour_incidents: { id: string; agent: string }[];
  felyx: { sessions: { question: string }[] };
  finops: { recurring_tasks: unknown[] };
  caching_and_logging: { cache_incident: { id: string } };
};

const cents = (n: number) => Math.round(n * 100);
const HERO = S.hero.id;

let mock: Mock;

beforeAll(async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(`${S.as_of}T15:00:00Z`));
  vi.stubEnv("VITE_GENARYX_MOCK", "1");
  vi.stubEnv("VITE_GENARYX_SCENARIO", "meridian-bank");
  vi.resetModules();
  mock = await import("./mockPreview");
});

afterAll(() => {
  vi.unstubAllEnvs();
  vi.useRealTimers();
});

describe("the meridian-bank scenario wires the scenario file into every plane", () => {
  it("the_fleet_is_the_scenario_fleet", () => {
    expect(mock.FLEET.map((a) => a.id).sort()).toEqual(S.agents.map((a) => a.id).sort());
  });

  it("every_agent_spends_its_scenario_figure_across_its_runs", async () => {
    const runs = await mock.mockInvoke<Run[]>("money_runs");
    for (const a of S.agents) {
      const mine = runs.filter((r) => r.agent_id === a.id);
      expect(mine.length, a.id).toBeGreaterThan(0);
      expect(cents(mine.reduce((s, r) => s + r.spent_usd, 0)), a.id).toBe(cents(a.mtd_spend_usd));
      expect(mine.reduce((s, r) => s + r.calls, 0), a.id).toBe(a.calls_mtd);
    }
    expect(runs.every((r) => S.agents.some((a) => a.id === r.agent_id))).toBe(true);
  });

  it("unit_totals_reconcile_with_the_scenario_and_the_runs", async () => {
    const units = await mock.mockInvoke<{ units: { unit: string; month_spent_usd: number; cap_usd: number }[] }>("money_units");
    for (const u of S.units) {
      const row = units.units.find((x) => x.unit === u.id);
      expect(row, u.id).toBeDefined();
      expect(cents(row!.month_spent_usd)).toBe(cents(u.mtd_spend_usd));
      expect(row!.cap_usd).toBe(u.monthly_ai_budget_usd);
    }
    expect(units.units).toHaveLength(S.units.length);
    const overview = await mock.mockInvoke<{ total_spent_usd: number }>("money_overview");
    expect(cents(overview.total_spent_usd)).toBe(cents(S.units.reduce((s, u) => s + u.mtd_spend_usd, 0)));
    const owners = await mock.mockInvoke<{ spent_usd: number }[]>("money_owners");
    expect(cents(owners.reduce((s, o) => s + o.spent_usd, 0))).toBe(cents(overview.total_spent_usd));
  });

  it("the_hero_card_tells_the_story", async () => {
    const rec = await mock.mockInvoke<{
      owner: string;
      budgetUsd: number;
      spentUsd: number;
      history: { ts: string; kind: string }[];
      bank: { costCentre: string; unitLabel: string; monthlyBudgetUsd: number; ownerName: string; denied: string[] };
    }>("agent_record", { agent_id: HERO });
    expect(rec.owner).toBe("r.okafor");
    expect(rec.bank.ownerName).toBe("Rachel Okafor");
    expect(rec.bank.unitLabel).toBe("Credit Risk");
    expect(rec.bank.costCentre).toBe("CC-4400");
    expect(rec.bank.monthlyBudgetUsd).toBe(18500);
    expect(rec.budgetUsd).toBe(3.2);
    expect(rec.bank.denied.join(" ")).toMatch(/loan_decision_write/);
    expect(rec.history.map((h) => h.ts)).toEqual(S.hero.lifecycle.map((e) => new Date(e.ts).toISOString()));
    const runs = (await mock.mockInvoke<Run[]>("money_runs")).filter((r) => r.agent_id === HERO);
    expect(runs[0].budget_usd).toBe(18500);
    expect(runs.some((r) => r.run_id === S.injection.run)).toBe(true);
    const slice = await mock.mockInvoke<{ parents: { id: string }[] }>("agent_slice", { agent_id: HERO });
    expect(slice.parents.map((p) => p.id)).toContain("user://meridian.io/r.okafor");
  });

  it("every_behaviour_incident_and_both_anomalies_are_incidents_and_on_the_bus", async () => {
    const incidents = await mock.mockInvoke<{ id: string }[]>("money_incidents");
    for (const inc of S.behaviour_incidents) expect(incidents.map((i) => i.id)).toContain(inc.id);
    expect(incidents.map((i) => i.id)).toContain(S.anomaly.id);
    expect(incidents.map((i) => i.id)).toContain(S.caching_and_logging.cache_incident.id);
    const bus = await mock.mockInvoke<{ run_id: string | null; source: string; data: { incident?: string } | null }[]>("recent_events", { limit: 60 });
    const steps = bus.filter((e) => e.run_id === S.injection.run);
    // trailryx reads the bus, Felyx and the console only view it: their steps stay in the incident text.
    const writers = S.injection.steps.filter((s) => !["trailryx", "felyx", "genaryx"].includes(s.source));
    expect(steps.map((e) => e.source).sort()).toEqual(writers.map((s) => s.source).sort());
    for (const inc of S.behaviour_incidents) expect(bus.some((e) => e.data?.incident === inc.id), inc.id).toBe(true);
    const heroEvents = await mock.mockInvoke<{ data: { incident?: string } | null }[]>("agent_events", { agent_id: HERO, limit: 50 });
    expect(heroEvents.some((e) => e.data?.incident === S.injection.incident)).toBe(true);
  });

  it("every_bank_bus_event_is_a_type_its_source_writes_per_spec_6_2", async () => {
    // agent-passport SPEC.md 6.2, the registry of what each producer writes today.
    const REGISTRY: Record<string, string[]> = {
      tokenfuse: ["budget_exhausted", "sustained_loop", "spend_spike", "fanout_explosion", "breaker_tripped", "dlp_block", "taint_block", "mcp_drift", "identity_mismatch", "tool_call", "budget_threshold", "run_killed", "unit_cap_exceeded", "policy_deny", "dependency_failed", "taint_shadow", "taint_raised", "taint_cleared", "breaker_shadow", "run_stalled", "call_retained", "retained_closed", "dlp_shadow", "rate_limited", "price_fallback"],
      engram: ["memory_written", "reflection_run", "contradiction_found", "memory_forgotten"],
      idryx: ["identity_finding"],
      qryx: ["crypto_finding", "crypto_drift", "policy_violation", "evidence_signed"],
      wardryx: ["policy_allow", "policy_deny", "approval_requested", "approval_granted", "approval_denied", "approval_timeout", "approval_unanswered", "approval_expired", "approval_withdrawn", "policy_updated", "agent_assertion_refused", "identity_mismatch"],
      verdryx: ["eval_run", "quality_score", "quality_drift", "slo_burn"],
      mockryx: ["sim_run", "sim_finding", "blast_radius_measured"],
      console: ["console_command"],
      heraldyx: ["alert_sent"],
      vouchryx: ["delegation_issued", "delegation_denied", "delegation_revoked"],
      scopyx: ["web_fetch", "web_blocked"],
      costcrew: ["spend_spike", "budget_threshold", "anomaly_triaged", "anomaly_explained", "anomaly_accepted", "anomaly_dismissed", "budgets_set", "forecast_frozen", "explainer_published", "sprint_planned", "agent_hired", "agent_rebriefed", "agent_removed", "agent_transferred", "agent_state_changed", "generated_estate_replaced", "option_refused", "option_applied", "decision_requested", "cadence_set", "crew_ran", "plan_asked", "anomaly_hinted"],
      typryx: ["typed_answer", "typed_unanswered", "typed_refused", "calibration_drift"],
      "agent-conform": ["chain_broken", "chain_unchained", "chain_restarted"],
      keyryx: ["witness_stream_rewritten", "witness_stream_truncated", "witness_chain_restarted", "witness_checkpoint_invalid", "witness_checkpoint_unsigned", "witness_root_missing", "witness_root_equivocated", "key_rotated", "key_revoked"],
    };
    const bank = await import("../demo/meridianBank");
    const bus = await mock.mockInvoke<{ source: string; type: string }[]>("recent_events", { limit: 5000 });
    const invented = [...bank.allStoryEvents(), ...bus]
      .filter((e) => !(REGISTRY[e.source] ?? []).includes(e.type))
      .map((e) => `${e.source}/${e.type}`);
    expect([...new Set(invented)]).toEqual([]);
  });

  it("felyx_answers_from_its_sessions_and_reads_the_injection_case", async () => {
    const sessions = await mock.mockInvoke<{ sessions: unknown[] }>("copilot_sessions");
    expect(sessions.sessions).toHaveLength(S.felyx.sessions.length);
    const ans = await mock.mockInvoke<{ text: string }>("copilot_ask", { question: S.felyx.sessions[1].question });
    expect(ans.text).toMatch(/Credit Risk/);
    const explain = await mock.mockInvoke<{ text: string }>("copilot_explain", { incident_id: S.injection.incident });
    expect(explain.text).toMatch(/payslip/);
  });

  it("no_tab_command_answers_empty", async () => {
    const lists = [
      "money_runs", "money_incidents", "money_owners", "policy_list_approvals", "policy_list_policies",
      "identity_list_identities", "identity_list_alerts", "identity_list_remediations", "identity_rescan",
      "quality_list_run_summaries", "quality_list_baselines", "recent_events", "run_events",
    ];
    for (const c of lists) expect((await mock.mockInvoke<unknown[]>(c)).length, c).toBeGreaterThan(0);
    const objects: [string, (v: Record<string, unknown>) => boolean][] = [
      ["money_units", (v) => (v.units as unknown[]).length > 0],
      ["money_gateways", (v) => (v.gateways as unknown[]).length > 0],
      ["egress_recent", (v) => (v.rows as unknown[]).length > 0],
      ["notifications_sent", (v) => (v.records as unknown[]).length > 0],
      ["record_status", (v) => (v.seal as { records: number }).records > 0],
      ["routines_status", (v) => (v.routines as unknown[]).length >= S.finops.recurring_tasks.length],
      ["onboard_status", (v) => (v.passports as unknown[]).length > 0],
      ["memory_stats", (v) => (v.facts_total as number) > 0],
      ["lifecycle_blocks", (v) => Array.isArray(v.agents)],
      ["scenario_brief", (v) => (v.units as unknown[]).length === S.units.length],
      ["stats_counts", (v) => (v.agents as unknown[]).length >= S.agents.length],
      ["credentials_keys", (v) => (v.keys as unknown[]).length > 0],
    ];
    for (const [c, ok] of objects) expect(ok(await mock.mockInvoke<Record<string, unknown>>(c)), c).toBe(true);
    const recall = await mock.mockInvoke<{ id: string }[]>("memory_recall", { query: "control", limit: 10 });
    expect(recall.length).toBeGreaterThan(0);
    await expect(mock.mockInvoke("memory_why", { memory_id: recall[0].id })).resolves.toBeTruthy();
    await expect(mock.mockInvoke("memory_forget", { memory_id: recall[0].id })).resolves.toMatchObject({ deleted: false });
  });
});

describe("stops follow enforcement", () => {
  it("no_agent_is_stopped_before_its_policy_began_to_decide", async () => {
    const hero = await mock.mockInvoke<{ history: { kind: string; ts: string }[] }>("agent_record", { agent_id: HERO });
    const heroLive = hero.history.find((h) => h.kind === "live")!.ts;
    const fileLive = (scenario as unknown as { hero: { lifecycle: { kind: string; ts: string }[] } }).hero.lifecycle.find((e) => e.kind === "live")!.ts;
    expect(Date.parse(heroLive)).toBe(Date.parse(fileLive));
    for (const a of mock.FLEET) {
      const live = a.history.find((h) => h.kind === "live");
      const stops = await mock.mockInvoke<{ entries: { ts: string; type_: string }[] }>("agent_stops", { agent_id: a.id });
      // Still in its shadow week: priced and checked, nothing refused.
      if (!live) {
        expect(stops.entries, a.id).toEqual([]);
        continue;
      }
      for (const e of stops.entries) expect(e.ts >= live!.ts, `${a.id} ${e.type_} at ${e.ts} before ${live!.ts}`).toBe(true);
    }
    const heroStops = await mock.mockInvoke<{ entries: { ts: string; type_: string; reason: string }[] }>("agent_stops", { agent_id: HERO });
    expect(heroStops.entries.some((e) => e.type_ === "approval_requested" && e.reason.startsWith("INC-2291") && e.ts.startsWith("2026-12-09"))).toBe(true);
  });
});

describe("without the variable the default demo is what it was", () => {
  it("the_default_fleet_is_the_four_unit_estate", async () => {
    vi.unstubAllEnvs();
    vi.stubEnv("VITE_GENARYX_MOCK", "1");
    vi.resetModules();
    const plain = await import("./mockPreview");
    expect(plain.FLEET.some((a) => a.id === HERO)).toBe(false);
    expect(plain.FLEET.some((a) => a.id === "agent://meridian.io/sre/rca-copilot")).toBe(true);
    expect(await plain.mockInvoke("scenario_brief")).toBeNull();
    expect(await plain.mockInvoke("copilot_sessions")).toBeNull();
  });
});
