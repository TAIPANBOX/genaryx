import { describe, expect, it } from "vitest";
import fullText from "../../../../crates/connectors/tests/fixtures/risk/risk.json?raw";
import type { IdryxAlert, IdryxRiskReport } from "../identityTypes";
import type { Approval } from "../policyTypes";
import { approvalLinkFrom } from "./approvalLink";
import { mockInvoke } from "./mockPreview";

const real = JSON.parse(fullText) as IdryxRiskReport;

/** The published preview shows the level a visitor will meet on a box, so its
 * document has the keys of a real one and keeps the same promises. */
describe("the preview's risk document", () => {
  it("the_preview_answers_in_the_shape_idryx_serves", async () => {
    const mock = await mockInvoke<IdryxRiskReport>("identity_risk");
    expect(mock.schema).toBe(real.schema);
    expect(Object.keys(mock.agents[0]).sort()).toEqual(Object.keys(real.agents[0]).sort());
    const reasons = mock.agents.flatMap((a) => [...a.reasons, ...a.notes]);
    expect(Object.keys(reasons[0]).sort()).toEqual(Object.keys(real.agents[0].reasons[0]).sort());
    expect(new Set(mock.agents.map((a) => a.agent)).size).toBe(mock.agents.length);
  });

  it("the_preview_calls_no_agent_baseline_over_an_alert_it_shows", async () => {
    const mock = await mockInvoke<IdryxRiskReport>("identity_risk");
    const alerts = await mockInvoke<IdryxAlert[]>("identity_list_alerts");
    const loud = new Set(alerts.filter((a) => ["critical", "high", "medium"].includes(a.severity)).map((a) => a.identity));
    const levels = new Set(mock.agents.map((a) => a.level));
    for (const level of ["high", "elevated", "unknown", "baseline"]) expect(levels, level).toContain(level);
    for (const a of mock.agents.filter((x) => x.level === "baseline")) {
      expect(loud.has(a.agent), a.agent).toBe(false);
      expect([...a.reasons, ...a.not_read, ...a.not_observed]).toEqual([]);
      expect(a.at_least).toBe(false);
    }
  });
});

describe("the preview's approvals", () => {
  it("every_approval_of_the_preview_has_an_address", async () => {
    const approvals = await mockInvoke<Approval[]>("policy_list_approvals");
    expect(approvals.length).toBeGreaterThan(0);
    for (const { approval_id } of approvals) {
      expect(approvalLinkFrom({ pathname: `/approvals/${approval_id}`, hash: "" }), approval_id).toEqual({ id: approval_id });
    }
  });
});
