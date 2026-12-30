import type { Approval } from "../policyTypes";
import { approvalOutcome } from "./approvalOutcome";
import { bounded, riskTime } from "./riskLevel";
import type { ConsoleRole } from "./transport";

/**
 * The address of one approval: `<console>/approvals/<approval id>`
 * (invariant 62).
 *
 * TokenFuse 1.39.0 sends a person here when a tool call of theirs is held. The
 * address is a coordinate, like an alert mail's (`lib/mailLink.ts`): it opens the
 * Policy tab at that row and decides nothing. Whoever wrote it chose the id, so
 * one of another shape is dropped here, and one of the right shape is only ever
 * looked for in the list the console reads anyway. It is in no request.
 */
export interface ApprovalLink {
  /** `null` when the address names no approval this console could look for. */
  id: string | null;
}

const PREFIX = "/approvals/";

/** The approval an address names, or `null` when it is some other address. The
 * path wins over the fragment, which is the form a static deployment can serve.
 * Nothing is decoded: no id needs an escape, so one that has it is no id. */
export function approvalLinkFrom(loc: { pathname: string; hash: string }): ApprovalLink | null {
  const address = [loc.pathname, loc.hash.replace(/^#/, "")].find((a) => a.startsWith(PREFIX));
  if (address === undefined) return null;
  const id = address.slice(PREFIX.length).replace(/\/$/, "");
  return { id: /^[A-Za-z0-9_-]{1,64}$/.test(id) ? id : null };
}

/** What the Policy tab says about the approval the address names. `approvals` is
 * the list as last read, `null` before the first read; `failed` says that the
 * last read went wrong. */
export function approvalLinkNotice(
  link: ApprovalLink,
  approvals: readonly Approval[] | null,
  failed: boolean,
  role: ConsoleRole | null | undefined,
): string {
  const { id } = link;
  if (id === null) {
    return "The address you followed does not name an approval: an id is up to 64 letters, digits, dashes and underscores. Nothing was looked up.";
  }
  if (approvals === null) {
    return failed
      ? `The approvals could not be read, so this console has nothing to say about ${id} yet.`
      : `Reading the approvals to find ${id}.`;
  }
  const found = approvals.find((a) => a.approval_id === id);
  if (!found) {
    return `The policy plane lists no approval ${id} for this console. Check the address against where you got it.`;
  }
  if (found.pending) {
    return role === "viewer"
      ? `Approval ${id} waits for a decision. You are signed in as a viewer, which can read it and cannot decide it.`
      : `Approval ${id} waits for a decision. The address decides nothing: read the marked row and decide there.`;
  }
  return `Approval ${id} no longer waits for anybody: ${closed(found)}.`;
}

/** How a hold was closed, and by whom where a person did it. */
function closed(a: Approval): string {
  const { kind, label } = approvalOutcome(a);
  const by = a.decided_by ? ` by ${bounded(a.decided_by)}` : "";
  const how = kind === "grant" ? `granted${by}` : kind === "deny" ? `denied${by}` : label.charAt(0).toLowerCase() + label.slice(1);
  return a.decided_at ? `${how}, ${riskTime(a.decided_at)}` : how;
}
