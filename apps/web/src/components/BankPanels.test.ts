// @vitest-environment jsdom
/**
 * The bank demo scenario's own panels render what the scenario says, and
 * nothing at all where the preview does not answer their reads (the default
 * preview and every real box).
 */

import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const box = vi.hoisted(() => ({ answers: {} as Record<string, unknown>, refuse: false }));

vi.mock("../lib/transport", () => ({
  hasBackend: () => false,
  isWebShell: () => false,
  webApiBase: () => "",
  subscribeBackend: () => () => {},
  requiredRoleFromCommandError: () => null,
  invokeBackend: async (command: string) => {
    if (box.refuse) throw { error: "unknown command" };
    return box.answers[command] ?? null;
  },
}));

import * as bank from "../demo/meridianBank";
import { BankAgentProfile, BankBehaviourSection, BankFinOpsSections, BankLoggingSection, FelyxSessionsPanel } from "./BankPanels";

let host: HTMLDivElement;
let root: Root;

async function render(el: ReturnType<typeof createElement>): Promise<string> {
  await act(async () => {
    root.render(el);
  });
  await act(async () => {
    await new Promise((r) => setTimeout(r, 0));
  });
  return host.textContent ?? "";
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-12-13T15:00:00Z"));
  box.answers = { scenario_brief: bank.scenarioBrief(), copilot_sessions: bank.felyxBrief() };
  box.refuse = false;
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.useRealTimers();
});

describe("the bank scenario's panels", () => {
  it("the_finops_sections_show_chargeback_unit_economics_routines_models_and_caching", async () => {
    const text = await render(createElement(BankFinOpsSections));
    expect(text).toContain("Chargeback and showback");
    expect(text).toContain("CC-4400");
    expect(text).toContain("$561,681");
    expect(text).toContain("$1,443,000");
    expect(text).toContain("Unit economics");
    expect(text).toContain("application reviewed");
    for (const t of bank.SCENARIO.finops.recurring_tasks) expect(text).toContain(t.task);
    expect(text).toContain("Spend by model");
    expect(text).toContain("Spend by team");
    expect(text).toContain("Prompt caching");
    expect(text).toContain("$495,604");
    expect(text).toContain(bank.SCENARIO.caching_and_logging!.cache_incident.id);
  });

  it("the_behaviour_section_lists_every_behaviour_incident_with_what_caught_it", async () => {
    const text = await render(createElement(BankBehaviourSection));
    for (const line of bank.SCENARIO.behaviour_explainer) expect(text).toContain(line);
    for (const inc of bank.SCENARIO.behaviour_incidents) expect(text).toContain(inc.id);
    expect(text).toContain("Caught by tokenfuse");
  });

  it("the_logging_section_lists_the_pipeline", async () => {
    const text = await render(createElement(BankLoggingSection));
    expect(text).toContain("How every call is recorded");
    for (const step of bank.SCENARIO.caching_and_logging!.logging) expect(text).toContain(step);
  });

  it("felyx_sessions_show_question_proposal_and_signed_outcome", async () => {
    const text = await render(createElement(FelyxSessionsPanel));
    expect(text).toContain("Felyx sessions");
    for (const s of bank.SCENARIO.felyx.sessions) {
      expect(text).toContain(s.question);
      expect(text).toContain(s.outcome);
    }
    expect(text).toContain("Proposal:");
  });

  it("the_agent_profile_shows_owner_job_description_tokens_incidents_and_lifecycle", async () => {
    const hero = bank.bankFleet().find((a) => a.id === bank.HERO_ID)!;
    const text = await render(createElement(BankAgentProfile, { facts: hero.bank, history: hero.history }));
    expect(text).toContain("Rachel Okafor");
    expect(text).toContain("CC-4400");
    expect(text).toContain("$18500.00");
    expect(text).toContain("held: loan_decision_write");
    expect(text).toContain("cache hit rate");
    expect(text).toContain("INC-2291");
    expect(text).toContain("Lifecycle");
  });

  it("nothing_renders_where_the_preview_does_not_answer", async () => {
    box.answers = {};
    expect(await render(createElement(BankFinOpsSections))).toBe("");
    expect(await render(createElement(BankBehaviourSection))).toBe("");
    expect(await render(createElement(FelyxSessionsPanel))).toBe("");
    box.refuse = true;
    expect(await render(createElement(BankLoggingSection))).toBe("");
    expect(await render(createElement(FelyxSessionsPanel))).toBe("");
  });
});
