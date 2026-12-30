import { describe, expect, it } from "vitest";
import type { Approval } from "../policyTypes";
import { approvalLinkFrom, approvalLinkNotice } from "./approvalLink";

const at = (pathname: string, hash = "") => approvalLinkFrom({ pathname, hash });

function approval(over: Partial<Approval> = {}): Approval {
  return {
    approval_id: "ap_7f",
    agent_id: "agent://acme.example/payer",
    run_id: "run-1",
    requested_at: "2026-12-30T10:00:00Z",
    decided_at: null,
    decided_by: null,
    decision: null,
    pending: true,
    tool_names: ["pay"],
    est_cost_usd: null,
    reason: null,
    on_behalf_of: null,
    policy_version: null,
    org: null,
    model: null,
    tool_call: null,
    hold_kind: null,
    identity_source: null,
    ...over,
  };
}
const decided = (decision: string, by: string | null = null) =>
  approval({ pending: false, decision, decided_by: by, decided_at: "2026-12-30T10:05:00Z" });
const says = (list: Approval[] | null, role: "viewer" | "approver" | null = "approver", failed = false) =>
  approvalLinkNotice({ id: "ap_7f" }, list, failed, role);

describe("the address of an approval", () => {
  it("the_address_tokenfuse_gives_names_one_approval", () => {
    expect(at("/approvals/ap_7f")).toEqual({ id: "ap_7f" });
    expect(at("/approvals/ap_7f/")).toEqual({ id: "ap_7f" });
    expect(at(`/approvals/${"a".repeat(64)}`)).toEqual({ id: "a".repeat(64) });
    // A static deployment has no such file, so it takes the fragment.
    expect(at("/demo/", "#/approvals/ap_7f")).toEqual({ id: "ap_7f" });
    expect(at("/approvals/ap_1", "#/approvals/ap_2")).toEqual({ id: "ap_1" });
  });

  it("an_id_of_another_shape_is_never_carried_on", () => {
    const bad = [
      "a".repeat(65),
      "",
      "ap_7f/decide",
      "../policies",
      "..%2Fpolicies",
      "ap%5F7f",
      "<img src=x>",
      "%3Cimg%20src=x%3E",
      "ap 7f",
      "ap_7f\n",
      "ap_7f?x=1",
      "https://evil.example",
    ];
    for (const id of bad) expect(at(`/approvals/${id}`), id).toEqual({ id: null });
  });

  it("no_other_address_is_an_approval", () => {
    for (const path of ["/", "/approvals", "/approval/ap_7f", "/i/approval_requested:run-1", "//evil.example/approvals/ap_7f"]) {
      expect(at(path), path).toBeNull();
    }
  });
});

describe("what the page says about it", () => {
  it("a_waiting_approval_is_decided_on_its_row_and_not_by_the_address", () => {
    expect(says([approval()])).toMatch(/ap_7f.*waits for a decision.*address decides nothing/i);
  });

  it("a_viewer_is_told_that_the_role_cannot_decide", () => {
    expect(says([approval()], "viewer")).toMatch(/waits for a decision.*viewer.*cannot decide/i);
    expect(says([approval()], "approver")).not.toMatch(/cannot decide/i);
    // No session to read a role from: nothing is claimed about it.
    expect(says([approval()], null)).not.toMatch(/role/i);
  });

  it("a_closed_approval_says_how_it_was_closed", () => {
    expect(says([decided("grant", "user://acme/ann")])).toMatch(/no longer waits.*granted by user:\/\/acme\/ann.*2026-12-30/i);
    expect(says([decided("deny", "user://acme/ann")])).toMatch(/no longer waits.*denied by user:\/\/acme\/ann/i);
    expect(says([decided("expired")])).toMatch(/no longer waits.*expired, nobody decided in time/i);
    expect(says([decided("withdrawn")])).toMatch(/no longer waits.*withdrawn by the agent/i);
    expect(says([decided("vetoed")])).toMatch(/no longer waits.*closed \(vetoed\)/i);
    for (const d of ["expired", "withdrawn", "vetoed"]) expect(says([decided(d)]), d).not.toMatch(/granted|denied/i);
  });

  it("an_unknown_approval_is_said_to_be_unknown_and_nothing_is_guessed", () => {
    const text = says([approval({ approval_id: "ap_8" })]);
    expect(text).toMatch(/lists no approval ap_7f/i);
    expect(text).not.toMatch(/expired|decided|deleted|ap_8/i);
  });

  it("a_list_that_was_not_read_says_nothing_about_the_approval", () => {
    expect(says(null)).toMatch(/reading/i);
    expect(says(null, "approver", true)).toMatch(/could not be read/i);
    for (const failed of [true, false]) expect(says(null, "approver", failed)).not.toMatch(/lists no|waits/i);
  });

  it("an_address_with_no_usable_id_says_so_and_does_not_repeat_it", () => {
    const text = approvalLinkNotice({ id: null }, [approval()], false, "approver");
    expect(text).toMatch(/does not name an approval/i);
    expect(text).toMatch(/nothing was looked up/i);
  });

  it("who_decided_is_written_out_and_cut", () => {
    const text = says([decided("grant", `ann\u202e${"x".repeat(5000)}`)]);
    expect(text).not.toContain("\u202e");
    expect(text.length).toBeLessThan(600);
  });
});
