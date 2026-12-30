// @vitest-environment jsdom
/**
 * The address of one approval in a real document: the whole console behind its
 * sign-in form, with the box's answers given by the preview's own transport.
 *
 * What this holds is what no pure function can: that the address outlives the
 * sign-in, that the row is found, marked and scrolled to, and that following an
 * address sends the box no id and no decision.
 */

import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Approval } from "../policyTypes";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root;
let host: HTMLDivElement;
let signedIn: boolean;
let role: string;
let approvals: Approval[];
let requests: { url: string; body: string }[];
let scrolledTo: string[];

async function until<T>(what: string, read: () => T | null | undefined | false): Promise<T> {
  for (let i = 0; i < 200; i++) {
    const found = read();
    if (found) return found;
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 15));
    });
  }
  throw new Error(`gave up waiting for ${what}`);
}

const notice = () => document.querySelector('[data-testid="approval-link"]')?.textContent ?? null;
const told = (what: RegExp) => until(String(what), () => (what.test(notice() ?? "") ? notice() : null));

function type(id: string, value: string) {
  const input = document.getElementById(id) as HTMLInputElement;
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, value);
  input.dispatchEvent(new Event("input", { bubbles: true }));
}

const waiting: Approval = {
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
};

/** Open the console at an address, signed in or out. */
async function openAt(address: string) {
  window.history.replaceState(null, "", address);
  const [{ WebGate }, { PopoverProvider }, { AppShell }] = await Promise.all([
    import("./WebGate"),
    import("../lib/popover"),
    import("./AppShell"),
  ]);
  // What `App.tsx` mounts on a box, without the published demo's sign-in steps.
  await act(async () => {
    root.render(createElement(WebGate, null, createElement(PopoverProvider, null, createElement(AppShell))));
  });
}

beforeEach(async () => {
  vi.resetModules();
  vi.stubEnv("VITE_GENARYX_MOCK", "");
  vi.stubEnv("VITE_GENARYX_API", "/api");
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  vi.stubGlobal(
    "EventSource",
    class {
      addEventListener() {}
      removeEventListener() {}
      close() {}
    },
  );
  scrolledTo = [];
  Element.prototype.scrollIntoView = function (this: Element, how?: boolean | ScrollIntoViewOptions) {
    scrolledTo.push(`${this.id} ${typeof how === "object" ? how.behavior : ""}`);
  };
  signedIn = true;
  role = "approver";
  approvals = [waiting, { ...waiting, approval_id: "ap_8" }];
  requests = [];

  const { mockInvoke } = await import("../lib/mockPreview");
  vi.stubGlobal("fetch", async (input: string, init?: RequestInit) => {
    const url = String(input);
    const body = String(init?.body ?? "");
    requests.push({ url, body });
    const reply = (value: unknown, status = 200) => new Response(JSON.stringify(value ?? null), { status });
    if (url.endsWith("/auth/session")) {
      return reply({ configured: true, signed_in: signedIn, user: "ann", role, method: "local", oidc_available: false });
    }
    if (url.endsWith("/auth/login")) {
      signedIn = true;
      return reply({ ok: true, next: "https://evil.example/" });
    }
    const command = url.split("/command/")[1];
    if (command === undefined) return reply({ error: "no route" }, 404);
    if (command === "policy_list_approvals") return reply(approvals);
    return reply(await mockInvoke(command, JSON.parse(body || "{}")).catch(() => null));
  });

  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => {
    root.unmount();
  });
  host.remove();
  window.history.replaceState(null, "", "/");
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("following the address of an approval", () => {
  it("the_address_opens_policy_with_that_row_marked_and_in_view", async () => {
    await openAt("/approvals/ap_7f");
    await told(/ap_7f waits for a decision/);
    expect(document.getElementById("approval-ap_7f")?.className).toContain("approval-focused");
    expect(document.getElementById("approval-ap_8")?.className).not.toContain("approval-focused");
    // At once: a smooth scroll is dropped when the decision stream above the
    // list fills in under it, and the person is left at the top of the page.
    expect(scrolledTo).toEqual(["approval-ap_7f instant"]);
    // The note stays in view with the row, which can be far down the list.
    expect((document.querySelector('[data-testid="approval-link"]') as HTMLElement).style.position).toBe("sticky");
  });

  it("the_address_outlives_the_sign_in_and_leads_to_no_other_host", async () => {
    signedIn = false;
    await openAt("/approvals/ap_7f?next=https://evil.example/");
    await until("the sign-in form", () => document.getElementById("gx-user"));
    expect(notice()).toBeNull();
    expect(requests.filter((r) => r.url.includes("/command/"))).toEqual([]);
    const host = window.location.host;
    await act(async () => {
      type("gx-user", "ann");
      type("gx-pass", "a-test-passphrase");
    });
    await act(async () => {
      document.querySelector("form")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    });
    await told(/ap_7f waits for a decision/);
    expect(window.location.host).toBe(host);
    // Read once, then dropped: a reload is an ordinary reload.
    expect(window.location.pathname + window.location.search).toBe("/");
  });

  it("following_an_address_decides_nothing_and_sends_no_id", async () => {
    await openAt("/approvals/ap_7f");
    await told(/waits for a decision/);
    const commands = requests.map((r) => r.url.split("/command/")[1]).filter(Boolean);
    expect(commands).toContain("policy_list_approvals");
    expect(commands.filter((c) => /decide|grant|always|cancel|webauthn/.test(c))).toEqual([]);
    expect(requests.filter((r) => (r.url + r.body).includes("ap_7f"))).toEqual([]);
  });

  it("an_address_with_a_hostile_id_opens_policy_and_draws_none_of_it", async () => {
    await openAt("/approvals/%3Cimg%20src=x%20onerror=alert(1)%3E");
    await told(/does not name an approval/i);
    expect(document.body.innerHTML).not.toContain("onerror");
    expect(requests.filter((r) => (r.url + r.body).includes("onerror"))).toEqual([]);
    expect(document.querySelector(".approval-focused")).toBeNull();
  });

  it("an_approval_already_closed_says_so_and_marks_its_history_row", async () => {
    approvals = [{ ...waiting, pending: false, decision: "expired", decided_at: "2026-12-30T10:05:00Z" }];
    await openAt("/approvals/ap_7f");
    await told(/no longer waits.*expired/i);
    expect(document.getElementById("approval-ap_7f")?.className).toContain("approval-focused");
  });

  it("an_unknown_approval_and_a_viewer_are_told_apart", async () => {
    role = "viewer";
    await openAt("/approvals/ap_nobody");
    await told(/lists no approval ap_nobody/);
    await act(async () => root.unmount());
    root = createRoot(host);
    vi.resetModules();
    await openAt("/approvals/ap_7f");
    await told(/viewer.*cannot decide/);
  });
});
