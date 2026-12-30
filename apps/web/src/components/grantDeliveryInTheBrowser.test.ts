// @vitest-environment jsdom
/**
 * The Policy view driven by clicks against a wardryx that keeps a grant for the
 * agent's repeat: the token is in no document, store, address, log or export,
 * the state on screen follows wardryx's list, and a waiting grant can be taken
 * back.
 */

import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Approval, DecideOutcome, Grant } from "../policyTypes";

const RAW = "invented-claims-segment.invented-signature-segment";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const UNTIL = new Date(Date.now() + 10 * 60_000).toISOString();

function grant(state: string): Grant {
  return { delivery: "retry", state, expires_at: UNTIL, settled_at: null, settled_by: null };
}

const world = vi.hoisted(() => ({
  state: null as string | null,
  cancelled: [] as string[],
  exported: [] as unknown[],
  /** The next read of the list is kept back until the test answers it. */
  keepNextRead: false,
  answerKeptRead: null as null | (() => void),
  reads: 0,
  /** What `cancel-grant` refuses with, and what the list reads afterwards. */
  refuseCancel: null as null | { status: number; message: string; leaves: string },
  settledAt: null as string | null,
}));

function row(): Approval {
  const decided = world.state !== null;
  return {
    approval_id: "ap_1",
    agent_id: "agent://example.invalid/agents/held",
    run_id: "run-held",
    requested_at: new Date().toISOString(),
    decided_at: decided ? new Date().toISOString() : null,
    decided_by: decided ? "approver:ops" : null,
    decision: decided ? "grant" : null,
    pending: !decided,
    tool_names: ["fetch_url"],
    est_cost_usd: 0.5,
    reason: "no grant for this tool call",
    on_behalf_of: null,
    policy_version: "v1",
    org: "example",
    model: null,
    tool_call: { name: "fetch_url", target: "https://example.invalid", arguments_truncated: false, digest: "ab".repeat(32) },
    hold_kind: null,
    identity_source: null,
    grant: world.state === null || world.state === "gone" ? null : { ...grant(world.state), settled_at: world.settledAt },
  };
}

const OUTCOME: DecideOutcome = {
  summary: "approval ap_1 granted",
  http_status: 200,
  verify_result: "granted ceiling_usd:0.50 ttl_s:600",
  sig_alg: "webauthn-es256",
  sig_fpr: "cred",
  token: null,
  approval_token: RAW,
  grant: grant("waiting"),
  bus_recorded: true,
  bus_error: null,
};

vi.mock("../lib/policy", async (original) => ({
  ...(await original<typeof import("../lib/policy")>()),
  fetchPolicyStatus: async () => ({
    state: "ready",
    source: { source: "env_fallback" },
    wardryx_url: "http://wardryx.invalid",
    org_domain: "example.invalid",
  }),
  fetchApprovals: async () => {
    world.reads += 1;
    const read = [row()];
    if (!world.keepNextRead) return read;
    world.keepNextRead = false;
    return new Promise<Approval[]>((resolve) => {
      world.answerKeptRead = () => resolve(read);
    });
  },
  fetchPolicies: async () => [],
  decideApproval: async () => {
    world.state = "waiting";
    return OUTCOME;
  },
  cancelGrant: async (id: string) => {
    world.cancelled.push(id);
    const refused = world.refuseCancel;
    if (refused !== null) {
      world.state = refused.leaves;
      throw { kind: "wardryx", status: refused.status, message: refused.message };
    }
    world.state = "cancelled";
    return { summary: "grant of ap_1 cancelled", bus_recorded: true, bus_error: null };
  },
}));

vi.mock("../lib/download", () => ({
  downloadCsv: (...args: unknown[]) => world.exported.push(args),
  downloadJson: (...args: unknown[]) => world.exported.push(args),
}));

let root: Root;
let host: HTMLDivElement;
const written: unknown[][] = [];

async function settle(ms = 20): Promise<void> {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, ms));
  });
}

async function until<T>(what: string, read: () => T | null | undefined): Promise<T> {
  for (let i = 0; i < 200; i++) {
    const found = read();
    if (found !== null && found !== undefined && found !== false) return found;
    await settle();
  }
  throw new Error(`gave up waiting for ${what}`);
}

function buttonNamed(name: string): HTMLButtonElement | undefined {
  return Array.from(document.querySelectorAll("button")).find((b) => b.textContent?.trim() === name);
}

async function press(name: string): Promise<void> {
  const button = await until(`a button named ${name}`, () => buttonNamed(name));
  await act(async () => {
    button.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
  });
}

function pageText(): string {
  return document.body.textContent ?? "";
}

function stateLine(): string {
  return document.querySelector('[data-testid="grant-state"]')?.textContent ?? "";
}

/** The view's next read of the list, without waiting for it. */
async function nextPoll(): Promise<void> {
  await act(async () => {
    vi.advanceTimersByTime(20_000);
  });
  await settle();
}

async function grantTheHold(): Promise<void> {
  await press("Grant");
  await press("Confirm grant");
}

beforeEach(async () => {
  world.state = null;
  world.cancelled.length = 0;
  world.exported.length = 0;
  written.length = 0;
  world.keepNextRead = false;
  world.answerKeptRead = null;
  world.refuseCancel = null;
  world.settledAt = null;
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  const keep = (...args: unknown[]) => {
    written.push(args);
  };
  for (const method of ["log", "info", "warn", "error", "debug", "trace"] as const) {
    vi.spyOn(console, method).mockImplementation(keep);
  }
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(keep);
  vi.spyOn(history, "pushState").mockImplementation(keep);
  vi.spyOn(history, "replaceState").mockImplementation(keep);
  Element.prototype.scrollIntoView = () => {};

  const { PolicyView } = await import("./PolicyView");
  const { PopoverProvider } = await import("../lib/popover");
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => {
    root.render(
      createElement(
        PopoverProvider,
        null,
        createElement(PolicyView, {
          focusApprovalId: null,
          approvalLink: null,
          onDismissApprovalLink: () => {},
          mutedKeys: new Set<string>(),
          onToggleMuteAgent: () => {},
          onOpenAgent: () => {},
        }),
      ),
    );
  });
});

afterEach(async () => {
  await act(async () => {
    root.unmount();
  });
  host.remove();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("a grant in the Policy view that the agent's repeat applies", () => {
  it("the_token_of_a_retry_grant_is_in_no_document_store_address_log_or_export", async () => {
    await grantTheHold();
    await until("the grant line", () => stateLine().includes("passes once"));
    await press("Export CSV");
    await press("Export JSON");
    const everything = [
      document.documentElement.outerHTML,
      JSON.stringify(written),
      JSON.stringify(world.exported),
      JSON.stringify([...Array(localStorage.length)].map((_, i) => localStorage.getItem(localStorage.key(i) ?? ""))),
      JSON.stringify([...Array(sessionStorage.length)].map((_, i) => sessionStorage.getItem(sessionStorage.key(i) ?? ""))),
      document.cookie,
      window.location.href,
    ].join("\n");
    expect(world.exported.length).toBeGreaterThan(0);
    for (const part of [RAW, ...RAW.split(".")]) expect(everything).not.toContain(part);
  });

  it("the_decided_row_says_the_repeat_passes_once_and_can_take_the_grant_back", async () => {
    await grantTheHold();
    await until("the history row", () => document.querySelector('[data-testid="row-grant-state"]'));
    expect(document.querySelector('[data-testid="row-grant-state"]')?.textContent).toContain("repeat passes once until");
    await press("Take grant back");
    await press("Confirm take grant back");
    await until("the cancellation", () => stateLine().includes("Cancelled:"));
    expect(world.cancelled).toEqual(["ap_1"]);
    expect(document.querySelector('[data-testid="row-grant-state"]')?.textContent).toContain("cancelled");
    expect(buttonNamed("Take grant back")).toBeUndefined();
    expect(pageText()).toContain("grant of ap_1 cancelled");
    expect(document.documentElement.outerHTML).not.toContain(RAW);
  });

  it("a_refused_take_back_reads_the_list_again_and_keeps_the_error_in_sight", async () => {
    await grantTheHold();
    await until("the history row", () => document.querySelector('[data-testid="row-grant-state"]'));
    world.refuseCancel = { status: 409, message: "this approval was already used", leaves: "redeemed" };
    await press("Take grant back");
    await press("Confirm take grant back");
    await until("the list's word", () => stateLine().includes("Redeemed:"));
    expect(document.querySelector('[data-testid="grant-problem"]')?.textContent).toContain("already used");
    expect(buttonNamed("Take grant back")).toBeUndefined();
    await nextPoll();
    expect(document.querySelector('[data-testid="grant-problem"]')?.textContent).toContain("already used");
  });

  it("a_cancellation_wardryx_could_not_record_can_still_be_finished", async () => {
    await grantTheHold();
    await until("the history row", () => document.querySelector('[data-testid="row-grant-state"]'));
    world.refuseCancel = { status: 500, message: "internal error", leaves: "cancelled" };
    await press("Take grant back");
    await press("Confirm take grant back");
    await until("the problem", () => document.querySelector('[data-testid="grant-problem"]'));
    expect(document.querySelector('[data-testid="grant-problem"]')?.textContent).toContain("Finish recording");
    world.refuseCancel = null;
    await press("Finish recording");
    await press("Confirm finish recording");
    await until("the second call", () => world.cancelled.length === 2);
    await until("the problem gone", () => document.querySelector('[data-testid="grant-problem"]') === null);
  });

  it("a_recorded_cancellation_offers_nothing_more_to_finish", async () => {
    world.settledAt = new Date().toISOString();
    await grantTheHold();
    world.state = "cancelled";
    await nextPoll();
    await until("the state", () => stateLine().includes("Cancelled:"));
    expect(buttonNamed("Finish recording")).toBeUndefined();
  });

  it("an_older_read_that_arrives_late_neither_wins_nor_redraws_the_token", async () => {
    await grantTheHold();
    await until("the grant line", () => stateLine().includes("passes once"));
    await press("Hand the token over by hand");
    world.keepNextRead = true;
    await nextPoll();
    world.state = "redeemed";
    await nextPoll();
    await until("the newer word", () => stateLine().includes("Redeemed:"));
    await act(async () => {
      world.answerKeptRead?.();
    });
    await settle();
    expect(stateLine()).toContain("Redeemed:");
    expect(document.documentElement.outerHTML).not.toContain(RAW);
  });

  it("a_token_wardryx_reads_as_spent_is_dropped_from_the_page_for_good", async () => {
    await grantTheHold();
    await until("the grant line", () => stateLine().includes("passes once"));
    await press("Hand the token over by hand");
    world.state = "redeemed";
    await nextPoll();
    await until("the newer word", () => stateLine().includes("Redeemed:"));
    // The row is purged a day later, and the list stops saying anything of it.
    world.state = "gone";
    await nextPoll();
    await until("the list saying nothing", () => stateLine().includes("unknown"));
    expect(document.documentElement.outerHTML).not.toContain(RAW);
    expect(buttonNamed("Hand the token over by hand")).toBeUndefined();
  });
});
