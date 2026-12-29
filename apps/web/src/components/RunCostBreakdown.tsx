import { useEffect, useState, type ReactNode } from "react";
import { describeMoneyError, fetchRunCost } from "../lib/money";
import type { MoneyError, RunCost, RunCostEstimate, RunCostReply, RunCostStep } from "../moneyTypes";

/**
 * One run opened into its cost by component (invariant 59), as
 * `tokenfuse run-cost` gave it. Three rules hold here and in the reader behind
 * it: a component the gateway did not give is not drawn; an estimate is always
 * labelled an estimate and is in no sum; an unknown is said as unknown and
 * never drawn as zero. Money is the decimal text the backend made from integer
 * microdollars, printed as it arrives: nothing here does arithmetic on it.
 */

const LABELS: Record<string, string> = {
  input: "Input, read fresh",
  cache_read: "Input read from the prompt cache",
  cache_write_5m: "Cache write, 5 minute lifetime",
  cache_write_1h: "Cache write, 1 hour lifetime",
  input_cache_unknown: "Input, cache split not recorded",
  output: "Output, reasoning included",
  unmetered: "Calls settled with no token counts",
  guardrail: "Guardrail charges",
};

const count = (n: number) => n.toLocaleString("en-US");

const faint = { fontSize: 11, color: "var(--faint)" } as const;

function Note({ children, warn }: { children: ReactNode; warn?: boolean }) {
  return (
    <div style={{ ...faint, color: warn ? "var(--ember)" : "var(--faint)", marginTop: 4 }}>{children}</div>
  );
}

function Components({ cost }: { cost: RunCost }) {
  const line = { display: "grid", gridTemplateColumns: "minmax(220px, 1fr) 110px 130px", gap: 12 } as const;
  return (
    <div className="mono" style={{ fontSize: 11.5, maxWidth: 520 }}>
      <div style={{ ...line, ...faint }}>
        <span>component</span>
        <span style={{ textAlign: "right" }}>tokens</span>
        <span style={{ textAlign: "right" }}>cost</span>
      </div>
      {cost.components.map((c) => (
        <div key={c.key} data-component={c.key} style={line}>
          <span>{LABELS[c.key] ?? c.key}</span>
          <span style={{ textAlign: "right" }}>{c.tokens === null ? "not counted" : count(c.tokens)}</span>
          <span style={{ textAlign: "right" }}>${c.cost_usd}</span>
        </div>
      ))}
      <div style={{ ...line, borderTop: "1px solid var(--faint)", marginTop: 3, paddingTop: 3 }}>
        <span>total, the gateway's recorded cost</span>
        <span />
        <span style={{ textAlign: "right" }}>${cost.cost_usd}</span>
      </div>
    </div>
  );
}

/** New and resent tool-result tokens by step. A step that sent nothing has no
 * row; one that was not measured says so and gets no bar. */
function StepChart({ steps }: { steps: RunCostStep[] }) {
  const sent = steps.filter((s) => s.sent_calls > 0);
  const measured = sent
    .flatMap((s) => [s.new_tokens_est, s.resent_tokens_est])
    .filter((n): n is number => n !== null);
  const top = Math.max(1, ...measured);
  const bar = (name: string, tokens: number, color: string) => (
    <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
      <div style={{ width: 160 }}>
        <div data-bar={name} style={{ width: `${(tokens / top) * 100}%`, height: 6, background: color }} />
      </div>
      <span style={faint}>
        {count(tokens)} {name}, estimate
      </span>
    </div>
  );
  return (
    <div className="mono" style={{ fontSize: 11, marginTop: 6 }}>
      <div style={faint}>tool-result tokens by step, estimate</div>
      {sent.map((s) => (
        <div key={s.step} data-step={s.step} style={{ display: "flex", gap: 10, marginTop: 3 }}>
          <span style={{ width: 56 }}>step {s.step}</span>
          {s.new_tokens_est === null || s.resent_tokens_est === null ? (
            <span style={faint}>not measured</span>
          ) : (
            <div>
              {bar("new", s.new_tokens_est, "var(--ember)")}
              {bar("resent", s.resent_tokens_est, "var(--faint)")}
            </div>
          )}
        </div>
      ))}
    </div>
  );
}

function Estimate({ estimate, steps }: { estimate: RunCostEstimate | null; steps: RunCostStep[] }) {
  if (estimate === null) return <Note>Tool results: the gateway gave no estimate.</Note>;
  const coverage = `measured on ${estimate.measured_calls} of ${estimate.sent_calls} sent calls`;
  if (estimate.measured_calls === 0) {
    return <Note>Tool results: no estimate: {coverage}.</Note>;
  }
  return (
    <div style={{ marginTop: 8 }}>
      <div className="mono" style={{ fontSize: 11.5 }}>
        {estimate.cost_usd_est === null ? (
          <div>Tool results, estimate: no cost could be estimated.</div>
        ) : (
          <div>Tool results, estimate: ${estimate.cost_usd_est}</div>
        )}
        {estimate.new_tokens_est !== null && estimate.resent_tokens_est !== null && (
          <div>
            Tokens, estimate: {count(estimate.new_tokens_est)} sent for the first time,{" "}
            {count(estimate.resent_tokens_est)} sent again
          </div>
        )}
      </div>
      <Note>
        Already inside the input lines above and not added to the total; {coverage}, with a cost on{" "}
        {estimate.priced_calls}.
      </Note>
      <StepChart steps={steps} />
    </div>
  );
}

function Ready({ cost }: { cost: RunCost }) {
  return (
    <>
      <Components cost={cost} />
      <Note>
        {count(cost.calls)} calls: {count(cost.sent_calls)} sent, {count(cost.cache_hits)} from the cache,{" "}
        {count(cost.blocked_calls)} blocked, {count(cost.other_calls)} other;{" "}
        {count(cost.guardrail_charges)} guardrail charge(s); {count(cost.price_row_missing_calls)} priced from a
        row this price book lacks.
      </Note>
      {cost.price_row_missing_calls > 0 && (
        <Note warn>
          Those calls' cost is right and its split is weighed at the fallback's rates. Give the console the
          gateway's own TOKENFUSE_PRICE_BOOK.
        </Note>
      )}
      {cost.fallback_priced_calls > 0 && (
        <Note warn>
          {count(cost.fallback_priced_calls)} call(s) were charged at the fallback rate: the price book had no row
          for their model.
        </Note>
      )}
      <Estimate estimate={cost.tool_results_estimate} steps={cost.steps} />
      <Note>
        Read from the gateway's call trace on this box; a run still going can be short of its last calls.
      </Note>
      <Note>
        Compute and memory are not in this split: the console reads no cloud bills, and CostCrew shows them.
      </Note>
    </>
  );
}

function why(reply: Exclude<RunCostReply, { state: "ready" }>): string {
  switch (reply.state) {
    case "unsupported":
      return `This gateway version has no run-cost command (it needs tokenfuse ${reply.needs} or later; found ${reply.found}).`;
    case "not_configured":
      return `The console cannot read this run's cost: ${reply.missing} is not set up.`;
    case "not_in_trace":
      return "The gateway trace on this box holds no calls of this run.";
    case "busy":
      return "Too many of these reads are running; try again in a moment.";
    case "unavailable":
      return `The run's cost could not be read: ${reply.detail}`;
  }
}

export function RunCostBody({ reply, error }: { reply: RunCostReply | null; error: MoneyError | null }) {
  if (error) return <Note warn>{describeMoneyError(error)}</Note>;
  if (reply === null) return <Note>Reading the trace...</Note>;
  if (reply.state !== "ready") return <Note>{why(reply)}</Note>;
  return <Ready cost={reply.cost} />;
}

export function RunCostBreakdown({ runId }: { runId: string }) {
  const [reply, setReply] = useState<RunCostReply | null>(null);
  const [error, setError] = useState<MoneyError | null>(null);
  useEffect(() => {
    let live = true;
    setReply(null);
    setError(null);
    fetchRunCost(runId).then(
      (r) => live && setReply(r),
      (e: MoneyError) => live && setError(e),
    );
    return () => {
      live = false;
    };
  }, [runId]);
  return (
    // The board scrolls sideways when it is narrow (see RunsBoard), so the panel
    // keeps to the visible left edge and wraps rather than running under it.
    <div
      role="region"
      aria-label={`Cost of run ${runId}`}
      style={{ position: "sticky", left: 0, maxWidth: 640, padding: "8px 20px 14px" }}
    >
      <RunCostBody reply={reply} error={error} />
    </div>
  );
}
