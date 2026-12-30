import { beforeEach, describe, expect, it, vi } from "vitest";
import type { IdentityError, IdryxIdentity, IdryxRiskReport, IdryxRiskRow } from "../identityTypes";
// What the real `idryx serve` answered: crates/connectors/tests/fixtures/risk/SOURCE.
import fullText from "../../../../crates/connectors/tests/fixtures/risk/risk.json?raw";
import partialText from "../../../../crates/connectors/tests/fixtures/risk/risk-partial.json?raw";
import identitiesText from "../../../../crates/connectors/tests/fixtures/risk/identities.json?raw";
import { toCsv } from "./download";
import { IDENTITY_COLUMNS, identityExportMeta, identityExportRows } from "./identityExport";
import { fetchRisk } from "./identity";
import { RISK_LOADING, bounded, readRisk, riskAge, riskFailure, riskMark, riskRead, worstFirst, type RiskRead } from "./riskLevel";

vi.mock("./identity", async (real) => ({ ...(await real<typeof import("./identity")>()), fetchRisk: vi.fn() }));

const full = JSON.parse(fullText) as IdryxRiskReport;
const partial = JSON.parse(partialText) as IdryxRiskReport;
const identities = (JSON.parse(identitiesText) as Partial<IdryxIdentity>[]).map(
  (i) => ({ created: "", last_used: "", runtime: "", owner: "", on_behalf_of: [], permissions: [], remediation: null, rotation: null, privileged: false, events: 0, alerts: 0, ...i }) as IdryxIdentity,
);
const at = Date.parse(full.computed_at);
const A = "agent://acme.example/";
const agent = (name: string) => ({ id: A + name, agent: true });
const failed = (error: IdentityError): RiskRead => ({ state: "failed", error });
const OLD = failed({ kind: "risk_not_reported", needs: "1.6.0" });
const DOWN = failed({ kind: "idryx", status: null, message: "could not reach idryx: refused" });

function changed(name: string, over: Partial<IdryxRiskRow>): RiskRead {
  return riskRead({ ...full, agents: full.agents.map((r) => (r.agent === A + name ? { ...r, ...over } : r)) });
}

describe("the level a console shows is the one idryx gave", () => {
  it("each_level_is_drawn_as_idryx_gave_it", () => {
    const got = ["refunds", "scanner", "reporter", "planner", "sleeper", "steady"].map((n) => riskMark(agent(n), riskRead(full), at).label);
    expect(got).toEqual(["critical", "high or above", "elevated", "unknown", "unknown", "baseline"]);
  });

  it("an_agent_with_no_row_is_not_reported_never_baseline", () => {
    const mark = riskMark(agent("nobody-listed-me"), riskRead(full), at);
    expect(mark).toMatchObject({ key: "not_reported", label: "not reported" });
    expect(mark.means).not.toContain("No rule fired");
  });

  it("a_level_this_console_does_not_know_never_reads_as_an_all_clear", () => {
    for (const level of ["catastrophic", "", "Baseline", "baseline ", "constructor", "__proto__"]) {
      const mark = riskMark(agent("refunds"), changed("refunds", { level }), at);
      expect(mark.key, level).toBe("other");
      expect(mark.label, level).not.toBe("baseline");
      expect(mark.means, level).toContain("Read it as unknown");
    }
  });

  it("a_read_that_failed_or_did_not_end_is_not_a_level", () => {
    expect(riskMark(agent("steady"), RISK_LOADING, at).key).toBe("loading");
    expect(riskMark(agent("steady"), DOWN, at)).toMatchObject({ key: "not_read", label: "not read" });
    expect(riskMark(agent("steady"), OLD, at)).toMatchObject({ key: "not_reported", label: "not reported" });
  });

  it("a_person_a_server_and_a_claim_have_no_level_to_report", () => {
    const none = identities.filter((i) => !i.agent).map((i) => riskMark({ id: i.id, agent: false }, riskRead(full), at).key);
    expect(none.length).toBeGreaterThan(3);
    expect(new Set(none)).toEqual(new Set(["none"]));
  });
});

describe("a failure names itself", () => {
  it("an_older_idryx_is_told_which_version_is_needed", () => {
    expect(riskFailure(OLD)).toContain("idryx 1.6.0 or later");
    expect(riskFailure(riskRead(full))).toBeNull();
    expect(riskFailure(RISK_LOADING)).toBeNull();
  });

  it("an_unreachable_idryx_is_an_error_and_not_no_risk", () => {
    expect(riskFailure(DOWN)).toMatch(/could not be read.*could not reach idryx: refused/);
    const page = riskFailure(failed({ kind: "idryx", status: 500, message: `\u202e${"x".repeat(9_000)}` })) ?? "";
    expect(page).not.toContain("\u202e");
    expect(page.length).toBeLessThan(500);
  });

  it("reading_never_throws_and_keeps_the_failure", async () => {
    vi.mocked(fetchRisk).mockRejectedValueOnce({ kind: "no_environment" });
    expect(await readRisk()).toEqual({ state: "failed", error: { kind: "no_environment" } });
    vi.mocked(fetchRisk).mockResolvedValueOnce(full);
    expect((await readRisk()).state).toBe("read");
  });
});

describe("how old the levels are", () => {
  it("the_age_of_the_document_is_told_and_an_old_one_is_stale", () => {
    expect(riskAge(full.computed_at, at + 40_000)).toEqual({ text: "less than a minute ago", stale: false });
    expect(riskAge(full.computed_at, at + 5 * 60_000)).toEqual({ text: "5m ago", stale: false });
    expect(riskAge(full.computed_at, at + 61 * 60_000)).toEqual({ text: "1h 1m ago", stale: true });
    expect(riskAge(full.computed_at, at + 50 * 3_600_000)).toEqual({ text: "2d 2h ago", stale: true });
  });

  it("a_time_that_cannot_be_read_or_lies_ahead_vouches_for_nothing", () => {
    for (const time of ["", "yesterday", "2026-99-99T00:00:00Z"]) expect(riskAge(time, at).stale, time).toBe(true);
    expect(riskAge(full.computed_at, at - 60_000).stale).toBe(false);
    expect(riskAge(full.computed_at, at - 3_600_000)).toMatchObject({ stale: true, text: expect.stringContaining("ahead of this clock") });
  });

  it("a_stale_baseline_says_so_on_its_badge", () => {
    expect(riskMark(agent("steady"), riskRead(full), at + 7_200_000)).toMatchObject({ key: "baseline", label: "baseline, stale", stale: true });
  });
});

describe("the order of the table", () => {
  it("worst_first_and_what_is_not_known_stands_above_baseline", () => {
    const keys = ["none", "baseline", "unknown", "not_reported", "not_read", "elevated", "other", "critical", "high"] as const;
    expect(worstFirst(keys, (k) => k)).toEqual(["other", "critical", "high", "elevated", "not_read", "not_reported", "unknown", "baseline", "none"]);
  });

  it("rows_of_one_level_keep_the_order_they_came_in", () => {
    const rows = [{ n: 1, k: "high" }, { n: 2, k: "critical" }, { n: 3, k: "high" }] as const;
    expect(worstFirst(rows, (r) => r.k).map((r) => r.n)).toEqual([2, 1, 3]);
  });
});

describe("text a producer chose", () => {
  it("is_written_out_and_cut_with_its_length", () => {
    expect(bounded("a\u202eb\n")).toBe("a\\u{202e}b\\u{a}");
    const long = bounded("y".repeat(10_000));
    expect(long.length).toBeLessThan(260);
    expect(long).toContain("10000 characters");
  });
});

describe("the identities export carries the level", () => {
  const META = { environment: "e", takenAt: new Date(at + 60_000).toISOString(), snapshotAt: null, rescanAt: null };
  const row = (name: string, read: RiskRead) => identityExportRows(identities.filter((i) => i.id === A + name), read)[0];
  const caveats = (read: RiskRead, takenAt = META.takenAt) => {
    const meta = identityExportMeta({ ...META, takenAt, identities, risk: read });
    return [...(meta.windows ?? []), ...(meta.caveats ?? [])].join("\n");
  };

  it("an_export_carries_the_level_with_what_it_stands_on", () => {
    expect(row("refunds", riskRead(full))).toMatchObject({
      risk_level: "critical",
      risk_at_least: false,
      risk_reasons: "agent_shadow_tool:high; tainted_agent:high",
      risk_compound: "tainted_agent; agent_shadow_tool",
      risk_not_read: null,
      risk_computed_at: full.computed_at,
    });
    expect(row("scanner", riskRead(full))).toMatchObject({ risk_level: "high", risk_at_least: true, risk_not_observed: "egress" });
    expect(row("sleeper", riskRead(partial))).toMatchObject({ risk_level: "unknown", risk_not_read: "egress", risk_declared_out: "mcp" });
    expect(row("planner", riskRead(full)).risk_reasons).toContain("claimed:shadow_ai:medium");
  });

  it("an_export_never_writes_a_level_that_was_not_read", () => {
    const without = riskRead({ ...full, agents: [] });
    for (const [read, word] of [[without, "not reported"], [OLD, "not reported"], [DOWN, "not read"], [RISK_LOADING, "not read"]] as const) {
      expect(row("steady", read)).toMatchObject({ risk_level: word, risk_at_least: null, risk_reasons: null, risk_computed_at: null });
    }
    const person = identityExportRows(identities.filter((i) => i.id === "ann@acme.example"), riskRead(full))[0];
    expect(person.risk_level).toBeNull();
  });

  it("an_export_says_when_the_levels_were_computed_or_why_there_are_none", () => {
    expect(caveats(riskRead(full))).toContain(`computed by idryx at ${full.computed_at}`);
    expect(caveats(riskRead(full))).not.toContain("stale");
    expect(caveats(riskRead(full), new Date(at + 7_200_000).toISOString())).toContain("stale");
    expect(caveats(OLD)).toContain("idryx 1.6.0 or later");
    expect(caveats(DOWN)).toContain("could not be read");
  });

  it("a_level_in_a_saved_file_cannot_start_a_formula_or_a_line", () => {
    const read = changed("steady", { level: '=HYPERLINK("x")\n', reasons: [{ detector: "=cmd", severity: "high", class: "reach", until: "record", findings: 1 }] });
    const saved = row("steady", read);
    expect(saved.risk_level).toMatch(/^unrecognised level "/);
    expect(saved.risk_reasons).toMatch(/^"=cmd"/);
    const csv = toCsv(IDENTITY_COLUMNS, [saved], identityExportMeta({ ...META, identities, risk: read }));
    expect(csv.trimEnd().split("\n").pop()).toContain("HYPERLINK");
  });
});

beforeEach(() => vi.mocked(fetchRisk).mockReset());
