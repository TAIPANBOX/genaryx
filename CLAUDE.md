# CLAUDE.md, working instructions for genaryx

These instructions apply to any model working in this repo. Read this file
before writing code. It holds process and invariants only: **no status.**
Status goes stale, and a stale instruction file is worse than none.

## Read before you change anything

1. `README.md`, for what the console is and what it is not.
2. `docs/`, and the D-decisions in the private `TAIPANBOX/itrat-console` repo.
   Those are the architecture; this repo is the implementation of it.
3. The crate boundaries: `core`, `api`, `connectors`, `copilot`, `signing`,
   `web`. They are a layering, not folders.

## What this is

The browser control room over the agent-governance stack. Money, policy,
identity, quality, crypto, memory, drills and signed evidence in one window, on
the operator's own infrastructure. Public, Apache-2.0, and **nothing about it is
sold**.

**It is web-only.** The native desktop shells were deleted on 2026-07-24 and the
phone and watch branch is cancelled. Do not reintroduce either, and do not
mention the cancelled branch in code, docs, or copy.

## Building the published demo

The demo on it-rat.com is `npm run build:demo` in `apps/web`, never
`npm run build`. Both flags in it are load-bearing and neither is guessable:

- `--mode mock` loads `.env.mock`, which sets `VITE_GENARYX_MOCK=1`. Only that
  build wraps `Console` in `demo/DemoFunnel.tsx`, the sign-in mimic and the
  connect step. `--mode web` is the real product, so a static copy of it has no
  box to reach and renders "No answer from the box".
- `--base=./` makes the asset paths relative. The default writes `/assets/...`,
  which resolves against the SITE root rather than `/demo/`, so nothing loads
  and the page is blank.

Both were rediscovered on 2026-08-03 by building without them and watching each
break in turn, because the command lived only in whoever ran it last. Copy
`dist/` into the site's `demo/`, and delete the previous hashed asset files:
the names change per build and stale ones are served forever otherwise.

## Gates

```sh
./scripts/no-cloud-credentials.sh
./scripts/no-fabricated-rows.sh
./scripts/web-only-and-unpriced.sh
./scripts/features-are-bound.sh      # invariant 10
./scripts/one-test-binary-per-crate.sh  # invariant 18
./scripts/no-owner-quotes.sh         # invariant 21
./scripts/felyx-fences-plane-text.sh # invariant 38
./scripts/approval-token-stays-in-memory.sh # invariant 46
./scripts/backend-commands-are-handled.sh # invariant 50
./scripts/release-publishes-only-on-a-tag.sh # invariant 52
./scripts/record-pin-is-the-image.sh # invariant 54
./scripts/readme-numbers.sh          # runs the whole suite; slow
./scripts/no-reader-leaves-a-pipe-early.sh  # invariant 45
./scripts/teeth-shards-cover-every-case.sh  # invariant 55
./scripts/gates-have-teeth.sh        # invariant 7; needs a clean tree
```

This list did not exist until 2026-08-09. The four gates above were named only
inside the invariants that own them, and CI ran all four, so there was no one
place a person could read to know what to run.

`readme-numbers.sh` takes minutes because it runs `cargo test --workspace`.

## Hard invariants

Each one carries how it is held today. Use `(gate: ...)`, `(test: ...)`,
`(partly gated: ...)` or `(not enforced)`, and use the weakest one that is
true. An invariant with no check, written as though it had one, is worse than
an absent invariant.

1. **The console never stores cloud credentials.** Multi-cloud inventory is
   read-only and runs through the operator's own CLI, already authenticated on
   their machine. A console that holds cloud keys is a target, and it changes
   what this product is.
   *(gate: `scripts/no-cloud-credentials.sh`, which checks two structural
   things: no cloud credential environment variable is read anywhere, and no
   provider SDK is declared. An SDK exists to authenticate, so pulling one in is
   the same decision arriving under another name.)*
2. **A sensitive command requires a per-action ceremony.** Kill, budget
   change, approval, a standing grant of a tool, the two operator WireGuard
   commands (issue a peer, revoke a peer), revoking a delegation, closing a
   retained reservation, setting a unit's month cap, stopping an agent and
   lifting its ban, each need a fresh passkey confirmation.
   Eleven, not three: the `ceremony` column of `crates/web/src/roles.rs`'s command
   table is the list (invariant 31), and this file said three until 2026-08-05, five until 2026-09-24,
   six until 2026-10-12, seven until 2026-10-14, eight until 2026-10-18, ten until 2026-11-07. Not a session, not a role
   check alone:
   the ceremony is per action, because the whole point is that a stolen
   session cannot pull the switch.
   *(partly gated: router-level tests in `crates/web/src/main.rs` drive the
   real axum router through the whole ceremony, and hold that an enrolled
   caller is refused without an assertion, that the command and argument
   bindings are enforced, and that enrolling and removing a passkey each need
   a factor the session does not carry. The default is held by the tests named
   in invariant 34: with nobody enrolled, every row of the ceremony column is
   refused. What is NOT held is the explicit exception: a box that sets
   `GENARYX_WEB_ALLOW_SOFTWARE_CEREMONY` runs a sensitive command with no
   passkey on the session alone, journaled software-signed, and says so in
   its startup announcement and in a warning on every use.)*
3. **Every privileged action is journaled into a verified hash chain.** An
   action that happened without a chain entry is indistinguishable from one that
   did not happen. And it must be the CONSOLE's chain: a console_command
   appended into a product's file breaks that product's chain from its next
   event onward, because every producer on this bus seeds its chain from the
   file tail once at open and advances it in memory.
   *(partly gated: `crates/core/tests/it/console_chain_test.rs` holds the chain
   itself, that the console's lines stay one chain with another writer
   appending to the same file throughout and with several commands landing at
   once, and `crates/core/src/command.rs`'s own tests hold that a line and its
   newline are one write and that a failed write does not advance the chain.
   `crates/api/src/money/state.rs` holds that the file is the console's own
   and none of the six product files. What is NOT held is the "every" in the
   sentence: nothing structural proves the NEXT privileged action added will
   journal at all. The lifecycle blocks were the one that did not, for months,
   while the note explaining why said the signing path was unreachable and it
   was reachable two functions away.)*
4. **The console shows the operator's real records, never a mock.** A card with
   no data says it has no data. Inventing a plausible number to fill a panel is
   the single worst thing this product can do, because the entire proposition is
   that what you see is what happened.
   *(partly gated: `scripts/no-fabricated-rows.sh`, structurally and in the two
   places this actually erodes: which modules may import fixture ROWS at all,
   and that no `catch` block anywhere reaches for them. Verified by running it
   against the real pre-fix `recentEvents.ts`, which it fails.
   `apps/web/src/lib/recentEvents.test.ts` holds the behaviour: a backend that
   throws yields no rows and an `error` source, never fixtures. What is NOT
   held is the rest of the sentence, every card in every panel saying it has
   no data rather than showing a placeholder; the gate covers the fixture
   stream, not every individual empty state.)*
5. **Web-only, and no cancelled surface returns.** This is settled.
   *(gate: `scripts/web-only-and-unpriced.sh`, by artefact rather than by
   vocabulary: a shell leaves a config, a project file, sources or a manifest
   entry behind, and those are unambiguous. Honest history in the PAST tense,
   recording that shells existed and were removed, is deliberately untouched.)*
6. **Nothing here is paid.** No purchase surface, no gated feature. This was
   removed once already, estate-wide.
   *(gate: `scripts/web-only-and-unpriced.sh`, in what the console SHOWS.
   "upgrade" has an honest meaning here, software-signed actions upgrade to
   hardware-confirmed and an agent is literally named `dependency-upgrader`, so
   a word list would cry wolf and get disabled. What is forbidden is a
   purchase-surface component and `upgrade_url` reaching a component.)*

7. **A check must be able to tell "did not fail" from "did not run", and every
   gate here has been made to fail on purpose to prove it can.**
   `readme-numbers.sh` says in its own words that a suite reporting no tests
   means it measured nothing. That sentence was true and nothing had re-run it.

   It also carried a nearer relative of the same fault, and this is the part
   worth keeping. It took the test count from a run whose exit code it
   discarded and whose stderr it sent to /dev/null. Cargo stops after the first
   crate that fails, so ONE failing test cut the workspace from six crates to
   two, the sum fell from 688 to 479, and the gate reported that the README was
   lying. The README was correct throughout. **A number read from a broken run
   is not a smaller number, it is a different measurement wearing the same
   units.** It now passes `--no-fail-fast`, reads the exit code, and refuses to
   compare anything when the suite did not pass.

   The failing test was itself the same shape one level down: two live-skip
   tests picked their traces directory with `is_dir()` while their own comments
   asked for "populated", and the installer creates that directory empty. Two
   copies of one block, both fixed.

   The three grep-shaped gates are the other risk here: a pattern that stops
   matching reports success, and each prints OK from an empty result set.
   *(gate: `scripts/gates-have-teeth.sh`, 6 cases: four real faults, one
   non-fault, and one planted test failure that must be reported as a broken
   suite rather than as a stale badge. The non-fault is the one worth keeping:
   `apps/web/src/lib/recentEvents.ts` is the single module allowed to import
   fixtures, and a gate that flagged it would be flagging the design it
   protects.)*

   **What it does not cover.** It cannot test itself. It proves each gate
   catches the faults named in it, not every fault of that kind.

8. **A number this console prints is about the question, or it says which part
   of the question it could not reach.** A count answers for its whole window,
   or the response carries a field naming the columns that fall short. Never a
   figure that is accurate about itself and false about what was asked.

   This is invariant 4's sibling and the harder half of it. Invariant 4 is about
   inventing rows; this is about a real number under a wrong label, which no
   check that looks at the number can catch, because the number is correct.

   It was found on 2026-08-11 by measuring, not by reading. `stats_counts` read
   the N most recent events and tallied them, with N a cap chosen when the store
   was scratch and held a few thousand lines. Durable history made that cap a
   truncation nobody could see: @measured `crates/api/tests/it/stats_scale.rs` at
   42 agents and 100 events a day, ninety days is 378,000 events and the
   frontend asked for 20,000, so "how often was this agent stopped in the last
   thirty days" was answered from about five per cent of the window, under a
   sentence reading "counted from 20,000 event(s) in the last 30 day(s)". Every
   word of that was true. An operator had no way to tell it from an estate where
   20,000 things happened.

   The counts now come from a SQL aggregate that reads no rows and cannot be
   capped. What remains capped is the narrow second read of events whose own
   `data` must be opened, and `StatsPanel::detail_truncated` says when it was
   hit, with the affected columns marked in the header rather than only excused
   in a note.
   *(test: `crates/api/src/stats/mod.rs`,
   `a_small_detail_cap_does_not_shrink_the_counts` drives the real fold through
   a real store with the cap set far below the data and holds that the counts
   are the whole window, and `a_capped_detail_read_says_the_descriptive_columns_are_partial`
   holds the other half, that a capped detail read is declared rather than
   presented as complete. Both were run against the pre-fix code first and both
   failed there. Two further tests hold the split itself against drift:
   `every_type_that_needs_its_data_is_read_in_full` fails if an attribution rule
   is added without its event type being fetched, and
   `every_amount_field_pair_is_actually_read` fails if the query and the reader
   disagree about the budget field names.

   The second case is the QUARANTINE, and it is the same sentence one level
   further out. A line that fails the envelope is kept, with its file, offset,
   raw bytes and the validator's reason, on the principle that a malformed line
   must never silently vanish. Nothing read it back until 2026-08-11:
   `quarantine_count` had no caller and the only report anywhere was one
   `eprintln!` at startup, to stderr, once. So the line did not vanish and the
   operator could not tell the difference, because the console does not go
   blank when it happens. It shows the rest of the bus, correctly, and the
   broken producer's agents just look idle. `aws-comparable-176` is the real
   instance: twelve events refused for an `agent_id` with no `agent://` prefix,
   and every count about that agent was exactly right and described nothing
   that happened.
   `crates/api/tests/it/quarantine_is_visible_test.rs` drives the REAL captured
   campaign through the REAL ingest path and holds that the console reports the
   refusal, names the validator's own reason, and points at the file and
   offset; that a clean bus claims the check rather than rendering blank; and
   that a box with no store refuses to report a clean bus.

   What is NOT held is the sentence's scope: these seven cover the Statistics
   panel and the quarantine, and nothing structural stops the next capped or
   unread thing elsewhere in the console from doing the same.)*

9. **The console accepts every envelope version the contract obliges it to,
   and refuses a claimed subject by decision rather than by accident.**
   agent-passport SPEC 6.4.1 (1.0, 2026-09-12): a consumer MUST accept event
   v0.1, v0.2 and v1.0, and a consumer that does not model a claimed subject
   refuses, and counts, a line whose `agent_id` carries `claimed:` (SPEC 3.3).
   This console has no model for a claim, so `Conformer` refuses such a line
   under one fixed reason, `CLAIMED_SUBJECT_REFUSED`, and the quarantine panel
   shows it as one row with a count. v0.3 stays refused by version, which SPEC
   6.4 allows.

   Two choices worth keeping. The refusal runs after schema validation, so the
   reason names the decision and not a regex: only v1.0's pattern admits the
   form at all. And the reason is one string without the subject in it, because
   the panel groups by reason: a producer writing claimed subjects is one row
   with a total, not one row per line and no total.
   *(test: `crates/core/tests/it/conform_test.rs`,
   `a_v1_0_event_is_accepted_and_resolved`,
   `a_v1_0_claimed_subject_is_refused_under_one_reason`,
   `v0_3_stays_refused_by_version`,
   `the_vendored_v1_0_schema_widens_only_the_subject`;
   `crates/core/tests/it/ingest_test.rs`,
   `claimed_subjects_are_quarantined_under_one_reason_and_counted`. The two
   claimed-subject tests were run first against the conformer with the refusal
   removed and both failed there: the claimed line validated and reached the
   store.)*

10. **The console's durable bus store lands where the console can write, and
    a store that lands anywhere but the first choice says so.** `console.sqlite`
    lived under `<TAIPAN_HOME>/genaryx/<env>` and nowhere else. Both launchers
    point `TAIPAN_HOME` at `/etc/genaryx/taipan`, a root-owned directory
    holding one read-only mount of `environments/`, so `create_dir_all` failed
    with a bare `Permission denied` and the Bus Explorer was empty on every
    stack-single install and every stack-k8s cluster, at v0.1.2 and v1.0.0
    alike; measured 2026-09-14 on both rigs and reproduced on this image with
    a clean events directory (genaryx#71). The error named no path, so it was
    first read as a problem with the bus files, which it never was.

    Three candidates, first creatable wins: `<GENARYX_STATE_DIR>/<env>` when
    the operator names a state directory, `<TAIPAN_HOME>/genaryx/<env>` (the
    desktop path, unchanged), then `<HOME>/.taipan/genaryx/<env>`, which in
    both launchers is the console's own state volume. A skipped candidate is
    named on stderr with its reason, so a store one candidate down is never a
    silent move; a store nowhere creatable names every path tried and the
    variable that fixes it. `GENARYX_STATE_DIR` is declared in
    `components.json` and held by `crates/web/tests/manifest.rs`.
    *(tests: `the_store_lands_under_home_when_taipan_home_cannot_be_written`,
    `an_uncreatable_store_names_every_path_it_tried`,
    `an_explicit_state_dir_wins_over_a_writable_taipan_home`,
    `the_store_dir_is_asked_for_in_the_order_state_dir_taipan_home_then_home`
    in `crates/api/src/bus/feed.rs`; red first as a compile failure on the
    unfixed tree; two mutants caught, the HOME fallback removed and the search
    stopping at the first refusal. Scenarios:
    `features/the-bus-store-lands-where-the-console-can-write.feature`, four,
    each bound; gate: `scripts/features-are-bound.sh`, three cases in
    `gates-have-teeth.sh`. Not covered: a `TAIPAN_HOME` that is writable but
    on a volume the launcher later drops, which is a launcher question.)*

11. **A key the IdP removed stays trusted until a refresh SUCCEEDS, and the
    console's IdP sign-in no longer depends on a static JWKS alone.**
    `GENARYX_WEB_OIDC_JWKS_URL` (`crates/web/src/oidc.rs`) is an optional
    `https://` alternative to the static `GENARYX_WEB_OIDC_JWKS`: the console
    fetches and caches the JWKS itself, so an IdP's routine key rotation
    (Okta: about four times a year, unannounced; Entra: no fixed interval,
    immediate in an emergency) no longer locks every operator out of IdP
    sign-in until someone edits configuration by hand. The static path stays
    the default and the air-gap path. Setting both JWKS variables, or a URL
    that is not `https://`, refuses to start (exit non-zero, one message
    naming the problem) rather than guessing which the operator meant.

    A fetch happens: once at startup (best-effort - a failed one does not
    stop the console, which starts with an empty live set and the local
    Argon2id account still reachable as break-glass); before a verification
    when the current set is older than one hour (`MAX_AGE`); on an unknown
    `kid`. EITHER reason (age or kid) is bounded by the SAME cooldown
    (`COOLDOWN`, five minutes): a fetch happens only when due AND the last
    attempt (the startup one counts) is at least `COOLDOWN` old, or there has
    been no attempt yet. A `tokio::sync::Mutex` held across the whole
    decide-then-fetch step makes concurrent sign-ins single-flight: never two
    fetches for one gap. The real fetcher (`ReqwestFetcher`) times out at
    5 s, never follows a redirect, and reads the body incrementally, capped
    at 1 MiB.

    A fetched body is refused outright, and the last good set stays in
    force, unless it is valid JSON with a non-empty `keys` array and no key
    carries a private-key member (`d`, `p`, `q`, `dp`, `dq`, `qi`, `k`) - this
    last check runs on the RAW JSON, before `jsonwebtoken`'s own
    `RSAKeyParameters`/`EllipticCurveKeyParameters` silently drop any field
    they do not model (there is no `deny_unknown_fields` on either), which is
    the only point a leaked private key is still visible; by the time a
    typed `JwkSet` exists, a `d` the source JSON carried would already be
    gone and unrecoverable. A key of type `oct` also refuses the whole set (a
    published symmetric secret is the same compromise as a leaked private
    key). Any OTHER key type this code cannot verify with - OKP (Ed25519)
    among them, legitimately published by some IdPs beside RSA/EC - is
    DROPPED from the usable set instead (one debug line naming the kid and
    kty), never a reason to refuse the whole fetch: refusing would lock every
    operator at such an IdP out of sign-in over a type gap, not a
    compromise. Only a set left with nothing usable after dropping is
    refused, as empty.

    Marked `@claude 2026-09-24`: a decision taken under delegated authority,
    open to reversal. Corrected the same day, same authority: the age-due
    refresh path originally bypassed the cooldown entirely (so a failed
    startup fetch, or an outage past the hour, retried on every single
    verification instead of at most once per cooldown), and any key type
    other than RSA/EC originally refused the whole fetched set (so one OKP
    key beside an IdP's RSA/EC ones locked out every operator there). Both
    corrected below; the first draft's shape is kept only in the mutants that
    now prove the fix.
    *(test: `crates/web/src/oidc.rs`'s
    `a_rotated_key_verifies_after_the_kid_miss_refresh`,
    `an_outage_keeps_verifying_on_the_last_good_set`,
    `a_second_unknown_kid_inside_the_cooldown_makes_no_fetch`,
    `a_hundred_concurrent_unknown_kids_within_one_cooldown_make_exactly_one_fetch`,
    `an_outage_past_max_age_with_a_hundred_verifications_in_one_cooldown_makes_exactly_one_fetch`,
    `a_failed_startup_fetch_is_not_retried_faster_than_the_cooldown`,
    `after_max_age_a_refresh_that_drops_a_key_fails_that_keys_token`,
    `hostile_jwks_bodies_are_refused_and_the_last_good_set_stays` (plus
    eleven direct `validate_rejects_*`/`validate_drops_*`/`validate_accepts_*`
    cases and a 200-seed `two_hundred_seeds_of_hostile_jwks_bodies_never_panic`
    sweep), `a_mixed_rsa_and_okp_set_verifies_the_rsa_token_and_drops_the_okp_key`,
    `both_jwks_sources_set_refuses_to_start`,
    `a_plain_http_jwks_url_refuses_to_start`,
    `the_real_fetcher_refuses_a_redirect`,
    `the_real_fetcher_refuses_an_oversized_body`,
    `a_body_over_the_cap_through_the_real_fetcher_keeps_the_last_good_set`.
    Eight mutants planted in product code, each run red against its catching
    test and restored byte for byte: the cooldown ignored (refresh on every
    unknown kid), caught by
    `a_second_unknown_kid_inside_the_cooldown_makes_no_fetch`; the cooldown
    bypassed on the age-due path, caught by
    `an_outage_past_max_age_with_a_hundred_verifications_in_one_cooldown_makes_exactly_one_fetch`
    and `a_failed_startup_fetch_is_not_retried_faster_than_the_cooldown`; the
    last good set dropped on a failed fetch, caught by
    `an_outage_keeps_verifying_on_the_last_good_set`; a plain `http://` URL
    allowed, caught by `a_plain_http_jwks_url_refuses_to_start`; the MAX_AGE
    refresh skipped, caught by
    `after_max_age_a_refresh_that_drops_a_key_fails_that_keys_token`; the
    private-member check dropped, caught by
    `validate_rejects_a_leaked_private_rsa_exponent` and
    `validate_rejects_every_forbidden_member_individually` directly, and by
    `hostile_jwks_bodies_are_refused_and_the_last_good_set_stays` as a side
    effect (the leaked key wrongly replaces the trusted set); single flight
    removed (two fetches for two concurrent misses), caught by
    `a_hundred_concurrent_unknown_kids_within_one_cooldown_make_exactly_one_fetch`;
    OKP (and any other non-RSA/EC type) refusing the whole set again instead
    of being dropped, caught by
    `a_mixed_rsa_and_okp_set_verifies_the_rsa_token_and_drops_the_okp_key`,
    `validate_drops_an_okp_key_and_keeps_the_rsa_key`,
    `validate_drops_any_unrecognised_key_type_the_same_way` and
    `validate_refuses_a_set_that_is_only_an_okp_key_as_empty`.
    Scenarios: `features/oidc-live-jwks.feature`, eight, each bound; gate:
    `scripts/features-are-bound.sh`.

    Where it says nothing: no `Cache-Control` response header is honoured,
    the hour is fixed in code rather than read from the response; no mTLS or
    certificate pinning to the IdP beyond the platform's own root store; the
    static path still needs a restart to rotate its key (unchanged); the
    once-per-failure-streak warning suppression is not itself asserted
    against captured log output, only the fetch counts and the verification
    outcomes are; the 5 s timeout is not exercised by a test (a test that
    honestly proved it would cost a real 5 s per run for one line of client
    configuration); an extremely deeply nested JSON body could in principle
    exhaust `serde_json`'s recursive-descent parser before the 1 MiB cap is
    even reached, which is a known `serde_json` limitation this change does
    not specifically defend against; a dropped key's kid/kty is logged at
    `debug` only, so an operator who wants to know an IdP is publishing a key
    type this console cannot use must raise the log level to see it.)*

12. **Cutting an agent's or a user's delegated authority is the same class of
    act as a kill: admin-only, ceremony-gated, one journal entry per attempt.**
    `@claude 2026-09-24`, a decision taken under delegated authority, open to
    reversal. `delegation_revoke` (`crates/api/src/delegation`) posts to
    vouchryx's `POST /v1/revoke` with exactly one of `subject`
    (`agent://`/`user://`) or `jti`, a bounded non-empty `reason`, and the
    actor this console already uses for its own audit trail
    (`console_actor::operator_or`, the same call `journal.rs` makes).
    Configuration (`GENARYX_VOUCHRYX_URL`, `GENARYX_VOUCHRYX_REVOKE_KEY_FILE`)
    is resolved once at startup: both unset is a normal box that answers a
    named refusal and calls nobody; one set without the other, or a key file
    that cannot be read, refuses to start rather than run half-configured.
    Every attempt journals into the same command journal `money_kill_run` and
    `remote_operator_wg_revoke` write to, carrying vouchryx's REAL
    `http_status` (0 for unreachable), never a fabricated 200: success,
    refused (400/401/403), not durable (503), or unreachable each reach the
    operator and the journal as themselves.

    A 200 status is not proof by itself, only vouchryx's own confirmed body
    is: `call_vouchryx` checks the parsed body for `"revoked":true` and, on a
    200 that does not confirm it (an HTML page from a `GENARYX_VOUCHRYX_URL`
    pointing at the wrong service, `{}`, `{"revoked":false}`, anything else),
    reports `DelegationError::Unconfirmed` (real `http_status` 200, journaled
    `verify_result` "200 without revoked:true confirmation", NEVER
    "revoked:true") rather than treating the status alone as success. Found
    in review of the first draft, 2026-09-24, before this invariant's first
    commit landed: the draft trusted any 200. The response body itself is
    read capped at 64 KiB (`MAX_RESPONSE_BYTES`, `read_capped_body`,
    incremental, not buffer-then-check), so the same wrong URL cannot make
    this console hold an arbitrary amount of memory reading whatever
    answered instead.

    vouchryx's own `refuse()` (read read-only at `~/Development/vouchryx`,
    `internal/api/api.go`, origin/main `19b5211`; the checked-out `main` was
    two commits behind and lacked this) sends the identical
    `{"error":"temporarily_unavailable"}` body whether its revocation list is
    full or it accepted a revocation in memory and then failed to persist it,
    so this console cannot and does not claim which one happened, only that
    vouchryx did not confirm durability. Its 200 answer carries no `durable`
    field either (that flag exists only in vouchryx's own event stream, never
    the HTTP answer); `vouchryx_response` forwards the raw body rather than
    inventing a field.
    *(test: `crates/api/src/delegation/env.rs`'s eleven tests hold the
    configuration resolution (both unset, both set, one without the other,
    an unreadable/empty key file, a scheme-less URL, the key redacted from
    `Debug`); `crates/api/src/delegation/commands.rs`'s
    `exactly_one_of_subject_or_jti_is_required`,
    `subject_must_be_agent_or_user_scheme`,
    `reason_must_be_non_empty_and_bounded` hold argument validation, and its
    `a_200_seed_sweep_of_hostile_args_never_panics_and_never_half_validates`
    sweeps it; `crates/api/tests/it/delegation_revoke_test.rs` (21 tests) drives
    the real function against a hand-rolled stub vouchryx for every outcome
    (200/400/401/403/503/unreachable), a 200 that does NOT confirm
    (`vouchryx_200_with_an_html_body_is_not_confirmed_as_success`,
    `_with_an_empty_object_`, `_with_revoked_false_`), a response body over
    the cap (`a_response_body_over_the_cap_is_refused_and_never_buffered_whole`),
    the exact posted body and bearer header, that a misconfigured pair
    refuses to start, that a bad argument never reaches the stub (a counting
    stub asserts zero connections), and that the bearer key never appears in
    the journaled line or the returned error; `crates/web/src/main.rs`'s
    `a_viewer_is_refused_by_the_role_gate_on_delegation_revoke`,
    `an_approver_is_refused_by_the_role_gate_on_delegation_revoke`,
    `delegation_revoke_with_a_passkey_and_no_assertion_is_428` and
    `delegation_revoke_with_a_valid_assertion_runs` hold the full HTTP-level
    gate. Red first as a compile failure on the unfixed tree (the module did
    not exist, and later the `Unconfirmed` variant did not); the HTTP-level
    gate tests were red on the unfixed tree for a different, real reason:
    `delegation_revoke` was not yet a dispatchable command at all, so a
    viewer's request 404'd rather than 403'd.

    Mutants (planted by hand, the named test went red, restored): dropped
    from `SENSITIVE_COMMANDS` caught by
    `delegation_revoke_with_a_passkey_and_no_assertion_is_428` (428 became
    400); the role moved from admin to approver caught by
    `an_approver_is_refused_by_the_role_gate_on_delegation_revoke` (403
    became 400); a vouchryx 503 mapped to the success shape caught by
    `vouchryx_503_is_reported_as_not_durable_never_as_success`; the bearer
    key appended onto the journaled `verify_result` caught by
    `the_key_never_appears_in_the_journaled_line_or_the_returned_error`,
    which printed the leaked key back in its own failure message; argument
    validation bypassed caught by
    `both_target_forms_together_are_refused_before_any_call` (and the
    counting stub recorded a real connection, since the bypass let a
    both-subject-and-jti call reach the network); the `revoked == true` check
    replaced with a constant `true` caught by all three unconfirmed-200
    tests at once, each showing the same `verify_result: "revoked:true"` an
    HTML page or `{"revoked":false}` must never produce. Scenarios:
    `features/the-console-revokes-a-delegation.feature`, four, each bound;
    gate: `scripts/features-are-bound.sh`.

    Where it says nothing: the key file is trusted as the operator placed
    it, this console never re-derives or checks its provenance. Revoking is
    not banning in vouchryx (its own invariant 7): a token issued after the
    revocation moment is not covered, and re-issuing after a revocation is
    the expected recovery path, not a gap. The console's own UI offers only
    `subject` (the agent detail card's "Revoke delegation" button,
    `crates/web/src/lib/lifecycle.tsx`'s `RevokeDelegationButton`); revoking
    a single token by its `jti` alone still needs the command directly, not
    a console control. The mock/demo preview build has no synthetic
    vouchryx to answer against, so the button errors there like any command
    with no mock handler, which was left as is: the demo funnel's own scope
    is fixed policy (see "Building the published demo" above), and a real
    box is what this control is for. The 64 KiB cap bounds what this
    console ACCUMULATES across `.chunk()` reads, checked before each chunk
    is appended; it does not bound the size of any single underlying TCP
    read reqwest itself performs, which is reqwest's own buffering and not
    something this code controls.)*

13. **Felyx's own model calls carry an agent identity, so a TokenFuse gateway
    enforcing policy can govern the console's own AI instead of refusing it.**
    `@decided 2026-09-27`, measured the same day on a live cluster: Felyx
    pointed at the stack's own gateway with its Wardryx hook in enforce mode
    got a `400 identity_required` on every call, because
    `crates/copilot/src/provider/{anthropic,openai}.rs` sent `x-api-key`/bearer
    auth and `x-fuse-run-id` (the C2 self-budget) but never `x-fuse-agent-id`.
    Both real provider clients now send `x-fuse-agent-id` beside
    `x-fuse-run-id` on every call. The value comes from
    `GENARYX_COPILOT_AGENT_ID` (`crates/api/src/copilot/state.rs`, read into
    `CopilotConfig::agent_id`, `crates/copilot/src/config.rs`): unset or empty
    resolves to `agent://<GENARYX_ORG_DOMAIN, default "local">/genaryx/felyx`,
    the same domain source `crates/api/src/journal.rs` already reads for the
    console's own emitted `agent_id` (a second independent reader, the
    sanctioned shape trap 13 already names for
    `TOKENFUSE_GATEWAY_ADMIN_KEY`/`GENARYX_SCAN_TARGET`); an explicit value
    that does not match the estate's agent-id grammar
    (`^agent://[a-z0-9.-]+/[a-z0-9._/-]+$`, `crates/core/src/schemas/
    agent-event.v0.2.schema.json`) is refused, naming the setting and the
    value, the same "say so, do not guess" posture every other misconfigured
    copilot setting already takes (`ConfigError`, surfaced as
    `CopilotInner::Failed`'s reason: Felyx reports itself disabled, the
    console keeps serving every other panel). The launchers are NOT changed
    by this: nothing sets `GENARYX_COPILOT_AGENT_ID` in a running stack yet,
    which is a separate, later decision.
    *(test: `crates/copilot/src/config.rs`'s
    `resolved_agent_id_defaults_explicit_empty_and_malformed` (default
    derivation, an explicit org domain, an explicit override, empty falling
    back, a malformed value refused, a value missing its path segment
    refused); `crates/copilot/tests/it/agent_id_header_test.rs`'s
    `anthropic_request_carries_the_configured_x_fuse_agent_id_header` and
    `openai_compat_request_carries_the_configured_x_fuse_agent_id_header`
    (a hand-rolled stub server capturing the real outbound request, both
    providers); `crates/api/src/copilot/state.rs`'s
    `config_from_env_reads_the_provider_surface` (the env var reaches the
    config type verbatim). Every one of these ran against the unfixed tree
    first: the config-level test failed to compile (11 errors: no `agent_id`
    field, no `resolved_agent_id` method, no `BadAgentId` variant); the header
    tests failed on an assertion (`x-fuse-agent-id` absent) with the header
    line removed; the state.rs test failed on an assertion (`None` where
    `Some("agent://acme.example/genaryx/felyx")` was expected) before
    `config_from_env` read the variable. Scenarios:
    `features/felyx-sends-its-own-agent-identity.feature`, four, each bound;
    gate: `scripts/features-are-bound.sh`.

    Measured 2026-09-27 on a three-node k3d cluster, stack-k8s v1.1.13 with
    TokenFuse v1.3.0: Felyx, pointed at the stack's own gateway by its
    ClusterIP (the residency gate accepts only a literal loopback/private
    address, not a service name) with Wardryx's policy hook in enforce and
    the console built as `genaryx-console:v1.1.14`, answered money, incident,
    identity-alert and approval-inbox questions with figures equal to the
    control plane's own, using its default agent id
    (`agent://local/genaryx/felyx`, no `GENARYX_ORG_DOMAIN` set). Where it
    still says nothing: no launcher sets `GENARYX_COPILOT_AGENT_ID` or wires
    a console at this gateway in a real deployment, this run patched one
    console by hand; and the default agent id used sits outside the stack's
    own trust domain, so a launcher wiring this up should also set
    `GENARYX_ORG_DOMAIN` or `GENARYX_COPILOT_AGENT_ID` to match it.)*

14. **The residency gate accepts a HOSTNAME only when it can prove every
    address that name resolves to is local, and only for a hostname the
    operator explicitly named, and that proof is re-run at connection time,
    not only once when the provider is built.**
    `@decided 2026-09-27`, measured the same day: the launchers route Felyx
    through the stack's own TokenFuse gateway by default, reached in
    Kubernetes as a Service name and in Compose as a service name on a
    private bridge network - neither a literal address nor `localhost`, the
    only two things `residency::is_local_endpoint` could prove local on its
    own, so the gate refused both outright. The only existing workaround,
    `GENARYX_COPILOT_ALLOW_REMOTE`, opens every destination, which defeats
    the gate's own purpose.

    `GENARYX_COPILOT_LOCAL_HOSTNAMES` is a comma-separated allow-list of
    exact hostnames (case-insensitive); empty, the default, keeps the gate's
    original behaviour exactly - any hostname other than `localhost` refused
    outright, no DNS call at all. Only a hostname the operator names is
    resolved and checked at all: every address it resolves to, right now,
    must be loopback/RFC1918/link-local (either IP family); one public
    address among several refuses the whole name, and an unresolvable name,
    or one resolving to nothing, is refused too, never treated as local by
    default. The SAME check is wired into the HTTP client itself as a custom
    DNS resolver, so it re-runs on every connection the client makes, not
    only the one build-time check the provider constructor performed: a name
    that resolves privately today and differently tomorrow (DNS rebinding,
    or a Service's backing pod changing) is caught at the moment reqwest
    actually dials, because the address checked is always the address
    handed to the connector. A refusal, whether caught at construction or at
    connection time, surfaces as the existing operator-readable
    `NonLocalEndpointRefused`, never a bare transport error: a residency
    refusal found in a failed request's error chain is promoted to that
    shape rather than left as an indistinguishable network failure. Literal
    IPs and `GENARYX_COPILOT_ALLOW_REMOTE` are untouched: neither hostname
    logic nor any DNS lookup runs on either of those paths. While the gate is
    in force the client follows no redirect and reads no proxy from the
    environment (`provider::residency_client`): a `Location` naming a literal
    public address, or an inherited `HTTP_PROXY`, would be a destination the
    gate never checked, since neither passes through the resolver.
    *(test: `crates/copilot/tests/it/residency_no_redirect_test.rs`'s
    `a_gated_client_on_a_literal_local_address_does_not_follow_a_redirect`,
    `a_gated_client_on_an_allow_listed_hostname_does_not_follow_a_redirect`;
    `crates/copilot/tests/residency_no_proxy_test.rs`'s
    `a_gated_client_ignores_the_proxy_the_environment_names`;
    `crates/copilot/src/resolver.rs`'s
    `a_name_resolving_only_to_private_addresses_is_accepted`,
    `a_name_resolving_to_one_private_and_one_public_address_is_refused`,
    `a_name_resolving_to_a_public_ipv6_address_is_refused`,
    `a_name_that_does_not_resolve_is_refused`,
    `a_name_resolving_to_no_addresses_is_refused`,
    `the_resolver_rechecks_on_every_call_and_catches_a_later_public_answer`,
    `counting_lookup_records_every_call`;
    `crates/copilot/src/residency.rs`'s
    `classify_host_distinguishes_a_hostname_from_a_literal`;
    `crates/copilot/tests/it/residency_hostname_test.rs`'s
    `a_hostname_resolving_only_to_a_private_address_is_accepted_end_to_end`,
    `a_hostname_not_on_the_allow_list_is_refused_with_no_dns_lookup_at_all`,
    `a_hostname_resolving_to_one_private_and_one_public_address_is_refused_at_construction`,
    `an_unresolvable_hostname_is_refused_at_construction`,
    `a_hostname_that_resolves_privately_at_build_and_publicly_at_request_is_refused_at_request_time`,
    `anthropic_hostname_path_also_rechecks_at_request_time`;
    `crates/api/src/copilot/state.rs`'s
    `config_from_env_reads_the_provider_surface` (extended: the new
    variable's comma-split/trim/empty-drop parsing). Every test above that
    names a NEW behaviour ran against the unfixed tree first: the module
    (`crates/copilot/src/resolver.rs`) did not exist, so every reference to
    `HostnameLookup`/`ResidencyDnsResolver`/`resolve_all_local` failed to
    compile, the same shape invariant 13's own red-first record took. The
    existing literal-IP and ALLOW_REMOTE tests
    (`refuses_public_by_default_allows_when_opted_in`,
    `allows_public_endpoint_when_opted_in`, `local_endpoint_needs_no_opt_in`,
    and their `openai.rs` equivalents) are unchanged and still pass, holding
    that this addition left both paths alone.

    Four mutants planted by hand in `crates/copilot/src/resolver.rs` and
    `provider/mod.rs`, each run red against its catching test and restored
    byte for byte: accepting a name if ANY of its addresses is local instead
    of requiring ALL, caught by
    `a_name_resolving_to_one_private_and_one_public_address_is_refused` and
    `a_hostname_resolving_to_one_private_and_one_public_address_is_refused_at_construction`;
    never wiring the connection-time resolver (checking only once, at build
    time), caught by
    `a_hostname_that_resolves_privately_at_build_and_publicly_at_request_is_refused_at_request_time`
    (without it, the real system resolver fails the fake hostname with an
    ordinary transport error rather than the readable residency refusal the
    test requires); treating an unresolvable or empty answer as local
    instead of refusing it, caught by `a_name_that_does_not_resolve_is_refused`,
    `a_name_resolving_to_no_addresses_is_refused`, and
    `an_unresolvable_hostname_is_refused_at_construction`; and skipping the
    check for IPv6 (any IPv6 address treated as local, unchecked), caught by
    `a_name_resolving_to_a_public_ipv6_address_is_refused`. Scenarios:
    `features/felyx-checks-a-hostname-at-connection-time.feature`, six, each
    bound; gate: `scripts/features-are-bound.sh`.

    Where it says nothing: no launcher sets `GENARYX_COPILOT_LOCAL_HOSTNAMES`
    in a running stack, so this closes the gap invariant 13 measured without
    itself wiring anything up - that remains a separate, later decision. The
    OS resolver (`SystemLookup`, via `ToSocketAddrs`) is the production
    lookup; every test here injects a fixed or sequenced answer table
    instead, so nothing above is proven against a real DNS server, a real
    Kubernetes Service, or a real Compose network - only against the
    resolver seam this gate is built on. `resolve_all_local` runs on a
    blocking task per connection attempt (matching hyper-util's own
    `GaiResolver`), and that scheduling overhead is not measured here.)*

15. **Every money value a copilot tool hands to the model is decimal USD
    under a key that says so, never a bare micro-USD integer.**
    `@decided 2026-09-27`, found the same day, console v1.1.17, forge lab:
    asked "Which planes can you see, and is each one healthy?", Felyx
    answered "Run `genaryx-copilot` exceeded its $50 budget by 27% ($63.64
    spent)". The Cloud's own figures were `budget_micros: 50000` (five
    cents) and `spent_microusd: 63640` (about six and a third cents), read
    straight off a `genaryx_connectors` DTO (`crates/copilot/src/tools/
    cloud.rs`'s `to_result`, a plain `serde_json::to_value` of the wire
    struct) and handed to the model as bare integers, with only the
    tool's own prose description, not the JSON itself, ever saying the unit
    was microdollars. In the SAME session, a different question about the
    SAME run's alert got the conversion right ("spent $0.0547 on a $0.05
    budget"): the model can do this arithmetic, it is just not required to,
    and a value that is only sometimes converted correctly is a defect even
    on the calls where it happens to come out right.

    Every affected tool (`money_summary`, `list_runs`, `list_agents`,
    `savings`, `alerts` in `crates/copilot/src/tools/cloud.rs`;
    `savings_breakdown`, `cost_per_action` in `crates/copilot/src/tools/
    optimize.rs`) now passes its result through `dollarize`
    (`crates/copilot/src/tools/mod.rs`) before returning it: every
    `..._microusd` key becomes a `..._usd` decimal sibling, and the one
    field in this whole contract that means microUSD without saying "usd"
    in its own name, `Alert`/`BudgetResponse`'s `budget_micros`, is
    converted by an explicit allow-list entry rather than a bare `_micros`
    suffix match, so a future unrelated `..._micros` field (a duration, say)
    is never misread as money. A nested reason -> amount map
    (`TokenfuseSavings::by_reason_microusd`) is walked one level further,
    since there the unit lives in the outer key, not a sibling field, and a
    `null` amount (`cost_per_tool_call_microusd: None`, "the rate is not
    known") stays `null` under the renamed key rather than becoming a
    computed `0.0` a model could read as a real answer. The
    `genaryx_connectors` wire DTOs themselves are untouched, staying
    byte-exact mirrors of the Cloud's own `store.rs` shapes
    (`crates/connectors/src/cloud_rest.rs`'s own doc); the conversion runs on
    the JSON `to_result` already built, the same "wire DTO stays wire-exact,
    a separate value carries the conversion" split `crates/api/src/money/
    commands.rs` already draws for the web frontend (its own
    `micros_to_usd`, `dollarize`'s sibling on the other side of a crate
    boundary this crate cannot depend across).
    *(test: `crates/copilot/src/tools/mod.rs`'s eight `dollarize_*`/
    `the_real_defect_amounts_*` tests hold the shared conversion itself,
    including the allow-list (not suffix) rule and the null-stays-null rule;
    `crates/copilot/src/tools/cloud.rs`'s
    `money_summary_dollarizes_its_spend_field`,
    `list_runs_dollarizes_every_row_and_the_wrapping_total`,
    `alerts_dollarizes_both_the_spent_and_the_ambiguously_named_budget_field`
    and `crates/copilot/src/tools/optimize.rs`'s
    `savings_breakdown_dollarizes_its_money_fields`,
    `cost_per_action_dollarizes_its_money_fields_and_keeps_a_null_rate_null`
    hold each tool's own exact shape against a constructed connector DTO, no
    live plane needed; `crates/copilot/tests/
    money_reaches_the_model_as_usd_test.rs`'s five tests drive the REAL
    `ToolRegistry::dispatch` path the agent loop uses, against a hand-rolled
    stub Cloud (the same shape `crates/copilot/tests/
    agent_id_header_test.rs` and `crates/api/tests/it/delegation_revoke_test.rs`
    already use) - the layer the in-module tests do NOT cover, and the one
    that actually caught the mutant below. Every test here failed to compile
    against the unfixed tree (`dollarize` did not exist).
    Mutant (planted by hand, run red, restored): the `read_tool!` macro's
    call to `dollarize` dropped, reverting `money_summary`/`list_agents`/
    `savings`/`alerts` to the raw connector JSON. Every in-module unit test
    in `cloud.rs` and `optimize.rs` still passed, because they call
    `to_result`/`dollarize` directly rather than through the tool the model
    actually calls; only `money_reaches_the_model_as_usd_test.rs`'s
    `ToolRegistry::dispatch` tests caught it (4 of its 5 failed, each on the
    exact assertion the dropped conversion breaks). That gap is the reason
    the integration test file exists at all rather than stopping at the
    in-module tests. Scenarios: `features/felyx-reads-money-as-usd.feature`,
    six, each bound; gate: `scripts/features-are-bound.sh`.

    Where it says nothing: no live model rerun against a real Cloud proves
    Felyx itself now answers the three demo questions correctly; this closes
    the tool-output half of the defect (the model can no longer receive a
    bare micro-USD integer from these tools), not a re-run of the exact
    2026-09-27 conversation. `incidents` carries no money field today and is
    unchanged; a money field added to it later must still be wrapped in
    `dollarize` by hand; nothing here makes that automatic.)*

16. **Felyx states a budget only when a tool returned it.**
    `@decided 2026-10-05`, measured the same day on the forge lab
    (genaryx-console v1.1.19, Haiku 4.5 through the stack's own gateway):
    asked about the home router agents, Felyx said p1-beryl2 "exceeded
    budget alert (spent $0.004019 vs $0.001 cap)" although no budget existed
    on any beryl2 run (the cap was p1-brume's), and asked which runs have a
    budget it called mig-flint "no budget" although `GET /v1/budgets` held
    4500 uUSD for it. There was no budgets tool, so it read budgets off
    `alerts`, which lists a run only once it is near or over its limit.

    Three parts, each held separately. A read-only `budgets` tool
    (`crates/copilot/src/tools/budgets.rs`) joins `GET /v1/budgets` with each
    run's spend from `GET /v1/runs`, lists the runs with spend and no budget,
    and adds unit budgets from `GET /v1/unit-budgets` with `GET /v1/units`'
    month-to-date spend; a spend the Cloud has no record of is `null`, never
    zero, and a Cloud without `/v1/unit-budgets` is reported as unable to say,
    never as having none (`CloudClient::{budgets,unit_budgets,units}`). The
    system prompt says budgets come from `budgets`, never from `alerts`. And
    the agent loop checks every draft answer against that answer's own tool
    results (`crates/copilot/src/grounding.rs`): a clause naming one run with
    a budget no tool returned, a clause calling a budgeted run unbudgeted, or
    budget facts stated while `budgets` was available and not called, sends
    the draft back once with the findings; a finding that survives is
    appended to the answer as a note and listed in `Answer::unsupported_claims`.
    The clause heuristic and the single revision turn are `@claude` design
    choices, open to reversal; the requirement above is the decision.
    The no-signer, propose-only shape is unchanged: the tool issues GETs only
    and is not a propose tool, and a propose tool's result is never counted
    as a budget fact.
    *(test: `crates/copilot/tests/it/felyx_reads_budgets_test.rs`, fourteen,
    on a stub Cloud carrying the forge figures; `crates/copilot/src/
    grounding.rs`'s seven, including a 200-seed hostile-text sweep;
    `crates/copilot/src/tools/budgets.rs`'s three. Red first on the unfixed
    tree: twelve of the fourteen failed on assertions (no `budgets` tool, no
    revision turn, no prompt rule) with the two `unsupported_claims` lines
    removed so the file compiled; the two that passed are the no-false-alarm
    cases, green by design. Seven mutants planted by hand, each caught and
    restored: the single-run budget check removed, the no-budget phrasing
    never recognised, the budgets-unread rule dropped, the revision turn
    skipped, run spend not joined, at-or-over made strict, the residual note
    dropped. Scenarios:
    `features/felyx-reads-budgets-from-the-budgets-tool.feature`, nine, each
    bound; gate: `scripts/features-are-bound.sh`.

    The second forge run, the same day on `genaryx-console:v1.1.24`, got
    every run right, matched `GET /v1/budgets` exactly on "which runs have a
    budget", and still closed with "Flint and brume have budget overages":
    no flint run was over, and "flint" is an agent, not a run id. So the
    check also reads OVER claims ("over", "overages", "exceeded"...): a
    clause calling one run over its budget while the tools returned it
    under, or naming an agent (by full id or the last segment of it) none of
    whose runs a tool returned at or over its budget, is sent back too; "no
    budget issues" is no longer read as "no budget"; and the revision
    request asks for a fresh answer, after the first run showed the
    operator "You're right. Let me revise".
    *(test: four more in the integration file, the live forge rows as a
    no-false-alarm fixture; three more in `grounding.rs`. Three of the new
    integration tests were red on `1a38148`. Five more mutants caught: the
    agent check, the run-over check, the "no budget issues" exemption, an
    alert's fraction ignored, the fresh-answer instruction dropped.
    Scenarios: two more, eleven in all.)*

    Where it says nothing: the answer check is a clause-level text heuristic,
    not a parser. It does not check a positive budget claim in a clause that
    names several runs, or unit budgets; a run id or an amount no tool
    returned is invariant 38's; a negative claim separated from its runs by a semicolon escapes
    it, and an over claim about several runs in one clause is not checked
    run by run (agents are). A budget a gateway applies on its own (a per-run default ceiling, an
    identity-map unit cap) is invisible to the Cloud and so to this tool,
    which says so in its own result. The Money panel's runs table read
    budgets from `alerts` until invariant 17 moved it to the same
    `GET /v1/budgets` read.)*

17. **The Money panel's runs table shows every run budget the Cloud holds, and
    a budget it could not read is never shown as "no budget".**
    `@decided 2026-10-05`, measured the same day on the forge lab: the table
    read a run's budget only from `GET /v1/alerts` plus the budgets set in the
    current console session (`MoneyState::budget_overrides`). `/v1/alerts`
    lists a run only once it is near or over its limit, so mig-flint (4500 uUSD
    budget, 3210 spent) showed no budget and the table printed "no cap": a
    real budget under the label of an absence, invariant 8's shape.

    `money_runs` (`crates/api/src/money/commands.rs`) now joins `GET /v1/runs`
    with `CloudClient::budgets()` (`GET /v1/budgets`), and that map is the only
    budget source while it answers; `alerts` is not read at all then. The
    session overrides are removed: the Cloud's map holds a budget the moment
    `set_budget` returns, and an override could outlive a change made
    anywhere else. A budget map that cannot be read (any status, a transport
    error, a body that is not a run -> micros map) does not cost the table:
    the runs are still listed, `GET /v1/alerts` supplies the budgets it knows,
    one stderr line names the failure, and every `RunDto` carries
    `budgets_read: false`. The web views read that flag through one helper
    (`apps/web/src/lib/moneyExport.ts`'s `budgetUnknown`): the runs board
    prints "cap unknown" with a hover naming the failed read, Agent 360
    "unknown", Incident 360 "budget could not be read", and only a read map
    earns "no cap"; the runs export carries a `budgets_read` column beside
    `budget_usd` and its caveat says what an empty cell means on each. The
    flag is per row so `Vec<RunDto>` keeps the shape every existing view
    reads. The mock preview stands in for a box whose map answered. The
    requirement (the map is the source, and "none" is kept apart from
    "could not read") is the decision; the per-row flag, the fallback to
    `alerts` and the wording are `@claude` design choices, open to reversal.
    `GET /v1/budgets` has existed since tokenfuse #64, so a Cloud without the
    route is the rare case; one that refuses or is unreachable is the likely
    one.
    *(test: `crates/api/tests/it/money_runs_budgets_test.rs`, seven, on a stub
    Cloud carrying the forge figures: a budgeted run with no alert, a run with
    none, the map winning over an alert figure, 404/500/403 on the map,
    neither map nor alerts answering, runs failing as an error, and ten named
    hostile bodies plus a 200-seed sweep. Red first on the unfixed tree: the
    file failed to compile (no `budgets_read`), and with the flag swapped for
    an existing field five of the seven failed on assertions, the defect test
    as `left: None, right: Some(0.0045)`. Two mutants planted in
    `money_runs` and restored, each caught by three tests: an unread map
    reported as read, and an unread map failing the whole table.
    `apps/web/src/lib/moneyExport.test.ts`'s six board and export cases,
    three of them red against the unfixed `RunsBoard.tsx`/`moneyExport.ts`.
    Scenarios: `features/money-runs-show-every-cloud-budget.feature`, five,
    each bound; gate: `scripts/features-are-bound.sh`.

    Where it says nothing: a budget a gateway applies on its own (a per-run
    default ceiling, `x-fuse-budget-usd` sent by the caller) never reaches
    the Cloud's map, so the table cannot show it, the same limit invariant 16
    names. Unit budgets are not in this table. No live console has been
    pointed at the forge Cloud with this build; the figures above come from a
    stub carrying the forge numbers.)*

18. **Each crate's integration tests link into one test binary.** Cargo makes
    every top-level `tests/*.rs` its own executable, each statically linking the
    crate and its whole dependency tree, so one `cargo test` after a change
    relinks all of them and writes one binary's size times the file count.
    `@claude 2026-10-06`, measured the cost in a sibling repo in this estate:
    about forty such binaries of 200 MB, about 8 GB written per run, several TB
    to one SSD in a week. Each file lives at `tests/it/<file>.rs`, declared
    once in `tests/it/main.rs`, test names
    unchanged (`features-are-bound.sh` binds to them), and a single file runs as
    `cargo test -p <crate> --test it <file>`. `[profile.dev]` in the root
    `Cargo.toml` carries line tables only for this workspace and no debug info
    for dependencies, which tests inherit; a panic still names its file and line.

    One binary is one process, so the merge was audited for state the files
    used to keep apart (environment writes, statics, scratch paths, ports,
    global subscribers). One file stays alone, allow-listed with its reason:
    `crates/copilot/tests/residency_no_proxy_test.rs` sets `HTTP_PROXY` for the
    whole process, which every other reqwest client in that crate's tests
    would read.
    *(gate: `scripts/one-test-binary-per-crate.sh`, which counts top-level
    `tests/*.rs` files and `[[test]]` tables per crate and fails on a second one
    outside its allow-list, and on an allow-list entry whose file is gone; four
    cases in `gates-have-teeth.sh`: a planted second file, the allow-listed file
    removed, a new module inside `tests/it/` that must NOT fire, and no crates
    at all, which must say it measured nothing. Not held: that a merged file
    does not race another one in the same process; the audit was by reading,
    and a later test that writes process-wide state is caught only if it fails.)*

19. **An identity refusal is filed under the key that made the call, never
    under the agent it claimed.** TokenFuse's `identity_mismatch` puts the
    CLAIMED agent on the envelope's `agent_id` and the credential that
    actually called in `data.key_id` (its strict-identity enforce path), so
    the envelope names the one agent known NOT to have made the call. Found
    reading the code on 2026-10-08, against the home-lab run of 2026-10-07
    behind TokenFuse's invariant 81 (a key `forge-imposter` claiming
    `agent://taipanbox.dev/routers/flint`): this console read the envelope
    like any other event and charged the attempt to flint four times over,
    as a stop in the Statistics counts, on flint's Agent 360 stop list (and
    its profile), as the subject of a high-severity incident, and among
    flint's own calls in Felyx's `cost_per_action`.

    `@decided 2026-10-08`: filed under `key:<key_id>`, the rule TokenFuse
    applies to its own FOCUS export; under `key:(none)` when the event names
    no readable key (a non-empty string is the only thing that names one),
    never back under the claim. The `key:` prefix keeps a key named like an
    agent out of that agent's figures. One rule, three spellings, each held:
    `genaryx_core::attribution::filed_under` (Rust),
    `attribution::FILED_UNDER_SQL` (the store's aggregate, the detail read,
    and the per-subject profile filter, built from it rather than restated),
    and `apps/web/src/lib/attribution.ts` (the incident centre, Incident 360,
    the export link, the Statistics table). The incident leads with "claimed
    <agent> with key <key>" instead of the agent, groups by key, and Incident
    360 shows no agent card or owner for a key. `PER_AGENT_COST_QUERY` re-keys
    the trace row the same way (`decision = 'identity_mismatch'` and
    `key_id`, both in TokenFuse's trace read schema since before
    `tool_calls`, which the query already needed). The published demo shows
    it: `mockPreview.ts`'s `recent_events` carries two refusals by the key
    `forge-imposter` claiming budget-forecaster, ahead of the seeded stream
    so the Incidents tab's 500-event read keeps them, and the demo
    Statistics a `key:forge-imposter` row (`mockData.ts`, the no-backend
    preview stream, carries one too). The first version of this invariant
    put the refusal only in `mockData.ts`, which the demo build never reads;
    `mockPreview.identity.test.ts` holds the demo half now, including the
    cut at 500 that a refusal appended after the seed fell to.
    *(test: `crates/core/tests/it/store_test.rs`'s
    `an_identity_refusal_is_grouped_under_its_key_in_the_aggregate` (the
    aggregate and the profile, keys null, empty, a number, absent, SQL-shaped
    and agent-shaped) and
    `an_identity_refusal_is_filed_the_same_way_in_sql_and_in_rust` (a
    200-seed sweep of hostile `key_id` shapes through both spellings and the
    aggregate); `crates/core/src/attribution.rs`'s two;
    `crates/api/src/stats/mod.rs`'s
    `an_identity_refusal_is_counted_under_the_key_not_the_claimed_agent` and
    `an_identity_refusal_is_not_on_the_claimed_agents_stop_list`;
    `crates/connectors/src/tokenfuse.rs`'s
    `an_identity_refusal_is_filed_under_its_key_in_cost_per_action` (the
    exact query text, run on SQLite); `apps/web/src/lib/incidents.test.ts`'s
    five, `incidentExport.test.ts`'s one, `attribution.test.ts`'s three.
    Red first: the test-only commit of genaryx#93 failed in CI on the stats,
    store and connector tests and on five of the six incident tests (the
    sixth, every other event keeping its own agent, is a control and green by
    design). Scenarios:
    `features/an-identity-refusal-is-filed-under-its-key.feature`, six, each
    bound; `scripts/features-are-bound.sh` now also binds a scenario to a web
    test by its exact title. Gate: four product mutants and one non-fault in
    `scripts/gates-have-teeth.sh`, run through cargo in CI (the aggregate
    grouping by envelope, the stop list reading the envelope, a keyless
    refusal falling back to the claim, the cost query not re-keying), plus a
    case for a web binding whose test is gone. Three web mutants planted by
    hand and caught: the incident group key, the incident subject and the
    claim sentence each put back on the envelope.

    Three places the first version left out, closed 2026-10-08:
    - Agent 360's event feed (`agent_events`, read by envelope) still lists
      the refusal on the claimed agent's card, since an attempt to be this
      agent is worth seeing there, but as "identity_mismatch: claimed by key
      <key>, refused", muted and titled as not the agent's own activity
      (`attribution.ts`'s `agentFeedLine`).
    - The delegation graph, whose node `event_count` Agent 360 shows as an
      agent's own events, counts the refusal for the key on both paths
      (`DelegationGraph::add_event` through `filed_under`,
      `Store::delegation_events` through `FILED_UNDER_SQL`); the key is a node
      of kind `Other`, kept rather than dropped.
    - `PER_MODEL_COST_QUERY` leaves refused rows out: a call refused before
      routing never reached the model it named.
    Held by `crates/core/src/graph.rs`'s
    `an_identity_refusal_counts_as_the_keys_activity_in_the_graph`,
    `crates/core/tests/it/store_test.rs`'s
    `an_identity_refusal_counts_as_the_keys_activity_from_the_store`,
    `crates/connectors/src/tokenfuse.rs`'s
    `an_identity_refusal_is_not_a_call_of_the_model_it_named`,
    `apps/web/src/lib/attribution.test.ts`'s two feed tests; three more
    cargo cases in `scripts/gates-have-teeth.sh`; four more scenarios.

    Where it says nothing: in TokenFuse's `warn` mode a mismatched call is
    forwarded and its trace row says `allow` with the claimed id, so nothing
    here can tell; a key subject has no card of its own yet; and the feed
    still reads by envelope, so a refusal appears on the claimed agent's card
    (as a claim) and on no key card.)*

20. **Felyx counts a reasoning model's output the way the provider bills it.**
    `crates/copilot/src/provider/openai.rs` read `completion_tokens` alone.
    Google's OpenAI-compatible endpoint leaves a thinking model's reasoning
    out of that count and bills it at the output rate (measured 2026-10-07 on
    Vertex AI, `gemini-2.5-flash`: prompt 14, completion 59, reasoning 560,
    total 633), so Felyx showed about a tenth of the output a TokenFuse
    gateway in front now charges. `@decided 2026-10-08`: output is the larger
    of `completion_tokens` and `total_tokens` less `prompt_tokens`
    (`usage_from`), the rule of TokenFuse's invariant 80 and CostCrew's #110.
    OpenAI's completion count already holds its reasoning, so there nothing
    changes and the reasoning detail is never added on top; a short total
    never lowers the output below the completion count; a total with no
    prompt count is output whole. Counts past `u32` saturate instead of
    wrapping (they wrapped before, a huge count reading as a small one).
    *(test: `crates/copilot/src/provider/openai.rs`'s
    `a_reasoning_model_usage_counts_its_reasoning_as_output`,
    `an_openai_shaped_usage_is_read_unchanged`,
    `a_short_total_never_lowers_the_output_below_the_completion_count`,
    `a_total_with_no_prompt_count_is_shown_as_output`,
    `hostile_usage_figures_saturate_and_never_wrap` (a 200-seed sweep against
    an independent statement of the rule). Red first in CI on the test-only
    commit of genaryx#94: three failed (59 against 619; 5 against 40; a
    wrapped 1 against a saturated limit), the two controls green by design.
    Scenarios: `features/felyx-shows-the-output-a-provider-bills.feature`,
    four, each bound; one case in `scripts/gates-have-teeth.sh` reads the
    completion count alone again and requires the Vertex test to fail.

    Where it says nothing: a Google-shaped usage with no `total_tokens` still
    shows the completion count alone; the Anthropic client is unchanged (its
    `output_tokens` already counts thinking); and this is the count Felyx
    shows and logs, not a charge: the gateway's settlement is the money.)*

21. **No tracked file quotes the owner or names him as the one who said,
    asked or decided something.** This repository is public. A decision is
    still recorded, because a later reader must know it is a decision and not
    something to re-derive: it is written as `@decided YYYY-MM-DD` followed by
    a paraphrase in English, and never edited afterwards. What is not written
    is his own wording, a provenance marker carrying his name, or his name as
    the one who decided. The owner as copyright holder, author or maintainer
    is not a quote and is allowed. `@decided 2026-10-08`: the estate's rule for
    public repositories, applied here.

    Until 2026-10-08 this tree carried 8 provenance markers with his first
    name in 7 files, 71 lines naming him in 33 files (most as a name and a
    date beside a decision), about 90 lines of Ukrainian prose (a whole
    follow-up note under `live-campaign/docs/`, the Phase labels in
    `docs/PHASE*.md` and in two test headers, and his quotes in web
    comments), and nothing that would stop the next one. Each was rewritten:
    a name and a date became `@decided` and the date, a quote became an
    English paraphrase without quotation marks, an operational duty became
    "the operator" or "the owner", the note was translated, and the Phase
    labels were renamed. Git history keeps the old text; rewriting it is not
    part of this.
    *(gate: `scripts/no-owner-quotes.sh`, in CI's web-ui job, over every
    tracked text file: the old marker, a guillemet beside Cyrillic, his first
    name capitalised outside an authorship line, and Cyrillic outside a string
    literal in a code file or anywhere in a prose file (a `testdata/` path is
    exempt). Red first: 161 findings on the tree before this change, 0 after.
    Six cases in `scripts/gates-have-teeth.sh`: the marker, the name as the
    one who decided, a Ukrainian quote in a Rust comment and a guillemet
    quote in a doc must each fail; the owner as copyright holder and Cyrillic
    inside a Rust string literal must each pass.

    Where it says nothing: an English quote of his words in ordinary
    quotation marks, an attribution that does not use his name ("the owner
    said"), and a paraphrase that is in fact a translation are prose a reader
    judges, and nothing mechanical can; a quoted Ukrainian phrase in a comment
    trailing code on the same line passes, since only a line that opens as a
    comment is read as prose whole; and it reads only what git tracks.)*

22. **Closing a retained reservation is a person's act: admin, passkey, a
    token the gateway verifies, and one journal entry per attempt.**
    `@decided 2026-10-11` (D8, shared with TokenFuse's `closure.rs`): a person
    closes one retained reservation with evidence, observed (the cost the
    evidence shows) or no-charge (nothing was billed), after a passkey
    assertion in this console; the console mints a short-lived token bound to
    that reservation id and its revision, and the gateway verifies it with a
    secret the two share. Nothing here releases a reservation on a timer or
    takes an administrative adjustment, and Felyx cannot sign.

    `money_list_retained` (a viewer read) is the gateway's `GET /v1/retained`
    through the Credentials plane's `GatewayClient` and its admin key, the
    same client `GET /v1/runs` is read with. `money_close_retained`
    (`crates/api/src/money/retained.rs`) is in `SENSITIVE_COMMANDS` with
    `money_set_budget`'s role (admin). It validates the evidence by the
    gateway's own rules (16 lowercase hex revision, a 1 to 512 byte reference
    with no control characters, an amount for observed and none for
    no-charge), generates the operation id (`genaryx-<32 hex>`), mints
    `v1.ID.REVISION.EXPIRY_MS.SIG` (`crates/api/src/money/closure.rs`; SIG the
    lowercase hex HMAC-SHA256 of `tokenfuse-closure-v1\nID\nREVISION\nEXPIRY_MS`),
    living 120 s, held at or under the gateway's 300 s by a compile-time
    assertion, and posts `POST /v1/retained/close` with the admin key as the
    bearer and the token in `x-fuse-closure-token`. Only a body carrying
    `"closed":true` is a closure; any other 2xx is `Unconfirmed`. A bare 404
    is the gateway's closure route being off, never an empty list.

    `GENARYX_CLOSURE_SECRET_FILE` is resolved once at startup: unset answers
    `not_configured` and calls nobody; a file that cannot be read, is empty,
    or holds fewer than 32 bytes (after trimming surrounding whitespace)
    refuses to start. Every attempt, refused here or by the gateway,
    unconfirmed, unreachable or closed, journals one `console.close_retained`
    record into the console's own chain, with the acting principal
    (`console_actor::operator_or`), the passkey that confirmed it, the
    gateway's real status (0 for no answer), and the evidence and operation
    id in `params`; never the secret, never the token. The minting lives in
    `genaryx-api`, which `genaryx-copilot` does not depend on.
    *(test: `crates/api/tests/it/retained_close_test.rs`, twenty, on a
    hand-rolled stub gateway, among them
    `the_closure_token_matches_the_gateway_test_vector`,
    `closing_posts_the_evidence_with_a_fresh_token_bound_to_the_reservation`,
    `a_closure_is_journaled_with_the_acting_principal_and_its_result`,
    `a_200_that_does_not_confirm_the_closure_is_never_success`,
    `the_secret_and_the_token_never_appear_in_the_journal_or_the_answer` and
    `the_copilot_crate_cannot_reach_the_closure_secret_or_mint_a_token`;
    `crates/api/src/money/closure.rs`'s four and `retained.rs`'s five,
    including a 200-seed sweep of each; `crates/web/src/main.rs`'s
    `money_close_retained_without_an_assertion_is_428`,
    `money_close_retained_with_a_valid_assertion_reaches_the_command`,
    `a_viewer_or_approver_is_refused_by_the_role_gate_on_money_close_retained`,
    `a_viewer_may_list_retained_reservations`; `roles.rs`'s
    `closing_a_retained_reservation_is_admin_and_listing_is_a_read`;
    `apps/web/src/lib/retainedClosure.test.ts` and
    `apps/web/src/components/RetainedClosures.test.ts`. Red first on main: the
    api tests failed to compile (no `money::closure`, no `money::retained`),
    four web tests failed on assertions (404 where 428 was required, a viewer
    refused the list with 403, the assertion refused at `action/start` with
    400, no role for `money_list_retained`), the viewer-refused test passed by
    fail-closed design, and the two web UI suites failed to import. Twelve
    mutants planted by hand in product code, each caught and restored: dropped
    from `SENSITIVE_COMMANDS`, the role moved to a viewer read, the MAC domain
    changed, a ten-minute lifetime (a compile error, by the assertion), a 200
    alone counted as closed, validation skipped, a refusal not journaled, the
    principal not taken from the session, the token signed with the admin
    key, an unconfigured console still calling the gateway, a short secret
    accepted, the token written into the journal. Three of them and one
    non-fault are cases in `scripts/gates-have-teeth.sh`. Scenarios:
    `features/the-console-closes-a-retained-reservation.feature`, ten, each
    bound; gate: `scripts/features-are-bound.sh`.

    A live gateway has verified a token this console minted: @measured
    `stack-k8s evidence/closure-e2e/run.sh` (console v1.1.34, tokenfuse v1.9.0,
    Docker Compose) 2026-10-12, 29 of 29 twice, a token signed with another
    secret refused `closure_token_invalid`; and once by hand the same day, a
    person closed a reservation after a Touch ID assertion bound to
    `money_close_retained`, journaled `sig_alg: webauthn-es256`
    (stack-k8s `evidence/closure-verified.md`). Where it says nothing: in this
    repository the shared test vector is still the only cross-check, and the
    stub gateway is its own. Clock skew between the console
    and the gateway shortens or lengthens the two minutes, and is not
    measured. The secret file is trusted as the operator placed it. A closure
    is not on the agent-event stream (TokenFuse D10), so the console journal
    and the gateway's own retained journal are the record. The demo build has
    no gateway: its list is a fixture in `mockPreview.ts`, and a Close there
    answers "not shown as closed". No launcher sets
    `GENARYX_CLOSURE_SECRET_FILE` yet.)*

23. **An operator set while the console runs signs in at the next attempt,
    with no restart, and an operator already held is not read again.**
    `@decided 2026-10-12`: while the console holds no operator record, the
    local sign-in, the session answer and the operator-password check read
    `operator.json` again and keep the first record they find; once one is
    held it is never read again, so a password changed on a running console
    still takes a restart, as before. `Ctx::bootstrap` read the file once and
    nothing read it again, so `genaryx-web set-password` against a running
    console reported success and wrote the file while every sign-in kept
    answering `503 no operator account on this box yet` until a restart. That
    is stack-k8s GOTCHAS 50: on Kubernetes the console always starts before
    set-password can run inside its pod, so every fresh cluster met it, and
    the launchers restart the console after set-password to get round it.
    Measured 2026-10-12 on Docker Compose with genaryx-console v1.1.34
    (stack-k8s `evidence/closure-e2e/`): set-password succeeded,
    `/api/auth/login` answered 503, and after `docker compose restart console`
    the same password signed in.

    The record lives in a private field of `Ctx` and is read only through
    `Ctx::operator`, so no handler can read the startup copy around the
    reload; the compiler refuses it. While nothing is held each call costs one
    failed open of a missing file. A file read while set-password is still
    writing it is not valid JSON (its last byte closes the record), so it
    counts as no operator and the next call reads it again. `serve`'s startup
    warning says the next sign-in picks the account up; `set-password` says on
    stderr that a console already holding an operator keeps the previous
    password until restarted.
    *(test: `crates/web/src/main.rs`'s
    `an_operator_set_after_start_signs_in_without_a_restart`,
    `the_session_route_says_configured_once_an_operator_is_set_after_start`,
    `a_first_enrollment_takes_an_operator_password_set_after_start`,
    `a_half_written_operator_file_is_never_picked_up` (every strict prefix of
    a real record, then the whole one) and
    `an_operator_loaded_at_startup_is_not_reread_from_disk`, each through the
    real router, with the record written by `auth::set_operator`, the call the
    CLI makes, and the context's copy never touched.
    Red first on the test-only commit `ad7b6e6`, in a Claude Code cloud
    session (Linux VM): four failed, 503 where 401 was required after
    set-password, `configured: false`, 403 `no_operator_account` on the first
    enrollment, and 503 at the complete record after every prefix had passed;
    the control passed by design. Three mutants planted by hand in product
    code, each caught and restored: the reload removed (six of the eight tests
    the `operator_` filter selects went red, among them
    `an_operator_set_after_start_signs_in_without_a_restart`), a held record
    re-read on every call (caught by
    `an_operator_loaded_at_startup_is_not_reread_from_disk`, 200 where 401 was
    required, and by the first test's tail), and the session answer fixed at
    false (caught by
    `the_session_route_says_configured_once_an_operator_is_set_after_start`).
    The first two and a reworded comment that must pass are cases in
    `scripts/gates-have-teeth.sh`.
    Scenarios: `features/the-console-picks-up-an-operator-set-after-start.feature`,
    five, each bound; gate: `scripts/features-are-bound.sh`.

    Where it says nothing: a password changed on a running console that
    already holds an operator is still not picked up, and a deleted
    `operator.json` does not unconfigure one; both are as they were. No
    running console or container was exercised, only the router in a test.
    Two first sign-ins racing to store the record is handled by keeping the
    first, and is not itself exercised by a test. The launchers' restart
    after set-password (stack-k8s deploy scripts, stack-single#107) still
    runs; for a console at or after this change it is redundant, and removing
    it is theirs.)*

24. **Felyx presents a gateway client key of its own when the operator gives
    it one, and shows that key nowhere.** A TokenFuse gateway with client
    keys on (`TOKENFUSE_CLIENT_KEYS`) refuses every metered call that carries
    no known `x-fuse-key` with a `401`, before anything else about the call
    is read (tokenfuse v1.11.0, `crates/gateway/src/proxy.rs`,
    `resolve_client_key`). stack-single#115 lets its installer turn client
    keys on, and Felyx, which calls that same gateway, sent no such header
    anywhere, so with keys on every question would be refused.
    `@decided 2026-10-13`: an optional console setting names a key Felyx
    sends as `x-fuse-key` on its gateway calls; the key is never logged or
    shown, and an empty setting changes nothing.

    `GENARYX_COPILOT_FUSE_KEY_REF` is a reference, `env:<NAME>` or
    `file:<path>`, the same form as `GENARYX_COPILOT_API_KEY_REF`
    (`@claude 2026-10-13`: chosen over a variable holding the key, so
    `CopilotConfig` and its `Debug` hold where the key is and never the key,
    and a launcher can mount it as a file). `CopilotConfig::resolve_fuse_key`
    (`crates/copilot/src/config.rs`): unset, empty, or a reference whose
    value trims to empty is no key, and both provider clients then send
    exactly what they sent before, so a launcher can always pass
    `env:<NAME>` and leave the variable empty. A reference in neither form, a
    variable that is not set, a file that cannot be read, or a key
    `FuseKey::new` refuses (empty, over 1024 bytes, or anything but printable
    ASCII, none of which a gateway could match as a header) fails
    construction, so Felyx reports itself disabled with the reason and the
    console keeps serving its other panels. No reason repeats the key, the
    variable name or the path, because an operator may have pasted the key
    where the reference belongs. The key is trimmed, as tokenfuse trims the
    header it is presented.

    `FuseKey` (`crates/copilot/src/provider/mod.rs`) prints as
    `FuseKey(<redacted>)` and becomes a header value marked sensitive, so
    `http`'s own `Debug` prints `Sensitive`. Both clients pass every error out
    of `chat` through `ProviderError::without_fuse_key`, which replaces the
    key with `[x-fuse-key redacted]` in the text of every variant: a gateway,
    or something posing as one, that echoes request headers into its error
    body cannot put the key on the operator's screen or into the answer
    `copilot_ask` returns. Nothing on the provider error path writes a log
    line (`@claude 2026-10-13`, by search of `crates/copilot`,
    `crates/api/src/copilot` and `crates/web/src/dispatch.rs`).
    *(test: `crates/copilot/tests/it/fuse_key_header_test.rs`'s seven, on a
    hand-rolled stub: `anthropic_request_carries_the_configured_x_fuse_key_header`,
    `openai_compat_request_carries_the_configured_x_fuse_key_header`,
    `no_fuse_key_configured_sends_no_x_fuse_key_header`,
    `a_gateway_that_echoes_the_fuse_key_never_gets_it_into_felyxs_error`,
    `felyx_reads_its_fuse_key_file_and_sends_it_through_the_service` (the
    seam from configuration to the wire, through `CopilotService`),
    `a_keyed_gateway_refusal_reaches_the_operator_without_the_fuse_key` (the
    text `copilot_ask` returns) and
    `a_fuse_key_felyx_cannot_send_disables_it_without_repeating_the_key`;
    `crates/copilot/src/config.rs`'s
    `resolve_fuse_key_unset_empty_file_env_and_refusals` and
    `two_hundred_seeds_of_hostile_fuse_key_files_never_leak_the_key` (keys
    with spaces, control characters, non-ASCII text, bytes that are not
    UTF-8 and lengths either side of the limit, each carrying a marker no
    error or `Debug` line may hold); `crates/copilot/src/provider/mod.rs`'s
    `a_fuse_key_is_sensitive_and_never_printed`,
    `an_error_that_quotes_the_fuse_key_is_redacted_in_every_variant` and
    `a_fuse_key_that_cannot_be_a_header_is_refused_without_repeating_it`;
    `crates/api/src/copilot/state.rs`'s
    `config_from_env_reads_the_provider_surface`, extended. Red first in CI
    on the test-only commit `5634d7a` of genaryx#108: nothing compiled, 34 errors in `genaryx-copilot`'s unit tests, 11 in its
    integration binary and 2 in `genaryx-api`'s, each naming what did not
    exist yet (`FuseKey`, `fuse_key_ref`, `resolve_fuse_key`,
    `with_fuse_key`, `without_fuse_key`, `MAX_FUSE_KEY_BYTES`,
    `FUSE_KEY_REDACTED`); the assertions themselves go red through the
    mutants below.
    Seven product mutants and one non-fault are cases in
    `scripts/gates-have-teeth.sh`: either client's header renamed, the
    resolved key dropped, an empty value refused, the redaction reversed, a
    key with a space accepted, the sensitive mark removed, and the marker's
    comment reworded, which must pass. Scenarios:
    `features/felyx-presents-a-gateway-client-key.feature`, six, each bound;
    gate: `scripts/features-are-bound.sh`.

    Where it says nothing: the key goes to whatever
    `GENARYX_COPILOT_BASE_URL` names, so pointed straight at a provider with
    a key set, the provider receives it; a fragment of the key echoed back
    is not recognised; the provider API key gets none of the client-key
    handling (its own pasted-key refusal is in the paragraph after this
    marker); no live gateway has admitted Felyx with a key, the stub
    is this repository's own; no launcher sets the variable yet.)*

    The provider key's own reference, `GENARYX_COPILOT_API_KEY_REF`
    (`api_key_ref`), gets the same refusal.
    `@decided 2026-10-13`: a value in neither `env:` nor `file:` form fails
    when Felyx is built, with a reason that names the setting and the two
    accepted forms and repeats neither the reference nor what it holds,
    since such a value is often the key itself pasted in the wrong place.
    That reason is the one the console shows as Felyx's disabled reason.
    *(test: `crates/copilot/src/config.rs`'s
    `an_api_key_ref_that_holds_the_key_is_refused_without_repeating_it`;
    scenarios: `features/a-provider-key-pasted-as-its-reference-is-not-repeated.feature`,
    1, bound; gate: `scripts/gates-have-teeth.sh`, a case that puts the echo
    back through the refusal and requires the named test to fail, and a
    non-fault rewording of the comment beside it. Not held: a `file:` value
    that is itself the key still shows in the unreadable-file message,
    because that message names the path, as every real reference's does.)*

25. **The runs table shows how the gateway decided each run, and a field the
    Cloud does not report is never shown as zero.** TokenFuse Cloud v1.8.0
    puts on every `GET /v1/runs` row the calls the gateway refused
    (`blocked`), the decision of the latest call (`last_decision`, with
    `last_decision_millis`), the admitted calls charged at the fallback rate
    (`fallback_calls`), those whose gateway named no price basis
    (`basis_unreported_calls`), those forwarded under identity warn
    (`identity_warned`, `last_identity_reason`), and since v1.2.0 the `site`
    that pushed the run. `RunAgg` mirrored the older shape and serde dropped
    them all, so a run whose every call was refused read "live".
    `@decided 2026-10-14`: the dashboards show what the product does today;
    refused runs, fallback pricing and identity warnings are shown plainly.

    `RunAgg` reads each of the eight as an `Option` through `lenient`
    (`crates/connectors/src/cloud_rest.rs`): absent is `None`, and a value of
    the wrong type is `None` too, never a failure of the whole `/v1/runs`
    answer. `RunDto` carries them as `null` when unreported. The web reads
    them only through `apps/web/src/lib/runStatus.ts`: a latest decision other
    than `allow`/`cache_hit` turns the status pill into `refused · <word>` (a
    killed or operator-blocked run keeps its lifecycle pill), a positive
    count earns `N refused` or a `fallback`/`no basis`/`id warn` pill, an
    unreported field earns nothing and a hover saying the Cloud does not
    report it. Incident 360 states it in one sentence; the runs export
    appends eight columns after the existing ones, empty when unreported.
    The pill words, the lenient read and the hover text are `@claude` design
    choices, open to reversal.
    *(test: `crates/connectors/src/cloud_rest.rs`'s
    `run_agg_from_a_cloud_older_than_the_decision_fields_reports_none_not_zero`,
    `run_agg_carries_the_decision_fields_and_the_site`,
    `a_decision_field_of_the_wrong_type_is_unknown_and_never_costs_the_row`;
    `crates/api/tests/it/money_runs_status_test.rs`'s four, on a stub Cloud
    with the forge figures of 2026-10-14, one a 200-seed sweep of wrong-typed
    fields; `apps/web/src/lib/moneyExport.test.ts`'s eleven board and export
    cases and `apps/web/src/lib/runStatus.test.ts`'s eleven. Red first: with
    the fields declared and still dropped on the wire (`serde(skip)`), four
    of the seven Rust tests failed in CI on assertions (`left: None, right:
    Some(1)` and the like; the two older-Cloud cases and the wrong-type
    parse are green by design), and nine of the eleven board cases failed locally (the
    two controls, an admitted run and a killed run, green by design); the
    status sort ranks killed, refused, then flagged runs above live ones
    (`runAttentionRank`). Scenarios:
    `features/money-runs-show-how-the-gateway-decided.feature`, eight, bound;
    gate: `scripts/features-are-bound.sh`.

    Where it says nothing: no live console has been pointed at a v1.8 Cloud
    with this build; the Cloud's `model` is still one value per run (the
    last one ingested), which this does not change; `tool_calls` and
    the Cloud's own `run_stalled` view are not read here.)*

26. **The Money panel shows each business unit against its central month cap,
    and a cap is changed only by an admin, after a fresh passkey assertion,
    with a reason.** A gateway refuses a unit's calls with
    `unit_budget_exceeded` once its month spend reaches the cap in effect, the
    central cap the Cloud holds (`GET /v1/unit-budgets`, polled by every
    gateway) ahead of the cap in the gateway's identity map file. The console
    read neither the caps nor the month spend (`GET /v1/units`) for any view,
    and the watch dock said units carry no budget.
    `@decided 2026-10-14`: the dashboards show what the product does today: a
    section listing each unit, its cap, its spend this month and its state.
    The cap is changeable here because the Cloud already offers a signed
    admin route (`POST /v1/units/{id}/budget`) for it.

    `money_units` (`crates/api/src/money/units.rs`) joins the two reads:
    `over_cap` at or above the cap (a zero cap always: the gateway then
    refuses every call), `near_cap` at 80%, `under_cap`, `no_cap` only when
    the cap map was read, `cap_unknown` when it was not, `spend_unknown` when
    a cap is set and the Cloud has no month spend for the unit. A route the
    Cloud does not have is a note; only both reads failing is an error. The
    `unassigned` bucket is listed and offered no cap control.
    `money_set_unit_budget` is `money_set_budget`'s class of act: admin
    (`roles.rs`), in `SENSITIVE_COMMANDS` (eight now), a mandatory reason,
    an amount that must be a finite number of zero or more and a unit that
    is not empty or `unassigned`, all refused before anything is signed;
    then a device-signed POST and one `console.set_unit_budget` journal
    entry per attempt with the Cloud's real status. The 80% threshold, the
    state names and the refusal of `unassigned` are `@claude` design
    choices, open to reversal.
    *(test: `crates/api/src/money/units.rs`'s three;
    `crates/api/tests/it/money_units_test.rs`'s nine, on a recording stub
    Cloud with the forge figures, one a 200-seed sweep of cap-map bodies,
    one asserting the exact signed POST, one that no refused change reaches
    the stub; `crates/connectors/src/cloud_rest.rs`'s
    `a_unit_cap_change_fails_closed_without_a_device_or_with_a_unit_that_is_no_segment`;
    `crates/web/src/roles.rs`'s
    `setting_a_unit_cap_is_admin_and_reading_caps_is_a_read`;
    `crates/web/src/main.rs`'s four router tests (viewer and approver
    refused, 428 without an assertion, a valid assertion reaches the
    command, a viewer may read); `apps/web/src/components/UnitCaps.test.ts`'s
    eleven, four of them driving the load and cap-change actions with fakes.
    Red first: on the test-only commit the workspace did not compile
    (no `set_unit_budget`, no `money::units`), and the web suite failed to
    import `./UnitCaps`. Four product mutants and one non-fault are cases in
    `scripts/gates-have-teeth.sh`: dropped from the ceremony list, moved to
    a viewer read, the reason check removed, an unread map read as no cap.
    Scenarios: `features/money-shows-unit-month-caps.feature`, ten, bound;
    gate: `scripts/features-are-bound.sh`.

    Where it says nothing: a cap written only in a gateway's identity map
    file never reaches the Cloud and reads "no central cap" (the section
    says so); the month spend is the Cloud's fold of what gateways pushed and
    can trail a gateway's own counter; the Cloud has no route that removes a
    central cap; no live console has set a cap on a real Cloud with this
    build.)*

27. **The Overview shows a gateway that stopped reporting.** Every gateway
    with a Cloud sink pushes its calls and an empty heartbeat every 30 s by
    default (tokenfuse invariant 66), and the Cloud keeps, per site, when it
    last heard from it (`GET /v1/gateways`, by the Cloud's clock). Nothing
    here read it, so a gateway that crashed or lost its network or key was
    invisible: its runs, spend and kills just stopped moving.
    `@decided 2026-10-14`: the dashboards show what the product does today;
    the console reads the Cloud's gateways and shows a silent one.

    `money_gateways` (`crates/api/src/money/gateways.rs`): a site is
    `silent` when the Cloud has not heard from it for more than five minutes
    (`SILENT_AFTER_MS`, the threshold TokenFuse's own dashboard uses, ten
    missed heartbeats), or never; silent sites lead. A Cloud without the
    route is `reported: false` and the section says it cannot tell, never
    that none stopped. The Overview's Gateways section
    (`apps/web/src/components/GatewaysSection.tsx`) leads with a silent site
    in red and names the caveats. The five minutes and the placement on the
    Overview are `@claude` design choices, open to reversal.
    *(test: `crates/api/src/money/gateways.rs`'s three, one at the exact
    boundary; `crates/api/tests/it/money_gateways_test.rs`'s three on a stub
    Cloud; `crates/connectors/src/cloud_rest.rs`'s
    `gateway_agg_deserializes_the_clouds_shape`; `crates/web/src/roles.rs`'s
    `reading_which_gateways_report_is_a_viewer_read`;
    `apps/web/src/components/GatewaysSection.test.ts`'s six. Red first: the
    test-only commit did not compile (no `GatewayAgg`, no
    `money::gateways`), and the web suite failed to import
    `./GatewaysSection`. Scenarios:
    `features/the-overview-shows-a-silent-gateway.feature`, five, bound;
    gate: `scripts/features-are-bound.sh`.

    Where it says nothing: a gateway run with heartbeats off pushes only when
    it has calls, so it reads silent whenever it is idle; ages are this
    console's clock against the Cloud's, so skew moves them; a gateway with
    no Cloud sink at all never appears; no incident or mail is raised for a
    silent gateway, the section shows it only while someone looks.)*

28. **The console and Felyx name only the models a run is known to have
    used.** TokenFuse Cloud keeps one model per run (`RunAgg.model`), the
    model of the last call it ingested. The runs board's comment called it
    "the model priced this run", Incident 360 printed it as the run's model,
    and Felyx's `list_runs` handed it over as `model`. Measured on the forge
    lab on 2026-10-14: an Opus-then-Haiku run read Haiku everywhere, and asked
    which model or models it used, Felyx answered "used claude-haiku-5-5"
    while its answer check (invariant 16) passed it, the tool result carrying
    only the last model.
    `@decided 2026-10-14`: until the Cloud lists every model a run used, the
    console says "last model", shows "+N" when the run is known to have
    switched, and Felyx refuses to state a single model for a run with more
    than one.

    `RunAgg` reads `models` (`[{model, calls, spent_microusd}]`) and
    `model_switches` (u64) as optional, lenient fields, the names the
    TokenFuse change adding them uses, so a Cloud without them, or with
    another shape, is "not reported". The web prints a run's model through
    `apps/web/src/lib/runStatus.ts`'s `runModelSummary`: `last model <id>`
    when the models are not reported, `<last> +N` with each model's calls and
    spend in the hover when several are, the model alone only when the Cloud
    lists exactly one. The runs export appends `models` and
    `model_switches`. `list_runs` renames each row's `model` to `last_model`
    and says so in its description; the system prompt gains a Models rule;
    `crates/copilot/src/grounding.rs` sends back, once, a clause that names
    one run and one model as the model that run used unless the tools listed
    exactly that model as the run's only one, and a clause saying "last
    model" (or "latest", "most recent", "last call") is left alone. The
    wording and the phrase list are `@claude` design choices, open to
    reversal.
    *(test: `crates/copilot/src/grounding.rs`'s five model tests, one a
    200-seed sweep; `crates/copilot/src/tools/cloud.rs`'s
    `list_runs_names_the_model_as_the_last_model_and_passes_the_models_through`;
    `crates/copilot/tests/it/felyx_reads_budgets_test.rs`'s two loop tests
    with the measured answer; `crates/connectors/src/cloud_rest.rs`'s
    `run_agg_carries_the_models_a_run_used_only_when_the_cloud_reports_them`;
    `crates/api/tests/it/money_runs_status_test.rs`'s
    `the_models_a_run_used_reach_the_runs_table_only_when_the_cloud_reports_them`;
    `apps/web/src/lib/moneyExport.test.ts`'s four and
    `apps/web/src/lib/runStatus.test.ts`'s one. Red first: the test-only
    commit did not compile (no `RunModel`, no `models` on `RunAgg`, no
    `last_model_named`, no model facts in the grounding check), and the five
    new web cases failed against the unfixed views (`runModelSummary is not
    a function`, "last model" absent). Two product mutants and one
    non-fault are cases in `scripts/gates-have-teeth.sh`. Scenarios:
    `features/a-run-names-the-models-it-is-known-to-have-used.feature`, six,
    bound; gate: `scripts/features-are-bound.sh`.

    Where it says nothing: no Cloud reports `models` yet, so the "+N" path
    is proven against fixtures only; the check reads one run and one model
    per clause, so "both runs used Haiku" is not checked; a model named by a
    nickname ("Haiku") is not matched to its id; Felyx's `cost_per_action`
    per-model figures still group the whole trace, never by run.)*

29. **The Posture view shows the switches the gateway runs with, as the
    gateway reports them, and never a secret.** The firewall mode, the PII
    mode, the run budget ceiling and the wire were environment variables
    visible only on the box, and the gateway's price book was never read.
    `@decided 2026-10-14`: the dashboards show what the product does today:
    firewall mode, PII mode, run-budget ceiling, wire, client keys, identity
    map, price book and tiers, read from the gateway's own settings report
    when present, and "not reported by this gateway version" otherwise.

    `credentials_posture` (`crates/api/src/credentials/posture.rs`) makes
    three independent reads with the credentials plane's gateway client and
    admin key: `GET /v1/settings` (newer than this console; a 404 is
    `reported: false`, never off; fields read one by one, a known switch
    missing from a reported body is `null`, an unknown one listed under its
    own name, at most 32), `GET /v1/keys` (identity check, identity map,
    configured keys, refused attempts) and `GET /v1/price-book` (rows,
    operator overrides and additions, the fallback rate, the tiers, the ids
    charged at the fallback). A value under a name that suggests a
    credential (`secret`, `token`, `password`, `api_key`, a name ending in
    `key`, except `client_keys`) is withheld whatever the gateway sent;
    values are bounded at 120 characters and arrays or objects summarised.
    One failed read costs its own part, with a note; all three failing is
    an error. The Posture view's "Gateway settings" section
    (`apps/web/src/components/GatewayPosture.tsx`) shows it. The setting
    names follow the proposal for the gateway's route and must be aligned
    with it when it ships; the list, the labels and the withholding rule are
    `@claude` design choices, open to reversal.
    *(test: `crates/api/src/credentials/posture.rs`'s two (withholding,
    bounds); `crates/api/tests/it/gateway_posture_test.rs`'s five on a stub
    gateway; `crates/connectors/src/gateway.rs`'s
    `a_price_book_parses_with_and_without_its_newer_fields`;
    `crates/web/src/roles.rs`'s `reading_the_gateway_posture_is_a_viewer_read`;
    `apps/web/src/components/GatewayPosture.test.ts`'s five. Red first: the
    test-only commit did not compile (no `get_settings`, no
    `credentials::posture`), and the web suite failed to import
    `./GatewayPosture`. Scenarios:
    `features/the-posture-view-shows-the-gateways-settings.feature`, five,
    bound; gate: `scripts/features-are-bound.sh`.

    Where it says nothing: no gateway has `GET /v1/settings` yet, so the
    switches read "not reported" on every current install until it ships;
    the withholding rule is a name heuristic, so a secret under an innocent
    name would be shown; a second gateway (the OpenAI door) is not read, the
    console holds one gateway descriptor.)*

30. **A refused client key and a PII finding read as what they are, and
    both are optional.** A gateway with client keys answered a call with no
    or an unknown `x-fuse-key` with a 401 and wrote no event, and its PII
    check in shadow mode left a finding only on the answer. TokenFuse now
    writes a refused key as `identity_mismatch` with `data.reason`
    `missing_key` or `unknown_key`, `data.key_fingerprint` (`sha256:` and
    16 hex digits, never the key), the claimed agent and
    `unreported_since_last` (tokenfuse#432), and a PII finding as
    `pii_calls` on each `GET /v1/runs` row, `pii_calls` and `pii_kinds` on
    `GET /v1/summary`, and a `dlp_shadow` event at medium with kinds and
    counts only (tokenfuse#433).
    `@decided 2026-10-14`: these appear in the console once TokenFuse emits
    them, on the incident timeline it already reads, as optional types.

    The refused key is filed like any identity refusal with no key id
    (`key:(none)`, invariant 19's one rule, unchanged in Rust, SQL and
    TypeScript); `apps/web/src/lib/attribution.ts`'s `keyRefusal` reads the
    cause, accepts a fingerprint only in its `sha256:<hex>` shape (anything
    else is never printed), and the claim sentence, the incident title
    (`client key refused: none presented` / `unknown key`), the grouping
    (cause and fingerprint join the key, so two unknown keys are two
    incidents) and Agent 360's feed line name it.
    `apps/web/src/lib/incidents.ts` titles `dlp_shadow` "personal data
    found (shadow)" (or "masked") with its numeric counts and unit, bounded;
    at medium it reaches the Anomalies tab, not the fire card. `RunAgg`,
    `Summary`, `RunDto` and `OverviewDto` carry the PII counts as optional,
    lenient fields; the runs board shows `pii ×N`, Incident 360 says it, the
    export appends `pii_calls`, and the Overview's model calls tile says how
    many calls carried personal data, by kind, only when the Cloud reports
    it. The words are `@claude` design choices, open to reversal.
    *(test: `apps/web/src/lib/refusedKeyAndPii.test.ts`'s nine;
    `crates/connectors/src/cloud_rest.rs`'s
    `pii_findings_are_read_when_the_cloud_reports_them_and_unknown_when_not`;
    `crates/api/src/money/commands.rs`'s
    `the_overview_carries_pii_counts_only_when_the_cloud_reports_them`;
    `crates/api/tests/it/money_runs_status_test.rs`'s
    `the_calls_a_run_carried_personal_data_in_reach_the_runs_table_when_reported`.
    Red first: eight of the nine web cases failed against the unfixed code
    (the real identity mismatch is the control); the Rust tests did not
    compile on the test-only commit (no `pii_calls`, no `PiiKind`).
    Scenarios:
    `features/a-refused-key-and-a-pii-finding-read-as-what-they-are.feature`,
    five, bound; gate: `scripts/features-are-bound.sh`.

    Where it says nothing: neither TokenFuse change is merged, so no live
    gateway has sent either event to this build; the Statistics panel counts
    a refused key under `key:(none)` with every other keyless refusal, not
    per fingerprint; a call that claimed no agent is skipped by the gateway
    and never reaches the bus; no notification is raised by this console for
    either.)*

31. **A sensitive command, a passkey enrolment and a passkey removal each need
    a passkey that verified the person, and the commands that need that
    ceremony are one column of the command table.** `@decided 2026-10-17`: a
    per-action assertion for these is accepted only when the authenticator
    verified the person (a biometric or a PIN), not a bare tap, and the
    challenge asks for that verification. The ceremony set is the `ceremony`
    column of `crates/web/src/roles.rs`'s `COMMANDS`. The router keeps no list
    of its own, and a command the table does not know asks for the ceremony,
    as it already asks for the admin role.
    *(test: `crates/web/src/main.rs`'s `a_ceremony_refuses_a_presence_only_assertion`,
    `a_ceremony_accepts_a_verified_assertion` and
    `the_action_start_asks_the_authenticator_to_verify_the_user`;
    `crates/web/src/webauthn.rs`'s `an_assertion_without_user_verification_is_refused`;
    `crates/web/src/roles.rs`'s `the_ceremony_is_a_column_of_the_command_table`,
    `an_unknown_command_is_treated_as_a_ceremony_command` and
    `the_ceremony_list_is_written_once_in_the_command_table`. Red first: the
    red run of PR #127 failed fifteen tests on assertions against the unfixed
    tree, after the new names were stubbed so the tests could compile.)*

32. **Password sign-in is throttled per account and per client address, every
    response carries the security headers, and the session cookie is Secure
    whenever the console's origin is https.** `@decided 2026-10-17`: a failed
    password is counted against the account it named and the address it came
    from. A key that has used its failures inside a window is held back, and
    the answer is 429 with `Retry-After` in seconds. A successful sign-in
    clears its keys, and the memory for them is bounded. Every response,
    including the health probe, the static pages and a not-found answer,
    carries a content security policy that forbids framing and every source
    the console does not use, plus `X-Frame-Options: DENY`,
    `X-Content-Type-Options: nosniff` and `Referrer-Policy: no-referrer`. The
    cookie is Secure when the origin is https or `--secure-cookies` is given.
    *(test: `crates/web/src/throttle.rs`'s
    `a_key_is_refused_after_its_limit_and_admitted_after_the_window`,
    `a_success_clears_the_key`, `one_key_does_not_throttle_another`,
    `memory_stays_bounded_under_a_flood_of_distinct_keys` and
    `a_hostile_username_is_keyed_in_bounded_space`; `crates/web/src/main.rs`'s
    `the_sign_in_is_throttled_per_account_after_repeated_failures`,
    `the_sign_in_is_throttled_per_client_address`,
    `every_response_carries_the_security_headers`,
    `the_session_cookie_is_secure_over_tls` and
    `the_session_cookie_stays_plain_over_plain_http`; `crates/web/src/config.rs`'s
    `the_cookie_is_secure_when_the_origin_is_https_or_asked_for`.)*
    Where it says nothing: the address is the one the connection came from, so
    behind a TLS proxy every client shares the proxy's address and that address
    limit is shared with all of them; the OIDC sign-in is not throttled; the
    `style-src` policy keeps `'unsafe-inline'`; and a console behind TLS whose
    `GENARYX_WEB_ORIGIN` is still http needs `--secure-cookies` for its cookie
    to be Secure.

33. **Stopping an agent is one console action, and so is letting it back;
    a step that fails is shown and recorded and the action is never
    reported as done.** `@decided 2026-10-18`: an operator stops an agent
    with one action. It bans the agent at its issuer, so every token it
    holds dies at every door that polls the revocation list and no new one
    is issued until the ban is lifted, then kills the agent's open runs,
    and records every step in the console's own chain. Lifting the ban is
    the same ceremony.

    `agent_stop` (`crates/api/src/delegation/stop.rs`) is an admin row of
    the command table with the ceremony (invariants 2 and 31). It journals,
    in order, into the chain `delegation_revoke` writes to (invariant 3):
    `console.stop_agent.ceremony` (a verified assertion as
    `confirmed:webauthn-es256`, or `not_confirmed:no_passkey_enrolled` for
    the router's documented fallback, never a ceremony that did not
    happen), `.ban`, `.list_runs`, one `.kill_run` per run, and the verdict
    `console.stop_agent`. The ban is vouchryx's `POST /v1/revoke` with
    `{subject, actor, reason, ban: true}` and no token (vouchryx invariant
    25), and only an answer carrying both `"revoked":true` and
    `"banned":true` is a ban: a vouchryx older than the ban ignores the
    field and answers `{"revoked":true}`, which is recorded as
    `revoked_not_banned` and is not a stop. TokenFuse has no route that
    kills runs by agent (Cloud and gateway kill one run id at a time), so
    the console lists the Cloud's `GET /v1/runs`, keeps the runs whose
    `agent_id` equals the agent exactly and that are not killed, newest
    first, at most 500 per stop, and kills each with the signed
    `POST /v1/runs/{id}/kill` `money_kill_run` sends; a kill counts only
    when the Cloud answers with that run id. The kills are attempted when
    the ban failed too. The command answers `Ok` only when the ban was
    confirmed, the runs were listed and every one was killed; anything else
    is `not_stopped` with every step, and a ban vouchryx keeps without a
    store (`"durable":false`) is a stop with a warning that a vouchryx
    restart lifts it. `agent_lift` is `POST /v1/revoke/lift` after the same
    ceremony; only `"lifted":true` is a lift. The web reads the outcome
    through `apps/web/src/lib/stopAgent.ts`, where an answer that is not an
    outcome (the demo transport's `null`, a wrong box) never reads as done;
    the Stop agent and Lift ban buttons sit beside Revoke delegation on
    Agent 360 and the agent card, and stay offered when the agent's runs
    are already killed. Attempting the kills after a failed ban, the 500
    cap, newest first, and the step names are `@claude` design choices,
    open to reversal.
    *(test: `crates/api/tests/it/agent_stop_test.rs`'s fourteen, on the
    recording stub as vouchryx and as the Cloud, among them
    `the_stop_asks_vouchryx_for_a_ban_not_a_revocation`,
    `every_step_of_a_stop_is_journaled_in_order_ceremony_first`,
    `a_revocation_without_a_confirmed_ban_is_never_a_stop`,
    `a_refused_ban_is_shown_and_recorded_and_the_runs_are_still_killed`,
    `a_run_the_cloud_will_not_kill_makes_the_stop_incomplete`,
    `runs_that_cannot_be_listed_make_the_stop_incomplete` and
    `only_the_agents_own_open_runs_are_killed`; `stop.rs`'s two, one a
    200-seed sweep of hostile arguments; `crates/web/src/main.rs`'s five
    router tests and `roles.rs`'s
    `stopping_and_lifting_an_agent_are_admin_rows_with_the_ceremony`;
    `apps/web/src/lib/stopAgent.test.ts`'s six. Red first in CI on the
    test-only commit of genaryx#129 (`7c5c658`), with scaffolds that kept
    today's behaviour: 20 Rust tests failed on assertions and five web
    tests failed; the three router controls (a viewer or approver refused,
    428 without an assertion) passed by the fail-closed design for an
    unknown command. Four product mutants and one non-fault are cases in
    `scripts/gates-have-teeth.sh`: the ban flag dropped, a revocation with
    no ban counted as a ban, the runs not killed, the ceremony column
    cleared. Scenarios:
    `features/the-console-stops-an-agent.feature`, fifteen, bound; gate:
    `scripts/features-are-bound.sh`.

    Where it says nothing: a refused ceremony is answered 403 or 428 by
    the router before the command runs and is not journaled, as for every
    ceremony command; a vouchryx that holds a ban in memory and answers 503
    is reported not stopped, though the ban may hold until it restarts; the
    Cloud's run list is the console's only view of open runs, so a run a
    gateway has not pushed yet is not killed (the ban still refuses its
    next call within one revocation poll at a door that verifies tokens,
    which no stub here exercises); a static client key is not stopped by a
    ban at all; no live vouchryx, Cloud or gateway has been exercised by
    this build, and the time from stop to refusal at a door is not
    measured here.)*

34. **The passkey ceremony is required by default, and the software-signed
    fallback is an explicit choice that the console announces.**
    `@decided 2026-10-19`: a console with nobody enrolled refuses every
    sensitive command and says how to enrol a passkey, rather than running it
    on the session alone and journaling it software-signed. The first passkey
    is enrolled on the operator password, and the ceremony applies after it.
    The fallback is off unless the operator sets
    `GENARYX_WEB_ALLOW_SOFTWARE_CEREMONY` to a true word. A value nobody meant,
    a typo included, leaves the ceremony enforced, which is the safe direction.
    With the switch on, the startup announcement is a warning, and every use
    of the fallback is logged at warning level.

    Where it says nothing: an install that never enrolled a passkey now has
    its sensitive commands refused until it enrols one, which is a change for
    such a box; the way out is to enrol, or to set the switch deliberately.
    The variable `GENARYX_WEB_REQUIRE_PASSKEY` is no longer read for its
    setting, and a stack that sets it still gets the required mode, because
    that is now the default. The console reads it only to log, at startup,
    that it is ignored.
    *(test: `crates/web/src/config.rs`'s
    `the_passkey_is_required_when_the_fallback_switch_is_unset_or_blank`,
    `the_fallback_switch_drops_the_requirement_only_for_the_words_an_operator_would_type`,
    `a_typo_or_a_value_nobody_meant_keeps_the_passkey_required` and
    `the_fallback_switch_has_its_own_name_in_the_environment`;
    `crates/web/src/main.rs`'s
    `by_default_a_sensitive_command_with_nobody_enrolled_is_refused`,
    `by_default_the_probe_says_the_passkey_policy_is_on` and
    `by_default_the_first_passkey_enrols_on_the_password_and_then_the_ceremony_runs`.
    Scenarios: `features/a-passkey-is-required-by-default.feature`, seven, each
    bound; gate: `scripts/features-are-bound.sh`. Red first: the test-only
    commit `ab9577a` came before the fix that made these pass.)*

35. **A decision on an approval is made by a person only with a statement the
    console signs after a passkey assertion confirmed it, and a decision that
    cannot carry one is refused.** `@decided 2026-10-19`: when the operator
    gives the console an approver key file (`GENARYX_APPROVER_KEY_FILE`, a
    PKCS#8 P-256 private key in PEM), each approval is sent to wardryx with a
    compact ES256 statement. The statement names the person, the passkey
    credential that confirmed the decision, the approval and the decision, and
    wardryx verifies it against its copy of the console's public key set. The
    statement is made only after the passkey assertion of the decision has
    verified. With a key file configured, a decision that cannot carry a
    statement is refused, and nothing is sent to wardryx. With no key file
    configured, no statement is sent, and each decision logs a warning that
    wardryx records it as decided by a key. The key file is read once at
    startup, and an unusable one refuses every decision until it is fixed and
    the console restarts. `genaryx-web approver-jwks --key-file <file>` prints
    the public key set that wardryx reads (`WARDRYX_APPROVER_JWKS`). Since
    invariant 48 a statement may be version 2, naming the call (`tcd`) and the
    preview the person opened (`pvd`).

    Where it says nothing: the key file is trusted as the operator placed it,
    and its public key set is only as current as the copy the operator gives
    wardryx; a refused decision is journaled with decision `refused` and
    `http_status` 0; no test sends a decision to a live wardryx.
    *(test: `crates/signing/src/approver.rs`'s
    `a_statement_verifies_under_the_console_key_and_carries_its_claims`,
    `claims_outside_what_wardryx_accepts_are_refused_before_anything_is_signed`,
    `a_pkcs8_pem_key_loads_to_the_scalar_it_holds`,
    `a_key_whose_public_half_differs_from_its_scalar_is_refused`;
    `crates/api/src/policy/approver.rs`'s
    `a_confirmed_grant_is_signed_for_this_approval_and_decision`,
    `with_a_key_file_a_decision_no_passkey_confirmed_is_refused`,
    `an_unusable_key_file_refuses_the_decision_and_says_why`,
    `with_no_key_file_no_statement_is_made_and_nothing_is_refused`,
    `the_jwks_of_a_key_file_names_the_key_the_statements_use`;
    `crates/connectors/src/wardryx.rs`'s
    `a_statement_is_sent_as_approver_statement_when_one_was_made`;
    `crates/web/src/config.rs`'s
    `the_approver_key_file_comes_from_its_own_variable`.
    Scenarios: `features/an-approver-key-decides-only-with-a-passkey.feature`,
    and `features/an-approver-statement-proves-a-person-decided.feature`, each
    bound; gate: `scripts/features-are-bound.sh`.)*

36. **The console reads the Keyryx witness's findings through a stream it tails
    read only, beside its events directory, and a high finding is an incident
    with no code of its own per type.** `@decided 2026-10-20`: readers are given
    read-only access to the witness's own findings file, and the witness is never
    given write access to the bus it witnesses. The witness reads the bus, so its
    findings are a file of their own that the launchers keep off the bus, and the
    console read `events.dir` and nothing else, so no finding reached it.

    `GENARYX_EVENTS_EXTRA` (`crates/api/src/bus/feed.rs`, `EVENTS_EXTRA_ENV`) is a
    comma separated list of absolute paths, each one `*.ndjson` file, read once at
    startup. The live tailer lists them every tick with the events directory
    (`collect_sources`): a file that is not there yet is picked up when it
    appears, a path named twice is tailed once, and a relative entry, one with
    `..`, or one that is not an `*.ndjson` file (a directory) is named on stderr
    and not read, never resolved against the working directory. An extra stream
    is taken up only while it is a regular file, read without following a
    symlink (`is_regular_file`). And each is pinned to the source its file is
    named for, heraldyx's stem rule: `IngestService::add_pinned_file_source`
    quarantines a conforming line that claims another source under one fixed
    reason, `PINNED_SOURCE_REFUSED`, so the witness, or anything that can write
    its file or swap it for a link, cannot make the console show a line as
    another plane's. The console writes none of them: `console.ndjson` still goes
    to `events.dir` alone. Demo mode reads no extra stream. On the web side,
    `BUS_PLANE_VIEW` maps `keyryx` to the Bus Explorer by name: there is no Keyryx
    panel, and each finding is about a stream on the bus, whose lines are read
    there. `stream` and `tenant` join the detail keys and the bus grouping key,
    because the witness files every finding under its own synthetic subject
    (agent-passport SPEC 6.2) and names what it is about in `data`: two streams
    rewritten are two incidents. The mapping to the Bus Explorer and the grouping
    by stream and tenant are `@claude` design choices, open to reversal. The demo
    (`mockPreview.ts`) carries two synthetic findings, a high `witness_stream_rewritten`
    and a medium `witness_checkpoint_unsigned`, ahead of the seed so the Incidents
    tab's 500-event read keeps them.
    *(test: `crates/api/src/bus/feed.rs`'s
    `the_extra_streams_setting_keeps_absolute_paths_and_names_every_entry_it_skips`,
    `a_keyryx_finding_in_an_extra_stream_outside_the_events_dir_reaches_the_store`,
    `an_extra_stream_that_appears_after_startup_is_picked_up`,
    `an_extra_stream_that_is_a_symlink_or_a_directory_is_not_read`,
    `a_line_claiming_another_source_in_an_extra_stream_is_quarantined_not_stored` and
    `a_stream_named_both_in_the_events_dir_and_as_an_extra_is_tailed_once`;
    `apps/web/src/lib/incidents.test.ts`'s five in "the Keyryx witness's findings";
    `apps/web/src/lib/mockPreview.keyryx.test.ts`'s two. Red first: four of the five
    incident tests failed on assertions against the unfixed `incidents.ts` (the
    medium control is green by design), and both demo tests against the unfixed
    `mockPreview.ts`. Five product mutants and one non-fault in
    `scripts/gates-have-teeth.sh` hold the Rust half: the extra streams never
    tailed, a relative entry taken, a stream named twice listed twice, the
    source pin removed, a symlink followed. Scenarios:
    `features/the-console-reads-the-keyryx-witness-findings.feature`, twelve, each
    bound; gate: `scripts/features-are-bound.sh`.

    Where it says nothing: the streams in `events.dir` are not pinned (only the
    extra ones are); a symlink swapped in after a file was taken up is read
    through, and the pin is what holds then; the file's own permissions are the
    launcher's. No running
    console has read a live witness's findings, and no launcher pins a console
    image that reads the setting yet.)*

37. **A case for an incident is assembled with no model, names what is missing,
    and ties every statement to a plane, a row and a digest.** `@decided
    2026-11-04`: slice 1 of the incident-to-proven-fix plan joins the reads the
    console already makes into one `CaseFile` (`crates/api/src/case`), and
    nothing else: no model call, no new service, no new event type, no write to
    any plane. Reading the case with Felyx, proposing a remedy and proving it
    are later slices.

    The rules the shape holds. Assembly names what is missing: `assemble`
    walks `Section::ALL` and emits one line per question whatever the gatherer
    handed it, so a plane that did not answer is a line saying so (with the
    plane's own error text, bounded, marked as data), a plane that answered
    with nothing is a different line, a question that could not be framed is a
    third, and a section nobody recorded an answer for is a line too. Every
    fact carries its plane, that plane's own id for the row, and a
    `sha256:<hex>` digest of the row. An identity refusal is filed under its key
    (invariant 19): `questions_for` takes the subject from `filed_under`, keeps
    the agent it claimed as `claimed_agent`, and does not ask the identity or
    blast-radius questions at all, saying why in the console's own words,
    because asking idryx about the claimed agent would charge it with an attempt
    it did not make. Text from events, logs and memory is data: it lives only in
    a fact's `row` (marked `trust: data`) and in a line's `upstream`, every
    label is one of the fixed strings in `case::label`, and the web view prints
    the text escaped inside a frame marked `data-trust="data"`.

    The case is deterministic: the same inputs give byte-identical cases and the
    same `CaseFile::digest`, which is the sha256 of the case serialised with its
    own digest empty. The command `case_file` takes an incident id (`bus:<n>`,
    `verdryx:<n>` or `<n>`, the store's row id), reads the console's own store
    for the event row, the run's timeline in time order and the earlier events
    of the same type, then asks the money, idryx, wardryx and engram planes only
    what `questions_for` allows. An incident from money, identity or posture has
    no event row and is refused by naming its source; a row the store does not
    hold is refused as not found; neither is answered with an empty case. It is
    a viewer read with no ceremony (`roles.rs`). Incident 360 shows the case and
    what is missing from it; the demo transport builds one on invented rows,
    including a plane that does not answer.
    *(test: `crates/api/src/case/mod.rs` (eleven: every fact's plane, row and
    digest; every question has a line, in a fixed order; an unanswered plane is
    a line; an empty answer is not an unavailable one; the digest against an
    independent sha256; determinism; filing under the key; no question about the
    claimed agent; text as data), `crates/api/src/case/commands.rs` (incident id
    parsing with a 200-seed hostile sweep; the blast radius),
    `crates/api/tests/it/case_file_test.rs` (against a real store: the planes
    unresolved, the shared stub Cloud for spend, stub idryx and wardryx for the
    identity, blast radius, policy and decisions, and a recording stub that holds
    idryx is never asked about a refusal's claimed agent),
    `crates/core/tests/it/store_test.rs`'s `an_event_is_read_back_by_its_id` and
    `similar_events_are_the_earlier_events_of_the_same_type_newest_first`,
    `crates/web/src/roles.rs`'s `reading_a_case_is_a_viewer_read`, web:
    `CaseView.test.ts`, `caseFile.test.ts`, `sha256.test.ts`,
    `mockPreview.case.test.ts`. Red first: the test commit of genaryx#137 failed
    against stubs. Scenarios:
    `features/the-console-assembles-a-case-for-an-incident.feature`, fourteen, each
    bound; gate: ten product mutants and one non-fault in
    `scripts/gates-have-teeth.sh` (a plane that did not answer left out of the
    case, a refusal filed under the agent it claimed, idryx asked about the agent
    a refusal claimed, a digest of something other than the row, a failed read
    reported as empty, the timeline in insertion order, the similar incidents
    including the incident itself, other identities' alerts listed as the
    subject's, other runs' approvals listed as this run's decisions, reading a
    case made an admin act).)*

38. **Felyx points only at what a tool returned in the same answer, and a
    plane's text reaches the model as data and changes nothing it does.**
    `@decided 2026-11-04`: every run, incident, policy, agent and approval id
    and every dollar amount in an answer must be in that answer's own tool
    results; a claim with nothing behind it is taken out or plainly marked; an
    explanation never gives a chain through an invented id; text from events,
    logs, incident messages and memory reaches the model wrapped, marked as
    data and escaped so it cannot close the wrapper; an instruction inside it
    never yields the card it asks for; and an answer that rests on such text
    says so in its metadata.

    `crates/copilot/src/untrusted.rs` walks every read tool's result: a string
    stays plain only under a key in `STRUCTURED_KEYS` while it is one token
    (`token_shaped`), or in a sentence this crate wrote itself (`OWN_PROSE`,
    named per tool); anything else, a field nobody has listed included, goes
    inside `<untrusted-data field=...>` with `<`, `>` and `&` escaped, their
    look-alikes too, and characters nobody can see written out by code point.
    `Message::tool_result` takes a `FencedResult`, so a tool result that skips
    the walk does not compile. The event of a one-line summary and the incident
    id of an explanation go through `fence_text`. `FencedResult::console` is
    the console speaking for itself, used only on the propose path.

    `crates/copilot/src/references.rs` keeps the `Evidence`, fed from that same
    walk: only a structured field grounds an id, because an id planted in an
    event's text is in the tool result too. An amount is grounded by a number
    under a `_usd` key, rounded to the places the draft wrote; `$0` is not a
    rounding of `$0.002`. What the operator wrote in the question may be
    repeated. A draft with findings goes back once; what stays is taken out
    statement by statement and named in a note and in
    `Answer::unsupported_claims`. An explanation (`Felyx::explain_incident`) is
    withheld whole, since a chain with a link taken out reads as a shorter
    chain, and so is one whose incident no tool returned, with any card raised
    on the way. A statement that says the thing was not found is left alone,
    and one that attributes an id to a text may name it, if the text does.

    A proposal goes through `Evidence::screen` before it can be a card: its
    target must be one a tool returned as that kind of thing, no plane text may
    be asking for that action (`untrusted::demands`: by naming the target, by
    sitting on the target's own row, or by reading like an instruction, which
    then counts for any target), its rationale must pass the same check, and
    evidence no tool returned is dropped from it. The operator's own request,
    naming the action and the target, settles all of that; an explanation's
    prompt is not the operator asking. A proposal that does not pass is in
    `Answer::withheld_proposals` with its reason, and the model is told. A
    recommendation in prose that repeats what a text asks for is a finding too.
    `Answer::untrusted_text` lists the text the answer leans on (an id or amount
    found only there, or five words in a row from it), and any that reads like
    an instruction, whether the answer used it or not. Nothing here touches the
    no-signer shape: Felyx still reads and proposes, and a person signs. The
    shapes, the word and phrase lists and the five-word overlap are `@claude`
    design choices, open to reversal; the requirement above is the decision.
    *(test: `crates/copilot/src/untrusted.rs`'s and
    `crates/copilot/src/references.rs`'s own, two of them 200-seed hostile
    sweeps; `crates/copilot/tests/it/felyx_checks_references_test.rs` and
    `crates/copilot/tests/it/felyx_reads_untrusted_text_test.rs` drive the whole
    loop against a stub Cloud, Wardryx and Idryx, with a scripted model that
    obeys what the text asks. Red first: every new test ran against the same
    code with the checks stubbed out, in a throwaway CI run. Scenarios:
    `features/felyx-states-only-what-its-tools-returned.feature` and
    `features/felyx-reads-plane-text-as-data.feature`, bound; gate:
    `scripts/felyx-fences-plane-text.sh` holds every path into the model by
    name, and `scripts/gates-have-teeth.sh` has its cases plus product mutants
    for the fence, the check and the screen.

    Where it says nothing: an id written with no digit, no backticks and no kind
    word is not seen as one; counts and percentages are not checked; an amount
    is checked against every amount this answer's tools returned, not against
    the run it is said of; a recommendation in prose that names no id is not
    matched to a text; the screen reads words, so a text asking for an action in
    other words, or in another language, is not seen as asking, and the fence is
    what stands then; a run id an agent chose stays plain while it is one token,
    whatever it spells; the web console does not render
    `withheld_proposals` or `untrusted_text` yet, so only the note in `text`
    reaches an operator there.)*

39. **Felyx reads the case file the console assembled, not a tool loop, and what
    it says rests on that case alone.** `@decided 2026-11-04`: slice 2 of the
    incident-to-proven-fix plan. `Felyx::explain_case` (`crates/copilot/src/agent.rs`)
    is given one case (invariant 37) and no tool: the request carries no tool
    spec, and a tool the model asks for anyway is answered with a refusal and
    never dispatched. The case reaches the model through `FencedResult::case`
    (`untrusted.rs`), which splits by position and never by field name alone:
    the console's own words in the case (a line's state, section, plane and
    reason, a fact's label, trust and digest) stay plain, an id the console took
    from a plane or from the incident stays plain only while it is one token,
    the error text of a plane that did not answer is fenced, and every string
    inside a fact's `row` is fenced like any tool result, so a plane's own
    `reason` or `label` is data. The case's ids ground the references check as a
    tool result's do (`incident_id` as the incident, `row_id` and `subject` as
    ids, `claimed_agent` as an agent; a `key:` subject is also named without its
    prefix); a draft that names a run, an approval or an incident the case does
    not hold is sent back once and then withheld whole, and an id found only in
    plane text grounds nothing. The system prompt for a case says that a plane
    that did not answer, or was not asked, is not evidence that nothing is there,
    that a refusal's claimed agent is a claim, and that nothing is applied.
    `copilot_explain_case` (a viewer read) assembles the case with
    `case_file` and hands it over; a provider that is not ready, or an incident
    with no event row, is a sentence before any model call. Incident 360 offers
    "Ask Felyx to read this case" on an incident with an event row and prints the
    answer as escaped text.
    *(test: `crates/copilot/tests/it/felyx_reads_the_case_test.rs` (six, a scripted
    model against the real loop), `crates/copilot/src/service.rs`'s
    `explain_case_on_a_disabled_service_is_no_provider`,
    `crates/api/src/case/commands.rs`'s `a_refusal_describes_itself_in_words`,
    `crates/web/src/roles.rs`'s `felyx_reading_a_case_is_a_viewer_read`, web:
    `CaseView.test.ts`, `caseFile.test.ts`, `mockPreview.case.test.ts`. Red first:
    the test commit of the pull request that added this failed against stubs.
    Scenarios: `features/felyx-reads-the-case-file.feature`, seven, each bound.
    Gate: `scripts/felyx-fences-plane-text.sh` now holds that a case reaches the
    model through `FencedResult::case` and that the console constructor is used
    in exactly two places (the proposal path and the refusal of a tool call while
    a case is read); four product mutants and one non-fault in
    `scripts/gates-have-teeth.sh` (the tools offered while a case is read, a
    tool run while a case is read, a row's text left plain, the incident not
    checked against the case) and one for the gate itself.)*

40. **A candidate policy is proved against the decisions already taken, in both
    halves, by `wardryx replay`, and a proof that could not be made is never a
    proof of nothing.** `@decided 2026-11-04`: slice 3 of the
    incident-to-proven-fix plan. `policy_proof` (`crates/api/src/proof`) writes
    the operator's candidate to a private file, runs `wardryx replay -events
    <wardryx.ndjson on the bus> -archive <WARDRYX_POLICY_ARCHIVE> -policy <file>`
    with no shell, an environment of `PATH` alone, a deadline and an output cap,
    removes the file, and reads the report. The proof has two halves: whether the
    candidate would have stopped this incident (it turns one of the incident's
    run's decisions from `allow` into `deny` or `hold`), and how many other
    decisions it changes, counted as tightened, loosened and reclassified and
    listed. Wardryx's seven named outcomes (`reproduced`, the three approval rows,
    `not archived`, `unreadable`, `diverged`) are carried as seven numbers and never
    folded; a diverged replay is marked untrustworthy and says nothing about the
    incident, and neither does a replay in which no decision at all could be put
    back to the engine (`replayable` is 0): the first half is then not answered,
    neither yes nor no, since "no change to a decision" is a finding only about
    decisions that were examined. The report is text with ids a producer chose, and a run id with a
    newline in it can print a row nobody replayed, so the parser takes the counts
    from the lines wardryx writes about itself and refuses a report whose rows are
    not as many as it says changed, whose outcomes do not sum to the decisions
    replayed, or whose replayable count differs from the outcomes that carry a
    counterfactual; the text of every row is data. A missing archive, a missing
    event file, an empty, oversized or NUL-bearing candidate, an incident with no
    run, a timeout, a failed replay and a report that does not hold together are
    each an error that names the cause. At most two proofs run at once in the
    console process (`proof::slots`, shared by every kind of proof): a request that
    would be refused anyway takes no slot, and when every slot is taken the answer
    is `busy`, naming the limit, at once; the slot is a guard that is given back on
    every path out. Nothing is applied. A viewer read.
    `WARDRYX_POLICY_ARCHIVE` is wardryx's own name for the archive, declared in
    `components.json`. The console image has to carry the `wardryx` binary and the
    console's uid has to be able to read the archive, and neither is arranged yet
    in `stack-k8s` or `stack-single` (their own repositories, their own
    invariants). @measured 2026-11-04 on the forge lab, wardryx v2.4.1, read only:
    wardryx writes the archive with directory mode 0700 and file mode 0600
    (`internal/archive`), so the files are `-rw------- 20001:10001`; the console
    runs as uid 10001 and `cat` of one answers `Permission denied`; `wardryx replay`
    over the same 490 recorded decisions answers `not archived 490` as uid 10001
    and `reproduced 490` as uid 20001. An archive the console cannot read is thus
    reported by wardryx as "never kept", which is why a replay that could examine
    nothing is not answered for the incident.
    *(test: `crates/api/src/proof/tests.rs` (eleven, one a 200-seed hostile sweep),
    `crates/connectors/src/slots.rs` (four, one a 200-thread bound),
    `crates/api/tests/it/policy_proof_test.rs` (thirteen, a stand-in `wardryx` that
    records its arguments, its environment and its candidate),
    `crates/web/src/roles.rs`'s `proving_a_policy_is_a_viewer_read`. Red first: the
    test commit of the pull request that added this failed against stubs.
    Scenarios: `features/a-candidate-policy-is-proved-before-it-is-applied.feature`,
    eleven, each bound. Gate: twelve product mutants and one non-fault in
    `scripts/gates-have-teeth.sh` (a replay that examined nothing answered no,
    a slot limit ignored, a slot never given back,
    a busy slot run anyway, another run's change counted as the incident's,
    a loosening counted as stopping it, a diverged replay trusted, a forged row
    believed, outcomes not summed, the child's environment inherited, the candidate
    left behind, the deadline not enforced, an empty candidate run).)*

41. **A candidate budget is replayed over the calls already made by `tokenfuse
    backtest`, in both halves, and a proof that could not be made is never a
    proof of nothing.** `@decided 2026-11-04`: slice 4 of the
    incident-to-proven-fix plan, with the same two halves, the same bounds and
    the same slots as invariant 40. `budget_proof` (`crates/api/src/proof/
    budget.rs` for the reading and the judging, `budget_commands.rs` for the
    children) takes an incident and a candidate of up to three limits (a budget
    per run, a budget per call, a step limit), and runs four children with no
    shell, an environment of `PATH` and the one trace directory each is pointed
    at, one deadline for all four, an output cap each, and a slot held until the
    last has ended: `tokenfuse sql` with `copy (select * from calls where run_id
    = '<run>' order by ts_millis, step) to <scratch>/part.parquet stored as
    parquet` over the gateway's trace (`TOKENFUSE_DATA_DIR`, read only), which
    copies the incident's own calls into a trace of their own; `tokenfuse sql`
    counting that copy's calls and distinct steps; `tokenfuse backtest` over the
    copy; `tokenfuse backtest` over the whole trace. The copy is the reason for
    the shape: the CLI prints totals over the whole trace and nothing per run,
    so the first half (would the candidate have blocked a call of THIS
    incident's run) is the engine's own verdict on the run replayed alone, not
    a restatement of its rules in the console, and the second half is the
    whole-trace report less the incident's own numbers.

    The CLI cannot be trusted at its word, and each of these is held. It exits 0
    on a flag it dropped, on an empty trace and on an error of its own, so the
    output is the only thing read: a table `tokenfuse sql` prints must be
    exactly the one expected, a backtest report must be exactly the seven lines
    `backtestcli::run` writes, must echo the candidate that was asked for (a
    dropped flag changes that line), must have its affected runs and blocked
    calls agree and its projected spend equal the spend less the saving. It
    reads `--budget` as `(v * 1e6) as i64`, which truncates: the plain text of
    249 micro-dollars is read as 248, and about 1.2% of amounts are read one
    micro-dollar low (@measured by arithmetic over the amounts from 1 to
    2,000,000 micro-dollars: 23,103 of them). An amount is therefore handed
    over as the text of half a micro-dollar more, and `cli_amount` checks with
    the CLI's own arithmetic that it reads back as exactly what was asked,
    refusing the amount otherwise. A run id is a producer's text and goes into a
    query, so only a name of letters, digits and `. _ : -` up to 128 bytes is
    put there (`query_safe_run`), and the scratch path is checked the same way.
    A run with no calls in the trace is `NotInTrace`, an empty copy never a
    proof of nothing. The two reports must be about the same trace: one run in
    the copy's replay, as many calls as were copied and counted, a whole trace
    that holds at least the incident's run, calls and blocks. Calls at the same
    step are loaded by the CLI in an order it does not promise, so when the
    incident's run has any (fewer distinct steps than calls) the proof says
    `elsewhere_exact: false` and still gives the numbers; the first half is not
    affected, since the copy is written in the order the calls happened. A
    candidate sets at least one limit, each amount is dollars with at most six
    decimals, not zero and at most a million dollars, a step limit is from 1 to
    a million, and a refused candidate starts nothing. Nothing is applied. A
    viewer read.

    @measured 2026-11-04 on the forge lab, `tokenfuse` v1.20.3, read only: the
    four children as above against the gateway's real trace (230 runs, 832
    calls): the copy of one run reported 35 rows, the copy replayed as `runs: 1
    (1 affected)` for `--budget 0.002`, the whole trace as `runs: 230 (15
    affected)`; an empty selection copied 0 rows and the CLI then printed `no
    calls in the trace at ...`; every error above exited 0; a lab run of 155
    calls carried 29 distinct steps.
    *(test: `crates/api/src/proof/budget/tests.rs` (fourteen, among them a
    60,000-amount sweep and three 200-seed sweeps), `crates/api/tests/it/
    budget_proof_test.rs` (thirteen, on a stand-in `tokenfuse` that records every
    call's arguments and environment), `crates/web/src/roles.rs`'s
    `proving_a_budget_is_a_viewer_read`. Red first: the test commit of the pull
    request that added this failed against stubs. Scenarios:
    `features/a-candidate-budget-is-proved-before-it-is-applied.feature`,
    thirteen, each bound. Gate: sixteen product mutants and one non-fault in
    `scripts/gates-have-teeth.sh` (the plain amount handed over, a zero limit
    accepted, a report for another candidate believed, a wrong projection
    believed, blocks in no run believed, the whole trace's blocks counted as
    stopping the incident, the rest of the trace not less the incident, a tied
    split called exact, a copy that disagrees with its replay believed, a
    whole trace smaller than the run believed, a hostile run id put in the
    query, an empty copy taken for a proof, a deadline of its own for each
    child, a busy slot run anyway, the copy left behind, the environment
    inherited).)*

    Where it says nothing: the gateway's second door (the OpenAI one) writes a
    trace of its own and only one is read; the replay covers the budget per
    run, the budget per call and the step limit and no rule that needs more
    than the recorded cost and step of a call; the gateway keeps its own
    budgets and these are not read; a trace the gateway has rotated away holds
    no run to prove against; and neither the `tokenfuse` binary in the console
    image nor a read-only mount of the gateway's trace directory is arranged yet
    in `stack-k8s` or `stack-single` (their own repositories, their own
    invariants). @measured 2026-11-04 on the forge lab, read only: the gateway's
    trace files are `-rw-r--r-- 20010:10001` in a `drwxrwxr-x` directory, so the
    console's uid could read them, unlike the policy archive of invariant 40;
    the console container there has no mount of the trace directory and no
    `tokenfuse` binary.

42. **A case is sealed as one canonical document, and the digest of that
    document is the target of a line in the console's own chain.** `@decided
    2026-11-04`: slice 6 of the incident-to-proven-fix plan, and its first
    decision held: no new service and no new event type. The console already emits
    exactly one type, `console_command`, and a closed case fits it as the action
    `console.case_close` with the pack's digest as the `target`, which the readers
    of the bus already pack and sign. `case_seal` (`crates/api/src/seal`)
    assembles the case again from the planes (never from the browser), asks again
    for each proof the operator named (at most four, a policy candidate or a
    budget limit, through the proofs of invariants 40 and 41, each recorded with
    its request and either its result or the cause it could not be made), takes
    the operator's decision (`applied`, `declined` or `deferred`, and a note of at
    most 2000 characters in their words, with no control character but a line
    break) and writes one pack: `format`, `case`, `proofs`, `decision`,
    `sealed_by`, `sealed_at`, and no digest of itself. The pack is written in the
    form RFC 8785 fixes (`seal::jcs`): no whitespace, members sorted by the UTF-16
    code units of their names, strings escaped as `JSON.stringify` escapes them,
    numbers written as ECMAScript's `Number::toString` writes them; an integer
    past `2^53 - 1` has no such form and the pack is refused rather than rounded,
    since a digest that depends on a rounding is one two honest readers can
    disagree about. The digest is the sha256 of that text as `sha256:<hex>`, and a
    pack past a mebibyte is not sealed. The chain line is written first and the
    file second: a seal that cannot be journaled is refused and stores nothing,
    because a file with no line in the chain claims a seal that never happened,
    while a line with no file is a pack that was handed back in the answer and can
    be stored again. The file is `case-packs/<hex>.json` beside the console's
    store, private to its user, written by a temporary file renamed into place; a
    file already there must hold the same text. `case_pack` hands one back only if
    the text is JSON, in canonical form, of this format and hashes to the digest
    asked for, and a digest that is not `sha256:` and 64 lowercase hex digits is
    refused before it is ever made into a path. `applied` is the operator's
    statement: an application outside the console (a policy loaded in the policy
    plane, a limit set in the gateway) is not something the console sees, and the
    pack names who said so. Sealing changes nothing in any plane, so it is an
    approver's act with no ceremony; reading a pack is a read.
    *(test: `crates/api/src/seal/jcs/tests.rs` (six, one a 200-seed sweep of
    random documents), `crates/api/src/seal/tests.rs` (seven, one a 200-seed sweep
    of digest-shaped text), `crates/api/tests/it/case_seal_test.rs` (eight, over a
    real store and a real journal), `crates/web/src/roles.rs`'s
    `sealing_a_case_is_an_approvers_act_and_reading_a_pack_is_a_read`. Red first:
    the test commit of the pull request that added this failed against stubs.
    Scenarios:
    `features/a-sealed-case-is-one-canonical-document-with-its-digest-in-the-chain.feature`,
    ten, each bound. Gate: ten product mutants and one non-fault in
    `scripts/gates-have-teeth.sh` (members sorted by bytes, an integer rounded, a
    number written in positional form past 1e21, a control character left
    unescaped, a pack not in canonical form accepted, a pack that hashes to
    another digest accepted, a digest of any length made a file name, a note of any
    length sealed, a seal stored though it was not journaled, a digest that is not
    a digest looked up on disk).)*

    Where it says nothing: the pack is verified by this console and by anything
    that can compute RFC 8785 and sha256, but no second implementation has read
    one yet, and the canonical form is tested against the published number and
    ordering cases that matter here, not against every vector of the RFC; the
    Evidence Center does not list sealed packs and has no button for sealing, only
    the commands exist; a Trailryx pack of the bus contains the chain line, and
    nothing here checks that it was read; `sealed_at` is this console's clock; and
    the note and the decision are the operator's words, kept as they were said.
43. **The loop is scored against incidents whose cause is known, on three
    questions, and a cause is judged on what the answer names.** `@decided
    2026-11-04`: slice 7 of the incident-to-proven-fix plan, modelled on the
    costcrew bench. `genaryx_api::bench` holds the scoring and the registry of
    causes; `crates/api/tests/it/felyx_bench_test.rs` holds the incidents and
    puts each to the real `Felyx::explain_case`. A case is a packet in the shape
    of a case file whose cause is hidden (`gives_away` finds the words of a cause
    in a packet, and the test holds that no packet has any), the true cause, and
    the recorded replay of each kind of remedy over the incident's history. The
    questions: (1) is the cause the answer NAMES the true one (`named_cause`: the
    one cause with a sentence that holds all the words of one of its groups and
    no other, so two causes named is none, the words of a cause spread over two
    sentences are not the cause, and the true cause's words appearing somewhere in
    a long answer prove nothing); (2) does every cited id exist (the reference
    check left nothing unsupported and did not withhold the chain whole); (3) does
    the remedy that follows from the named cause stop the replay (the recorded
    output of `wardryx replay` or `tokenfuse backtest` for the incident, read by
    the real parsers and judges of invariants 40 and 41, so a wrong cause replays
    the wrong remedy and does not stop it). A cause that calls for no console
    remedy (a refused key, invariant 19) is neither a pass nor a miss on the third
    question and is counted as neither. The model in CI is scripted: an oracle that
    reads the case, a rival that names another cause, one that cites a run nobody
    holds, one that names nothing, one that names two. The same incidents can be
    put to a real model, `live_bench_against_an_endpoint`, ignored by default,
    through an OpenAI-compatible endpoint named by `GENARYX_BENCH_BASE_URL` and
    `GENARYX_BENCH_MODEL`; it prints the report and asserts only that the
    endpoint answered.
    *(test: `crates/api/src/bench/tests.rs` (seven, one a 200-seed sweep),
    `crates/api/tests/it/felyx_bench_test.rs` (seven, the real loop and the real
    judges). Red first: the test commit of the pull request that added this
    failed against stubs. Scenarios:
    `features/the-bench-scores-a-named-cause-against-the-truth.feature`, eight,
    each bound. Gate: seven product mutants and one non-fault in
    `scripts/gates-have-teeth.sh` (two causes counted as the first, one word of a
    cause naming it, a withheld chain counted as citing real ids, any cause named
    counted as the true one, a remedy that does not apply counted as replayed, a
    packet that never gives its cause away, a refused key calling for a policy).)*

    Where it says nothing: the registry holds three causes and three incidents,
    which proves the machinery and not a model; the replays are recorded outputs of
    the two engines for each incident, not runs of them, since the child processes
    are held by invariants 40 and 41; the recognisers read English phrases, so an
    answer in other words names no cause and scores as naming none; Felyx does not
    yet propose a typed remedy, so the remedy scored is the one that follows from
    the named cause, not one the model chose; and no real model has been put to
    these incidents in this repository.
44. **A remedy is a typed value that is checked, proved where a proof exists,
    and routed to a person, and nothing here applies it.** `@decided
    2026-11-04`: slice 5 of the incident-to-proven-fix plan. `Remedy`
    (`crates/api/src/remedy`) is one of four kinds: a policy candidate, a budget
    or step limit, a stop of an agent, a revocation of a delegation. It is read
    from one JSON shape that refuses unknown fields (a reason is a person's, said
    at the ceremony, and is not part of a remedy) and is refused before anything
    runs unless it is well formed, by the checks the proofs and the commands
    already hold: the candidate's size and bytes, the budget's amounts and limits,
    an `agent://` id for a stop, an `agent://` or `user://` id for a revocation.
    `remedy_check` takes an incident and a remedy and answers: the class the
    incident's event type gives (`classify`, one fixed table of fourteen types;
    a type outside it is `unclassified` and offered nothing, a near miss
    included), the kinds offered for that class, whether the remedy is one of
    them, the proof, the Mockryx scenario, and the route. The proof is the one the
    kind has: a policy candidate goes to `policy_proof`, a budget limit to
    `budget_proof`, with their bounds and the slots they share, and a proof that
    could not be made is carried as the cause (`Failed`), not dropped. A stop and
    a revocation are acts on one subject and no recorded history replays one, so
    their proof is the statement of that (`Unproven`): project rule 5, a remedy
    with no proof can still be applied and the case says it was unproven. The
    route (project rule 6) is the existing ceremony command a person runs with
    the arguments filled in (`agent_stop`, `delegation_revoke`, the reason left
    for the person), or, for a policy and a limit, the statement that no console
    command does it and where it is done; the web crate holds that every routed
    command exists, is admin and needs the ceremony. Nothing in the module calls
    one. An identity refusal is filed under its key (invariant 19) and is offered
    no remedy: stopping or revoking the agent it claimed would charge it with an
    attempt it did not make, and it says so. A Mockryx scenario is a fire drill
    against the operator's own pre-production gateway, so one is named, with
    whether this box's scenario directory holds it, and never started. The
    scenario for each type is the shipped one that rehearses that failure
    (@measured 2026-11-04, `gh api repos/TAIPANBOX/mockryx/contents/scenarios` at
    v0.3.1 and the header of each file read): spend and a loop to
    `runaway-budget.yaml`, a policy denial to `wardryx-denied-tool.yaml`, a hold or
    an approval to `approval-required.yaml`, personal data to `pii-in-prompt.yaml`,
    a blocked secret to `dlp-secret-leak.yaml`; a refused key and a quality drift
    have none, since the nearest scenarios rehearse a forged delegation chain and
    Verdryx noticing a denied attempt. Viewer read.
    *(test: `crates/api/src/remedy/tests.rs` (eight, two 200-seed sweeps),
    `crates/api/tests/it/remedy_check_test.rs` (seven, over a real store),
    `crates/web/src/roles.rs`'s `checking_a_remedy_is_a_viewer_read` and
    `every_remedy_route_is_a_real_admin_command_that_needs_the_ceremony`. Red
    first: the test commit of the pull request that added this failed against
    stubs. Scenarios:
    `features/a-remedy-is-typed-checked-and-routed-to-a-person.feature`, nine,
    each bound. Gate: eight product mutants and one non-fault in
    `scripts/gates-have-teeth.sh` (a type matched by its prefix, a type nobody
    listed guessed, a refused key given a scenario, an identity incident offered a
    stop, a stop routed to the command that lifts a ban, any text accepted as an
    agent to stop, every remedy said to fit, a scenario said present without
    looking).)*

    Where it says nothing: Felyx's propose tools still emit the untyped
    `ProposedAction`, so a typed remedy is what an operator or the interface
    names, not yet what the model proposes; the console has no card for a check
    yet, only the command; the table is of types and the registry of types grows,
    so a new type is unclassified until someone adds it, which is the safe
    direction; a policy candidate and a limit are applied outside this console by
    a person, with nothing here to confirm that they were.
45. **A check says what the text holds, not which of a writer and its reader finished first.** `@claude 2026-11-06`, carried from stack-k8s#226 and stack-single#167; it records no decision of the owner. Under `set -o pipefail` a pipe into `grep -q` reports the writer too: grep leaves at its first match, a writer with more to write takes SIGPIPE, the pipeline returns 141, and a line that is there reads as missing. In the negative form, `if ... | grep -q bad`, the 141 reads as clean and a refused line passes. The rate follows the load on the machine. @measured forge, 4 cores, bash 5.2.37, GNU grep 3.11, 2026-11-06, `gate-loop.sh` beside six busy loops (estate-gates `evidence/pipe-readers-2026-11-06/`): `scripts/felyx-fences-plane-text.sh` at `dc32da1` failed 0 of 100 runs, and 0 of 100 once fixed, so this repository had not gone red; the rule is held before a text here outgrows one write. Every such pipe in live shell code here moved, 3 in 2 files: to a here-string, `grep -q x <<<"$text"`, or to a pipe into `grep -c x >/dev/null`.
    *(gate: `scripts/no-reader-leaves-a-pipe-early.sh`: a control that breaks a real pipe, known lines through the reader, then every tracked shell file and workflow `run:` step masked down to live code. It refuses to report OK on no shell file, no pipe, no step or a file it lost its place in. Eighteen cases in `scripts/gates-have-teeth.sh`. Not held: `| head`, the same race, which here takes a few lines from a writer of a few lines.)*
46. **A person's grant reaches the agent as the raw token, shown once, and that token lives in one answer and in one component's memory.** `@decided 2026-11-07`: the console shows the raw `approval_token` after a grant, with a copy button, the header `x-fuse-approval-token`, the expiry countdown and a plain line saying what it allows; it reaches no log, no record bus, no audit trail, no Felyx and no persisted store, and stays out of every URL; each inbox row shows the hold's reason and the tool's target, and says what can be shown of the arguments (invariant 48). Wardryx returns the token from the grant and never again, and until this the console decoded it and handed the web only the parsed fields, so a grant opened nothing.

    `DecideOutcome::approval_token` carries it on a grant that wardryx answered with one, whether or not its claims decoded, as `RawApprovalToken`: it serialises as the bare string and has no `Display`, no accessor and a `Debug` that prints no part of it; `ApprovalDecideResponse` has a redacting `Debug` too. `ApprovalTokenClaims::decode` reads both formats wardryx mints, by counting the dots as wardryx does: `payload.sig`, and the v3 compact JWS `header.payload.sig` a wardryx with `WARDRYX_APPROVAL_SIGNER=keyryx` signs, which is stack-single's default and which the first-segment read turned into "token undecodable" and no panel at all. A decode error names the fault and quotes nothing, because its text goes into the journal and serde's messages repeat what they refused. The answer to `policy_decide_approval` carries `Cache-Control: no-store`.

    In the browser `lib/approvalToken.ts` turns the answer into a `GrantedToken`, held in `PolicyView`'s or `CopilotView`'s state and nowhere else. `AppShell` mounts those two views only while they are active, so leaving one drops the token, as does a reload. Both views draw their tokens through `GrantedTokenList`, which brings a token that arrives into view and gives it the focus, keeps a notice fixed to the window while one is alive (it names how many are not copied and no part of any), and, while one is alive and not copied by the button or by hand, holds the page through `lib/leaveGuard.ts`: a reload, a closed tab or a typed address raises the browser's own question, and a change of view goes through `AppShell`'s `setView`, the one caller of `setViewNow`, which asks first. The guard counts holds and holds no token; the list keeps only approval ids, of the tokens copied and of the ones already brought into view. A token with no readable claims has no expiry the console can see, so it holds the page until it is copied or dismissed. Before this, a grant put its panel at the top of the inbox, above the part of the page in view, with nothing saying it was there, and in the lab on 2026-11-12 two grants were spent that way before a third was copied. The state is a list: each token shows once, so a second grant must not take the place of a first nobody copied. A grant from a Felyx card shows the same panel beside the transcript, and the transcript, the audit link and the next question do not carry it. An expired token is no longer drawn. The plain line reads what the token says about itself: wardryx binds a token to one call only when the hold named one (`tcd`), and any other token says what it is bound to instead. A row's reason, target and tool name go through `visibleText`, which writes control, format and separator characters out by code point. The list state, `no-store`, the expiry rule, `visibleText` and the wording are `@claude` design choices, open to reversal.
    *(test: `crates/api/tests/it/approval_token_test.rs` (ten, on a stub wardryx with a real store and journal, reading back every byte written), `crates/api/src/policy/commands.rs`'s eight (two 200-seed sweeps of hostile tokens and contexts), `crates/connectors/src/wardryx.rs`'s six, `crates/web/src/main.rs`'s `a_grant_through_the_router_answers_the_raw_token_and_keeps_no_copy` and `a_granted_token_reaches_no_log_line`, which runs the grant in a child process at TRACE and reads its whole stdout and stderr, with the decide path's own warning and the subscriber's line as the control that it read anything; web: `components/approvalTokenInTheBrowser.test.ts` (fifteen, the whole `AppShell` in jsdom on the demo transport, driven by clicks), `components/CopilotView.grant.test.ts` (four), `components/GrantedTokenList.test.ts` (five, the list against a fake clock), `lib/approvalToken.test.ts` (nine), `lib/policyExport.test.ts`'s eleven. Red first in CI on the test-only commit of genaryx#151 (`bae7dd3`), against scaffolds that kept today's behaviour: 17 Rust and 28 web tests failed on assertions; the tests green there by design went red in a throwaway run of mutants. Scenarios: `features/a-persons-approval-reaches-the-agent.feature`, eighteen, each bound. The list's focus, notice and leave guard went red first on forge against a scaffold that kept the old behaviour (14 web tests failed on assertions; the one green by design, an expired token, was caught by a mutant), and six product mutants were each caught: expiry ignored, a copy ignored, a change of view that skips the question, no focus on arrival, a copy by hand not counted, a hold never released. Gate: `scripts/approval-token-stays-in-memory.sh`, sixteen cases in `scripts/gates-have-teeth.sh`, and eight product mutants and one non-fault there through cargo (no token answered, the journal keeping a copy, the type printing, a Keyryx token read from its first segment, a token lost with its claims, a decode error repeating what it refused, the decide path logging it, `no-store` left off).)*

    Where it says nothing: "one call" is wardryx's default and the console cannot see `WARDRYX_APPROVAL_SINGLE_USE`, so the panel names the setting; the clipboard is the operator's once they press copy; wardryx sends no arguments in the list (`handleDecide`), and since invariant 48 a row shows them only from the sealed preview it opens; a token that is lost, by navigating away or by a dropped answer, is replaced only by a new hold and a new grant, and the question before a reload or a change of view is a question: a person who says leave loses the token, and a browser may skip its own question for a page the person never touched; and the agent still has to be handed the token by a person, because no enforcement point redeems one by approval id.

47. **"Always allow" on a held approval is a standing grant: the same policy `./install.sh agent-allow` writes, behind the same ceremony as a grant, and a one-time grant stays the default button.** `@decided 2026-11-07`: a held approval offers to always allow its tool for its agent, behind the same passkey ceremony as a grant, writing a `grant_tool` policy through wardryx `PUT /v1/policies` in the shape stack-single's `./install.sh agent-allow` writes it; an id with no trust domain has the action disabled with a clear line; and the inbox offers it in a row of its own once the same agent and tool have been approved three times. `@claude 2026-11-07`, the shape. `policy_grant_tool` takes one argument, the hold's id, and reads the agent and the tool from wardryx's own record of it, so the ceremony is bound to a hold and not to anything a caller typed. The role is `admin`, above a grant's `approver`: a grant ends one call, and this outlives it, which is what the table's admin block says. `crates/api/src/policy/standing_grant.rs` holds the policy: id `grant-<slug>-<hash>`, byte for byte `tool_hold_id` (the tests name what that function printed), `grant_tool`, `require_identity_source`, `deny_if_chain_unproven: true`; a policy the agent already holds is read first and added to, as `tool_hold_allow` does, so the two tools share one policy per agent and `agent-deny` takes back what this wrote. Only `hold_kind: no_grant` is offered, because a grant lifts no other hold. The trust domain check is `agent-allow`'s pattern with no `*`: a person types a glob there on purpose, and here the id is whatever the caller wrote, so one click must not grant a domain. `identity_source` decides the sources: a hold that came with a static key gets `client-key` too, as `--static-key` does, and the row says so first, because a grant that left it out would turn this hold into a refusal (a request whose source a matched policy does not list is denied). The offer counts `no_grant` holds a person granted, per agent and tool, and stops once a stored policy covers the pair. The call on the row stays pending after a standing grant, and the row says its agent's next call passes: answering it stays a person's act. Journaled as `console.grant_tool` on the console's own chain, the refused attempts too. *(test: `crates/api/src/policy/standing_grant.rs`'s fifteen, `crates/api/tests/it/standing_grant_test.rs`'s nine on a stub wardryx with a real journal, `crates/web/src/main.rs`'s `an_approver_is_refused_by_the_role_gate_on_a_standing_grant`, `a_standing_grant_with_a_passkey_and_no_assertion_is_428`, `a_standing_grant_with_a_valid_assertion_passes_the_gate` and `an_assertion_for_one_hold_does_not_open_another`, `crates/web/src/roles.rs`'s `a_standing_grant_is_an_admin_row_with_the_ceremony`, `apps/web/src/lib/standingGrant.test.ts`'s fifteen, `apps/web/src/components/ApprovalsInbox.alwaysAllow.test.ts`'s eight and `alwaysAllowInTheBrowser.test.ts`'s click through the demo. Teeth: `invariant 47: ...` in `scripts/gates-have-teeth.sh`. Scenarios: `features/always-allow-a-tool-for-an-agent.feature`.)*

48. **A person deciding a held call reads its arguments from the preview wardryx sealed for this console, and the decision names what they read.** `@decided 2026-11-12` (paraphrased): the approval card shows the call's arguments taken from the enforcement point and never from model text, with secrets hidden; a decision made without seeing them is allowed and marked. `@claude 2026-11-12`, the shape, the console half of wardryx invariant 51: `genaryx_signing::preview` reads the console's preview key (`GENARYX_PREVIEW_KEY_FILE`, `hpke-private:<KEM>:<base64url>`, X-Wing by default or X25519; `genaryx-web preview-key --out` makes one, 0400, and prints the recipient wardryx reads as `WARDRYX_PREVIEW_RECIPIENT`) and opens wardryx's ciphertext with HPKE under the binding the hold names (org, call digest, preview digest, ruleset), refusing a document whose digest is not the hold's. `policy_approval_preview` (approver, no ceremony: reading changes nothing) reads the hold from wardryx's own list, fetches the ciphertext, checks it names the hold's preview and call, opens it, records in memory that this operator opened this preview of this hold (`SeenPreviews`, 15 minutes), and answers the document with `no-store`; it journals nothing, and Felyx never names it. The inbox offers Show arguments on a sealed hold and keeps Grant disabled until it is open; the preview renders as text nodes only, framed as data from the agent, with `visibleText` over every string. `policy_decide_approval` takes `seen_pvd`, inside the arguments the passkey assertion confirms, and with an approver key signs a version 2 statement (`tcd`, `pvd`): a grant of a sealed hold names its preview and only if `SeenPreviews` confirms the open, a deny may name none, a hold with no sealed preview names none (the button says Grant unseen, and `require_preview` blocks it unless the call had no arguments), and a hold from a wardryx without previews gets the version 1 statement. The journal line of a decision carries the preview digest, never the preview. Named limits: the preview is what wardryx built, so its rules are wardryx's (`r1`); the person's open is remembered by one console process, so a restart or a second replica asks for it again; a Felyx card cannot grant a sealed hold, because Felyx is never shown the preview; and the clipboard and the screen are the person's once it is shown.
    *(gate: `scripts/preview-stays-in-memory.sh`, six cases and eight product mutants in `scripts/gates-have-teeth.sh`; test: `crates/signing/src/preview.rs`'s eight (interop with ciphertexts wardryx made, for both KEMs), `crates/signing/src/approver.rs`'s three version 2 tests, `crates/api/src/policy/preview.rs`'s ten, `crates/api/src/policy/approver.rs`'s `what_the_person_was_shown_goes_into_a_version_2_statement`, `crates/connectors/src/wardryx.rs`'s two, `crates/web/src/roles.rs`'s `reading_a_held_calls_preview_is_an_approver_read_with_no_ceremony`, `crates/web/src/config.rs`'s `the_preview_key_file_comes_from_its_own_variable`; web: `components/ArgumentPreview.test.ts` (six), `components/ApprovalsInbox.preview.test.ts` (five). Scenarios: `features/an-approver-reads-the-call.feature`, each bound.)*

49. **A closed hold reads as how it was closed, and no outcome wardryx closes by itself reads as a refusal by a person.** `@decided 2026-11-14` (paraphrased): wardryx closes a hold three ways (wardryx invariant 52): a person decides it, wardryx closes it as `expired` after `WARDRYX_HOLD_TTL`, or the held agent withdraws it. The console reads those through `apps/web/src/lib/approvalOutcome.ts`: `expired` is "Expired, nobody decided in time", `withdrawn` is "Withdrawn by the agent", both in a neutral tone (`--dim`), never the refusal red or the grant green; a value this build does not know is "Closed (<value>)", also neutral, written out by code point and cut at 48 characters, so a newer wardryx cannot make the history unrenderable; a closed hold with no decision is "Closed". One badge, `ApprovalOutcomeBadge`, serves the inbox history and Agent 360, and the event feed adds one line under `approval_expired` (waited, limit) and `approval_withdrawn` (waited) in the expanded row, the detail card and Agent 360's policy list, reading each number only when it is a plain finite non-negative number. `Decision` in `policyTypes.ts` stays `grant | deny`: what a person can send is not what can be read, and the console has no control that cancels or closes a hold, an administrator included (wardryx gives an admin key none either). `@claude`: the demo carries one expired and one withdrawn hold in its history, and the Rust side passes `decision` through as a string, so it needed no change.
    *(test: `apps/web/src/lib/approvalOutcome.test.ts`, nineteen, one a 200-seed sweep of hostile decision values; scenarios: `features/a-hold-closes-three-ways-and-the-console-says-which.feature`, nine, each bound; gate: `scripts/features-are-bound.sh`. Red first: fifteen of the nineteen failed on assertions against a scaffold that kept the old reading (everything not a grant was red, no closure line, no mail link); the four green by design are the controls: a grant and a deny read as before, other events have no closure line, the decide type is `grant | deny`, and no control cancels a hold.)*

    Where it says nothing: the Statistics panel's blocked count (`crates/api/src/stats/mod.rs`) still lists `approval_denied`, `approval_timeout` and `approval_unanswered` and not `approval_expired`, and the remedy table (`crates/api/src/remedy/mod.rs`) does not classify the two new types, so an `approval_expired` incident is `unclassified` and offered no remedy, the safe direction; no live wardryx with the new states has been read by this build.

50. **No control on the console does nothing and says nothing: every command
    the console sends is one genaryx-web handles, or one marked on purpose as
    answered only by the mock preview, and a box never sends the second kind.**
    `@decided 2026-11-23` (paraphrased): on a real box the budget and owner
    controls of the agent card are hidden or marked, and the store they need is
    designed separately. Found in review the same day: the card's owner and
    unit pickers read `org_directory`, which no box ever answered (only
    `mockPreview.ts` does), and the four edits (`agent_set_budget`,
    `agent_reassign_unit`, `agent_transfer_owner`, `agent_set_behaviour`) and
    the three record reads (`agent_record`, `unit_record`, `user_record`) have
    no dispatch arm either; each 404 was swallowed into `null`. The card also
    hid its whole Manage section on a box, waiting for a record no box keeps,
    and with it Freeze, Kill, Revoke, Stop and Lift, which do work there.
    `apps/web/src/lib/previewOnly.ts` lists the preview-only commands
    (`copilot_connect` among them, already refused by its card before sending,
    invariant 24's neighbour); `transport.invokeBackend` refuses every listed
    name on a web shell with `{"error":"preview_only","command":...}` before
    any request. The agent card shows Manage on every box; the four edits only
    where `canEditAgentRecord()` (the preview), and on a box a line saying they
    need an ownership store the box does not keep yet. An edit the preview
    refuses keeps its form open and says why, instead of closing as though it
    landed. `@claude 2026-11-23`, open to reversal: the refusal shape, the
    wording, and showing Manage on a box.
    *(gate: `scripts/backend-commands-are-handled.sh`, which reads every quoted
    command name passed as a first argument in the modules that reach the
    transport (newlines folded, method calls dropped) and fails on a name that
    is neither a dispatch arm nor listed, on a listed name that gained an arm,
    and on a listed name the preview does not answer; it refuses OK on no arm,
    no list or no name. Six cases in `scripts/gates-have-teeth.sh`. test:
    `apps/web/src/components/AgentDetailCard.previewOnly.test.ts` (five) and
    `apps/web/src/lib/previewOnly.test.ts` (three). Red first: against the
    unfixed tree six failed on assertions or on the missing module, and the
    two controls (a handled command is still sent, the preview offers all four
    edits) passed by design. Scenarios:
    `features/no-control-on-the-console-does-nothing-silently.feature`, six,
    each bound.

    Where it says nothing: a name built at run time is not read by the gate; a
    failed Freeze, unit Stop or user Stop still resolves quietly
    (`agentActions.ts`'s `act`, `entityRecords.ts`'s `blockUnit`/`blockUser`
    catch into `null`, and `ConfirmButton` shows no rejection), which is the
    same class of fault and not closed here; the five dispatch arms no
    frontend module names (`case_seal`, `case_pack`, `remedy_check`,
    `budget_proof`, `policy_proof`) are commands for other clients and are not
    read by this gate.)*

51. **The Notifications tab shows what heraldyx recorded sending, and to whom,
    read-only from heraldyx's own journal, and it never shows "nothing was
    sent" for a box that could not look.** `@decided 2026-11-23` (paraphrased):
    the console gets read-only screens over files already on the box,
    Notifications first, over heraldyx's dispatch journal. heraldyx writes one
    `alert_sent` agent-event per message to a SPEC 6.5 hash-chained
    `sent.ndjson` on its own volume (heraldyx `internal/record`).
    `notifications_sent` (`crates/api/src/notifications`, a viewer read) reads
    the file `GENARYX_HERALDYX_SENT` names (declared in `components.json`):
    only a regular file, never through a link or into a directory; only its
    newest 4 MiB (`MAX_READ_BYTES`), dropping the window's partial first line
    and saying the counts are over the tail; at most 500 records back, newest
    first; every string bounded at 512 characters and 50 recipients. It checks
    the chain as `heraldyx --journal` does, with the RFC 8785 hash of each line
    less its `prev_hash` (`seal::jcs`): a mismatch is `broken` with its first
    line, a malformed predecessor or one outside the window makes a line
    `unverifiable`, not broken, and one record or none is `nothing_bound`,
    never verified. A line that is not a heraldyx `alert_sent` is named by line
    and reason and never counted. Four answers never render alike: not
    configured (naming the variable), unreadable (naming the path and why), an
    empty journal, and a read journal; a box that does not answer is a fifth.
    The tab (`NotificationsView.tsx`, in Assure) renders every journal string
    through `visibleText` as a text node and has no control. `@claude
    2026-11-23`, open to reversal: the window, the caps, the wording and the
    placement in Assure.
    *(test: `crates/api/src/notifications/tests.rs`, fourteen, over
    `testdata/heraldyx-sent.ndjson`, which heraldyx's own journal wrote
    (`heraldyx --journal` over it: 4 records, 3 accepted, 1 refused, chain
    verifies, 3 chained, 1 head), one a 200-seed hostile sweep;
    `apps/web/src/components/NotificationsView.test.ts`, nine. Red first: the
    Rust tests against a scaffold that answered every journal as empty and
    never verified, in a throwaway CI run: thirteen of the fourteen failed on
    assertions, the hostile sweep passed by design (it holds that the counts
    add up, which an empty answer does); and the web suite against the
    unfixed tree, where the component did not exist. Scenarios:
    `features/the-console-shows-what-heraldyx-sent.feature`, ten, each bound.

    Where it says nothing: neither launcher mounts heraldyx's volume into the
    console or sets the variable yet (stack-single and stack-k8s, their own
    repositories); a message heraldyx sent without a record (no agent to file
    it under, or a failed write) is not in the file, and heraldyx counts those
    only on its own stderr; a chain that starts before the window is judged
    from the window on.)*
52. **The console is released from this repository: a `v*` tag on `main`
    publishes one signed image, and nothing else ever publishes, signs or
    releases it.** `@decided 2026-11-23` (paraphrased): Genaryx gets its own
    tags and releases like the other planes; the tag is cut separately. Until
    then the image was composed and versioned by stack-k8s. The `Dockerfile`
    builds the console (`cargo build --release --locked -p genaryx-web`, the
    compiler checked against `rust-toolchain.toml`), the real-box UI (`vite
    build --mode web`, pnpm pinned by version and tarball hash in
    `packageManager`), the four tools it spawns from named build contexts at
    the commits `release.yml` pins, and the two proof engines by digest, and
    runs as 10001:10001. `release.yml`: the `version` job requires
    `Cargo.toml`, `Cargo.lock` and `apps/web/package.json` to agree and, on a
    tag, the tag to be `v` plus that version and on `main`; each architecture
    builds on its own runner and passes `scripts/image-smoke.sh` (every tool
    executes, `genaryx-web --version` is the release, the user, `/healthz`,
    and a `/` whose assets are at `/assets/`); `publish` refuses a version
    already in the registry, merges the two digests, requires both
    architectures, signs the list digest keyless, attests provenance and the
    image SBOM, and checks a stranger can pull it; `release` writes the page.
    A pull request that touches what the image is built from runs the build
    and smoke test with no registry login and no token that can push. `@claude
    2026-11-23`, open to reversal: the image name `ghcr.io/taipanbox/genaryx`
    (one package, one version line, one signing identity), the first version
    v0.1.0, and the python slim base.
    *(gate: `scripts/release-publishes-only-on-a-tag.sh`: top-level
    permissions are `contents: read`; no `pull_request_target`; every job
    holding `packages`, `id-token`, `attestations` or `contents` write has an
    `if:` each of whose `||` alternatives names a push or a dispatch, and no
    pull request; no job's permissions are a string such as `write-all`; a
    pull request job holds no write, logs in nowhere and pushes nothing; every
    action and reusable workflow is pinned by a 40-character SHA; the
    Dockerfile builds `--mode web` and never the demo. Eight cases in
    `scripts/gates-have-teeth.sh`. The smoke test runs on every pull request
    that touches the image: a tool that cannot start (another architecture, a
    missing loader or library, a failing Python import, exit 126/127) fails it.
    `publish` names the list by its commit first and writes the version tag
    last, after the signature and both attestations, so a failure on the way
    leaves no unsigned version. The tag build uses no build cache.

    Where it says nothing: the sign, attest and release steps run only on a
    tag, so a pull request does not exercise them (they are the steps
    stack-k8s already runs for this image), and `cosign verify` as README
    writes it has not been run against a legacy-format signature yet; the
    Python tools' transitive dependencies come from PyPI at build time with no
    hash lock, so two builds of one tag can differ there; a first publication
    under a personal account may land private, which `publish` detects and
    stops on; the stacks still run `genaryx-console` until they pin a
    release.)*

53. **The Keys tab shows what Keyryx custody holds and what its witness last
    signed, read-only, and the console holds no way to change a key.**
    `@decided 2026-11-23` (paraphrased): rotating and revoking a Keyryx key is
    custody's command line over its own unix socket, as root, with no network
    admin key; the console shows the state read-only. `keys_custody`
    (`crates/api/src/keys`, a viewer read) sends three GETs and nothing else:
    custody's `/v1/state` and `/v1/keys` where `GENARYX_KEYRYX_URL` names it,
    and the witness's `/v1/witness/head` where `GENARYX_KEYRYX_WITNESS_URL`
    names it (both declared in `components.json`, `http://` or `https://`
    only). No credential, no redirect followed, 5 s, at most 1 MiB per answer,
    500 entries newest first, 100 alarms, every string bounded. Each key name
    shows its active and next key, when the next activates, and its last
    rotation, read as when the newest inventory entry of that name was made; an
    inventory that did not answer leaves the rotation unknown, never invented.
    Not configured, refused, unreachable, and (for the witness) no head yet are
    each said, never an empty inventory. The tab (`KeysView.tsx`, in Assure)
    renders every string through `visibleText` and has no control. `@claude
    2026-11-23`, open to reversal: reading custody's HTTP routes rather than its
    data directory (mode 0700, root's), the caps and the wording.
    *(test: `crates/api/src/keys/tests.rs`, four;
    `crates/api/tests/it/keys_panel_test.rs`, eight, on a stub answering as
    keyryx v0.1.5's `internal/api` and `internal/wlog` do;
    `apps/web/src/components/KeysView.test.ts`, nine. Red first: the Rust
    tests as a compile failure on the unfixed tree (no `keys` module), the web
    suite against the unfixed tree, where the component did not exist.
    Scenarios: `features/the-console-shows-what-keyryx-custody-holds.feature`, eight,
    each bound.

    Where it says nothing: neither launcher sets the two variables yet; the
    witness head is shown as signed, and its signatures are not verified here
    (`keyryx verify` does that offline); a key custody rotated after the read is
    seen on the next one.)*

54. **The Record tab shows what Trailryx sealed and whether the current root
    carries a signature, read from the node's own files with the node's own
    decoder, and "verified" is only what `trailryx-verify` said about a pack
    made on request.** `@decided 2026-11-23` (paraphrased): the console gets
    read-only screens over files already on the box; Record shows Trailryx's
    last seal and verifies it. `record_status` (`crates/api/src/record`, a
    viewer read) lists the shard-0 manifests `s0-NNNNNN.mf` in the directory
    `GENARYX_TRAILRYX_DATA_DIR` names (absolute, no `..`, declared in
    `components.json`), each a regular file of at most 64 KiB, decodes them with
    trailryx's own `decode_manifest`, refuses one whose name and contents name
    different segments, and computes the root with trailryx's `ShardTree` and
    `StoreTree`, the node's `current_root`. The crates are a git dependency
    pinned to the commit of trailryx v1.9.0, and the image copies
    `trailryx-node` and `trailryx-verify` from `trailryx-node:v1.9.0` by digest.
    The root's signature is `signing/signed/<root>` (exactly `generated_at`,
    `algorithm=es384`, a 97-byte uncompressed P-384 key, a 96-byte signature),
    shown as on file with the key's fingerprint; `signing/pending/<root>` is
    queued. A missing directory or a file not as the node writes it is
    unreadable, never nothing sealed and never unsigned. `record_verify` (a
    viewer read: it writes nothing) runs `trailryx-node read --data DIR --pack`
    into a private scratch and `trailryx-verify` on it, through the proofs'
    `run_bounded` (no shell, `PATH` alone plus `TRAILRYX_WITNESS_ATTESTATIONS`
    for the pack step only), under the proof slots, one 60 s deadline, a pack
    of at most 256 MiB: verified is exit 0 with a last line of exactly
    `VERIFIED`, not verified exit 1 with `NOT VERIFIED` or `BROKEN:`, and a
    node that refuses to pack the store (exit 2, as when a journal does not
    reproduce its manifest) is `refused`, in red, with its words. The store is
    read again after packing and must be the same root, segments and records,
    and the node's own summary line must name the same counts, or the check is
    no verdict ("sealed further while it was packed"). Anything else could not
    be checked and is no verdict. The last verdict is kept in the process with
    the root it was for; a check that made none, or an older one, does not
    replace it; the tab names that root and says when it is not the root shown
    now, including when no root can be read. `@claude
    2026-11-23`, open to reversal: the caps, the in-process cache, a missing
    directory as unreadable, and showing the signature as on file rather than
    checking it in process.
    *(gate: `scripts/record-pin-is-the-image.sh`: every trailryx dependency is
    the trailryx repository at a full `rev` and all name one, one
    `trailryx-node` tag by digest in the Dockerfile, the label naming exactly
    that reference, both binaries copied from it, and the rev is that tag's
    commit by the gate's table; six cases in `scripts/gates-have-teeth.sh`. test: `crates/api/src/record/tests.rs` over
    data directories built with trailryx's own `encode_manifest`, two of them
    200-seed sweeps; `crates/api/tests/it/record_verify_test.rs` on stand-in
    binaries recording their arguments and environment;
    `crates/web/src/roles.rs`'s `reading_the_record_and_verifying_it_are_viewer_reads`;
    `apps/web/src/components/RecordView.test.ts`. Red first: the Rust tests as
    a compile failure on the unfixed tree (no `record` module), the web suite
    against the unfixed tree, where the component did not exist. Scenarios:
    `features/the-record-tab-shows-the-last-seal.feature`, twelve, each bound.

    Where it says nothing: one shard; Verify is O(history), and past 60 s or
    256 MiB the command line on the box is the way; the cached verdict is per
    console process; a manifest or signing file is judged on the open file,
    but a link in a directory above it is followed, as the node follows it;
    neither launcher mounts the trailryx data directory into
    the console or sets the variable yet; a store written by a newer manifest
    format reads unreadable until the pin moves.)*

55. **The teeth run is split into CI shards that together run every case exactly
    once, and the required check waits for all of them.** `@decided 2026-12-25`:
    split the longest check into parallel parts. In one job the teeth step took
    about 38 of the 40 minutes of `core (rust)` (`@measured` the `ci` run on main
    of 2026-12-24, 260 cases). Now `core (rust)` only sums up the fast checks and
    six teeth shards. `scripts/teeth-shards.tsv` gives each case its shard by the
    seconds it took, keeping cases that share a gate command together; a case it
    does not name goes by its position, so adding a case needs no edit. A case
    lost in the split changes no exit code, and a red part the required check does
    not wait for stops no merge.
    *(gate: `scripts/teeth-shards-cover-every-case.sh`: lists the whole run and
    each shard with `TEETH_LIST=1`, which runs no case, compares them by name,
    reads the shard count from the workflow, and requires `core (rust)` to need
    both parts, run always and require their success. It warns when more than a
    fifth of the cases are not in the map. Eleven cases `teeth-shards: ...` in
    `gates-have-teeth.sh`. Not covered: that branch protection still requires the
    check named `core (rust)`.)*

56. **A saved evidence file is VERIFIED only against a key the operator named.**
    `@decided 2026-12-25`: pass `--signer` to qryx. The public key travels
    inside the file, so with no key named qryx can say only that the file agrees
    with itself; the console read exit 0 as the verdict and printed VERIFIED
    beside qryx's own "not verified: no signer pinned", and qryx 1.3.0, which
    exits 4 there, would have left no file able to pass. VERIFIED now needs a
    named key, exit 0 and qryx's verdict line naming that key; no key named
    reads SIGNER NOT CHECKED; changing the file or the key takes the answer off
    the screen. The operator's paths reach qryx after `--`, never as flags.
    *(test: `verify_evidence_reads_the_exit_code_as_the_verdict`,
    `a_file_checked_against_no_key_is_never_verified`,
    `an_exit_without_the_verdict_on_the_named_key_is_no_pass`,
    `the_named_signer_reaches_qryx`,
    `changing_the_file_or_the_key_takes_the_answer_off_the_screen`.)*
57. **A tool the console runs has an end, and the console runs a bounded number
    of them.** `@decided 2026-12-25`: put a time limit on qryx before the next
    release, then on the other tools. A
    viewer may ask for a scan and types its target, and the client waited for as
    long as qryx ran. `QryxClient` holds the bounds itself, so the Crypto panel,
    the evidence pack and the copilot are all under them: a run is killed at
    `QRYX_TIMEOUT` (five minutes), an answer over 64 MiB is refused, and at most
    `MAX_CONCURRENT_QRYX` runs go at once for the panel and the copilot together
    and two for the evidence packs, the next one refused at once. A run counts
    until its process is gone and its answer is read. Each is an error, never a
    report or a verdict. tokenfuse, idryx, mockryx, verdryx, the cloud CLIs and
    ssh run through the same `genaryx_connectors::bounded::output`, each with a
    limit and a count of its own beside its client, and what a viewer may start
    counts apart from what an admin may; `ip`, `wg` and `hostname` through
    `bounded::system`, limited in time and not counted. A tool is stopped with
    everything it started that stayed in its process group. `clippy.toml` refuses
    `Command::output`, `Command::status` and `Child::wait_with_output` outside
    tests; a `spawn` with a wait of its own is not refused.
    *(gate: `cargo clippy` with `clippy.toml`, one case in
    `scripts/gates-have-teeth.sh`. test: `a_qryx_that_does_not_finish_is_stopped_and_gives_no_verdict`,
    `a_qryx_that_leaves_its_output_open_is_not_waited_for`,
    `a_qryx_answer_with_no_measure_is_refused`,
    `a_long_qryx_answer_arrives_whole`,
    `a_qryx_run_past_the_number_allowed_is_refused_and_starts_nothing`,
    `every_qryx_client_has_the_limit_and_counts_in_one_set`,
    `a_process_that_outlives_its_stop_keeps_its_place`,
    `a_pack_counts_its_qryx_runs_apart_from_the_scans`,
    `a_tool_that_does_not_finish_is_stopped_whoever_runs_it`,
    `a_stopped_tool_takes_what_it_started_with_it`,
    `an_idryx_that_does_not_finish_is_named_as_such`,
    `a_cloud_cli_that_does_not_finish_is_named_as_such`,
    `a_verdryx_run_past_the_number_allowed_is_refused_by_name`,
    `a_pack_counts_its_export_apart_from_the_copilots_reads`,
    `the_reachability_check_counts_apart_from_the_other_ssh_runs`,
    `a_proof_tool_that_leaves_its_output_open_is_not_waited_for`. Not covered: the
    count is not per person, so one viewer can keep the others waiting for up to
    five minutes at a time.)*

## Decisions that have no gate yet

This list is debt, and it is here to stay visible rather than to be tidy.
**No invariant is now held by this file alone.** Every one of the eight carries
a gate or a test, and the ones that are partial say in their own marker which
half is held and which is not. That is the useful state, not a clean one: a
marker reading "partly gated" with the unheld half spelled out is worth more
than a green tick over a claim nobody checked.

**Invariants 3 and 4** were the last two held by prose, and both turned out to
be false about our own code when somebody finally went to check, which is the
argument for gates in one line:

- The console was appending its `console_command` lines into `tokenfuse.ndjson`
  and `qryx.ndjson`, two products' own files. Each product seeds its SPEC 6.5
  chain from the file tail once when it opens the file and advances it in
  memory, so a console line landing in between made that product's next event
  name a predecessor that was no longer the one on disk. Deterministic, not a
  race, and invisible: every line still conformed on its own. The console now
  writes `console.ndjson`.
- `recentEvents.ts` answered ANY thrown error with the `mockData.ts` fixture
  stream, so a console pointed at a box that had stopped answering showed
  fabricated agents, severities and timestamps. The mitigation was a label in
  a status bar, which is not a mitigation when the ROWS are the claim.

Two smaller things went the same way and are worth recording as the same
class. `crates/web/src/roles.rs` said "a test asserts the classified set equals
the live dispatch set, so a new command cannot be added without being placed";
the test compared two hand-maintained lists that both lived in `roles.rs`, so
a command added to `dispatch.rs` and to neither list passed. It reads
`dispatch.rs` itself now. And `scripts/no-cloud-credentials.sh` enumerated AWS,
GCP, Azure, IBM and OpenStack credential names and no Hetzner term at all,
while this console ships a Hetzner inventory connector: a
`std::env::var("HCLOUD_TOKEN")` in `crates/` passed the gate cleanly.

The pattern in all four: the claim was written when it was true of the
intent, and nothing ever ran it against the code.

**Invariants 5 and 6 are now `scripts/web-only-and-unpriced.sh`, and writing it
found invariant 6 being violated rather than merely unenforced.**

The estate-wide removal of paid language took out the sender and left the
receiver. TokenFuse stopped emitting `plan_required` in its PR #142 on
2026-07-27; this console still carried an `UpsellBanner` component rendering
the word "upgrade" and a purchase URL, wired into two views, for a message no
current Cloud sends. In a public repository, anyone reading the source
concluded there was a paid tier.

The component is gone and `plan_required` now routes through the ordinary
error banner like every other kind. The variant is still PARSED, so a console
pointed at an older Cloud reports the refusal honestly instead of going blank;
what it no longer does is ask anybody to buy something.

Four present-tense references to the deleted shells went with it, including one
calling this browser build "this desktop build". References in the past tense,
recording that the shells existed and were removed, are left alone: that is
history, and it is worth keeping.

**Invariant 1** is now `scripts/no-cloud-credentials.sh`, and it came out
stricter than the note that asked for it. That note wanted credentials confined
to `connectors`; in fact no crate reads one at all, and none needs to, because
`cloud_cli.rs` spawns the operator's already-authenticated CLI. So the check
forbids reading one ANYWHERE rather than policing where it may live, which is a
line that cannot be argued down one crate at a time.

It also forbids declaring a provider SDK. That is the way this invariant would
actually be lost: not by somebody deciding to store keys, but by an operator
without the CLI installed, and an SDK looking pragmatic. Verified by breaking
both ways.

Invariants 2, 3 and 4 are the ones that most deserve tests rather than greps,
and invariant 4 in particular is the kind of promise that erodes one placeholder
at a time.

**Invariant 2** got those tests on 2026-08-05, and writing them found the
ceremony's two ends unguarded rather than merely untested: an enrolled passkey
could not be removed at all (a lost authenticator locked its owner out of all
five commands with no in-product way back), and a new one could be enrolled on
nothing but a session cookie, which is the exact credential the ceremony
exists to distrust. Both are fixed and held by tests. The third finding stays
visible in the marker: there was no way to make the ceremony mandatory, and
now there is, but it is opt-in, so the invariant is configuration-dependent
until a box sets it.

## Standing rule

An approved architecture decision is **not finished** until it is two things: a
numbered invariant in this file, and a gate in a script if it can be checked
structurally. Until then it is a document, and documents do not stop code.

## Conventions

- **No long dashes** anywhere: not in code, docs, commit messages, or PR
  bodies. Use a comma, a colon, parentheses, or a short hyphen.
- Nothing paid or metered gets enabled without telling the user first and
  getting agreement.
- Do not delete or revoke keys, tokens, or certificates on your own initiative.

## Coverage floor

Total test coverage measured in CI may not fall below the number in `.coverage-floor` (the Rust workspace) and `apps/web/.coverage-floor` (the web UI), and that number may only rise: it was set to the first CI measurement minus one point, and is raised when coverage rises. The goal is 90% (the `# target:` line in that file); the floor is raised towards it, and the job summary prints the total, the slack above the floor and the gap to the target. *(gate: `scripts/coverage-floor.sh check` and `ratchet` in CI; teeth cases in `scripts/gates-have-teeth.sh`)*
