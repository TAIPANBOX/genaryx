import type { IdentityError, IdryxRiskReason, IdryxRiskReport, IdryxRiskRow } from "../identityTypes";
import { describeIdentityError, fetchRisk } from "./identity";
import { visibleText } from "./policyExport";

/**
 * The risk level of an agent, as idryx gave it (invariant 61).
 *
 * This console computes no level. What it decides is how to say that there is
 * none: an agent idryx has no row for, a document that did not come, a level it
 * does not know and a document gone stale each have words of their own, and none
 * of them reads as `baseline`.
 */

/** One reading of `identity_risk`. A failure stays a failure. */
export type RiskRead =
  | { state: "loading" }
  | { state: "read"; report: IdryxRiskReport; rows: ReadonlyMap<string, IdryxRiskRow> }
  | { state: "failed"; error: IdentityError };

export const RISK_LOADING: RiskRead = { state: "loading" };

export function riskRead(report: IdryxRiskReport): RiskRead {
  return { state: "read", report, rows: new Map(report.agents.map((r) => [r.agent, r])) };
}

/** Read the levels. Never throws, so a screen that asks for them beside its own
 * reads loses none of those when idryx has no level to give. */
export async function readRisk(): Promise<RiskRead> {
  try {
    return riskRead(await fetchRisk());
  } catch (error) {
    return { state: "failed", error: error as IdentityError };
  }
}

/** Who a level is asked about. idryx gives one to agents only. */
export interface RiskSubject {
  id: string;
  agent: boolean;
}

/** In the order of the table's "worst first": a level this console does not know
 * can be worse than critical, and one that is missing is no reason to look away. */
export const RISK_KEYS = [
  "other",
  "critical",
  "high",
  "elevated",
  "not_read",
  "not_reported",
  "unknown",
  "loading",
  "baseline",
  "none",
] as const;
export type RiskKey = (typeof RISK_KEYS)[number];

/** What each level means, in idryx's own words. */
const LEVEL_MEANS = new Map<string, string>([
  ["critical", "A critical finding, or a high finding about what the agent did together with a high finding of another kind."],
  ["high", "The worst finding is high."],
  ["elevated", "The worst finding is medium."],
  [
    "unknown",
    "No finding at medium or above, and not everything a level needs was read or saw this agent, or somebody uses its name. This is not an all-clear.",
  ],
  ["baseline", "No rule fired, and every plane that counts was read and saw this agent. It does not say the agent is safe."],
]);

const MAX_TEXT = 200;

/** Text a producer chose: characters nobody can see are written out, and a long
 * one is cut and says how long it was. */
export function bounded(text: string): string {
  const chars = text.length > MAX_TEXT ? [...text] : null;
  if (chars === null || chars.length <= MAX_TEXT) return visibleText(text);
  return `${visibleText(chars.slice(0, MAX_TEXT).join(""))}... (${chars.length} characters)`;
}

/** The same, quoted unless it is a plain name, for a list and a saved cell: it
 * cannot add an entry of its own or start a formula. */
export function plainName(text: string): string {
  return /^[A-Za-z0-9_][\w:.-]*$/.test(text) ? bounded(text) : `"${bounded(text.replace(/["\\]/g, "\\$&"))}"`;
}

const MINUTE = 60_000;

/** Past this a document is stale. idryx computes a new one when asked and keeps
 * it for a minute, so an older one is a page left open or a copy on the way. */
export const RISK_STALE_MS = 60 * MINUTE;

/** How far ahead of this clock a document may be before its time says nothing. */
const MAX_AHEAD_MS = 5 * MINUTE;

/** How long ago the levels were computed. A time that cannot be read, or that
 * lies ahead, vouches for nothing and counts as stale. */
export function riskAge(computedAt: string, nowMs: number): { text: string; stale: boolean } {
  const at = Date.parse(computedAt);
  if (Number.isNaN(at)) return { text: "at a time this console cannot read", stale: true };
  const age = nowMs - at;
  if (age < -MAX_AHEAD_MS) return { text: `${span(-age)} ahead of this clock`, stale: true };
  if (age < MINUTE) return { text: "less than a minute ago", stale: false };
  return { text: `${span(age)} ago`, stale: age > RISK_STALE_MS };
}

/** A length of time in its two largest units, as idryx writes one. */
function span(ms: number): string {
  const minutes = Math.floor(ms / MINUTE);
  const parts: [number, string][] =
    minutes >= 1440
      ? [[Math.floor(minutes / 1440), "d"], [Math.floor(minutes / 60) % 24, "h"]]
      : [[Math.floor(minutes / 60), "h"], [minutes % 60, "m"]];
  return parts.filter(([n]) => n > 0).map(([n, unit]) => `${n}${unit}`).join(" ");
}

export interface RiskMark {
  key: RiskKey;
  /** What the badge says. */
  label: string;
  /** What that means, in a sentence. */
  means: string;
  stale: boolean;
}

const mark = (key: RiskKey, label: string, means: string): RiskMark => ({ key, label, means, stale: false });

export function riskMark(who: RiskSubject, read: RiskRead, nowMs: number): RiskMark {
  const row = read.state === "read" ? read.rows.get(who.id) : undefined;
  if (read.state === "read" && row) {
    const { stale } = riskAge(read.report.computed_at, nowMs);
    const means = LEVEL_MEANS.get(row.level);
    const known = means !== undefined;
    // Nothing is above critical.
    const label = known ? `${row.level}${row.at_least && row.level !== "critical" ? " or above" : ""}` : unrecognised(row.level);
    return {
      key: known ? (row.level as RiskKey) : "other",
      label: stale ? `${label}, stale` : label,
      means: means ?? "This console does not know this level. Read it as unknown.",
      stale,
    };
  }
  if (!who.agent) return mark("none", "-", "idryx gives a level to agents only.");
  if (read.state === "loading") return mark("loading", "reading", "The risk levels are being read.");
  if (read.state === "read") {
    return mark("not_reported", "not reported", "idryx names no level for this agent. This is not an all-clear.");
  }
  const failure = riskFailure(read) ?? "";
  return read.error.kind === "risk_not_reported"
    ? mark("not_reported", "not reported", failure)
    : mark("not_read", "not read", failure);
}

function unrecognised(level: string): string {
  return `unrecognised level "${bounded(level.replace(/["\\]/g, "\\$&"))}"`;
}

/** Why there are no levels at all, or `null` where there are or may yet be. */
export function riskFailure(read: RiskRead): string | null {
  if (read.state !== "failed") return null;
  if (read.error.kind === "risk_not_reported") return describeIdentityError(read.error);
  return `The risk levels could not be read: ${bounded(describeIdentityError(read.error))}`;
}

/** Sorted by {@link RISK_KEYS}, rows of one level in the order they came in. */
export function worstFirst<T>(items: readonly T[], key: (item: T) => RiskKey): T[] {
  return items
    .map((item) => ({ item, rank: RISK_KEYS.indexOf(key(item)) }))
    .sort((a, b) => a.rank - b.rank)
    .map(({ item }) => item);
}

/** A moment as idryx wrote it, easier to read. */
export function riskTime(iso: string): string {
  return bounded(iso.replace(/^(\d{4}-\d{2}-\d{2})T([\d:]+)Z$/, "$1 $2 UTC"));
}

// ------------------------------------------------------- the saved table --

export interface RiskCells {
  risk_level: string | null;
  risk_at_least: boolean | null;
  risk_reasons: string | null;
  risk_compound: string | null;
  risk_not_read: string | null;
  risk_not_observed: string | null;
  risk_declared_out: string | null;
  risk_computed_at: string | null;
}

const NO_CELLS: RiskCells = {
  risk_level: null,
  risk_at_least: null,
  risk_reasons: null,
  risk_compound: null,
  risk_not_read: null,
  risk_not_observed: null,
  risk_declared_out: null,
  risk_computed_at: null,
};

const names = (items: readonly string[]) => (items.length > 0 ? items.map(plainName).join("; ") : null);

const reasonName = (r: IdryxRiskReason) => `${plainName(r.detector)}:${plainName(r.severity)}`;

/** The level of one identity as cells of the export. Where there is none the
 * level cell says why in words, and is empty for what is not an agent. */
export function riskCells(who: RiskSubject, read: RiskRead): RiskCells {
  const row = read.state === "read" ? read.rows.get(who.id) : undefined;
  if (read.state !== "read" || !row) {
    if (!who.agent) return NO_CELLS;
    const { key } = riskMark(who, read, 0);
    return { ...NO_CELLS, risk_level: key === "not_reported" ? "not reported" : "not read" };
  }
  return {
    risk_level: LEVEL_MEANS.has(row.level) ? row.level : unrecognised(row.level),
    risk_at_least: row.at_least,
    risk_reasons: row.reasons.length > 0 ? row.reasons.map(reasonName).join("; ") : null,
    risk_compound: names(row.compound),
    risk_not_read: names(row.not_read),
    risk_not_observed: names(row.not_observed),
    risk_declared_out: names(row.declared_out),
    risk_computed_at: bounded(read.report.computed_at),
  };
}
