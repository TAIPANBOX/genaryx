import { useMemo, useState } from "react";
import { isAgentIdentity } from "../lib/access";
import { cssVar } from "../lib/cssVars";
import { SCREEN_LIMITS, delegationText, sourceLabel } from "../lib/delegationChains";
import { RISK_KEYS, riskFailure, riskMark, riskTime, riskAge, worstFirst, type RiskKey, type RiskRead } from "../lib/riskLevel";
import { RiskBadge } from "./RiskLevelBlock";
import { IDENTITY_TYPES, type IdryxIdentity, type IdryxRemediation } from "../identityTypes";

const COLUMNS = "130px minmax(300px, 1fr) 150px 90px 130px 110px 80px 60px 70px 70px 150px 150px 120px 180px";

const HEADERS = [
  "type",
  "id",
  "risk",
  "source",
  "owner",
  "runtime",
  "privileged",
  "perms",
  "events",
  "alerts",
  "created",
  "last used",
  "idryx suggests",
  "on_behalf_of",
];

/** Every timestamp and free-text field on `IdryxIdentity` is
 * `#[serde(default)]` on a `String`, so an unrecorded one arrives as `""`.
 * A dash is that emptiness, and the legend below the filter chips says so on
 * the page: "-" under `last used` is idryx having no timestamp, which is a
 * weaker statement than the identity never having been used. */
function Absent() {
  return <span style={{ color: "var(--faint)" }}>-</span>;
}

function TextCell({ value, mono = true }: { value: string; mono?: boolean }) {
  if (value === "") return <Absent />;
  return (
    <span className={`${mono ? "mono " : ""}truncate text-[11.5px]`} title={value} style={{ color: "var(--dim)" }}>
      {value}
    </span>
  );
}

/**
 * One of idryx's own suggestions, opened under the row.
 *
 * `code` is rendered as what it is and nothing more. idryx sends it beside
 * every explanation and NOTHING in this console, in the connector, or in the
 * wire types establishes what it holds, so it is not labelled a fix command,
 * a policy document or a patch. It is shown verbatim, whole, with a line
 * saying the console does not interpret it. Guessing at it here would put a
 * sentence in an operator's head that no evidence supports.
 */
function SuggestionDetail({ label, suggestion }: { label: string; suggestion: IdryxRemediation }) {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center gap-2">
        <span className="badge" style={cssVar("tone", suggestion.kind === "rotation" ? "var(--sev-medium)" : "var(--sev-info)")}>
          {suggestion.kind || "(no kind)"}
        </span>
        <span className="mono text-[10px]" style={{ color: "var(--faint)" }}>
          {label}
        </span>
        <span className="mono text-[10px]" style={{ color: "var(--faint)" }}>
          {suggestion.created_at !== "" ? `created ${suggestion.created_at}` : "no created_at from idryx"}
        </span>
      </div>
      <span className="text-[11.5px]" style={{ color: "var(--dim)", lineHeight: 1.6 }}>
        {suggestion.explanation !== "" ? suggestion.explanation : "no explanation from idryx"}
      </span>
      {suggestion.code !== "" && (
        <>
          <span className="mono text-[10px]" style={{ color: "var(--faint)" }}>
            code, exactly as idryx sent it. This console does not interpret it and makes no claim about what it is for.
          </span>
          <pre
            className="mono text-[11px] px-3 py-2"
            style={{
              color: "var(--fg)",
              background: "var(--panel-2)",
              border: "1px solid var(--line)",
              borderRadius: 8,
              whiteSpace: "pre-wrap",
              wordBreak: "break-word",
              margin: 0,
            }}
          >
            {suggestion.code}
          </pre>
        </>
      )}
    </div>
  );
}

/** One accent per identity type, reusing the existing per-source palette
 * (`--src-*`) rather than inventing new CSS tokens - arbitrary but
 * consistent, matching how `cssVar()` lets any call site supply a color
 * without touching `index.css`. */
const TYPE_DOT: Record<string, string> = {
  human: "var(--src-engram)",
  service_account: "var(--src-verdryx)",
  key: "var(--src-mockryx)",
  agent: "var(--src-qryx)",
  mcp_server: "var(--src-tokenfuse)",
};

function TypeChip({ type }: { type: string }) {
  return (
    <span className="chip" style={cssVar("dot", TYPE_DOT[type] ?? "var(--faint)")}>
      <span className="dot" aria-hidden="true" />
      {type || "(unknown)"}
    </span>
  );
}

/** Type-filter chips: empty selection means no filter (show every type);
 * clicking a chip narrows the list to the union of selected types - same
 * "select to narrow" convention a faceted filter normally uses. */
function TypeFilterChips({
  active,
  onToggle,
}: {
  active: ReadonlySet<string>;
  onToggle: (t: string) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-1.5 px-5" role="group" aria-label="Filter by identity type">
      {IDENTITY_TYPES.map((t) => {
        const on = active.has(t);
        return (
          <button
            key={t}
            type="button"
            className="chip"
            style={{ ...cssVar("dot", TYPE_DOT[t] ?? "var(--faint)"), cursor: "pointer", opacity: on ? 1 : 0.45 }}
            aria-pressed={on}
            onClick={() => onToggle(t)}
          >
            <span className="dot" aria-hidden="true" />
            {t}
          </button>
        );
      })}
    </div>
  );
}

const RISK_FILTER_LABEL: Record<RiskKey, string> = {
  other: "unrecognised",
  critical: "critical",
  high: "high",
  elevated: "elevated",
  not_read: "not read",
  not_reported: "not reported",
  unknown: "unknown",
  loading: "reading",
  baseline: "baseline",
  none: "no level",
};

/** One chip for each level somebody has, with how many have it. A chosen level
 * nobody has any more keeps its chip, or it could not be let go of. */
function RiskFilterChips({
  counts,
  active,
  onToggle,
}: {
  counts: ReadonlyMap<RiskKey, number>;
  active: ReadonlySet<RiskKey>;
  onToggle: (k: RiskKey) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-1.5 px-5" role="group" aria-label="Filter by risk level">
      <span className="text-[11px]" style={{ color: "var(--faint)" }}>
        risk
      </span>
      {RISK_KEYS.filter((k) => counts.has(k) || active.has(k)).map((k) => (
        <button
          key={k}
          type="button"
          className="chip"
          style={{ cursor: "pointer", opacity: active.has(k) ? 1 : 0.6, paddingLeft: 9 }}
          aria-pressed={active.has(k)}
          onClick={() => onToggle(k)}
        >
          {RISK_FILTER_LABEL[k]} {counts.get(k) ?? 0}
        </button>
      ))}
    </div>
  );
}

function toggled<T>(set: ReadonlySet<T>, item: T): ReadonlySet<T> {
  const next = new Set(set);
  if (!next.delete(item)) next.add(item);
  return next;
}

/**
 * The Identities list (docs/PHASE3.md W2): `GET /api/identities`, with
 * type-filter chips (human/service_account/key/agent/mcp_server). `events`/
 * `alerts` render as explicit labeled COUNTS, never as if they were
 * clickable object lists (idryx: "events and alerts are integer COUNTS,
 * not the objects" - `crates/connectors/src/idryx.rs`). `on_behalf_of`
 * renders one chain per source, with an arrow only inside a chain that source
 * gave (`lib/delegationChains.ts`, invariant 60).
 *
 * `runtime`, `created`, `last_used` and idryx's two attached suggestions
 * (`remediation`, `rotation`) are on the wire and were rendered nowhere until
 * 2026-08-26. `last_used` in particular is what an access review is FOR: a
 * privileged service account last used eight months ago is the finding, and
 * this table could not show it. The suggestions open under the row rather
 * than into a tooltip, because `explanation` and `code` are both long enough
 * that a tooltip would truncate them and neither survives a screenshot.
 *
 * `risk` is the level idryx gives each agent, read apart from the identities: a
 * box with no level to give keeps every row, and each agent on it says that the
 * level is missing (invariant 61).
 */
export function IdentityList({
  identities,
  risk,
  nowMs,
  onOpenAgent,
}: {
  identities: IdryxIdentity[];
  risk: RiskRead;
  /** The clock the age of the levels is told by. */
  nowMs: number;
  /** Phase-3 wave-3 deep link (docs/PHASE3.md W3): opens the Agent 360 card
   * for a row's `id`. */
  onOpenAgent: (agentId: string) => void;
}) {
  const [activeTypes, setActiveTypes] = useState<ReadonlySet<string>>(new Set());
  const [openId, setOpenId] = useState<string | null>(null);

  const [activeRisks, setActiveRisks] = useState<ReadonlySet<RiskKey>>(new Set());
  const [byRisk, setByRisk] = useState(false);

  // By `risk` and not by the clock: a level that goes stale keeps its place.
  const riskKeys = useMemo(
    () => new Map(identities.map((i) => [i.id, riskMark({ id: i.id, agent: isAgentIdentity(i) }, risk, 0).key])),
    [identities, risk],
  );
  const riskCounts = useMemo(() => {
    const counts = new Map<RiskKey, number>();
    for (const k of riskKeys.values()) counts.set(k, (counts.get(k) ?? 0) + 1);
    return counts;
  }, [riskKeys]);

  const rows = useMemo(() => {
    const keyOf = (i: IdryxIdentity): RiskKey => riskKeys.get(i.id) ?? "none";
    const kept = identities.filter(
      (i) =>
        (activeTypes.size === 0 || activeTypes.has(i.type) || (activeTypes.has("agent") && isAgentIdentity(i))) &&
        (activeRisks.size === 0 || activeRisks.has(keyOf(i))),
    );
    return byRisk ? worstFirst(kept, keyOf) : kept;
  }, [identities, activeTypes, activeRisks, byRisk, riskKeys]);

  const failure = riskFailure(risk);
  const age = risk.state === "read" ? riskAge(risk.report.computed_at, nowMs) : null;

  return (
    <div className="flex flex-col gap-2">
      <TypeFilterChips active={activeTypes} onToggle={(t) => setActiveTypes((s) => toggled(s, t))} />
      <RiskFilterChips counts={riskCounts} active={activeRisks} onToggle={(k) => setActiveRisks((s) => toggled(s, k))} />

      {failure !== null && (
        <span className="text-[11.5px] px-5" style={{ color: "var(--sev-medium)", overflowWrap: "anywhere" }}>
          {failure.replace(/[^.]$/, "$&.")} The rest of this table does not depend on it.
        </span>
      )}
      {risk.state === "read" && age && (
        <span className="text-[11px] px-5" style={{ color: age.stale ? "var(--sev-medium)" : "var(--faint)", overflowWrap: "anywhere" }}>
          Risk is the level idryx gives each agent, computed at {riskTime(risk.report.computed_at)}, {age.text}.
          {age.stale && " Stale: Refresh reads it again."} Open an agent for what its level stands on.
        </span>
      )}

      <span className="text-[11px] px-5" style={{ color: "var(--faint)" }}>
        A dash is a field idryx sent empty, which means it recorded no value. An empty "last used" is not the same
        claim as never used.
      </span>

      {identities.length === 0 ? (
        <div className="px-5 py-6 mono" style={{ color: "var(--faint)", fontSize: 12 }}>
          no identities in this snapshot.
        </div>
      ) : rows.length === 0 ? (
        <div className="px-5 py-6 mono" style={{ color: "var(--faint)", fontSize: 12 }}>
          no identities match the selected filters.
        </div>
      ) : (
        <div style={{ overflowX: "auto" }}>
          <div
            className="grid gap-3 px-5 py-2"
            style={{ gridTemplateColumns: COLUMNS, borderBottom: "1px solid var(--line)" }}
          >
            {HEADERS.map((label) => label === "risk" ? (
              <button
                key={label}
                type="button"
                className="mono text-left"
                aria-pressed={byRisk}
                title={byRisk ? "Back to the order idryx lists them in" : "Sort the worst level first"}
                style={{
                  fontSize: 10,
                  letterSpacing: "0.08em",
                  textTransform: "uppercase",
                  color: byRisk ? "var(--fg)" : "var(--faint)",
                  background: "none",
                  border: "none",
                  padding: 0,
                  cursor: "pointer",
                }}
                onClick={() => setByRisk((v) => !v)}
              >
                risk {byRisk ? "\u2193" : "\u2195"}
              </button>
            ) : (
              <span
                key={label}
                className="mono"
                style={{ fontSize: 10, letterSpacing: "0.08em", textTransform: "uppercase", color: "var(--faint)" }}
              >
                {label}
              </span>
            ))}
          </div>
          {rows.map((i) => {
            const suggestions: [string, IdryxRemediation][] = [
              ...(i.remediation ? ([["remediation", i.remediation]] as [string, IdryxRemediation][]) : []),
              ...(i.rotation ? ([["rotation", i.rotation]] as [string, IdryxRemediation][]) : []),
            ];
            const open = openId === i.id;
            const delegation = delegationText(i, SCREEN_LIMITS);
            return (
              <div key={i.id} data-identity={i.id}>
              <div className="grid items-center gap-3 px-5 py-2.5 bus-row" style={{ gridTemplateColumns: COLUMNS }}>
                <span className="flex flex-wrap items-center gap-1">
                  <TypeChip type={i.type} />
                  {i.type !== "agent" && isAgentIdentity(i) && <TypeChip type="agent" />}
                </span>
                <button
                  type="button"
                  className="mono truncate text-[12px] text-left"
                  title={`Open Agent 360 for ${i.id}`}
                  style={{ color: "var(--fg)", background: "none", border: "none", padding: 0, cursor: "pointer" }}
                  onClick={() => onOpenAgent(i.id)}
                >
                  {i.id}
                </button>
                <span className="min-w-0 truncate">
                  <RiskBadge who={{ id: i.id, agent: isAgentIdentity(i) }} read={risk} nowMs={nowMs} />
                </span>
                <span className="mono truncate text-[11px]" style={{ color: "var(--dim)" }}>
                  {sourceLabel(i)}
                </span>
                <TextCell value={i.owner} />
                <TextCell value={i.runtime} />
                <span>
                  {i.privileged ? (
                    <span className="badge" style={cssVar("tone", "var(--sev-high)")}>
                      yes
                    </span>
                  ) : (
                    <Absent />
                  )}
                </span>
                <span className="mono tabular text-[12px]" style={{ color: "var(--fg)" }}>
                  {i.permissions.length}
                </span>
                <span className="mono tabular text-[12px]" style={{ color: "var(--dim)" }} title="event count, not the objects">
                  {i.events}
                </span>
                <span className="mono tabular text-[12px]" style={{ color: "var(--dim)" }} title="alert count, not the objects">
                  {i.alerts}
                </span>
                <TextCell value={i.created} />
                <TextCell value={i.last_used} />
                <span className="flex items-center gap-1">
                  {suggestions.length === 0 ? (
                    <Absent />
                  ) : (
                    <button
                      type="button"
                      className="chip"
                      aria-expanded={open}
                      style={{ ...cssVar("dot", "var(--sev-info)"), cursor: "pointer" }}
                      onClick={() => setOpenId(open ? null : i.id)}
                    >
                      <span className="dot" aria-hidden="true" />
                      {suggestions.map(([, s]) => s.kind || "(no kind)").join(" + ")}
                    </button>
                  )}
                </span>
                <span
                  className="mono truncate text-[11px]"
                  style={{ color: "var(--faint)" }}
                  title={delegation === "" ? undefined : delegation}
                >
                  {delegation === "" ? "-" : delegation}
                </span>
              </div>
              {open && suggestions.length > 0 && (
                <div className="px-5 py-3 flex flex-col gap-4" style={{ background: "var(--panel-2)", borderBottom: "1px solid var(--line)" }}>
                  {suggestions.map(([label, s]) => (
                    <SuggestionDetail key={label} label={label} suggestion={s} />
                  ))}
                </div>
              )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
