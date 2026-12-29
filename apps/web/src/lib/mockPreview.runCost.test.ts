import { describe, expect, it } from "vitest";

import { mockInvoke } from "./mockPreview";
import type { Run, RunCostReply } from "../moneyTypes";

const micros = (usd: string) => Number(usd.replace(".", ""));

describe("the demo's run cost", () => {
  it("adds up to the run it opens, and an unknown run is not in the trace", async () => {
    const [run] = await mockInvoke<Run[]>("money_runs");
    const r = await mockInvoke<RunCostReply>("money_run_cost", { run_id: run!.run_id });
    expect(r?.state).toBe("ready");
    if (r.state !== "ready") return;
    const total = micros(r.cost.cost_usd);
    expect(total).toBe(Math.round(run!.spent_usd * 1e6));
    expect(r.cost.components.reduce((n, c) => n + micros(c.cost_usd), 0)).toBe(total);
    expect(r.cost.steps.reduce((n, s) => n + micros(s.cost_usd), 0)).toBe(total);
    const none = await mockInvoke<RunCostReply>("money_run_cost", { run_id: "no-such-run" });
    expect(none?.state).toBe("not_in_trace");
  });
});
