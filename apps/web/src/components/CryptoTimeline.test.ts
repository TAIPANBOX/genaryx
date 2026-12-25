import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { NcscReport } from "../cryptoTypes";
import { CryptoTimeline } from "./CryptoTimeline";

const page = (migrated: Pick<NcscReport["highestPriority2031"], "migratedCount" | "migratedMeasured" | "migratedBasis">) =>
  renderToStaticMarkup(
    createElement(CryptoTimeline, {
      loading: false,
      error: null,
      report: {
        standard: "NCSC", generatedAt: "", root: "/src",
        discovery2028: {
          verdict: "on-track", coverageBySource: {}, totalInventoried: 0, quantumVulnerableCount: 0,
          migrationPlanExists: true, migrationPlanNote: "", quantumVulnerableFindings: [],
        },
        highestPriority2031: { verdict: "on-track", criteria: "exposed", count: 5, remainingCount: 5, note: "", findings: [], ...migrated },
        fullMigration2035: { verdict: "on-track", count: 0, findings: [] },
      },
    }),
  );

describe("the 2031 migrated count", () => {
  it("an_unmeasured_migrated_count_is_never_shown_as_a_number", () => {
    const now = page({ migratedCount: null, migratedMeasured: false, migratedBasis: "not measured: no --baseline was given" });
    expect(now).toContain(">not measured<");
    expect(now).toContain("migrated: not measured: no --baseline was given");
    expect(now).not.toContain("null");
    // qryx 1.2.0 and older: a literal 0, never measured.
    const old = page({ migratedCount: 0, migratedMeasured: false, migratedBasis: "" });
    expect(old).toContain(">not measured<");
  });

  it("a_measured_migrated_count_is_shown", () => {
    const m = page({ migratedCount: 3, migratedMeasured: true, migratedBasis: "against the baseline" });
    expect(m).toContain(">3<");
    expect(m).not.toContain("not measured");
  });
});
