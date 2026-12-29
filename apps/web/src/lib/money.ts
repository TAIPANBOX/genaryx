import { hasBackend, invokeBackend, requiredRoleFromCommandError, type ConsoleRole } from "./transport";
import { invokeWithCeremony } from "./webauthn";
import { notifyConsoleStateChanged } from "./consoleState";
import type {
  Incident,
  MoneyError,
  MoneyStatus,
  MutationOutcome,
  Overview,
  Owner,
  Run,
  RunCostReply,
  Gateways,
  Savings,
  UnitCaps,
} from "../moneyTypes";

/** Thrown by every fetcher/mutator below when there is no backend to
 * talk to (a plain `vite build`/browser preview) - mirrors
 * `lib/recentEvents.ts`'s `hasBackend()` guard, except the Money panel has no
 * sensible mock data to fall back to (there is no mock Cloud), so it
 * surfaces the same "no environment" state a real no-descriptor box would
 * show rather than inventing fake numbers. */
const NO_ENVIRONMENT_ERROR: MoneyError = { kind: "no_environment" };

/** Normalize whatever `invokeBackend()` rejected with into a `MoneyError`. genaryx-web
 * passes a command's `Err` value through as the structured object it was
 * serialized from, so this is normally already a `MoneyError` in disguise;
 * the fallback branch only matters for a transport-level failure (e.g.
 * "command not found"), which is not a shape `money::commands::MoneyError`
 * itself ever produces. */
function toMoneyError(err: unknown): MoneyError {
  const role = requiredRoleFromCommandError(err);
  if (role) return { kind: "role_required", role };
  if (err && typeof err === "object" && "kind" in err) {
    return err as MoneyError;
  }
  return { kind: "cloud", status: null, message: err instanceof Error ? err.message : String(err) };
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!hasBackend()) throw NO_ENVIRONMENT_ERROR;
  try {
    return await invokeBackend<T>(command, args);
  } catch (err) {
    throw toMoneyError(err);
  }
}

/** Same contract as {@link call}, but for the two sensitive money commands
 * (docs/CONSOLE-IDP.md B3/2): dispatches through the per-action WebAuthn
 * ceremony (`lib/webauthn.ts`'s `invokeWithCeremony`) instead of invoking
 * directly, so every caller of `killRun`/`setBudget` inherits the hardware
 * confirmation with no change of their own. */
async function callWithCeremony<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!hasBackend()) throw NO_ENVIRONMENT_ERROR;
  try {
    return await invokeWithCeremony<T>(command, args);
  } catch (err) {
    throw toMoneyError(err);
  }
}

/** Whole-panel connection state. Never throws: with no backend (or on any
 * transport failure) it resolves to a renderable status instead, matching every other
 * money_* fetcher's fail-closed contract but without a `MoneyError` to
 * unwrap since this is the command the UI uses to decide whether to call
 * the others at all. */
export async function fetchMoneyStatus(): Promise<MoneyStatus> {
  if (!hasBackend()) return { state: "no_environment" };
  try {
    return await invokeBackend<MoneyStatus>("money_status");
  } catch (err) {
    return {
      state: "pairing_failed",
      source: { source: "env_fallback" },
      cloud_url: "",
      reason: err instanceof Error ? err.message : String(err),
    };
  }
}

export const fetchOverview = (): Promise<Overview> => call<Overview>("money_overview");
export const fetchRuns = (): Promise<Run[]> => call<Run[]>("money_runs");

/** What one run cost by component, from the gateway's call trace. A run with no
 * figures is a `state` of the answer, not an error. */
export const fetchRunCost = (runId: string): Promise<RunCostReply> =>
  call<RunCostReply>("money_run_cost", { run_id: runId });

/** One agent's spend over a period. */
export interface AgentWindowSpend {
  /** The empty string is the Cloud's overflow bucket, never a real agent. */
  agent_id: string;
  spent_microusd: number;
  calls: number;
  blocked: number;
}

/** Spend over a PERIOD, which is the only shape that can answer one.
 *
 * `Run` folds per run over that run's whole life, so summing a filtered set of
 * runs gives the lifetime spend of recently-active runs and not the spend of a
 * week. That is not academic: it put a day at $8,151 beside a week at $15,024
 * on this very view before tokenfuse #199 existed. */
export interface WindowSpend {
  days_requested: number;
  /** How many days the Cloud actually HELD inside the request. A box up for
   * three days cannot answer thirty, and a smaller total shown without this
   * reads as a quiet month. */
  days_covered: number;
  from_day: number | null;
  spent_microusd: number;
  calls: number;
  blocked: number;
  agents: AgentWindowSpend[];
}

/** Spend for the last `days` UTC days, or `null` when this Cloud has no
 * `/v1/spend` at all (older than tokenfuse #199).
 *
 * `null` and "zero spend" are different facts. A box that cannot answer the
 * question must never render as a box that answered nothing, which is the same
 * rule `stats.ts`'s `measured` flag exists for. */
export const fetchSpendWindow = (days: number): Promise<WindowSpend | null> =>
  call<WindowSpend | null>("money_spend_window", { days });
export const fetchIncidents = (): Promise<Incident[]> => call<Incident[]>("money_incidents");
export const fetchSavings = (): Promise<Savings> => call<Savings>("money_savings");
/** The money plane's per-person rollup (`GET /v1/owners`). Attributes by who
 * STARTED the run; see `Owner` for why that is not the console's other owner
 * number and must never be folded into it. */
export const fetchOwners = (): Promise<Owner[]> => call<Owner[]>("money_owners");

// Argument keys are snake_case on purpose, matching the Rust side's own
// snake_case field names (`crates/api/src/money/commands.rs`) - one
// convention for the whole wire surface, args and return values alike,
// matching `UiEvent`'s existing snake_case shape.

// `killRun`/`setBudget` are break-glass overrides (Phase-2 wave 3B): both take
// a mandatory `reason`, threaded straight into the Rust side's
// `require_break_glass_reason` guard (`money::commands`) and, once past that,
// into the journaled `CommandRecord`'s `params`. `ConfirmButton`'s break-glass
// ceremony is what actually collects `reason` from the operator - it never
// reaches this module empty in normal use, but the Rust side still refuses a
// blank one rather than trusting the frontend alone (fail-closed, 06 §0.5).

// `killRun` broadcasts app-wide (`notifyConsoleStateChanged`) once the kill
// settles, so a run killed from the Money board / the watch dock / an agent
// card is reflected on EVERY other open panel within a beat, not only on the
// panel that issued it. Only fires on success: a rejected ceremony (or a
// backend refusal) never reaches the `.then`, so nothing broadcasts a kill
// that did not happen. In the mock the kill STICKS (no 20s self-heal), so the
// KILLED state the other panels then re-read persists.
export const killRun = (runId: string, reason: string): Promise<MutationOutcome> =>
  callWithCeremony<MutationOutcome>("money_kill_run", { run_id: runId, reason }).then((outcome) => {
    notifyConsoleStateChanged();
    return outcome;
  });

export const setBudget = (runId: string, budgetUsd: number, reason: string): Promise<MutationOutcome> =>
  callWithCeremony<MutationOutcome>("money_set_budget", { run_id: runId, budget_usd: budgetUsd, reason });

/** Which gateways the Cloud still hears from (`GET /v1/gateways`). */
export const fetchGateways = (): Promise<Gateways> => call<Gateways>("money_gateways");

/** Every business unit with its central month cap and this month's spend
 * (`GET /v1/units` joined with `GET /v1/unit-budgets`). */
export const fetchUnitCaps = (): Promise<UnitCaps> => call<UnitCaps>("money_units");

/** Set a unit's central month cap: break-glass like `setBudget`, admin only,
 * through the per-action passkey ceremony. Every gateway of the org enforces
 * it within seconds; the Cloud has no route that removes one. */
export const setUnitBudget = (unit: string, budgetUsd: number, reason: string): Promise<MutationOutcome> =>
  callWithCeremony<MutationOutcome>("money_set_unit_budget", { unit, budget_usd: budgetUsd, reason });

/** NOT break-glass: acknowledging an incident overrides no governance
 * decision, so this carries no reason and the Rust side journals it as
 * `decision: "allow"` rather than `"break_glass"`. */
export const ackIncident = (id: string): Promise<MutationOutcome> =>
  call<MutationOutcome>("money_ack_incident", { id });

/** Human-readable text for any `MoneyError` - used for the plain error
 * banner. Every kind routes through here, including `plan_required`.
 *
 * That one used to be rendered as an upsell tile instead. Nothing in this
 * stack is sold, so a console that shows an operator an upgrade prompt is
 * describing a product that does not exist. The variant is kept, and kept
 * tolerant, only because an OLDER TokenFuse Cloud may still answer 402 with
 * that envelope; a console that crashed or went blank on it would be worse
 * than one that says plainly what came back.
 *
 * `currentRole` is the signed-in operator's OWN role (from `useSession()`),
 * threaded in by callers that know it (`MoneyView.tsx`) so a `role_required`
 * refusal can say who you are, not just what was needed - optional, so every
 * OTHER existing call site (`OverviewView.tsx`, `Agent360.tsx`, ...) keeps
 * compiling unchanged and still gets an honest, just less complete, message. */
export function describeMoneyError(err: MoneyError, currentRole?: ConsoleRole | null): string {
  switch (err.kind) {
    case "bootstrapping":
      return "Still connecting to the Cloud environment.";
    case "no_environment":
      return "No TokenFuse Cloud environment found.";
    case "pairing_failed":
      return `Pairing failed: ${err.reason}`;
    case "plan_required":
      // Only reachable from a Cloud old enough to still send it. Reported as
      // what it is, a refusal by the plane, with no call to buy anything.
      return `The Cloud plane refused ${err.feature} for ${err.org}.`;
    case "break_glass_missing_reason":
      return "Break-glass override requires a non-empty reason.";
    case "invalid_argument":
      return `Not sent: ${err.message}`;
    case "cloud":
      return err.status !== null ? `Cloud error ${err.status}: ${err.message}` : err.message;
    case "role_required": {
      const need = `This action needs the ${err.role} role.`;
      return currentRole ? `${need} You are signed in as ${currentRole}.` : need;
    }
  }
}
