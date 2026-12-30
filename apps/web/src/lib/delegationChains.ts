import type { IdryxDelegationSource, IdryxIdentity } from "../identityTypes";
import { isAgentIdentity } from "./access";
import { visibleText } from "./policyExport";

/**
 * Who an identity acts for, as text (invariant 60).
 *
 * An arrow says that somebody reported that order. `on_behalf_of` is every
 * principal any source names, so no arrow is drawn through it: each chain is
 * drawn from `on_behalf_of_by_source`, with the source that gave it. Where
 * idryx did not keep the order, and against an idryx older than 1.5.0, which
 * sends no chains, the principals are listed with commas.
 */
export interface DelegationLimits {
  chains: number;
  principals: number;
}

/** What one table cell and its tooltip hold. One agent can act for thousands
 * of users; the export carries them all. */
export const SCREEN_LIMITS: DelegationLimits = { chains: 8, principals: 32 };

const NO_LIMITS: DelegationLimits = { chains: Infinity, principals: Infinity };

type Delegation = Pick<IdryxIdentity, "on_behalf_of" | "on_behalf_of_by_source" | "on_behalf_of_order_lost">;

/** Text a producer chose, so that it cannot draw an arrow, a separator or a
 * source of its own: anything but one plain word is quoted. */
function word(text: string): string {
  if (/^[^\s,;"\\()<>]+$/u.test(text)) return visibleText(text);
  return `"${visibleText(text.replace(/["\\]/g, "\\$&"))}"`;
}

function shownSource(s: IdryxDelegationSource): string {
  if (s.shown) return visibleText(s.shown);
  return s.source ? word(s.source) : "source not recorded";
}

const sourceKey = (s: IdryxDelegationSource) => JSON.stringify([s.source, s.stream, s.undeclared]);

function joined(items: readonly string[], separator: string, limit: number): string {
  const kept = items.slice(0, limit).map(word).join(separator);
  return items.length > limit ? `${kept}, and ${items.length - limit} more` : kept;
}

export function delegationText(identity: Delegation, limits: DelegationLimits = NO_LIMITS): string {
  const chains = (identity.on_behalf_of_by_source ?? []).filter((c) => c.principals.length > 0);
  const lost = identity.on_behalf_of_order_lost ?? [];
  if (chains.length === 0 && lost.length === 0) return joined(identity.on_behalf_of, ", ", limits.principals);

  const lines: string[] = [];
  // A source that lost an order has its principals as chains of one, and a
  // real chain of one reads the same: they make one list, marked.
  const unordered = new Map<string, { source: IdryxDelegationSource; principals: string[] }>();
  for (const s of lost) if (!unordered.has(sourceKey(s))) unordered.set(sourceKey(s), { source: s, principals: [] });
  for (const c of chains) {
    const list = c.principals.length === 1 ? unordered.get(sourceKey(c)) : undefined;
    if (list) list.principals.push(c.principals[0]);
    else lines.push(`${joined(c.principals, " -> ", limits.principals)} (${shownSource(c)})`);
  }
  // First, so that a cut never hides that an order is missing.
  const marked = [...unordered.values()].map(({ source, principals }) =>
    `${joined(principals, ", ", limits.principals)} (${shownSource(source)}, order not kept)`.trimStart(),
  );
  const all = [...marked, ...lines];
  const kept = all.slice(0, limits.chains).join("; ");
  return all.length > limits.chains ? `${kept}; and ${all.length - limits.chains} more` : kept;
}

/** The identity's source as idryx says to draw it. */
export function sourceLabel(identity: Pick<IdryxIdentity, "source" | "source_shown">): string {
  return visibleText(identity.source_shown || identity.source);
}

/** The type, and that it is an agent too where only another source says so. */
export function identityTypeLabel(identity: Pick<IdryxIdentity, "type" | "agent">): string {
  return identity.type !== "agent" && isAgentIdentity(identity) ? `${identity.type}, agent` : identity.type;
}
