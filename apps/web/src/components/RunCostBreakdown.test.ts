// @vitest-environment jsdom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { RunCostBody } from "./RunCostBreakdown";
import { RunsBoard } from "./RunsBoard";
import { fetchRunCost } from "../lib/money";
import type { MoneyError, Run, RunCost, RunCostReply } from "../moneyTypes";

vi.mock("../lib/money", async (real) => ({
  ...(await real<typeof import("../lib/money")>()),
  fetchRunCost: vi.fn(),
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

/** The figures of TokenFuse's published `run-components` answer. */
const COST: RunCost = {
  run_id: "run-components",
  cost_usd: "0.031539",
  calls: 6,
  sent_calls: 4,
  cache_hits: 1,
  blocked_calls: 1,
  other_calls: 0,
  guardrail_charges: 1,
  fallback_priced_calls: 0,
  price_row_missing_calls: 0,
  models: ["claude-haiku-4-5", "claude-sonnet-4-5", "gpt-4o"],
  components: [
    { key: "input", cost_usd: "0.013637", tokens: 6731 },
    { key: "cache_read", cost_usd: "0.001637", tokens: 8192 },
    { key: "cache_write_5m", cost_usd: "0.003870", tokens: 3096 },
    { key: "cache_write_1h", cost_usd: "0.002000", tokens: 1000 },
    { key: "output", cost_usd: "0.009645", tokens: 1027 },
    { key: "guardrail", cost_usd: "0.000750", tokens: null },
  ],
  tool_results_estimate: {
    cost_usd_est: "0.004881",
    tokens_est: 4600,
    new_tokens_est: 3100,
    resent_tokens_est: 1500,
    results: 6,
    sent_calls: 4,
    measured_calls: 3,
    priced_calls: 3,
  },
  steps: [
    { step: 2, cost_usd: "0.004056", sent_calls: 1, measured_calls: 1, new_tokens_est: 1500, resent_tokens_est: 0 },
    { step: 3, cost_usd: "0.000000", sent_calls: 0, measured_calls: 0, new_tokens_est: null, resent_tokens_est: null },
    { step: 4, cost_usd: "0.015575", sent_calls: 1, measured_calls: 1, new_tokens_est: 1600, resent_tokens_est: 1500 },
    { step: 6, cost_usd: "0.003250", sent_calls: 1, measured_calls: 0, new_tokens_est: null, resent_tokens_est: null },
  ],
};

function dom(reply: RunCostReply | null, error: MoneyError | null = null): HTMLElement {
  const el = document.createElement("div");
  el.innerHTML = renderToStaticMarkup(createElement(RunCostBody, { reply, error }));
  return el;
}

const ready = (over: Partial<RunCost> = {}) => dom({ state: "ready", cost: { ...COST, ...over } });
const text = (el: HTMLElement) => el.textContent ?? "";
const rows = (el: HTMLElement) =>
  Array.from(el.querySelectorAll("[data-component]")).map((r) => r.getAttribute("data-component"));

/** Every element that holds `figure` as its own text. */
function holders(el: HTMLElement, figure: string): Element[] {
  return Array.from(el.querySelectorAll("*")).filter((e) =>
    Array.from(e.childNodes).some((n) => n.nodeType === 3 && (n.textContent ?? "").includes(figure)),
  );
}

describe("a run opened into its cost", () => {
  it("each_component_the_gateway_gave_is_drawn_with_its_money", () => {
    const el = ready();
    expect(rows(el)).toEqual(["input", "cache_read", "cache_write_5m", "cache_write_1h", "output", "guardrail"]);
    expect(text(el.querySelector('[data-component="input"]') as HTMLElement)).toContain("$0.013637");
    expect(text(el.querySelector('[data-component="input"]') as HTMLElement)).toContain("6,731");
    expect(text(el.querySelector('[data-component="guardrail"]') as HTMLElement)).toContain("not counted");
    expect(text(el)).toContain("$0.031539");
  });

  it("a_component_the_gateway_did_not_give_is_never_drawn", () => {
    const el = ready({ components: [{ key: "output", cost_usd: "0.009645", tokens: 1027 }] });
    expect(rows(el)).toEqual(["output"]);
    expect(text(el)).not.toContain("Cache write");
    expect(text(el)).not.toContain("Input");
  });

  it("an_estimate_is_never_shown_without_the_word_estimate", () => {
    const el = ready();
    for (const figure of ["0.004881", "3,100", "1,500"]) {
      const found = holders(el, figure);
      expect(found.length, figure).toBeGreaterThan(0);
      for (const e of found) expect(text(e as HTMLElement).toLowerCase(), figure).toContain("estimate");
    }
    expect(text(el)).toContain("not added to the total");
    expect(text(el)).toContain("measured on 3 of 4 sent calls");
    // 0.031539 plus the estimate would be 0.036420.
    expect(text(el)).not.toContain("0.036420");
  });

  it("the_chart_draws_new_and_resent_tokens_only_for_measured_steps", () => {
    const el = ready();
    const step = (n: number) => el.querySelector(`[data-step="${n}"]`);
    expect(step(4)!.querySelectorAll("[data-bar]").length).toBe(2);
    expect((step(4)!.querySelector('[data-bar="resent"]') as HTMLElement).style.width).not.toBe("0%");
    expect(step(6)!.querySelectorAll("[data-bar]").length).toBe(0);
    expect(text(step(6) as HTMLElement)).toContain("not measured");
    expect(step(3)).toBeNull();
  });

  it("an_unmeasured_run_has_no_estimate_figures_and_no_chart", () => {
    const el = ready({
      tool_results_estimate: {
        cost_usd_est: null,
        tokens_est: null,
        new_tokens_est: null,
        resent_tokens_est: null,
        results: null,
        sent_calls: 3,
        measured_calls: 0,
        priced_calls: 0,
      },
    });
    expect(text(el)).toContain("no estimate: measured on 0 of 3 sent calls");
    expect(el.querySelector("[data-step]")).toBeNull();
    expect(el.querySelector("[data-bar]")).toBeNull();
    const none = ready({ tool_results_estimate: null });
    expect(text(none)).toContain("the gateway gave no estimate");
    expect(none.querySelector("[data-bar]")).toBeNull();
  });

  it("calls_priced_from_a_row_the_price_book_lacks_are_shown", () => {
    expect(text(ready())).toContain("0 priced from a row this price book lacks");
    const el = ready({ price_row_missing_calls: 2, fallback_priced_calls: 1 });
    expect(text(el)).toContain("2 priced from a row this price book lacks");
    expect(text(el)).toContain("TOKENFUSE_PRICE_BOOK");
    expect(text(el)).toContain("1 call(s) were charged at the fallback rate");
    expect(text(ready())).not.toContain("TOKENFUSE_PRICE_BOOK");
  });

  it("it_says_compute_and_memory_are_in_costcrew", () => {
    expect(text(ready())).toContain(
      "Compute and memory are not in this split: the console reads no cloud bills, and CostCrew shows them.",
    );
  });

  it("a_run_with_no_answer_says_why_and_draws_no_table", () => {
    const cases: [RunCostReply | null, MoneyError | null, string][] = [
      [
        { state: "unsupported", found: "tokenfuse v1.37.0", needs: "1.38.0" },
        null,
        "This gateway version has no run-cost command (it needs tokenfuse 1.38.0 or later; found tokenfuse v1.37.0).",
      ],
      [{ state: "not_configured", missing: "TOKENFUSE_DATA_DIR" }, null, "TOKENFUSE_DATA_DIR"],
      [{ state: "not_in_trace" }, null, "holds no calls of this run"],
      [{ state: "busy" }, null, "try again"],
      [{ state: "unavailable", detail: "disk is gone" }, null, "disk is gone"],
      [null, null, "Reading the trace"],
      [null, { kind: "no_environment" }, "No TokenFuse Cloud environment found."],
    ];
    for (const [reply, error, said] of cases) {
      const el = dom(reply, error);
      expect(text(el), said).toContain(said);
      expect(el.querySelector("[data-component]"), said).toBeNull();
      expect(text(el), said).not.toContain("$");
    }
  });
});

describe("the runs board's Cost control", () => {
  const RUN = {
    run_id: "run-components",
    agent_id: "agent://acme.example/bot/a",
    unit: "",
    owner: "",
    spent_usd: 0.031539,
    budget_usd: null,
    calls: 6,
    steps: 6,
    killed: false,
  } as unknown as Run;
  let root: Root;
  let host: HTMLDivElement;
  const onOpen = vi.fn();

  beforeEach(() => {
    vi.clearAllMocks();
    host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
  });
  afterEach(async () => {
    await act(async () => root.unmount());
    host.remove();
  });

  const button = (name: string) =>
    Array.from(host.querySelectorAll("button")).find((b) => b.textContent === name) as HTMLButtonElement | undefined;
  const click = async (el: Element) =>
    act(async () => {
      el.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    });

  it("a_run_opens_into_its_cost_and_closes_without_opening_the_agent", async () => {
    vi.mocked(fetchRunCost).mockResolvedValue({ state: "ready", cost: COST });
    await act(async () => {
      root.render(
        createElement(RunsBoard, {
          runs: [RUN],
          onKill: async () => {},
          onSetBudget: async () => {},
          onOpenAgentAt: onOpen,
          onReplayRun: () => {},
        }),
      );
    });
    expect(fetchRunCost).not.toHaveBeenCalled();
    await click(button("Cost")!);
    expect(fetchRunCost).toHaveBeenCalledWith("run-components");
    expect(host.textContent).toContain("$0.013637");
    await click(button("Hide cost")!);
    expect(host.textContent).not.toContain("$0.013637");
    expect(onOpen).not.toHaveBeenCalled();
  });
});
