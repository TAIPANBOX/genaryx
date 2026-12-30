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
./scripts/invariants-are-indexed.sh  # invariant 58
./scripts/teeth-shards-cover-every-case.sh  # invariant 55
./scripts/gates-have-teeth.sh        # invariant 7; needs a clean tree
```

This list did not exist until 2026-08-09. The four gates above were named only
inside the invariants that own them, and CI ran all four, so there was no one
place a person could read to know what to run.

`readme-numbers.sh` takes minutes because it runs `cargo test --workspace`.

## Invariants

**The text of invariant N is `docs/invariants/N.md`.** Below are only the titles. A title is not the rule: before changing
code, open every invariant the change can touch. Find them by the function, setting or file you are about to change, then
by area below:

```sh
grep -lF 'HCLOUD_TOKEN' docs/invariants/*.md
```

A new rule gets its own file, a line below and a gate or test wherever it can be checked, in the same session (how:
`docs/invariants/README.md`). Long text does not come back into this file: `scripts/invariants-are-indexed.sh` holds its size.
Which invariants are held only in part, and how that was found: `docs/invariants/without-a-gate.md`.

### Boundaries of the product

- 1 The console never stores cloud credentials.
- 4 The console shows the operator's real records, never a mock.
- 5 Web-only, and no cancelled surface returns.
- 6 Nothing here is paid.
- 9 The console accepts every envelope version the contract obliges it to, and refuses a claimed subject by decision rather than by accident.
- 10 The console's durable bus store lands where the console can write, and a store that lands anywhere but the first choice says so.
- 15 Every money value a copilot tool hands to the model is decimal USD under a key that says so, never a bare micro-USD integer.

### Ceremony, passkeys, sign-in and roles

- 2 A sensitive command requires a per-action ceremony.
- 3 Every privileged action is journaled into a verified hash chain.
- 11 A key the IdP removed stays trusted until a refresh SUCCEEDS, and the console's IdP sign-in no longer depends on a static JWKS alone.
- 23 An operator set while the console runs signs in at the next attempt, with no restart, and an operator already held is not read again.
- 31 A sensitive command, a passkey enrolment and a passkey removal each need a passkey that verified the person, and the commands that need that ceremony are one column of the command table.
- 32 Password sign-in is throttled per account and per client address, every response carries the security headers, and the session cookie is Secure whenever the console's origin is https.
- 34 The passkey ceremony is required by default, and the software-signed fallback is an explicit choice that the console announces.

### Commands that change another plane

- 12 Cutting an agent's or a user's delegated authority is the same class of act as a kill: admin-only, ceremony-gated, one journal entry per attempt.
- 22 Closing a retained reservation is a person's act: admin, passkey, a token the gateway verifies, and one journal entry per attempt.
- 26 The Money panel shows each business unit against its central month cap, and a cap is changed only by an admin, after a fresh passkey assertion, with a reason.
- 33 Stopping an agent is one console action, and so is letting it back; a step that fails is shown and recorded and the action is never reported as done.
- 47 "Always allow" on a held approval is a standing grant: the same policy `./install.sh agent-allow` writes, behind the same ceremony as a grant, and a one-time grant stays the default button.
- 50 No control on the console does nothing and says nothing: every command the console sends is one genaryx-web handles, or one marked on purpose as answered only by the mock preview, and a box never sends the second kind.

### Approvals and held calls

- 35 A decision on an approval is made by a person only with a statement the console signs after a passkey assertion confirmed it, and a decision that cannot carry one is refused.
- 46 A person's grant reaches the agent when it repeats the call, and the raw token is drawn only when a person asks for it; where wardryx keeps no grant the token is shown once; either way it lives in one answer and in one component's memory.
- 48 A person deciding a held call reads its arguments from the preview wardryx sealed for this console, and the decision names what they read.
- 49 A closed hold reads as how it was closed, and no outcome wardryx closes by itself reads as a refusal by a person.
- 62 The address of an approval opens its row and decides nothing.

### Felyx, the console's copilot

- 13 Felyx's own model calls carry an agent identity, so a TokenFuse gateway enforcing policy can govern the console's own AI instead of refusing it.
- 14 The residency gate accepts a HOSTNAME only when it can prove every address that name resolves to is local, and only for a hostname the operator explicitly named, and that proof is re-run at connection time, not only once when the provider is built.
- 16 Felyx states a budget only when a tool returned it.
- 20 Felyx counts a reasoning model's output the way the provider bills it.
- 24 Felyx presents a gateway client key of its own when the operator gives it one, and shows that key nowhere.
- 28 The console and Felyx name only the models a run is known to have used.
- 38 Felyx points only at what a tool returned in the same answer, and a plane's text reaches the model as data and changes nothing it does.
- 39 Felyx reads the case file the console assembled, not a tool loop, and what it says rests on that case alone.

### Money, runs and posture on screen

- 8 A number this console prints is about the question, or it says which part of the question it could not reach.
- 17 The Money panel's runs table shows every run budget the Cloud holds, and a budget it could not read is never shown as "no budget".
- 19 An identity refusal is filed under the key that made the call, never under the agent it claimed.
- 25 The runs table shows how the gateway decided each run, and a field the Cloud does not report is never shown as zero.
- 27 The Overview shows a gateway that stopped reporting.
- 29 The Posture view shows the switches the gateway runs with, as the gateway reports them, and never a secret.
- 30 A refused client key and a PII finding read as what they are, and both are optional.

### Cases, proofs and remedies

- 36 The console reads the Keyryx witness's findings through a stream it tails read only, beside its events directory, and a high finding is an incident with no code of its own per type.
- 37 A case for an incident is assembled with no model, names what is missing, and ties every statement to a plane, a row and a digest.
- 40 A candidate policy is proved against the decisions already taken, in both halves, by `wardryx replay`, and a proof that could not be made is never a proof of nothing.
- 41 A candidate budget is replayed over the calls already made by `tokenfuse backtest`, in both halves, and a proof that could not be made is never a proof of nothing.
- 42 A case is sealed as one canonical document, and the digest of that document is the target of a line in the console's own chain.
- 43 The loop is scored against incidents whose cause is known, on three questions, and a cause is judged on what the answer names.
- 44 A remedy is a typed value that is checked, proved where a proof exists, and routed to a person, and nothing here applies it.
- 56 A saved evidence file is VERIFIED only against a key the operator named.
- 61 An agent's risk level is the one idryx gave, and a missing level never reads as an all-clear.
- 60 Who an identity acts for is drawn one chain per source, and no arrow stands where no source reported that order.
- 59 A run's cost shows an estimate as an estimate, and never draws a component the gateway did not give.
- 57 A tool the console runs has an end, and the console runs a bounded number of them.

### Assure tabs: notifications, keys, record

- 51 The Notifications tab shows what heraldyx recorded sending, and to whom, read-only from heraldyx's own journal, and it never shows "nothing was sent" for a box that could not look.
- 53 The Keys tab shows what Keyryx custody holds and what its witness last signed, read-only, and the console holds no way to change a key.
- 54 The Record tab shows what Trailryx sealed and whether the current root carries a signature, read from the node's own files with the node's own decoder, and "verified" is only what `trailryx-verify` said about a pack made on request.

### Tests, gates and releases

- 7 A check must be able to tell "did not fail" from "did not run", and every gate here has been made to fail on purpose to prove it can.
- 18 Each crate's integration tests link into one test binary.
- 21 No tracked file quotes the owner or names him as the one who said, asked or decided something.
- 45 A check says what the text holds, not which of a writer and its reader finished first.
- 52 The console is released from this repository: a `v*` tag on `main` publishes one signed image, and nothing else ever publishes, signs or releases it.
- 55 The teeth run is split into CI shards that together run every case exactly once, and the required check waits for all of them.
- 58 `CLAUDE.md` carries every invariant by number and title, and the text lives in one file per invariant.


## Standing rule

An approved architecture decision is **not finished** until it is two things: a
numbered invariant in `docs/invariants/`, listed above, and a gate in a script if it can be checked
structurally. Until then it is a document, and documents do not stop code.

## Conventions

- **No long dashes** anywhere: not in code, docs, commit messages, or PR
  bodies. Use a comma, a colon, parentheses, or a short hyphen.
- Nothing paid or metered gets enabled without telling the user first and
  getting agreement.
- Do not delete or revoke keys, tokens, or certificates on your own initiative.

## Coverage floor

Total test coverage measured in CI may not fall below the number in `.coverage-floor` (the Rust workspace) and `apps/web/.coverage-floor` (the web UI), and that number may only rise: it was set to the first CI measurement minus one point, and is raised when coverage rises. The goal is 90% (the `# target:` line in that file); the floor is raised towards it, and the job summary prints the total, the slack above the floor and the gap to the target. *(gate: `scripts/coverage-floor.sh check` and `ratchet` in CI; teeth cases in `scripts/gates-have-teeth.sh`)*
