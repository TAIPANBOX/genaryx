import type { RiskRead } from "../lib/riskLevel";
import { riskMark } from "../lib/riskLevel";
export function RiskBadge({ who, read, nowMs }: { who: { id: string; agent: boolean }; read: RiskRead; nowMs: number }) {
  return <span className="badge" data-risk={riskMark(who, read, nowMs).key}>{riskMark(who, read, nowMs).label}</span>;
}
export function RiskLevelBlock({ who, read, nowMs }: { who: { id: string; agent: boolean }; read: RiskRead; nowMs: number }) {
  return <div><RiskBadge who={who} read={read} nowMs={nowMs} /></div>;
}
