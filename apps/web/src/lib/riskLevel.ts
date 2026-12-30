import type { IdentityError, IdryxRiskReport, IdryxRiskRow } from "../identityTypes";
import { fetchRisk } from "./identity";

export type RiskRead =
  | { state: "loading" }
  | { state: "read"; report: IdryxRiskReport; rows: ReadonlyMap<string, IdryxRiskRow> }
  | { state: "failed"; error: IdentityError };
export const RISK_LOADING: RiskRead = { state: "loading" };
export function riskRead(report: IdryxRiskReport): RiskRead {
  return { state: "read", report, rows: new Map(report.agents.map((r) => [r.agent, r])) };
}
export async function readRisk(): Promise<RiskRead> {
  return fetchRisk().then(riskRead, (error: IdentityError) => ({ state: "failed" as const, error }));
}
export type RiskKey = string;
export interface RiskMark { key: RiskKey; label: string; means: string; stale: boolean }
export function riskMark(who: { id: string; agent: boolean }, read: RiskRead, _nowMs: number): RiskMark {
  const level = (read.state === "read" ? read.rows.get(who.id)?.level : undefined) ?? "baseline";
  return { key: level, label: level, means: "", stale: false };
}
export function riskAge(_at: string, _nowMs: number): { text: string; stale: boolean } { return { text: "", stale: false }; }
export function worstFirst<T>(items: readonly T[], _key: (t: T) => RiskKey): T[] { return [...items]; }
export function riskFailure(_read: RiskRead): string | null { return null; }
export function bounded(text: string): string { return text; }
export function riskCells(_who: { id: string; agent: boolean }, _read: RiskRead): Record<string, string | boolean | null> { return {}; }
