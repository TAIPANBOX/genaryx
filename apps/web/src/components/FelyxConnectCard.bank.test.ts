/**
 * In the bank demo scenario Felyx's cloud presets are the newest models and
 * go through the stack's own TokenFuse gateway, as the scenario's model
 * policy says; everywhere else the product presets are untouched.
 */

import { describe, expect, it } from "vitest";
import { PROVIDERS, STACK_GATEWAY, providersFor } from "./FelyxConnectCard";

describe("Felyx presets in the bank scenario", () => {
  it("bank_presets_use_the_newest_models_through_the_stack_gateway", () => {
    const bank = providersFor(true);
    const anthropic = bank.find((p) => p.id === "anthropic")!;
    const openai = bank.find((p) => p.id === "openai_compat")!;
    expect(anthropic.defaultModel).toBe("claude-haiku-5-5");
    expect(STACK_GATEWAY).toBe("http://tokenfuse-gateway:4100");
    expect(anthropic.defaultBase).toBe(STACK_GATEWAY);
    expect(openai.defaultModel).toBe("gpt-5.4-mini");
    expect(openai.defaultBase).toBe(`${STACK_GATEWAY}/v1`);
    // Every cloud preset left in the list goes through the gateway.
    for (const p of bank.filter((x) => !x.local)) expect(p.defaultBase?.startsWith(STACK_GATEWAY), p.id).toBe(true);
    expect(bank.some((p) => p.id === "ollama")).toBe(true);
  });

  it("outside_the_bank_scenario_the_product_presets_are_unchanged", () => {
    expect(providersFor(false)).toBe(PROVIDERS);
  });
});
