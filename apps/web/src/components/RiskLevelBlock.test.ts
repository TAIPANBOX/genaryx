// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { IdryxIdentity, IdryxRiskReport, IdryxRiskRow } from "../identityTypes";
import fullText from "../../../../crates/connectors/tests/fixtures/risk/risk.json?raw";
import partialText from "../../../../crates/connectors/tests/fixtures/risk/risk-partial.json?raw";
import identitiesText from "../../../../crates/connectors/tests/fixtures/risk/identities.json?raw";
import { RISK_LOADING, riskRead, type RiskRead } from "../lib/riskLevel";
import { IdentityList } from "./IdentityList";
import { RiskLevelBlock } from "./RiskLevelBlock";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const full = JSON.parse(fullText) as IdryxRiskReport;
const partial = JSON.parse(partialText) as IdryxRiskReport;
const identities = (JSON.parse(identitiesText) as Partial<IdryxIdentity>[]).map(
  (i) => ({ created: "", last_used: "", runtime: "", owner: "", on_behalf_of: [], permissions: [], remediation: null, rotation: null, privileged: false, events: 0, alerts: 0, ...i }) as IdryxIdentity,
);
const now = Date.parse(full.computed_at) + 180_000;
const A = "agent://acme.example/";
const OLD: RiskRead = { state: "failed", error: { kind: "risk_not_reported", needs: "1.6.0" } };

function dom(html: string): HTMLElement {
  const el = document.createElement("div");
  el.innerHTML = html;
  return el;
}
const block = (name: string, read: RiskRead, nowMs = now) =>
  dom(renderToStaticMarkup(createElement(RiskLevelBlock, { who: { id: A + name, agent: true }, read, nowMs })));
const text = (el: Element | null) => el?.textContent ?? "";
const group = (el: HTMLElement, name: string) => text(el.querySelector(`[data-risk-group="${name}"]`));
/** What the badge says; a question mark leads one that is not a level that stands. */
const says = (el: HTMLElement) => text(badge(el)).replace(/^\? /, "");
const badge = (el: HTMLElement) => el.querySelector("[data-risk]") as HTMLElement;

describe("what an agent's level stands on", () => {
  it("a_critical_level_lists_its_findings_and_the_rule_that_raised_it", () => {
    const el = block("refunds", riskRead(full));
    expect(says(el)).toBe("critical");
    expect(group(el, "reasons")).toMatch(/agent_shadow_tool.*high.*supply.*until the record changes/i);
    expect(group(el, "reasons")).toMatch(/tainted_agent.*high.*behaviour.*until 2027-/i);
    expect(group(el, "compound")).toContain("tainted_agent + agent_shadow_tool");
    expect(text(el)).toContain("Computed by idryx at 2026-12-30 01:36:15 UTC, 3m ago");
  });

  it("a_lower_bound_says_so_and_names_what_did_not_see_the_agent", () => {
    const el = block("scanner", riskRead(full));
    expect(says(el)).toBe("high or above");
    expect(text(el)).toContain("lower bound");
    expect(group(el, "not_observed")).toContain("egress");
  });

  it("a_plane_not_read_says_why_and_which_detectors_could_not_answer", () => {
    const el = block("sleeper", riskRead(partial));
    expect(text(badge(el))).toBe("? unknown");
    expect(text(el)).toContain("not an all-clear");
    expect(group(el, "not_read")).toMatch(/egress.*not read.*no source of it was loaded.*beaconing/);
    expect(group(el, "not_observed")).toContain("spend_firewall");
    expect(group(el, "declared_out")).toMatch(/mcp.*declared out.*shadow_mcp/);
  });

  it("a_plane_read_with_silent_detectors_is_named_beside_a_baseline", () => {
    const el = block("steady", riskRead(full));
    expect(says(el)).toBe("baseline");
    expect(text(el)).toContain("does not say the agent is safe");
    expect(group(el, "partly")).toMatch(/spend_firewall.*mcp_drift, runaway_agent/);
  });

  it("a_claim_of_the_name_is_told_once", () => {
    const el = block("planner", riskRead(full));
    expect(text(el).match(/shadow_ai/g)).toHaveLength(1);
    expect(group(el, "reasons")).toContain("claimed:shadow_ai");
  });

  it("a_stale_document_is_said_to_be_stale", () => {
    const el = block("steady", riskRead(full), now + 7_200_000);
    expect(says(el)).toBe("baseline, stale");
    expect(text(el)).toContain("Stale");
    expect(text(el)).toContain("2h 3m ago");
  });
});

describe("no level is not an all-clear", () => {
  it("unknown_and_a_missing_level_look_like_neither_baseline_nor_green", () => {
    const baseline = badge(block("steady", riskRead(full)));
    expect(baseline.style.borderStyle).not.toBe("dashed");
    const odd = riskRead({ ...full, agents: full.agents.map((r) => ({ ...r, level: "calm" })) });
    const cases: [string, HTMLElement][] = [
      ["unknown", block("sleeper", riskRead(full))],
      ["not listed", block("not-listed", riskRead(full))],
      ["older idryx", block("steady", OLD)],
      ["failed", block("steady", { state: "failed", error: { kind: "unreachable", reason: "refused" } })],
      ["loading", block("steady", RISK_LOADING)],
      ["a level not known here", block("steady", odd)],
      ["stale", block("steady", riskRead(full), now + 7_200_000)],
    ];
    for (const [name, el] of cases) {
      expect(badge(el).style.borderStyle, name).toBe("dashed");
      expect(el.innerHTML, name).not.toMatch(/--mint|--sev-low/);
      if (name !== "stale") expect(says(el), name).not.toContain("baseline");
    }
    expect(baseline.outerHTML).not.toMatch(/--mint|--sev-low/);
  });

  it("an_older_idryx_names_the_version_and_an_unreachable_one_the_failure", () => {
    expect(text(block("steady", OLD))).toContain("idryx 1.6.0 or later");
    expect(text(block("steady", { state: "failed", error: { kind: "unreachable", reason: "refused" } }))).toMatch(/could not be read.*refused/);
    expect(text(block("not-listed", riskRead(full)))).toContain("names no level for this agent");
  });
});

describe("a producer's text in the block", () => {
  it("hostile_text_is_drawn_as_text_and_cut", () => {
    const evil = "<img src=x onerror=alert(1)>\u202e";
    const finding = { detector: evil, severity: evil, class: evil, until: evil, findings: 2 };
    const row: IdryxRiskRow = {
      ...full.agents[0], agent: A + "steady", level: evil,
      reasons: Array.from({ length: 500 }, () => finding),
      compound: [evil, evil], not_read: [evil], not_observed: ["z".repeat(50_000)], declared_out: [evil],
      notes: [finding], claimed: [finding], context: { ...full.agents[0].context, attestation: evil },
    };
    const el = block("steady", riskRead({ ...full, computed_at: evil, planes: [{ plane: evil, state: evil, why: [evil], silent: [evil] }], agents: [row] }));
    expect(el.querySelector("img")).toBeNull();
    expect(el.innerHTML).not.toContain("\u202e");
    expect(text(el)).toContain("<img src=x onerror=alert(1)>");
    expect(group(el, "reasons")).toContain("and 468 more");
    expect(text(el).length).toBeLessThan(20_000);
  });
});

describe("the identities table", () => {
  async function table(read: RiskRead) {
    const host = document.createElement("div");
    const root = createRoot(host);
    await act(async () => root.render(createElement(IdentityList, { identities, risk: read, nowMs: now, onOpenAgent: () => {} })));
    const names = () => Array.from(host.querySelectorAll("[data-identity]")).map((r) => r.getAttribute("data-identity")!.replace(A, ""));
    const click = async (label: RegExp) => {
      const b = Array.from(host.querySelectorAll("button")).find((x) => label.test(x.textContent ?? ""));
      expect(b, String(label)).toBeDefined();
      await act(async () => b!.click());
    };
    return { host, names, click };
  }

  it("the_table_sorts_the_worst_level_first_and_back", async () => {
    const t = await table(riskRead(full));
    const before = t.names();
    await t.click(/^risk/i);
    expect(t.names().slice(0, 2)).toEqual(["refunds", "scanner"]);
    expect(t.names().indexOf("steady")).toBeGreaterThan(t.names().indexOf("sleeper"));
    await t.click(/^risk/i);
    expect(t.names()).toEqual(before);
  });

  it("the_table_narrows_to_a_level_and_says_how_many_have_it", async () => {
    const t = await table(riskRead(full));
    await t.click(/^unknown 2$/);
    expect(t.names().sort()).toEqual(["planner", "sleeper"]);
    await t.click(/^critical 1$/);
    expect(t.names()).toHaveLength(3);
  });

  it("the_table_against_an_older_idryx_keeps_every_row_and_names_the_version", async () => {
    const t = await table(OLD);
    expect(t.names()).toHaveLength(identities.length);
    expect(t.host.textContent).toContain("idryx 1.6.0 or later");
    expect(t.host.textContent).not.toContain("baseline");
  });
});
