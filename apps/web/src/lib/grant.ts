/**
 * A grant wardryx keeps for the agent's repeat of the call (CLAUDE.md invariant
 * 46): how the console tells one apart, what it says about it, and where the
 * state comes from. There is no token here and none may arrive here.
 *
 * What became of a grant is what wardryx's own list says. This module never
 * turns the browser's clock into a state: a grant the list reads as waiting is
 * waiting, and a state this build has never heard of is said to be unknown.
 */

import { useEffect, useState } from "react";
import { fetchApprovals } from "./policy";
import { visibleText } from "./policyExport";
import type { Approval, Grant } from "../policyTypes";

/** How often the list is read, by the Policy view and by whoever follows a grant. */
export const REFRESH_INTERVAL_MS = 20_000;

/** Longest piece of an unknown state that is echoed back. */
const VALUE_SHOWN = 48;

export type GrantState = "waiting" | "redeemed" | "cancelled" | "expired";

function knownState(state: string | null | undefined): GrantState | null {
  switch (state) {
    case "waiting":
    case "redeemed":
    case "cancelled":
    case "expired":
      return state;
    default:
      return null;
  }
}

/** Whether a grant's answer says the agent's repeat applies it, readably enough
 * to say so and until when. Anything else is a token to hand over, as before. */
export function deliversByRetry(grant: Grant | null | undefined): boolean {
  return (
    grant?.delivery === "retry" &&
    knownState(grant.state) !== null &&
    Number.isFinite(Date.parse(grant.expires_at ?? ""))
  );
}

/** Whether wardryx says nothing can use this grant any more. */
export function isSpent(grant: Grant | null): boolean {
  const state = knownState(grant?.state);
  return state !== null && state !== "waiting";
}

/** A local time as `HH:MM`, with the day in front when it is not today. */
export function formatUntil(iso: string | null | undefined, nowMs: number): string {
  const at = new Date(iso ?? "");
  if (Number.isNaN(at.getTime())) return "an unknown time";
  const hh = String(at.getHours()).padStart(2, "0");
  const mm = String(at.getMinutes()).padStart(2, "0");
  if (at.toDateString() === new Date(nowMs).toDateString()) return `${hh}:${mm}`;
  return `${at.toLocaleDateString(undefined, { month: "short", day: "2-digit" })} ${hh}:${mm}`;
}

function unknownState(state: string | null | undefined): string {
  if (!state) return "Grant state unknown";
  const text = visibleText(state);
  return `Grant state unknown (${text.length > VALUE_SHOWN ? `${text.slice(0, VALUE_SHOWN)}...` : text})`;
}

/** The sentence a grant's panel says. `null` is a list that no longer says. */
export function grantStateLine(grant: Grant | null, nowMs: number): string {
  switch (knownState(grant?.state)) {
    case "waiting":
      return `Granted. The agent's next repeat of this same call passes once, until ${formatUntil(grant?.expires_at, nowMs)}. A changed call is held again, and so is the same call in riskier circumstances.`;
    case "redeemed":
      return "Redeemed: the one use of this grant is spent. Another repeat of the call is held again.";
    case "cancelled":
      return "Cancelled: this grant was taken back before it was used. A repeat of the call is held again.";
    case "expired":
      return "Expired: nobody used this grant in time. A repeat of the call is held again.";
    case null:
      return `${unknownState(grant?.state)}. This console cannot say whether the grant has been used.`;
  }
}

/** The short form on a decided row, or `null` when the row says nothing of a
 * kept grant: none was kept, the wardryx is older, or the token is how it
 * travels. */
export function rowGrantLine(grant: Grant | null | undefined, nowMs: number): string | null {
  if (grant?.delivery !== "retry") return null;
  switch (knownState(grant.state)) {
    case "waiting":
      return `repeat passes once until ${formatUntil(grant.expires_at, nowMs)}`;
    case "redeemed":
      return "grant redeemed";
    case "cancelled":
      return "grant cancelled";
    case "expired":
      return "grant expired unused";
    case null:
      return unknownState(grant.state);
  }
}

/** What the list says of each decided hold's grant; `null` for a decided hold
 * the list says nothing about. A pending row is left out: it is a list read
 * before the decision. */
export function grantsOfList(approvals: readonly Approval[]): Map<string, Grant | null> {
  return new Map(approvals.filter((a) => !a.pending).map((a) => [a.approval_id, a.grant ?? null]));
}

/** What can still be done about a grant: take back one that waits, or finish
 * the record of a cancellation wardryx could not write (it reads cancelled with
 * no time of settling, and cancelling again completes it). */
export function takeBackOf(grant: Grant | null | undefined): "take" | "finish" | null {
  if (grant?.delivery !== "retry") return null;
  if (grant.state === "waiting") return "take";
  return grant.state === "cancelled" && !grant.settled_at ? "finish" : null;
}

/** A grant the repeat applies whose one use the list says is gone: its token
 * opens nothing, so the page has no reason to keep it. */
export function spentByList(
  held: { approvalId: string; grant?: Grant | null },
  grants: ReadonlyMap<string, Grant | null>,
): boolean {
  return deliversByRetry(held.grant) && isSpent(grants.get(held.approvalId) ?? null);
}

/** Numbers the reads of the list: the function returned by each call says
 * whether no newer read has been asked for since. */
export function latestOnly(): () => () => boolean {
  let newest = 0;
  return () => {
    newest += 1;
    const mine = newest;
    return () => mine === newest;
  };
}

/** The list's view of the grants, for a view that does not read the list
 * itself. It reads only while a kept grant can still change; `stale` says the
 * newest read failed and the grants are what was last read. */
export function useGrantStatuses(followed: readonly { approvalId: string; grant?: Grant | null }[]): {
  grants: ReadonlyMap<string, Grant | null>;
  stale: boolean;
} {
  const [read, setRead] = useState<{ grants: ReadonlyMap<string, Grant | null>; stale: boolean }>(() => ({
    grants: new Map(),
    stale: false,
  }));
  const following = followed.some((held) => deliversByRetry(held.grant) && !spentByList(held, read.grants));
  useEffect(() => {
    if (!following) return;
    let cancelled = false;
    const begin = latestOnly();
    const once = async () => {
      const latest = begin();
      try {
        const approvals = await fetchApprovals();
        if (!cancelled && latest()) setRead({ grants: grantsOfList(approvals), stale: false });
      } catch {
        if (!cancelled && latest()) setRead((last) => ({ grants: last.grants, stale: true }));
      }
    };
    void once();
    const id = window.setInterval(() => void once(), REFRESH_INTERVAL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [following]);
  return read;
}
