# How this repository was opened

This repository was closed until **2026-07-27** and opened under Apache-2.0
with its history intact. A repository that changes licence owes the reader an
honest note rather than a badge, so here are the three things worth knowing
before you read further.

- **Parts of `docs/` are older than the licence.** Several design documents
  were written under the earlier model and still argue from it. They are left
  as they were written rather than quietly edited, because they record how the
  thing was built and when each decision was made. Read them as history; the
  code is the present tense.
- **The history is here, minus some media files.** Everything up to the flip is
  preserved. Screenshots carrying a pairing QR (a torn-down address and two
  one-time codes that expired in 274 seconds on 2026-07-20) and screen
  recordings from the same session were removed before publication. Nothing
  else was rewritten, and no credential, key or certificate has ever been
  committed here; that was verified across every commit before publication.
- **The licence gate is gone, the ML-DSA verifier is not.** A module that
  always granted and printed a TODO guarded a product nobody sells; it was
  deleted on 2026-07-27. The post-quantum verifier in `crates/signing` stayed:
  Genaryx never signs with ML-DSA, Qryx does, and this crate verifies what Qryx
  signed, which is a capability rather than a licence check.
