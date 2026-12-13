import { useEffect, useState, type ReactNode } from "react";
import { fetchFelyxSessions, fetchScenarioBrief, type FelyxSessions, type ScenarioBrief } from "../lib/scenarioBrief";
import { formatTimestamp, formatUsd } from "../lib/format";
import { prettyUnit } from "../lib/views";
import { Section } from "./dash";

/**
 * The bank demo scenario's own panels: FinOps (showback, chargeback, unit
 * economics, the routines agents run, spend by model and team, caching), the
 * behaviour incidents, and Felyx's sessions. Each renders nothing unless the
 * mock build answers its preview-only read, which only the bank scenario does
 * (`src/demo/meridianBank.ts`).
 */

function useBrief(): ScenarioBrief | null {
  const [brief, setBrief] = useState<ScenarioBrief | null>(null);
  useEffect(() => {
    let alive = true;
    void fetchScenarioBrief().then((b) => alive && setBrief(b));
    return () => {
      alive = false;
    };
  }, []);
  return brief;
}

const cell = { fontSize: 11.5, padding: "5px 10px" } as const;
const head = { ...cell, fontSize: 10, color: "var(--faint)", textTransform: "uppercase" as const, letterSpacing: "0.04em" };
const num = { ...cell, textAlign: "right" as const, fontVariantNumeric: "tabular-nums" as const };

function Table({ cols, rows, foot }: { cols: string[]; rows: ReactNode[][]; foot?: ReactNode[] }) {
  return (
    <div style={{ overflowX: "auto" }}>
      <table className="mono" style={{ width: "100%", borderCollapse: "collapse" }}>
        <thead>
          <tr>
            {cols.map((c, i) => (
              <th key={c} style={{ ...head, textAlign: i === 0 ? "left" : "right" }}>
                {c}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r, i) => (
            <tr key={i} style={{ borderTop: "1px solid var(--line)" }}>
              {r.map((v, j) => (
                <td key={j} style={j === 0 ? { ...cell, color: "var(--fg)" } : { ...num, color: "var(--dim)" }}>
                  {v}
                </td>
              ))}
            </tr>
          ))}
          {foot && (
            <tr style={{ borderTop: "1px solid var(--line-2)" }}>
              {foot.map((v, j) => (
                <td key={j} style={j === 0 ? { ...cell, color: "var(--fg)", fontWeight: 600 } : { ...num, color: "var(--fg)", fontWeight: 600 }}>
                  {v}
                </td>
              ))}
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}

const pct = (n: number) => `${(n * 100).toFixed(1)}%`;
const usd0 = (n: number) => `$${Math.round(n).toLocaleString("en-US")}`;
const short = (id: string) => id.split("/").slice(-2).join("/");

/** Money tab: the FinOps work of the month, by unit, team and model. */
export function BankFinOpsSections() {
  const b = useBrief();
  if (!b) return null;
  const [oct, nov, dec] = b.showback;
  const units = b.units.map((u) => u.unit);
  const rowOf = (m: typeof oct | undefined, unit: string) => m?.rows.find((r) => r.unit === unit);
  const sum = (xs: number[]) => xs.reduce((s, x) => s + x, 0);
  return (
    <>
      <Section title="Chargeback and showback" right={`${b.units.length} units · ${b.month} month to date (${b.mtd_days} days)`}>
        <Table
          cols={["unit", "cost centre", `${oct?.month ?? ""} charged`, `${nov?.month ?? ""} charged`, `${dec?.month ?? ""} to date`, "forecast", "budget", "of budget"]}
          rows={units.map((u) => {
            const d = rowOf(dec, u);
            return [
              prettyUnit(u),
              d?.cost_centre ?? "",
              usd0(rowOf(oct, u)?.chargeback_usd ?? 0),
              usd0(rowOf(nov, u)?.chargeback_usd ?? 0),
              usd0(d?.ai_spend_usd ?? 0),
              usd0(d?.forecast_month_end_usd ?? 0),
              usd0(d?.budget_usd ?? 0),
              d ? pct((d.forecast_month_end_usd ?? 0) / d.budget_usd) : "",
            ];
          })}
          foot={[
            "all units",
            "",
            usd0(sum(oct?.rows.map((r) => r.chargeback_usd ?? 0) ?? [])),
            usd0(sum(nov?.rows.map((r) => r.chargeback_usd ?? 0) ?? [])),
            usd0(sum(dec?.rows.map((r) => r.ai_spend_usd) ?? [])),
            usd0(sum(dec?.rows.map((r) => r.forecast_month_end_usd ?? 0) ?? [])),
            usd0(sum(dec?.rows.map((r) => r.budget_usd) ?? [])),
            "",
          ]}
        />
        <div className="mono" style={{ fontSize: 10.5, color: "var(--faint)", padding: "6px 10px 10px" }}>
          October and November are closed and charged back with the shared platform allocated by usage; December is showback until it closes.
        </div>
      </Section>

      <Section title="Unit economics" right="AI cost per business outcome against a person doing it">
        <Table
          cols={["unit", "outcome", "outcomes to date", "AI per outcome", "person per outcome", "cheaper by"]}
          rows={b.unit_economics.map((u) => [
            u.label,
            u.outcome,
            u.outcomes_mtd.toLocaleString("en-US"),
            `$${u.ai_cost_per_outcome_usd.toFixed(3)}`,
            `$${u.human_cost_per_outcome_usd.toFixed(2)}`,
            `${(u.human_cost_per_outcome_usd / u.ai_cost_per_outcome_usd).toFixed(1)}x`,
          ])}
        />
      </Section>

      <Section title="FinOps routines run by agents" right={`${b.recurring_tasks.length} routines`}>
        <Table
          cols={["routine", "agent", "cadence", "last run", "per run", "finding"]}
          rows={b.recurring_tasks.map((t) => [t.task, short(t.agent), t.cadence, formatTimestamp(t.last_run), `$${t.cost_per_run_usd.toFixed(2)}`, <span style={{ whiteSpace: "normal" }}>{t.findings}</span>])}
        />
      </Section>

      <Section title="Spend by model" right={b.model_mix_note}>
        <Table
          cols={["model", "agents", "calls", "spent", "share"]}
          rows={b.models.map((m) => [m.model, String(m.agents), m.calls.toLocaleString("en-US"), formatUsd(m.spentUsd), pct(m.spentUsd / b.totals.spent)])}
          foot={["fleet", String(b.totals.agents), b.totals.calls.toLocaleString("en-US"), formatUsd(b.totals.spent), "100%"]}
        />
      </Section>

      <Section title="Spend by team" right="teams roll up to their unit">
        <Table
          cols={["team", "unit", "agents", "calls", "spent"]}
          rows={b.teams.map((t) => [t.team, prettyUnit(t.unit), String(t.agents), t.calls.toLocaleString("en-US"), formatUsd(t.spentUsd)])}
          foot={["all teams", "", String(b.totals.agents), b.totals.calls.toLocaleString("en-US"), formatUsd(b.totals.spent)]}
        />
      </Section>

      {b.caching && (
        <Section title="Prompt caching" right={`saved ${usd0(b.caching.fleet.cache_saved_mtd_usd)} this month · average hit ${pct(b.caching.fleet.avg_hit_rate)}`}>
          <Table
            cols={["agent", "hit rate", "without cache", "saved"]}
            rows={b.caching.top.map((c) => [short(c.agent), c.hit_rate === null ? "-" : pct(c.hit_rate), c.without_cache_usd === null ? "-" : formatUsd(c.without_cache_usd), formatUsd(c.saved_usd)])}
          />
          <div className="mono" style={{ fontSize: 11, color: "var(--dim)", padding: "8px 10px" }}>
            <strong>{b.caching.incident.id}</strong> ({b.caching.incident.day}, {short(b.caching.incident.agent)}): {b.caching.incident.what} Fix: {b.caching.incident.fix}.
          </div>
          <ul className="mono" style={{ fontSize: 10.5, color: "var(--faint)", padding: "0 10px 10px 26px", margin: 0 }}>
            {b.caching.rules.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ul>
        </Section>
      )}
    </>
  );
}

/** Incidents tab: how the stack governs behaviour, and each case it caught. */
export function BankBehaviourSection() {
  const b = useBrief();
  if (!b) return null;
  return (
    <Section title="Behaviour, not only money" right={`${b.behaviour_incidents.length} incidents beyond budget`}>
      <div className="mono" style={{ fontSize: 11.5, color: "var(--dim)", padding: "6px 12px 10px", display: "flex", flexDirection: "column", gap: 4 }}>
        {b.explainer.map((l) => (
          <span key={l}>{l}</span>
        ))}
      </div>
      <div className="flex flex-col">
        {b.behaviour_incidents.map((i) => (
          <div key={i.id} style={{ borderTop: "1px solid var(--line)", padding: "8px 12px" }} className="mono flex flex-col gap-1">
            <span style={{ fontSize: 12, color: "var(--fg)" }}>
              <strong>{i.id}</strong> · {i.kind.replace(/_/g, " ")} · {i.severity} · {short(i.agent)} ({i.unit}, owner {i.agent_owner}) ·{" "}
              <span style={{ color: "var(--faint)" }}>{formatTimestamp(i.at)}</span>
            </span>
            <span style={{ fontSize: 11.5, color: "var(--dim)" }}>
              From {i.source}: {i.what}.
            </span>
            <span style={{ fontSize: 11, color: "var(--faint)" }}>Caught by {i.caught_by.join("; ")}.</span>
            <span style={{ fontSize: 11, color: "var(--mint)" }}>
              {i.response}. {i.outcome}.
            </span>
          </div>
        ))}
      </div>
    </Section>
  );
}

/** Record and Bus tabs: how every call becomes a record. */
export function BankLoggingSection() {
  const b = useBrief();
  if (!b?.caching) return null;
  return (
    <Section title="How every call is recorded" right="gateway record, bus, sealed record, FinOps exports">
      <ul className="mono" style={{ fontSize: 11.5, color: "var(--dim)", padding: "8px 12px 10px 28px", margin: 0, display: "flex", flexDirection: "column", gap: 4 }}>
        {b.caching.logging.map((l) => (
          <li key={l}>{l}</li>
        ))}
      </ul>
    </Section>
  );
}

/** Copilot tab: Felyx's model policy and its sessions, each with the
 * proposal it made and the signed outcome. */
export function FelyxSessionsPanel() {
  const [s, setS] = useState<FelyxSessions | null>(null);
  useEffect(() => {
    let alive = true;
    void fetchFelyxSessions().then((v) => alive && setS(v));
    return () => {
      alive = false;
    };
  }, []);
  if (!s) return null;
  return (
    <Section title="Felyx sessions" right={s.powers}>
      <div className="mono" style={{ fontSize: 11, color: "var(--faint)", padding: "6px 12px" }}>
        {s.model_policy}
      </div>
      {s.sessions.map((x) => (
        <div key={x.at} className="mono flex flex-col gap-1" style={{ borderTop: "1px solid var(--line)", padding: "8px 12px" }}>
          <span style={{ fontSize: 10.5, color: "var(--faint)" }}>
            {formatTimestamp(x.at)} · {x.user_name} ({x.user_role})
          </span>
          <span style={{ fontSize: 12, color: "var(--fg)" }}>{x.question}</span>
          <span style={{ fontSize: 11.5, color: "var(--dim)" }}>{x.answer}</span>
          {x.proposal && <span style={{ fontSize: 11.5, color: "var(--iris)" }}>Proposal: {x.proposal}</span>}
          <span style={{ fontSize: 11, color: "var(--mint)" }}>Outcome: {x.outcome}</span>
        </div>
      ))}
    </Section>
  );
}

type BankFacts = import("../demo/meridianBank").BankAgentFacts;
type BankHistory = { ts: string; kind: string; detail: string; actor: string; source?: string }[];

const factRow = (label: string, value: ReactNode) => (
  <div key={label} className="flex items-baseline gap-2 min-w-0">
    <span className="text-[10px] uppercase tracking-wider" style={{ color: "var(--faint)", width: 118, flexShrink: 0 }}>
      {label}
    </span>
    <span className="text-[11.5px] min-w-0" style={{ color: "var(--fg)" }}>
      {value}
    </span>
  </div>
);

const tok = (n: number | null) => (n === null ? "-" : n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n.toLocaleString("en-US"));

/** The bank scenario's profile of one agent: who answers for it, what its
 * job description allows and holds, and where its tokens and money went.
 * Shown on the agent card and on Agent 360, only when the record carries the
 * scenario's facts. */
export function BankAgentProfile({ facts, history }: { facts: BankFacts; history?: BankHistory }) {
  const f = facts;
  const heading = (t: string) => (
    <span className="mono" style={{ fontSize: 10.5, letterSpacing: "0.1em", textTransform: "uppercase", color: "var(--faint)", paddingTop: 6 }}>
      {t}
    </span>
  );
  return (
    <div className="flex flex-col gap-1.5" data-testid="bank-agent-profile">
      {heading("Profile")}
      <span className="text-[11.5px]" style={{ color: "var(--dim)" }}>
        {f.description}
      </span>
      {factRow("owner", `${f.ownerName}, ${f.ownerRole}`)}
      {factRow("unit", `${f.unitLabel} · ${f.costCentre}`)}
      {factRow("monthly budget", `${formatUsd(f.monthlyBudgetUsd)} · per run ${formatUsd(f.perRunCapUsd)}`)}
      {factRow("runs this month", `${f.runsMtd.toLocaleString("en-US")} · average ${formatUsd(f.avgRunCostUsd)} per run`)}
      {factRow("first-pass quality", `${(f.firstPassQuality * 100).toFixed(1)}%`)}
      {factRow("status", f.status)}
      {heading("Job description")}
      {f.denied.length === 0 ? (
        <span className="text-[11px]" style={{ color: "var(--faint)" }}>
          nothing held or denied beyond the fleet rules
        </span>
      ) : (
        <div className="flex flex-col gap-1">
          {f.denied.map((d) => (
            <span key={d} className="text-[11.5px]" style={{ color: /hold for a person/.test(d) ? "var(--amber)" : "var(--sev-high)" }}>
              {/hold for a person/.test(d) ? "held: " : "denied: "}
              {d}
            </span>
          ))}
        </div>
      )}
      {f.cacheHitRate !== null && (
        <>
          {heading("Tokens and cache, month to date")}
          {factRow("input", tok(f.inputTokensMtd))}
          {factRow("cache read", tok(f.cacheReadTokensMtd))}
          {factRow("cache write", tok(f.cacheWriteTokensMtd))}
          {factRow("output", tok(f.outputTokensMtd))}
          {factRow("cache hit rate", pct(f.cacheHitRate))}
          {factRow("without cache", f.costWithoutCacheUsd === null ? "-" : formatUsd(f.costWithoutCacheUsd))}
          {factRow("saved by cache", f.cacheSavedUsd === null ? "-" : formatUsd(f.cacheSavedUsd))}
        </>
      )}
      {f.incidents.length > 0 && (
        <>
          {heading("Incidents")}
          <span className="mono text-[11.5px]" style={{ color: "var(--sev-high)" }}>
            {f.incidents.join(" · ")}
          </span>
        </>
      )}
      {history && history.length > 0 && (
        <>
          {heading("Lifecycle")}
          {[...history]
            .sort((a, b) => a.ts.localeCompare(b.ts))
            .map((h, i) => (
              <div key={i} className="flex flex-col min-w-0" style={{ borderLeft: "2px solid var(--line-2)", paddingLeft: 8 }}>
                <span className="text-[11.5px]" style={{ color: "var(--fg)" }}>
                  {h.detail}
                </span>
                <span className="mono text-[10px]" style={{ color: "var(--faint)" }}>
                  {h.kind} · {h.source ?? h.actor} · {formatTimestamp(h.ts)}
                </span>
              </div>
            ))}
        </>
      )}
    </div>
  );
}
