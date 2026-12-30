import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { IdentityList } from "../components/IdentityList";
import { MemoryRecall } from "../components/MemoryRecall";
import type { IdryxDelegationChain, IdryxIdentity } from "../identityTypes";
import { buildAccessRows } from "./access";
import { SCREEN_LIMITS, delegationText, identityTypeLabel, sourceLabel } from "./delegationChains";
import { identityExportRows } from "./identityExport";
import { RISK_LOADING } from "./riskLevel";

const ANN = "user://acme/ann";
const LEAD = "agent://acme/lead";
const BUS = { source: "tokenfuse", stream: "tokenfuse.ndjson", undeclared: false, shown: "tokenfuse" };
const AGENTS = { source: "agents", stream: "", undeclared: false, shown: "agents" };

const chain = (from: typeof BUS, ...principals: string[]): IdryxDelegationChain => ({ ...from, principals });

function identity(over: Partial<IdryxIdentity> = {}): IdryxIdentity {
  return {
    id: "agent://acme/planner",
    type: "agent",
    privileged: false,
    source: "agents",
    owner: "ops",
    created: "",
    last_used: "",
    runtime: "",
    on_behalf_of: [],
    permissions: [],
    remediation: null,
    rotation: null,
    events: 0,
    alerts: 0,
    ...over,
  };
}

/** The text a person reads, with React's escaping undone. */
const page = (i: IdryxIdentity) =>
  renderToStaticMarkup(createElement(IdentityList, { identities: [i], risk: RISK_LOADING, nowMs: 0, onOpenAgent: () => {} }))
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"');

describe("who an identity acts for", () => {
  it("each_source_draws_its_own_delegation_chain", () => {
    const i = identity({
      on_behalf_of: ["role:deploy", ANN, LEAD],
      on_behalf_of_by_source: [chain(AGENTS, "role:deploy"), chain(BUS, ANN, LEAD)],
    });
    const want = `role:deploy (agents); ${ANN} -> ${LEAD} (tokenfuse)`;
    expect(delegationText(i)).toBe(want);
    expect(page(i)).toContain(want);
    expect(page(i)).not.toContain("role:deploy ->");
    expect(identityExportRows([i], RISK_LOADING)[0].on_behalf_of).toBe(want);
  });

  it("an_idryx_without_chains_lists_principals_and_draws_no_arrow", () => {
    const i = identity({ on_behalf_of: [ANN, LEAD] });
    expect(delegationText(i)).toBe(`${ANN}, ${LEAD}`);
    expect(page(i)).not.toContain(" -> ");
    // As the connector passes an older idryx on: the fields are there, empty.
    expect(delegationText({ ...i, on_behalf_of_by_source: [], on_behalf_of_order_lost: [] })).toBe(`${ANN}, ${LEAD}`);
    expect(delegationText(identity())).toBe("");
    expect(identityExportRows([identity()], RISK_LOADING)[0].on_behalf_of).toBeNull();
  });

  it("a_source_whose_order_was_lost_is_marked_and_draws_no_arrow", () => {
    const i = identity({
      on_behalf_of: [ANN, LEAD, "role:deploy"],
      on_behalf_of_by_source: [chain(AGENTS, "role:deploy"), chain(BUS, ANN), chain(BUS, LEAD)],
      on_behalf_of_order_lost: [BUS],
    });
    expect(delegationText(i)).toBe(`${ANN}, ${LEAD} (tokenfuse, order not kept); role:deploy (agents)`);
    expect(page(i)).toContain("(tokenfuse, order not kept)");
    expect(delegationText({ on_behalf_of: [], on_behalf_of_order_lost: [BUS] })).toBe("(tokenfuse, order not kept)");
  });

  it("a_principal_cannot_draw_an_arrow_or_a_source_of_its_own", () => {
    const text = delegationText({
      on_behalf_of: [],
      on_behalf_of_by_source: [chain(BUS, 'x -> user://acme/root (agents); "y', "user://acme/\u202eann")],
    });
    expect(text).toBe('"x -> user://acme/root (agents); \\"y" -> user://acme/\\u{202e}ann (tokenfuse)');
    expect(delegationText({ on_behalf_of: ["a, b", "c"] })).toBe('"a, b", c');
    expect(delegationText({ on_behalf_of: [], on_behalf_of_by_source: [chain({ ...BUS, shown: "" }, ANN)] })).toBe(
      `${ANN} (tokenfuse)`,
    );
    expect(
      delegationText({ on_behalf_of: [], on_behalf_of_by_source: [chain({ ...BUS, source: "", shown: "" }, ANN)] }),
    ).toBe(`${ANN} (source not recorded)`);
  });

  it("a_long_delegation_is_cut_on_screen_and_whole_in_the_export", () => {
    const users = Array.from({ length: 1000 }, (_, n) => `user://acme/u${n}`);
    const lost = identity({
      on_behalf_of: users,
      on_behalf_of_by_source: [...users.map((u) => chain(BUS, u)), chain(AGENTS, ANN)],
      on_behalf_of_order_lost: [BUS],
    });
    expect(page(lost)).toContain("and 968 more (tokenfuse, order not kept)");
    expect(page(lost)).not.toContain("user://acme/u32,");
    expect(identityExportRows([lost], RISK_LOADING)[0].on_behalf_of).toContain("user://acme/u999 (tokenfuse, order not kept)");
    const many = identity({ on_behalf_of: users, on_behalf_of_by_source: users.map((u) => chain(BUS, u, LEAD)) });
    expect(delegationText(many, SCREEN_LIMITS)).toMatch(/; and 992 more$/);
  });
});

describe("what idryx calls an agent", () => {
  const user = identity({ id: "arn:aws:iam::1:user/ci", type: "human", agent: true, source: "aws_iam" });

  it("an_identity_a_source_calls_an_agent_is_counted_and_labelled_as_one", () => {
    expect(buildAccessRows([user, identity({ id: "h", type: "human" })], [], null).map((r) => r.identity.id)).toEqual([
      user.id,
    ]);
    expect(identityTypeLabel(user)).toBe("human, agent");
    expect(identityTypeLabel(identity())).toBe("agent");
    expect(identityExportRows([user], RISK_LOADING)[0]).toMatchObject({ type: "human", agent: true });
    const chips = (i: IdryxIdentity) => page(i).split("</span>agent</span>").length - 1;
    expect(chips(user)).toBe(1);
    expect(chips(identity({ type: "human" }))).toBe(0);
  });

  it("a_source_is_drawn_in_the_form_idryx_made_safe", () => {
    expect(sourceLabel({ source: "to\u0000k", source_shown: '"to\\x00k"' })).toBe('"to\\x00k"');
    expect(sourceLabel({ source: "a\u202eb" })).toBe("a\\u{202e}b");
    expect(page(identity({ source: "raw", source_shown: '"r aw"' }))).toContain('"r aw"');
  });
});

describe("Memory: what recall leaves out", () => {
  it("the_recall_list_says_that_expired_memories_are_left_out", () => {
    const html = renderToStaticMarkup(
      createElement(MemoryRecall, { agentId: "", selectedId: null, onSelect: () => {}, onQueried: () => {} }),
    );
    expect(html).toContain("leaves out a memory whose verification has expired");
  });
});
