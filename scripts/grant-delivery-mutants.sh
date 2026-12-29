#!/usr/bin/env bash
# The kept grant's side of CLAUDE.md invariant 46, broken on purpose.
#
# Each mutant below is a way the console could show or keep the raw token of a
# grant wardryx applies at the retry, or say something about that grant which
# wardryx did not. None of them fails a type check, and most look right on
# screen, so a named test has to fail for each.
#
# The named test files run on the unchanged tree first. Then each mutant is
# planted alone, its anchor required exactly once, its test required to fail on
# an assertion, and the file restored from memory. It runs in the web CI job,
# which has node; `GRANT_MUTANTS="M1 M4"` runs only those.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)/apps/web" || exit 1

python3 - "${GRANT_MUTANTS:-}" <<'PY'
import pathlib, subprocess, sys

LIST = "src/components/ApprovalsInbox.tsx"
GRANT = "src/lib/grant.ts"
COPILOT = "src/components/CopilotView.tsx"
POLICY = "src/components/PolicyView.tsx"
T_POLICY = "src/components/grantDeliveryInTheBrowser.test.ts"
T_LIST = "src/components/GrantedTokenList.retry.test.ts"
T_COPILOT = "src/components/CopilotView.grant.test.ts"

MUTANTS = [
    ("M1", "a retry grant is treated as a token to hand over", GRANT,
     'grant?.delivery === "retry" &&\n', 'grant?.delivery === "never" &&\n',
     T_LIST, "a_grant_the_repeat_applies_keeps_the_token_out_of_the_document"),
    ("M2", "every token is drawn without being asked for", LIST,
     '!deliversByRetry(g.grant) || (g.raw !== "" && revealed.has(g.approvalId) && !isSpent(current(g)));',
     "!deliversByRetry(g.grant) || revealed.size >= 0;",
     T_LIST, "a_grant_the_repeat_applies_keeps_the_token_out_of_the_document"),
    ("M3", "the token is put into the panel's attributes", LIST,
     "aria-label={`Grant of ${granted.approvalId}`}",
     "aria-label={`Grant of ${granted.approvalId}`}\n      data-grant={granted.raw}",
     T_LIST, "a_grant_the_repeat_applies_keeps_the_token_out_of_the_document"),
    ("M4", "a token nobody asked for holds the page", LIST,
     "const alive = tokens.filter((g) => drawn(g) && !isExpired(g, now));",
     "const alive = tokens.filter((g) => !isExpired(g, now));",
     T_LIST, "a_grant_the_repeat_applies_neither_holds_the_page_nor_raises_the_notice"),
    ("M5", "a spent grant still shows the token asked for", LIST,
     "revealed.has(g.approvalId) && !isSpent(current(g)))", "revealed.has(g.approvalId))",
     T_LIST, "a_grant_wardryx_reads_as_spent_says_so_and_offers_no_token"),
    ("M6", "the list's word is ignored", LIST,
     "return listed === undefined ? (g.grant ?? null) : listed;", "return g.grant ?? null;",
     T_LIST, "a_grant_wardryx_reads_as_spent_says_so_and_offers_no_token"),
    ("M7", "a list that says nothing falls back to the first answer", LIST,
     "return listed === undefined ? (g.grant ?? null) : listed;", "return listed ?? g.grant ?? null;",
     T_LIST, "a_list_that_no_longer_says_what_became_of_a_grant_reads_as_unknown"),
    ("M8", "an unknown state reads as redeemed", GRANT,
     "    default:\n      return null;\n  }\n}\n\n/** Whether a grant's answer",
     "    default:\n      return state ? \"redeemed\" : null;\n  }\n}\n\n/** Whether a grant's answer",
     T_LIST, "a_state_this_console_does_not_know_is_shown_as_unknown_never_as_redeemed"),
    ("M9", "the browser's clock expires a waiting grant", GRANT,
     'switch (knownState(grant?.state)) {\n    case "waiting":',
     'switch (Date.parse(grant?.expires_at ?? "") < nowMs ? "expired" : knownState(grant?.state)) {\n    case "waiting":',
     T_LIST, "the_clock_alone_never_reads_a_waiting_grant_as_expired"),
    ("M10", "any delivery is a retry", GRANT,
     'grant?.delivery === "retry" &&\n', 'typeof grant?.delivery === "string" &&\n',
     T_LIST, "anything_but_a_readable_retry_grant_shows_the_token_as_before"),
    ("M11", "a time on another day loses its date", GRANT,
     "if (at.toDateString() === new Date(nowMs).toDateString()) return", "if (nowMs > 0) return",
     T_LIST, "the_time_a_grant_lasts_carries_the_date_when_it_is_not_today"),
    ("M12", "Felyx's view never reads the list", COPILOT,
     "useGrantStatuses(grantedTokens)", "useGrantStatuses([])",
     T_COPILOT, "a_felyx_grant_the_repeat_applies_shows_no_token_and_follows_the_list"),
    ("M13", "a list read before the decision counts", GRANT,
     "approvals.filter((a) => !a.pending)", "approvals",
     T_LIST, "a_list_read_before_the_decision_does_not_make_the_grant_unknown"),
    ("M14", "a late answer of the list wins", POLICY,
     "      if (!latest()) return;\n", "",
     T_POLICY, "an_older_read_that_arrives_late_neither_wins_nor_redraws_the_token"),
    ("M15", "a refused take-back reads nothing again", POLICY,
     "      }\n      void refresh();\n    },", "      }\n    },",
     T_POLICY, "a_refused_take_back_reads_the_list_again_and_keeps_the_error_in_sight"),
    ("M16", "a spent token stays in the view's memory", "src/lib/approvalToken.ts",
     "return list.map((held) => (dead(held) ?", "return list.map((held) => (dead(held) && !held.raw ?",
     T_POLICY, "a_token_wardryx_reads_as_spent_is_dropped_from_the_page_for_good"),
    ("M17", "Felyx's view reads the list for ever", GRANT,
     "deliversByRetry(held.grant) && !spentByList(held, read.grants)", "deliversByRetry(held.grant)",
     T_COPILOT, "felyx_stops_reading_the_list_once_the_grant_is_spent"),
    ("M18", "a failed read says nothing", GRANT,
     "setRead((last) => ({ grants: last.grants, stale: true }))", "setRead((last) => last)",
     T_COPILOT, "felyx_says_when_the_state_of_a_grant_could_not_be_refreshed"),
    ("M19", "a cancellation nobody recorded offers nothing", GRANT,
     'grant.state === "cancelled" && !grant.settled_at ? "finish" : null', "null",
     T_POLICY, "a_cancellation_wardryx_could_not_record_can_still_be_finished"),
]

wanted = sys.argv[1].split()
chosen = [m for m in MUTANTS if not wanted or m[0] in wanted]
if not chosen:
    sys.exit("measured nothing: no mutant has any of the ids " + " ".join(wanted))

def run(args):
    r = subprocess.run(["pnpm", "exec", "vitest", "run", *args], capture_output=True, text=True)
    return r.returncode, r.stdout + r.stderr

code, out = run(sorted({m[5] for m in chosen}))
if code != 0:
    print(out[-4000:])
    sys.exit("the tests fail on the unchanged tree, so no mutant can be judged")

failed = 0
for ident, what, path, old, new, test_file, test_name in chosen:
    file = pathlib.Path(path)
    original = file.read_text()
    count = original.count(old)
    if count != 1:
        print(f"STALE     {ident} {what}: the anchor stands {count} times in {path}")
        failed += 1
        continue
    try:
        file.write_text(original.replace(old, new))
        code, out = run([test_file, "-t", test_name])
    finally:
        file.write_text(original)
    if code != 0 and ("AssertionError" in out or "gave up waiting for" in out):
        print(f"killed    {ident} {what} -> {test_name}")
    elif code != 0:
        print(out[-3000:])
        print(f"NOT JUDGED {ident} {what}: the run failed, but not on an assertion")
        failed += 1
    else:
        print(f"SURVIVED  {ident} {what}: {test_name} did not fail")
        failed += 1

print(f"{len(chosen) - failed} of {len(chosen)} mutants killed")
sys.exit(1 if failed else 0)
PY
