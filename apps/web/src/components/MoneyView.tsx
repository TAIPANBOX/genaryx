import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  ackIncident,
  describeMoneyError,
  fetchIncidents,
  fetchRuns,
  fetchSavings,
  killRun,
  setBudget,
} from "../lib/money";
import { useMoneyStatus } from "../lib/useMoneyStatus";
import { useSession } from "../lib/useSession";
import { formatUsd } from "../lib/format";
import { sevColor, sevRank } from "../lib/dashData";
import { downloadCsv, downloadJson } from "../lib/download";
import {
  governedSavingsCaption,
  RUNS_EXPORT_COLUMNS,
  runsExportMeta,
  runsExportRows,
} from "../lib/moneyExport";
import type { Incident, MoneyError, MutationOutcome, Run, Savings } from "../moneyTypes";
import { MoneyEmptyState } from "./MoneyEmptyState";
import { RetainedReservationsSection } from "./RetainedReservations";
import { RetainedClosuresSection } from "./RetainedClosures";
import { RunsBoard } from "./RunsBoard";
import { UnitCapsSection } from "./UnitCaps";
import { BankFinOpsSections } from "./BankPanels";

/** The bank demo scenario adds its FinOps sections under the unit caps. */
const BANK_SCENARIO = import.meta.env.VITE_GENARYX_MOCK === "1" && import.meta.env.VITE_GENARYX_SCENARIO === "meridian-bank";

import { runAttentionRank } from "../lib/runStatus";
import { DashMain, Section, Composition, Feed } from "./dash";
import type { CompItem, FeedItem } from "./dash";
import { usePopover } from "../lib/popover";
import { AgentDetailCard } from "./AgentDetailCard";
import { SortBar, type SortDir } from "./SortBar";

const RUN_SORTS = [
  { key: "spend", label: "spend" },
  { key: "calls", label: "calls" },
  { key: "utilisation", label: "utilisation" },
  { key: "agent", label: "agent" },
  { key: "status", label: "status" },
];

function cmpRun(a: Run, b: Run, key: string): number {
  if (key === "calls") return a.calls - b.calls;
  if (key === "utilisation") {
    const ua = a.budget_usd ? a.spent_usd / a.budget_usd : 0;
    const ub = b.budget_usd ? b.spent_usd / b.budget_usd : 0;
    return ua - ub;
  }
  if (key === "agent") return a.agent_id.localeCompare(b.agent_id);
  // Killed, then refused, then flagged (fallback, no basis, identity warn).
  if (key === "status") return runAttentionRank(a) - runAttentionRank(b);
  return a.spent_usd - b.spent_usd; // spend (default)
}

const REFRESH_INTERVAL_MS = 20_000;
const RUNS_SHOWN = 18;

/**
 * The savings breakdown, and how often a budget actually broke.
 *
 * Its own component so the caption can be rendered and asserted without the
 * whole Money tab and its four reads: `budget_breaks` arrives on every refresh
 * and used to render only on Overview, so the Money tab said less about
 * savings than the summary card above it did.
 */
/** The Runs card's toolbar: the sort keys, then the export buttons pushed right. */
export function RunsToolbar({
  sort,
  onSort,
  exportButtons,
}: {
  sort: { key: string; dir: SortDir };
  onSort: (key: string, dir: SortDir) => void;
  exportButtons: ReactNode;
}) {
  return (
    <div className="flex items-center gap-2 px-5" style={{ paddingBottom: 8 }}>
      <SortBar options={RUN_SORTS} active={sort.key} dir={sort.dir} onChange={onSort} />
      <span className="flex-1" />
      {exportButtons}
    </div>
  );
}

export function GovernedSavingsSection({ savings }: { savings: Savings }) {
  const saved = savings.total_saved_usd;
  const items: CompItem[] = [
    { key: "blocked", label: "Runaway blocked", value: savings.blocked_spend_usd, total: saved, tone: "ember", valueText: formatUsd(savings.blocked_spend_usd) },
    { key: "cache", label: "Semantic cache", value: savings.cache_saved_usd, total: saved, tone: "mint", valueText: formatUsd(savings.cache_saved_usd) },
    { key: "router", label: "Model router", value: savings.router_saved_usd, total: saved, tone: "iris", valueText: formatUsd(savings.router_saved_usd) },
  ];
  return (
    <Section title="Governed savings" right={governedSavingsCaption(savings)}>
      <Composition items={items} />
    </Section>
  );
}

export function MoneyView({
  onOpenAgent,
  onOpenReplay,
  onExplainIncident,
}: {
  onOpenAgent: (agentId: string) => void;
  onOpenReplay: (runId: string) => void;
  /** "Explain with Felyx" (C1, docs/PHASE6-C1.md): hands the incident id up
   * to `AppShell`, which switches to the Copilot pane and seeds it with a
   * `copilot_explain` round trip - this view never calls the copilot itself,
   * see `AppShell.tsx`'s `onExplainIncident` doc comment. */
  onExplainIncident: (incidentId: string) => void;
}) {
  const status = useMoneyStatus();
  const ready = status?.state === "ready";
  const session = useSession();
  const { open } = usePopover();
  const openAgent = useCallback(
    (agentId: string, rect: DOMRect) =>
      open(<AgentDetailCard agentId={agentId} onOpenFull={onOpenAgent} onReplay={onOpenReplay} />, { anchor: rect }),
    [open, onOpenAgent, onOpenReplay],
  );

  const [runs, setRuns] = useState<Run[] | null>(null);
  const [incidents, setIncidents] = useState<Incident[] | null>(null);
  const [savings, setSavings] = useState<Savings | null>(null);
  const [error, setError] = useState<MoneyError | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [sort, setSort] = useState<{ key: string; dir: SortDir }>({ key: "spend", dir: "desc" });

  const refresh = useCallback(async () => {
    if (!ready) return;
    try {
      const [r, i, s] = await Promise.all([fetchRuns(), fetchIncidents(), fetchSavings()]);
      setRuns(r);
      setIncidents(i);
      setSavings(s);
      setError(null);
    } catch (err) {
      setError(err as MoneyError);
    }
  }, [ready]);

  useEffect(() => {
    void refresh();
    const id = window.setInterval(() => void refresh(), REFRESH_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [refresh]);

  const afterMutation = useCallback(
    (outcome: MutationOutcome) => {
      setNotice(
        outcome.bus_recorded
          ? `${outcome.summary} - signed console_command recorded, visible in the Bus tab.`
          : `${outcome.summary} (bus journal not recorded: ${outcome.bus_error ?? "unknown reason"})`,
      );
      void refresh();
    },
    [refresh],
  );

  // Each of these three sets the SAME `error` state `refresh()` above uses,
  // so a rejection (most notably a 403 `role_required` - docs/CONSOLE-IDP.md)
  // renders through the existing banner rather than vanishing as an unhandled
  // rejection. Still rethrown after: `ConfirmButton`'s break-glass ceremony
  // and `BudgetEditor`'s dialog both branch on resolve-vs-reject (the latter
  // deliberately stays open on failure so the operator can retry without
  // re-entering the amount/reason) - swallowing the rejection here would
  // make both ceremonies close as if they had succeeded.
  const handleKill = useCallback(
    async (runId: string, reason: string) => {
      try {
        afterMutation(await killRun(runId, reason));
      } catch (err) {
        setError(err as MoneyError);
        throw err;
      }
    },
    [afterMutation],
  );
  const handleSetBudget = useCallback(
    async (runId: string, budgetUsd: number, reason: string) => {
      try {
        afterMutation(await setBudget(runId, budgetUsd, reason));
      } catch (err) {
        setError(err as MoneyError);
        throw err;
      }
    },
    [afterMutation],
  );
  const handleAck = useCallback(
    async (id: string) => {
      try {
        afterMutation(await ackIncident(id));
      } catch (err) {
        setError(err as MoneyError);
        throw err;
      }
    },
    [afterMutation],
  );

  const topRuns = useMemo(() => {
    const sign = sort.dir === "desc" ? -1 : 1;
    return (runs ?? [])
      .slice()
      .sort((a, b) => cmpRun(a, b, sort.key) * sign)
      .slice(0, RUNS_SHOWN);
  }, [runs, sort]);
  const topIncidents = useMemo(
    () =>
      (incidents ?? [])
        .slice()
        .sort((a, b) => sevRank(b.severity) - sevRank(a.severity) || b.occurrences - a.occurrences)
        .slice(0, 7),
    [incidents],
  );

  if (!ready) {
    return <MoneyEmptyState status={status} />;
  }

  const allRuns = runs ?? [];
  // Fleet-wide totals (spend, active runs, calls, saved, open incidents) are
  // deliberately NOT recomputed here: they are the same numbers Overview's
  // own KPI band already shows (docs task 2026-07-24, "slim the duplicated
  // headers") - re-printing them above the Runs table would just repeat
  // Overview's header a second time. The savings composition keeps its own
  // total inside `GovernedSavingsSection`; nothing else from the old band is
  // kept.

  // Not a hook: this sits below an early return, and the value must be taken
  // at the moment the operator clicks rather than at the last render.
  const exportMeta = () =>
    runsExportMeta({
      shown: topRuns.length,
      total: allRuns.length,
      environment: window.location.host || "unknown",
      takenAt: new Date().toISOString(),
    });

  const incidentFeed: FeedItem[] = topIncidents.map((inc) => ({
    key: inc.id,
    color: sevColor(inc.severity),
    title: inc.kind.replace(/_/g, " "),
    sub: `${inc.run_id ?? inc.agent_id ?? "fleet"} · ${inc.occurrences}×`,
    onClick: inc.agent_id ? (rect) => openAgent(inc.agent_id as string, rect) : undefined,
    // "Explain with Felyx" (C1, docs/PHASE6-C1.md) sits beside the existing
    // Ack control rather than replacing it - explaining and acknowledging
    // are independent operator actions, so both stay reachable per row.
    action: (
      <span className="flex items-center gap-1.5">
        <button
          type="button"
          className="icon-btn"
          style={{ width: "auto", padding: "0 9px", fontSize: 11, color: "var(--iris)" }}
          title="Explain this incident with Felyx"
          onClick={() => onExplainIncident(inc.id)}
        >
          Explain
        </button>
        {inc.acknowledged ? (
          <span className="mono" style={{ fontSize: 10, color: "var(--faint)" }}>ack'd</span>
        ) : (
          <button
            type="button"
            className="icon-btn"
            style={{ width: "auto", padding: "0 9px", fontSize: 11 }}
            title="Acknowledge incident"
            onClick={() => void handleAck(inc.id)}
          >
            Ack
          </button>
        )}
      </span>
    ),
  }));

  return (
    <div className="flex-1 min-h-0 overflow-y-auto thin-scroll px-5 py-4 flex flex-col gap-4">
      {notice && (
        <div className="d-card px-3 py-2 mono" style={{ fontSize: 11.5, color: "var(--mint)" }}>
          {notice}
        </div>
      )}
      {error && (
        <div className="d-card px-3 py-2 mono" style={{ fontSize: 11.5, color: "var(--sev-high)" }}>
          {describeMoneyError(error, session?.role)}
        </div>
      )}

      {runs === null ? (
        <div className="mono" style={{ fontSize: 12, color: "var(--faint)" }}>
          loading money plane...
        </div>
      ) : (
        // No fleet-wide KPI band here (see the doc comment above `saved`):
        // Money leads straight with what is unique to it - the Runs table,
        // the savings breakdown, and Incidents. Overview's own KPI band is
        // one click away for the AI spend / active runs / model calls /
        // open incidents totals.
        <DashMain
          primary={
            <div className="flex flex-col gap-4">
            <Section
              title="Runs"
              right={`top ${Math.min(RUNS_SHOWN, allRuns.length)} of ${allRuns.length} · full stream in Bus`}
            >
              <RunsToolbar
                sort={sort}
                onSort={(key, dir) => setSort({ key, dir })}
                exportButtons={
                  <>
                    {/* Exports the WHOLE list the money plane returned, never the
                        sorted top slice on screen, and the meta block says which
                        of the two the reader is holding. It also carries the
                        fields the table cannot fit (last_seen) and the ones it
                        now shows only in passing (unit, model, cache hits). */}
                    <button
                      type="button"
                      className="mono text-[11.5px] px-3 py-1 rounded"
                      style={{ background: "var(--panel-2)", color: "var(--dim)", border: "1px solid var(--line)" }}
                      title={`Every one of the ${allRuns.length} run(s) this console received, not the ${topRuns.length} shown`}
                      onClick={() => downloadCsv("genaryx-money-runs.csv", RUNS_EXPORT_COLUMNS, runsExportRows(allRuns), exportMeta())}
                    >
                      Export CSV
                    </button>
                    <button
                      type="button"
                      className="mono text-[11.5px] px-3 py-1 rounded"
                      style={{ background: "var(--panel-2)", color: "var(--dim)", border: "1px solid var(--line)" }}
                      title={`Every one of the ${allRuns.length} run(s) this console received, not the ${topRuns.length} shown`}
                      onClick={() => downloadJson("genaryx-money-runs.json", runsExportRows(allRuns), exportMeta())}
                    >
                      Export JSON
                    </button>
                  </>
                }
              />
              <RunsBoard
                runs={topRuns}
                onKill={handleKill}
                onSetBudget={handleSetBudget}
                onOpenAgentAt={openAgent}
                onReplayRun={onOpenReplay}
              />
            </Section>
            {/* Business units against their central month caps, the cap
                every gateway enforces per unit (unit_budget_exceeded). */}
            <UnitCapsSection />
            {BANK_SCENARIO && <BankFinOpsSections />}
            </div>
          }
          rail={
            <>
              {savings && <GovernedSavingsSection savings={savings} />}
              <RetainedReservationsSection />
              <RetainedClosuresSection />
              <Section title="Incidents" right="worst first">
                <Feed items={incidentFeed} empty="no incidents" />
              </Section>
            </>
          }
        />
      )}
    </div>
  );
}
