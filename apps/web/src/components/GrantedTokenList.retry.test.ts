// @vitest-environment jsdom
/**
 * A grant wardryx applies at the agent's next repeat of the call (CLAUDE.md
 * invariant 46): the raw token is not drawn until a person asks for it, the
 * panel says what happens next, and what became of the grant is what wardryx's
 * list says, never what the browser's clock guesses.
 */

import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Approval, DecodedToken, Grant } from "../policyTypes";
import type { GrantedToken } from "../lib/approvalToken";
import { GrantedTokenList } from "./ApprovalsInbox";
import { grantsOfList } from "../lib/grant";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const RAW = "invented-claims-segment.invented-signature-segment";
// Local noon, so that ten minutes later is the same day in any time zone.
const NOW = new Date(2026, 11, 29, 12, 0, 0);
const UNTIL = new Date(2026, 11, 29, 12, 10, 0);

const CLAIMS: DecodedToken = {
  agent_id: "agent://example.invalid/agents/held",
  run_id: "run-held",
  tools: ["fetch_url"],
  cost_ceiling_usd: 0.5,
  exp_unix: UNTIL.getTime() / 1000,
  tool_call_digest: "ab".repeat(32),
};

function grant(over: Partial<Grant> = {}): Grant {
  return {
    delivery: "retry",
    state: "waiting",
    expires_at: UNTIL.toISOString(),
    settled_at: null,
    settled_by: null,
    ...over,
  };
}

function held(g: Grant | null): GrantedToken {
  return { approvalId: "ap_1", raw: RAW, claims: CLAIMS, grant: g };
}

let root: Root;
let host: HTMLDivElement;

const takenBack: string[] = [];

function render(tokens: GrantedToken[], grants?: ReadonlyMap<string, Grant | null>, stale = false): void {
  act(() => {
    root.render(
      createElement(GrantedTokenList, {
        tokens,
        grants,
        stale,
        onDismiss: () => {},
        onTakeBack: async (id: string) => {
          takenBack.push(id);
        },
      }),
    );
  });
}

function text(): string {
  return document.body.textContent ?? "";
}

/** Nothing of the token anywhere in the document: not text, not an attribute. */
function expectNoToken(): void {
  const html = document.documentElement.outerHTML;
  for (const part of [RAW, ...RAW.split(".")]) expect(html).not.toContain(part);
}

function buttonNamed(name: string): HTMLButtonElement | undefined {
  return Array.from(document.querySelectorAll("button")).find((b) => b.textContent?.trim() === name);
}

function press(button: HTMLButtonElement | undefined): void {
  act(() => {
    button?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
  });
}

function reveal(): void {
  const button = buttonNamed("Hand the token over by hand");
  expect(button, "the button that hands the token over").toBeDefined();
  act(() => {
    button?.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
  });
}

function tokenOnScreen(): string | null {
  return document.querySelector('[data-testid="approval-token"]')?.textContent ?? null;
}

function stateLine(): string {
  return document.querySelector('[data-testid="grant-state"]')?.textContent ?? "";
}

function leavingIsQuestioned(): boolean {
  const event = new Event("beforeunload", { cancelable: true });
  window.dispatchEvent(event);
  return event.defaultPrevented;
}

function notice(): Element | null {
  return document.querySelector('[data-testid="granted-token-notice"]');
}

/** A list of its own, for a test that walks several cases. */
function fresh(): void {
  act(() => {
    root.unmount();
  });
  root = createRoot(host);
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "Date"] });
  vi.setSystemTime(NOW);
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => {
    root.unmount();
  });
  host.remove();
  vi.useRealTimers();
});

describe("a grant the agent's repeat applies", () => {
  it("a_grant_the_repeat_applies_keeps_the_token_out_of_the_document", () => {
    render([held(grant())]);
    expectNoToken();
    expect(tokenOnScreen()).toBeNull();
    expect(stateLine()).toContain("The agent's next repeat of this same call passes once, until 12:10.");
    expect(stateLine()).toContain("A changed call is held again");
  });

  it("a_grant_the_repeat_applies_neither_holds_the_page_nor_raises_the_notice", () => {
    render([held(grant())]);
    expect(leavingIsQuestioned()).toBe(false);
    expect(notice()).toBeNull();
  });

  it("the_time_a_grant_lasts_carries_the_date_when_it_is_not_today", () => {
    const tomorrow = new Date(2026, 11, 30, 0, 5, 0);
    render([held(grant({ expires_at: tomorrow.toISOString() }))]);
    const day = tomorrow.toLocaleDateString(undefined, { month: "short", day: "2-digit" });
    expect(stateLine()).toContain(`until ${day} 00:05.`);
  });

  it("asking_for_the_token_by_hand_shows_it_with_its_safeguards_and_says_one_use", () => {
    render([held(grant())]);
    reveal();
    expect(tokenOnScreen()).toBe(RAW);
    expect(text()).toContain("x-fuse-approval-token");
    expect(text()).toContain("cannot be shown again");
    expect(text()).toContain("Both ways open the same single use");
    expect(leavingIsQuestioned()).toBe(true);
    expect(notice()).not.toBeNull();
    const focused = document.activeElement;
    expect(focused?.querySelector('[data-testid="approval-token"]')?.textContent).toBe(RAW);
  });

  it("the_clock_alone_never_reads_a_waiting_grant_as_expired", () => {
    render([held(grant())], new Map([["ap_1", grant()]]));
    act(() => {
      vi.advanceTimersByTime(60 * 60 * 1000);
    });
    expect(stateLine()).toContain("passes once, until 12:10");
    expect(text()).not.toMatch(/expired/i);
  });

  it("a_grant_wardryx_reads_as_spent_says_so_and_offers_no_token", () => {
    for (const [state, said] of [
      ["redeemed", "Redeemed:"],
      ["cancelled", "Cancelled:"],
      ["expired", "Expired:"],
    ]) {
      fresh();
      render([held(grant())]);
      reveal();
      render([held(grant())], new Map([["ap_1", grant({ state })]]));
      expect(stateLine()).toContain(said);
      expectNoToken();
      expect(buttonNamed("Hand the token over by hand")).toBeUndefined();
      expect(leavingIsQuestioned()).toBe(false);
      expect(notice()).toBeNull();
    }
  });

  it("a_state_this_console_does_not_know_is_shown_as_unknown_never_as_redeemed", () => {
    render([held(grant())], new Map([["ap_1", grant({ state: "quarantined" })]]));
    expect(stateLine()).toContain("Grant state unknown (quarantined)");
    expect(text()).not.toMatch(/redeemed/i);
    expectNoToken();
  });

  it("a_list_that_no_longer_says_what_became_of_a_grant_reads_as_unknown", () => {
    render([held(grant())], new Map<string, Grant | null>([["ap_1", null]]));
    expect(stateLine()).toContain("Grant state unknown");
    expect(text()).not.toMatch(/redeemed|passes once/i);
    expectNoToken();
  });

  it("anything_but_a_readable_retry_grant_shows_the_token_as_before", () => {
    for (const [what, g] of [
      ["no grant at all, an older wardryx", null],
      ["delivery by token", grant({ delivery: "token" })],
      ["an unknown delivery", grant({ delivery: "carrier-pigeon" })],
      ["an unknown state", grant({ state: "quarantined" })],
      ["no readable expiry", grant({ expires_at: "soon" })],
    ] as const) {
      fresh();
      render([held(g)]);
      expect(tokenOnScreen(), what).toBe(RAW);
      expect(leavingIsQuestioned(), what).toBe(true);
      expect(notice(), what).not.toBeNull();
      expect(buttonNamed("Hand the token over by hand"), what).toBeUndefined();
      expect(text(), what).not.toContain("Both ways open");
    }
  });

  it("a_list_read_before_the_decision_does_not_make_the_grant_unknown", () => {
    const row = { approval_id: "ap_1", pending: true, grant: null } as unknown as Approval;
    render([held(grant())], grantsOfList([row]));
    expect(stateLine()).toContain("passes once, until 12:10");
  });

  it("a_waiting_grant_can_be_taken_back_from_its_panel_under_its_own_name", async () => {
    takenBack.length = 0;
    render([held(grant())]);
    const take = buttonNamed("Take grant back");
    expect(take, "the take-back button").toBeDefined();
    expect(take?.getAttribute("aria-label")).toContain("ap_1");
    expect(buttonNamed("Hand the token over by hand")?.getAttribute("aria-label")).toContain("ap_1");
    expect(buttonNamed("Dismiss")?.getAttribute("aria-label")).toContain("ap_1");
    press(take);
    await act(async () => {
      buttonNamed("Confirm take grant back")?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    });
    expect(takenBack).toEqual(["ap_1"]);
    render([held(grant())], new Map([["ap_1", grant({ state: "redeemed" })]]));
    expect(buttonNamed("Take grant back")).toBeUndefined();
  });

  it("a_change_of_state_is_announced_in_a_live_region_that_was_already_there", () => {
    render([]);
    const region = document.querySelector('[data-testid="grant-announcer"]');
    expect(region?.getAttribute("role")).toBe("status");
    render([held(grant())]);
    render([held(grant())], new Map([["ap_1", grant({ state: "redeemed" })]]));
    expect(document.querySelector('[data-testid="grant-announcer"]')).toBe(region);
    expect(region?.textContent).toContain("ap_1");
    expect(region?.textContent).toContain("Redeemed:");
  });

  it("focus_stays_on_the_grant_when_the_list_hides_the_token_it_showed", () => {
    render([held(grant())]);
    reveal();
    render([held(grant())], new Map([["ap_1", grant({ state: "redeemed" })]]));
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Grant of ap_1");
  });

  it("a_grant_whose_state_could_not_be_refreshed_says_so", () => {
    render([held(grant())], new Map([["ap_1", grant()]]), true);
    expect(stateLine()).toContain("could not be refreshed");
    render([held(grant())], new Map([["ap_1", grant({ state: "redeemed" })]]), true);
    expect(stateLine()).not.toContain("could not be refreshed");
  });
});
