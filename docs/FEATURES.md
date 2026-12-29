# What the console does, feature by feature

In the order it was built, each with its date and the invariant in [CLAUDE.md](../CLAUDE.md) that holds it.

- **Phases 0-4: the console itself.** One shared Rust core (`genaryx-core`:
  ingest, store, reducers, commands, signing ceremonies, alerts, evidence,
  ToolRunner, MCP), environment connectors (FS, SSH, Cloud SSE, cloud
  inventory), and **every tab redesigned** (shared dash kit + FreshBadge).
  Phase-4 live exit gate **passed 2026-07-18**: the console raised its own
  WireGuard tunnel from the Remote panel to a Hetzner box whose control plane
  was closed to the internet (ufw), and sent a hardware-signed ES256 kill
  through it. The `set_addr` netmask bug on the WG data path was found and
  fixed live.
- **Felyx (D13).** The in-console AI copilot (`genaryx-copilot`): **read +
  propose, never act**. C0 read-only triage, C1 explanation, C2
  propose-and-confirm (every action still goes through the signed ceremony).
  Provider-agnostic, local/BYO model, residency-gated; validated against a
  real cloud model with bounded tool output, and, measured 2026-09-27 on a
  three-node cluster, against a governed stack's own TokenFuse gateway with
  its policy hook in enforce mode (console v1.1.14, Anthropic Haiku 4.5):
  Felyx answered money, incident, identity-alert and approval-inbox questions
  with figures equal to the control plane's own, proposed a kill on a
  stalled run with a stated confidence and reason, and had that kill refused
  without a passkey; lowering its run budget then had the next question
  refused before it reached the provider. The residency gate accepts a
  literal loopback or private address outright, and, since 2026-09-27
  (invariant 14), a HOSTNAME too when the operator names it in
  `GENARYX_COPILOT_LOCAL_HOSTNAMES` and it resolves to nothing but local
  addresses, checked again on every connection rather than only once at
  startup, so a Kubernetes Service name or a Compose service name
  (`tokenfuse-gateway`, not its ClusterIP) can satisfy the gate without
  opening it to every destination the way `GENARYX_COPILOT_ALLOW_REMOTE`
  does. Both launchers now set `GENARYX_COPILOT_LOCAL_HOSTNAMES` to
  `tokenfuse-gateway` (stack-single since v1.1.12, stack-k8s since v1.1.18)
  and neither sets `GENARYX_COPILOT_ALLOW_REMOTE`; the run measured above
  predates that and patched one console by hand, pointing it at the
  gateway's ClusterIP. Since 2026-10-05 (invariant 16) Felyx reads budgets
  from a `budgets` tool, the control plane's own run budgets joined with each
  run's spend plus unit budgets with month-to-date spend, instead of
  inferring them from `alerts`, which lists a run only once it is near or
  over its limit. A draft answer that states a run's budget no tool
  returned, or calls a budgeted run unbudgeted, is sent back once for
  revision, and a statement that survives reaches the operator with a note
  naming it. The check also covers over claims: a run called over budget
  that the tools returned under its budget, or an agent named as over budget
  when none of its runs is at or over, is sent back the same way, and the
  revision request asks for a fresh answer rather than an apology. Since
  2026-11-04 (invariant 38) every id and dollar amount in an answer must be
  one a tool returned in that same answer: a statement with nothing behind it
  goes back once and is then taken out and named, an explanation through an
  invented id is withheld whole, and a card needs a target a tool returned.
  Text from events, logs, incident messages and memory reaches the model
  wrapped and escaped, as data; an instruction inside it never yields the card
  it asks for, and an answer that rests on such text says so in its metadata.
  Held by tests whose scripted model obeys the text. Since 2026-10-13
  (invariant 24) Felyx can present a gateway client key of its
  own: `GENARYX_COPILOT_FUSE_KEY_REF` (`env:<NAME>` or `file:<path>`, like
  the provider key's reference) names it, Felyx sends it as `x-fuse-key`,
  and a TokenFuse gateway with client keys on admits its questions instead
  of answering 401. Left empty, nothing is sent; the key appears in no log,
  error message or debug line, and a gateway that echoes it back has it
  replaced by a marker before the operator sees the refusal.
- **The web shell** (`genaryx-web` + `genaryx-api`). `genaryx-api` holds the
  command layer the browser console calls, so every privileged action goes
  through one chokepoint. Operator auth is one account per box, Argon2id,
  password via stdin; **loopback / tunnel bind by default** (a wildcard bind
  works but warns). Environments resolve from `taipan up` descriptors;
  `genaryx-web doctor` explains empty panels. Proven against the live Hetzner
  stack over HTTP: all eight planes ready, a real drill fired end to end, SSE
  streaming. See [docs/WEB-SHELL.md](WEB-SHELL.md).
- **Provisioning.** Box-side WireGuard provisioner for the D11 console
  channel; the box **issues a ready device config**, the operator never
  assembles one by hand (`provisioning/`).
- **Multicloud remote (2026-07-22).** Provider-agnostic Remote panel, cloud
  inventory connectors (read-only, official-CLI ToolRunner), and the
  interactive console preview (PR #4). The WG console channel was already
  provider-agnostic.
- **Live campaign, epoch e01 (frozen 2026-07-20).** The whole open stack under
  Genaryx on a real Hetzner box, fictional tier-1 bank `meridian.example`:
  **$4,671.02 spend / 9,501 runs / 37,596 calls / 15 runaway runs killed /
  180 incidents / $3,131.82 governed savings / 29 identities, 43 alerts.**
  e01 is the citation epoch for the articles, briefs and explainer; the site's
  enterprise gallery separately shows a 2026-07-22 run. Records, shots,
  runbook and open items live in [`live-campaign/`](../live-campaign/)
  (`VERIFICATION-LOG.md`, `shots/2026-07-20/MANIFEST.md`, `OPEN-WORK.md`).
- **The "new agent" onboarding wizard (D15/B2).** One
  form generates the four artifacts registering an agent takes (Passport
  JSON, a minted `TOKENFUSE_CLIENT_KEYS` entry, an identity-map fragment for
  open TokenFuse's docs/20 map, a Wardryx policy stub, plus a Terraform
  alternative) and lists what is already provisioned. Propose-only by design:
  the operator commits everything themselves; the one convenience write is
  the passport file into the local staging dir (`~/.taipan/passports/`), and
  the minted secret is shown once, never persisted. `crates/api/src/onboard`
  + an Onboard view in the web shell; design in
  [`docs/ONBOARD.md`](ONBOARD.md).
- **Console IdP login and roles (D15/B3 part 1).** `genaryx-web` verifies a
  customer's own OIDC ID-tokens, offline by default (a static JWKS, never
  fetched) or, with `GENARYX_WEB_OIDC_JWKS_URL` set, against a JWKS the
  console fetches and caches itself so an IdP key rotation does not lock
  operators out (CLAUDE.md invariant 11) - alongside the existing local
  account either way. Three roles (`viewer`, `approver`, `admin`) gate every
  privileged command at the chokepoint before it dispatches, and a
  web-originated mutation now names the signed-in person in the audit trail
  instead of the box's OS account. The local account stays the break-glass
  admin. Design and the honest limits in
  [`docs/CONSOLE-IDP.md`](CONSOLE-IDP.md).
- **The approver reads the call before deciding it.** A held call's
  arguments reach the inbox as the preview wardryx built from the bytes the
  grant is bound to, with secrets and personal data hidden by its fixed rules
  and sealed to this console's preview key (`GENARYX_PREVIEW_KEY_FILE`; make
  one with `genaryx-web preview-key --out <file>` and give wardryx the printed
  recipient as `WARDRYX_PREVIEW_RECIPIENT`). Show arguments opens it; Grant
  waits until it is open, and the signed approver statement names the call and
  the preview the person read. A call whose arguments could not be shown is
  granted with a button that says Grant unseen, and the record says so. The
  preview is shown as text only, framed as data from the agent, and is kept
  nowhere: no journal line, no browser storage, never Felyx (CLAUDE.md
  invariant 48).
- **A person's approval reaches the agent.** Granting a held call shows the
  raw `approval_token` once, with a copy button, the header it goes in
  (`x-fuse-approval-token`), the expiry countdown and a plain line: it allows
  one call, bound to that call, and it cannot be shown again. The agent retries
  the call with that header. The panel is scrolled into view and takes the
  focus, and a notice fixed to the window says a token is on screen for as long
  as one is alive. The token lives in that one answer and in the memory of the
  view that shows it, so leaving the view or reloading the page drops it, and
  until it is copied the console asks first; it reaches no log, no bus, no audit
  trail, no Felyx, no store and no URL
  (CLAUDE.md invariant 46, `scripts/approval-token-stays-in-memory.sh`). Each
  row of the inbox shows the reason for the hold and the target of the tool, and
  says so where wardryx sends no arguments or the arguments were truncated.
- **Always allow, when a person keeps saying yes.** A call held because nothing
  grants the tool offers "Always allow" beside Grant and Deny, which writes the
  same `grant_tool` policy `./install.sh agent-allow` writes in stack-single:
  one policy per agent, in force with no restart, on the record, and taken back
  with `agent-deny`. Grant stays the default answer. It asks for the same
  passkey ceremony and the `admin` role, because it outlives the call, and the
  command reads the agent and the tool from wardryx's record of the hold, not
  from the browser. An agent id with no trust domain has the button off, with a
  line saying why. The inbox offers it in a row of its own once one agent has
  been granted one tool three times (CLAUDE.md invariant 47).
- **A grant that applies itself at the retry.** Where wardryx keeps a grant, the
  console draws no token: it says the agent's next repeat of the same call passes
  once and until when, follows the grant's state from wardryx's list, hands the
  token over only when a person asks, and can take a waiting grant back
  (CLAUDE.md invariant 46).
- **Per-action WebAuthn ceremony (D15/B3 part 2).** The twelve privileged
  commands (`money_kill_run`, `money_set_budget`, `policy_decide_approval`,
  `policy_grant_tool`, `policy_cancel_grant`, `remote_operator_wg_config`, `remote_operator_wg_revoke`,
  `delegation_revoke`, `money_close_retained`, `money_set_unit_budget`,
  `agent_stop`, `agent_lift`)
  additionally require a fresh, per-action passkey
  assertion once the operator has enrolled one: a challenge minted for that
  exact command and its arguments,
  verified server-side (ES256, attestation "none", no `webauthn-rs`/OpenSSL
  dependency), and the assertion's algorithm and credential id journaled into
  the same `CommandRecord` the action already writes
  (`sig_alg=webauthn-es256`, `sig_fpr=<credential id>`). An operator with no
  enrolled passkey is refused until one is enrolled (the default). The
  software-signed trial fallback runs the command on the session alone and
  journals it so, but only when the box sets `GENARYX_WEB_ALLOW_SOFTWARE_CEREMONY=1`. Enrolling and removing a passkey each need a
  factor the session does not carry: the operator password for the first
  enrollment and the last removal, an assertion from an enrolled key for
  everything between. Frontend (`lib/webauthn.ts`, the passkey panel in the
  session area) and server (`crates/web/src/webauthn.rs`) both built; design
  in [`docs/CONSOLE-IDP.md`](CONSOLE-IDP.md).
- **Delegation revoke (2026-09-24).** `delegation_revoke` cuts a compromised
  agent's or user's delegated authority at vouchryx (`POST /v1/revoke`), the
  same class of act as a kill: admin-only, WebAuthn-ceremony-gated, one
  attempt one journal entry, whatever vouchryx answers. Configured with
  `GENARYX_VOUCHRYX_URL` (vouchryx's own http(s) URL) and
  `GENARYX_VOUCHRYX_REVOKE_KEY_FILE` (a path; its trimmed content is the
  bearer key, read once at startup, never logged); both unset is a normal
  "not configured" box, one set without the other refuses to start. A
  refused, not-durable, or unreachable answer from vouchryx is reported as
  itself, never as success. `crates/api/src/delegation` + a "Revoke
  delegation" button on the agent detail card in the web shell.
- **Stop agent and Lift ban (2026-10-18, invariant 33).** One action stops an
  agent everywhere: after the passkey ceremony, `agent_stop` asks vouchryx
  for a ban (`POST /v1/revoke` with `ban: true`), so the tokens the agent
  holds die at every door that polls the revocation list and no new one is
  issued, then kills each of the agent's open runs on the Cloud, and writes
  every step into the console's chain. Only an answer confirming both the
  revocation and the ban counts as a ban, a run counts as killed only when
  the Cloud names it back, and a stop with any failed step is shown as not
  stopped with that step. `agent_lift` lifts the ban the same way. Buttons
  on Agent 360 and the agent card, next to Revoke delegation.
- **Closing a retained reservation (D8, 2026-10-12, invariant 22).** The
  Money panel lists the reservations the TokenFuse gateway holds after a call
  whose outcome it never learned (`money_list_retained`, the gateway's
  `GET /v1/retained` with the gateway admin key) and closes one with
  evidence: observed (the cost an invoice line or the provider's usage
  shows, in micro-USD) or no-charge. `money_close_retained` is admin-only and
  needs a fresh passkey assertion; only then does the console generate the
  operation id, mint a two-minute token bound to that reservation and its
  revision, and post `POST /v1/retained/close` with the token in
  `x-fuse-closure-token`. Configured with `GENARYX_CLOSURE_SECRET_FILE` (a
  path; its trimmed content is the secret the gateway reads from
  `TOKENFUSE_CLOSURE_SECRET`): unset answers "not configured", and a secret
  under 32 bytes refuses to start. Every attempt is journaled into the
  console's chain with who made it and what the gateway answered. Felyx
  cannot sign. Verified against a stub gateway and the token test vector
  shared with TokenFuse.
- **A run opens into its cost by component (invariant 59).** "Cost" on a row of
  the runs table reads `tokenfuse run-cost --json` over the gateway's call trace
  (`money_run_cost`): input, cache reads and writes, output, unmetered calls and
  guardrail charges, and beside them the gateway's estimate of what tool results
  took, labelled "estimate" and in no total, with new and resent tokens by step.
  It needs `TOKENFUSE_DATA_DIR`, a `tokenfuse` 1.38.0 or later on `PATH`, and the
  gateway's `TOKENFUSE_PRICE_BOOK` when it runs with one. Compute and memory are
  not in it.
- **Money runs table reads the Cloud's budgets (2026-10-05, invariant 17).**
  The table takes each run's budget from the Cloud's `GET /v1/budgets`, not
  from `alerts`, which lists a run only once it is near or over its limit, so
  a budgeted run that is still under that threshold shows its cap instead of
  "no cap". When the budget map cannot be read the runs are still listed, the
  board shows "cap unknown" rather than "no cap", and the runs export carries a
  `budgets_read` column beside `budget_usd` saying which of the two an empty
  cell means. Verified against a stub Cloud carrying the forge figures
  (`crates/api/tests/it/money_runs_budgets_test.rs`); invariant 17 records no run
  against a live console yet.
- **Money runs table shows how the gateway decided each run (2026-10-14,
  invariant 25).** TokenFuse Cloud v1.8.0 reports, on every `GET /v1/runs`
  row, the calls the gateway refused and the decision of the latest call, the
  calls it charged at the fallback rate because its price book had no row for
  the model, the calls from a gateway that named no price basis, the calls it
  forwarded under identity warn, and (since v1.2.0) the site that pushed the
  run. The runs board now prints them: a run whose latest call was refused
  reads `refused · budget` (or `taint`, `loop`, `identity`, `unit cap`...)
  instead of `live`, with the raw reason, its time and the identity reason in
  the hover; `N refused` sits under the call count; `fallback ×N`,
  `no basis ×N` and `id warn ×N` pills sit beside the status; the site is on
  the run's meta line. Incident 360's "What the whole run cost" says the same
  in one sentence, and the runs export appends eight columns (`site`,
  `blocked`, `last_decision`, `last_decision_at`, `fallback_calls`,
  `basis_unreported_calls`, `identity_warned`, `last_identity_reason`). A
  Cloud older than those fields leaves them empty: the board says the Cloud
  does not report refusals, and never prints a zero for a count nobody made.
  Verified against a stub Cloud carrying the forge figures of 2026-10-14
  (`crates/api/tests/it/money_runs_status_test.rs`).
- **Unit month caps (2026-10-14, invariant 26).** A Money section lists every
  business unit with its central month cap, what it has spent this UTC month,
  its calls, and where it stands: `over cap` (the gateways refuse its next
  call with `unit_budget_exceeded`; a zero cap refuses every call),
  `near cap` at 80%, `under cap`, `no central cap`, `cap unknown` when the
  Cloud's cap map could not be read (never shown as none), `spend unknown`
  when a cap is set and the Cloud has no spend for the unit this month. It
  joins the Cloud's `GET /v1/units` and `GET /v1/unit-budgets`
  (`money_units`). An admin can change a unit's cap from the row
  (`money_set_unit_budget`): a break-glass reason, a fresh passkey assertion,
  a device-signed `POST /v1/units/{id}/budget`, one journal entry per
  attempt; every gateway of the org polls the new cap within seconds. A cap
  written only in a gateway's identity map file does not reach the Cloud,
  so it is not shown here, and the Cloud has no route that removes a central
  cap. Verified against a recording stub Cloud with the forge lab's figures
  (`crates/api/tests/it/money_units_test.rs`).
- **Silent gateways (2026-10-14, invariant 27).** The Overview has a
  Gateways section over the Cloud's `GET /v1/gateways`: every site the Cloud
  hears from, when it last heard from it, its calls and spend. A gateway the
  Cloud has not heard from for more than five minutes (no calls and no
  30-second heartbeat) leads the section in red as `silent 47 min`; its runs,
  spend and kills are not moving through the Cloud. A Cloud without the
  route says it cannot show this, never that no gateway stopped. A gateway
  run with heartbeats off reads silent whenever it is idle, and the ages are
  the console's clock against the Cloud's; the section says both. Verified
  against a stub Cloud (`crates/api/tests/it/money_gateways_test.rs`), not
  yet against a live one.
- **A run's model is named for what it is (2026-10-14, invariant 28).** The
  Cloud keeps one model per run, the model of its last call, so the runs
  board and Incident 360 now say `last model claude-haiku-5-5`, with a hover
  saying whether the run used others is not known. When the Cloud reports
  every model a run used, the board shows the last one and `+N`, with each
  model's calls and spend in the hover, and the runs export carries `models`
  and `model_switches`. Felyx's `list_runs` hands the model over as
  `last_model`, its prompt says what that means, and its answer check sends
  back a claim that a run used one model unless the tools listed exactly that
  one: on the forge lab it had answered that an Opus-then-Haiku run "used
  claude-haiku-5-5". Proven against fixtures; no Cloud reports per-run models
  yet.
- **Gateway settings in the Posture view (2026-10-14, invariant 29).** The
  Posture view opens with the switches the gateway runs with (firewall mode,
  PII mode, run budget ceiling, wire, identity check, client keys, policy
  hook and fail mode, cache, router, closure), as the gateway reports them on
  `GET /v1/settings`; a gateway without that route reads "not reported by
  this gateway version", never off. Beside them: the client keys and
  identity map from `GET /v1/keys`, and the price book from
  `GET /v1/price-book` (rows, the operator's overrides and additions, the
  fallback rate, the prompt-length tiers, the model ids charged at the
  fallback). A value under a name that suggests a secret is withheld
  whatever the gateway sends. Verified against a stub gateway
  (`crates/api/tests/it/gateway_posture_test.rs`); no gateway ships the
  settings route yet.
- **A case for an incident (2026-11-04, invariant 37).** Incident 360 has a Case
  section: everything the console can say about an event-row incident, joined
  from reads it already makes and assembled with no model. The event row, the
  run's timeline in time order, the run's spend and gateway decisions, the
  subject's identity record and blast radius from Idryx, the policy status and
  approvals from Wardryx, earlier incidents of the same type, and what Engram
  recalls for that kind. Every fact names its plane, that plane's own row id
  and a digest of the row. A plane that did not answer is a line in the case,
  never a gap, and a question that could not be asked says why. An identity
  refusal is filed under its key, so nothing is asked about the agent it
  claimed. Text from events and memory is shown as data. Read with
  `case_file`, a viewer read; the demo shows one on invented rows.
- **A policy proof (2026-11-04, invariant 40).** `policy_proof` runs `wardryx
  replay` over the decisions already recorded against a candidate policy an
  operator wrote, and says both halves: whether the candidate would have stopped
  the incident, and how many other decisions it would have tightened, loosened or
  reclassified. What wardryx could not replay (not archived, unreadable,
  diverged, the approval rows) is shown by name and never folded into a count; a
  diverged replay, and one in which nothing could be replayed at all, is marked
  as one that does not answer for the incident. A proof that could
  not be made, for want of the archive, the binary or a run, or because the
  report does not add up, is an error that says so. At most two proofs run at
  once; a full house is a `busy` answer at once, never a queue. It applies nothing.
- **A budget proof (2026-11-04, invariant 41).** `budget_proof` runs `tokenfuse
  backtest` over the calls the gateway recorded against a candidate budget per
  run, budget per call or step limit, and says both halves: whether the
  candidate would have blocked a call of the incident's own run (the run is
  copied out of the trace and replayed alone, so the verdict is the engine's),
  and what it would have blocked and saved everywhere else. The amount is handed
  to the CLI as text it reads back exactly, since its own reading drops a
  micro-dollar for about 1.2% of amounts; its output is only believed when it
  echoes the candidate asked for and adds up; a run the trace does not hold, a
  child that timed out and a report that disagrees with the copy are each an
  error that says so. At most two proofs of any kind run at once. It applies
  nothing.
- **A sealed case (2026-11-04, invariant 42).** `case_seal` closes a case: the
  console assembles it again, asks again for the proofs the operator named, takes
  the operator's decision and note, and writes one document in the canonical form
  RFC 8785 fixes, so another implementation can reproduce its bytes. The sha256 of
  those bytes is the target of one `console.case_close` line in the console's own
  chain, and a private file is named by it. A seal that cannot be journaled
  stores nothing; a proof that could not be made is sealed as that; a stored pack
  is handed back by `case_pack` only if it still hashes to its name. Sealing
  changes nothing in any plane.
- **A bench for the loop (2026-11-04, invariant 43).** Incidents whose cause is
  known, with the cause hidden from the packet, are put to the real Felyx loop and
  scored on three questions modelled on the costcrew bench: did the answer NAME the
  true cause (two causes named is none), does every id it cites exist, and does the
  remedy that follows from the named cause stop the replay of the incident's
  recorded history. CI runs scripted models (one that reads the case, one that
  names another cause, one that cites a run nobody holds, one that names nothing);
  the same incidents can be put to a real model through an endpoint named by the
  environment.
- **Typed remedies (2026-11-04, invariant 44).** `remedy_check` takes an incident
  and one of four typed remedies (a policy candidate, a budget or step limit, a
  stop of an agent, a revocation of a delegation) and says whether it fits the
  incident's class, proves it with the policy or budget proof where one exists,
  names the Mockryx drill that rehearses the failure and whether this box has it,
  and names the ceremony command a person would apply it with. A stop or a
  revocation has no proof and says so. An identity refusal is offered no remedy,
  since it is filed under the key that made the call. It proves, names and
  routes, and applies nothing.
- **Felyx reads the case (2026-11-04, invariant 39).** On an incident with an
  event row, Incident 360 has an "Ask Felyx to read this case" button. Felyx is
  handed the case file (invariant 37) and no tool: it cannot look anything else
  up, a tool it asks for is refused, and what it says may cite only ids the case
  holds. The case reaches it with the console's own words plain and every string
  a plane wrote fenced as data; a chain that names a run, approval or incident
  the case does not hold is withheld, and a plane the case says did not answer
  is a gap the answer must name. It proposes nothing and applies nothing. The
  demo shows a reading of the demo case.
- **Refused client keys and PII findings (2026-10-14, invariant 30).** When
  TokenFuse reports a call refused for its client key (an `identity_mismatch`
  with `reason: missing_key` or `unknown_key`), the incident centre reads it
  as "client key refused: none presented" or "unknown key", naming the
  claimed agent, the key's fingerprint (never the key) and how many more the
  gateway's rate limit held back; two unknown keys are two incidents. A PII
  finding the gateway forwarded in shadow mode (`dlp_shadow`) reaches the
  Anomalies tab as "personal data found (shadow)" with its kinds and counts,
  a run with such calls carries a `pii ×N` pill, and the Overview's model
  calls tile says how many calls carried personal data, by kind. All of it is
  optional: a gateway or Cloud older than these changes reports none of it,
  and the console then says nothing about it rather than zero.

## Being written to, not just watched

Email alerts are built, in [heraldyx](https://github.com/TAIPANBOX/heraldyx),
a separate process beside this console on the same box: it reads the shared
event log, decides which events are worth a human's evening, and mails them.

This console's half is the other end of the one link that mail carries. It is
a coordinate, never a control: following it opens the panel that shows the
event, and the action still happens here, behind a sign-in and, for anything
destructive, a passkey. A link that ACTS would be an unauthenticated capability
held by whoever forwards the message, and mail gateways prefetch links.

What heraldyx sent, and to whom, is the Notifications tab (Assure). heraldyx
writes one hash-chained record per message to its own journal, `sent.ndjson`,
on its own volume; mount that volume read-only and name the file in
`GENARYX_HERALDYX_SENT`, and the tab lists each message (who was written to,
what about, which transport, accepted or refused and why) and checks the
chain the way `heraldyx --journal` does. "Accepted" means a mail server took
it, not that it reached a mailbox. The tab reads the newest 4 MiB of the file,
never follows a link, and sends nothing. A box that names no journal, a
journal that cannot be read, and an empty journal are three different
answers. stack-single mounts the journal
read-only and names it there.

What Keyryx custody holds is the Keys tab (Assure): each key name with its
active and next key, when the next activates and when the name last rotated,
custody's alarms, the full inventory, and the witness's latest signed tree
head. It reads custody's `GET /v1/state` and `GET /v1/keys` where
`GENARYX_KEYRYX_URL` names custody, and `GET /v1/witness/head` where
`GENARYX_KEYRYX_WITNESS_URL` names the witness, with no credential. It has no
control: rotating or revoking a key is custody's own command line on the box.

What Trailryx sealed is the Record tab (Assure): the segments and records, the
last segment, the store root computed with Trailryx's own decoder, and whether
a Keyryx signature for that root is on file or queued. Name the node's data
directory in `GENARYX_TRAILRYX_DATA_DIR`. Verify, the tab's one control, packs
the record with `trailryx-node read --pack` and runs `trailryx-verify` on it;
"verified" is only what that said, and a check that could not be made is
never a verdict.
