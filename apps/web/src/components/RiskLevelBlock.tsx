import type { ReactNode } from "react";
import type { IdryxRiskPlane, IdryxRiskReason, IdryxRiskReport, IdryxRiskRow } from "../identityTypes";
import { cssVar } from "../lib/cssVars";
import { bounded, riskAge, riskMark, riskTime, type RiskKey, type RiskRead, type RiskSubject } from "../lib/riskLevel";
import { SeverityBadge } from "./SeverityBadge";

/** `baseline` is neutral and never green: it says that no rule fired, not that
 * the agent is safe. */
const TONE: Partial<Record<RiskKey, string>> = {
  critical: "var(--sev-critical)",
  high: "var(--sev-high)",
  elevated: "var(--sev-medium)",
};

/** Whether the badge shows a level that stands. Everything else, `unknown`
 * included, is an empty dashed frame. */
const FIRM: ReadonlySet<RiskKey> = new Set(["critical", "high", "elevated", "baseline"]);

interface RiskProps {
  who: RiskSubject;
  read: RiskRead;
  nowMs: number;
}

/** The level of one agent as a badge, or the words for having none. */
export function RiskBadge({ who, read, nowMs }: RiskProps) {
  const { key, label, means, stale } = riskMark(who, read, nowMs);
  if (key === "none") {
    return (
      <span data-risk={key} title={means} style={{ color: "var(--faint)" }}>
        {label}
      </span>
    );
  }
  const firm = FIRM.has(key) && !stale;
  return (
    <span
      className="badge"
      data-risk={key}
      title={`${label}. ${means}`}
      style={{
        ...cssVar("tone", TONE[key] ?? "var(--dim)"),
        display: "inline-block",
        verticalAlign: "middle",
        maxWidth: "100%",
        overflow: "hidden",
        textOverflow: "ellipsis",
        borderStyle: firm ? "solid" : "dashed",
        ...(firm ? {} : { background: "transparent", borderColor: "var(--dim)" }),
      }}
    >
      {FIRM.has(key) || key === "loading" ? label : `? ${label}`}
    </span>
  );
}

const LINES_SHOWN = 32;

/** One named list of the block; nothing where the list is empty. */
function Group<T>({ id, title, items, line }: { id: string; title: string; items: readonly T[]; line: (item: T) => ReactNode }) {
  if (items.length === 0) return null;
  return (
    <div className="flex flex-col gap-1" data-risk-group={id}>
      <span className="text-[10px] uppercase tracking-wider" style={{ color: "var(--faint)" }}>
        {title}
      </span>
      {items.slice(0, LINES_SHOWN).map((item, i) => (
        <div key={i} className="flex flex-wrap items-baseline gap-x-2.5 gap-y-0.5 text-[11px] min-w-0" style={{ color: "var(--dim)", overflowWrap: "anywhere" }}>
          {line(item)}
        </div>
      ))}
      {items.length > LINES_SHOWN && (
        <span className="text-[11px]" style={{ color: "var(--faint)" }}>
          and {items.length - LINES_SHOWN} more
        </span>
      )}
    </div>
  );
}

function Name({ children }: { children: string }) {
  return (
    <span className="mono min-w-0" style={{ color: "var(--fg)" }}>
      {bounded(children)}
    </span>
  );
}

/** A list of names in one line, cut like the groups are. */
function listed(names: readonly string[], separator = ", "): string {
  const kept = names.slice(0, LINES_SHOWN).map(bounded).join(separator);
  return names.length > LINES_SHOWN ? `${kept}, and ${names.length - LINES_SHOWN} more` : kept;
}

function findingLine(f: IdryxRiskReason): ReactNode {
  return (
    <>
      <Name>{f.detector}</Name> <SeverityBadge severity={bounded(f.severity)} /> <span>{bounded(f.class)}</span>{" "}
      <span style={{ color: "var(--faint)" }}>
        {f.until === "record" ? "until the record changes" : `until ${riskTime(f.until)}`}
        {f.findings > 1 && `, ${f.findings} findings`}
      </span>
    </>
  );
}

function planeLine(planes: ReadonlyMap<string, IdryxRiskPlane>) {
  return (name: string): ReactNode => {
    const p = planes.get(name);
    return (
      <>
        <Name>{name}</Name> <span>{p ? bounded(p.state.replace(/_/g, " ")) : "not described"}</span>{" "}
        {p && p.why.length > 0 && <span>{listed(p.why, "; ")}</span>}{" "}
        {p && p.silent.length > 0 && (
          <span style={{ color: "var(--faint)" }}>could not answer in full: {listed(p.silent)}</span>
        )}
      </>
    );
  };
}

function Standing({ row, report }: { row: IdryxRiskRow; report: IdryxRiskReport }) {
  const planes = new Map(report.planes.map((p) => [p.plane, p]));
  const plane = planeLine(planes);
  const partly = report.planes
    .filter((p) => p.state === "read" && p.silent.length > 0 && !row.not_observed.includes(p.plane))
    .map((p) => p.plane);
  // Where a claim is why the level is unknown, idryx puts it among the reasons.
  const claimed = row.level === "unknown" ? row.claimed.slice(row.reasons.length) : row.claimed;
  return (
    <>
      {row.at_least && (
        <span className="text-[11px]" style={{ color: "var(--dim)" }}>
          This is a lower bound: what was not read or did not see this agent could raise it.
        </span>
      )}
      <Group id="reasons" title="Findings behind it" items={row.reasons} line={findingLine} />
      <Group
        id="compound"
        title="Raised to critical by"
        items={row.compound.length > 0 ? [listed(row.compound, " + ")] : []}
        line={(s) => <span className="mono">{s}</span>}
      />
      <Group id="not_read" title="Not read" items={row.not_read} line={plane} />
      <Group id="not_observed" title="Did not see this agent" items={row.not_observed} line={plane} />
      <Group id="partly" title="Read, and some detectors could not answer" items={partly} line={plane} />
      <Group id="declared_out" title="Declared out by the operator" items={row.declared_out} line={plane} />
      <Group id="notes" title="Notes, which move no level" items={row.notes} line={findingLine} />
      <Group id="claimed" title="About a claim of this name" items={claimed} line={findingLine} />
    </>
  );
}

/**
 * The level idryx gives one agent and everything it stands on (invariant 61).
 * The rule, the findings and the planes are idryx's; this console adds only how
 * old the answer is, and what to call it when there is none.
 */
export function RiskLevelBlock({ who, read, nowMs }: RiskProps) {
  const { means } = riskMark(who, read, nowMs);
  const row = read.state === "read" ? read.rows.get(who.id) : undefined;
  const age = read.state === "read" ? riskAge(read.report.computed_at, nowMs) : null;
  return (
    <div className="flex flex-col gap-2 min-w-0">
      <div className="flex flex-wrap items-center gap-2 min-w-0">
        <RiskBadge who={who} read={read} nowMs={nowMs} />
      </div>
      <span className="text-[11px]" style={{ color: "var(--dim)", overflowWrap: "anywhere" }}>
        {means}
      </span>
      {read.state === "read" && row && <Standing row={row} report={read.report} />}
      {read.state === "read" && age && (
        <span className="text-[11px]" style={{ color: "var(--faint)", overflowWrap: "anywhere" }}>
          Computed by idryx at {riskTime(read.report.computed_at)}, {age.text}
          {row && <> &middot; attestation {bounded(row.context.attestation)}</>}
          {age.stale && (
            <span style={{ color: "var(--sev-medium)" }}>
              {" "}
              Stale: idryx computes a new one when asked. Read it again before relying on it.
            </span>
          )}
        </span>
      )}
    </div>
  );
}
