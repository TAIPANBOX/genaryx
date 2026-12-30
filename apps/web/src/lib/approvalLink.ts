import type { Approval } from "../policyTypes";
import type { ConsoleRole } from "./transport";

export interface ApprovalLink {
  id: string | null;
}

export function approvalLinkFrom(_loc: { pathname: string; hash: string }): ApprovalLink | null {
  return null;
}

export function approvalLinkNotice(
  _link: ApprovalLink,
  _approvals: readonly Approval[] | null,
  _failed: boolean,
  _role: ConsoleRole | null | undefined,
): string {
  return "";
}
