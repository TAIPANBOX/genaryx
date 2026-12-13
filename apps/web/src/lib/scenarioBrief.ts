import { invokeBackend } from "./transport";
import type { scenarioBrief, felyxBrief } from "../demo/meridianBank";

/**
 * Reads for the bank demo scenario's own panels (FinOps, behaviour, Felyx
 * sessions). Both commands are preview-only (`lib/previewOnly.ts`): only the
 * mock build with `VITE_GENARYX_SCENARIO=meridian-bank` answers them, and the
 * panels that call these render only in that build. Anything else answers
 * `null`, and the caller shows nothing.
 */

export type ScenarioBrief = ReturnType<typeof scenarioBrief>;
export type FelyxSessions = ReturnType<typeof felyxBrief>;

export async function fetchScenarioBrief(): Promise<ScenarioBrief | null> {
  try {
    return await invokeBackend<ScenarioBrief | null>("scenario_brief");
  } catch {
    return null;
  }
}

export async function fetchFelyxSessions(): Promise<FelyxSessions | null> {
  try {
    return await invokeBackend<FelyxSessions | null>("copilot_sessions");
  } catch {
    return null;
  }
}
