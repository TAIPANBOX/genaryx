# Genaryx

[![ci](https://github.com/TAIPANBOX/genaryx/actions/workflows/ci.yml/badge.svg)](https://github.com/TAIPANBOX/genaryx/actions/workflows/ci.yml)
![tests](https://img.shields.io/badge/tests-1952-brightgreen.svg)
[![release](https://img.shields.io/github/v/release/TAIPANBOX/genaryx)](https://github.com/TAIPANBOX/genaryx/releases)
[![license](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

**The control room for a fleet of AI agents.** What they spend, what they were
allowed or refused, who they are, and the button that stops one, in a single
browser window served from your own infrastructure.

<table>
<tr>
<td width="50%"><img src="assets/console-overview.png" alt="Genaryx Overview tab: fleet AI spend with governed savings, active runs, open incidents, spend by agent, and a live incident centre"></td>
<td width="50%"><img src="assets/console-money.png" alt="Genaryx Money tab: every run with spend against its cap, killed and over-cap states, replay, cap and kill actions, and the governed-savings breakdown"></td>
</tr>
<tr>
<td><sub><b>Overview</b> - the whole fleet in one screen: what it costs, what governance recovered, what is still open.</sub></td>
<td><sub><b>Money</b> - per-run spend against its cap, with Replay, Cap and Kill on the row.</sub></td>
</tr>
<tr>
<td><img src="assets/console-policy.png" alt="Genaryx Policy tab: Wardryx decisions with allow, deny and hold outcomes and the approvals queue"></td>
<td><img src="assets/console-graph.png" alt="Genaryx Graph tab: the identity graph built by Idryx, 42 agents and 20 users across 61 links, laid out by event volume"></td>
</tr>
<tr>
<td><sub><b>Policy</b> - the Wardryx decision stream and the approvals a hold is waiting on.</sub></td>
<td><sub><b>Graph</b> - the Idryx identity graph: 42 agents, 20 users, 61 links, sized by event volume.</sub></td>
</tr>
</table>

These frames are the demo build on simulated data. Click through the same one at
[**it-rat.com/demo**](https://it-rat.com/demo/).

## Try it

**Just the console**, to look around. No stack is needed: with nothing connected,
the event bus tab plays an invented feed and says so.

```sh
docker run -d --name genaryx -p 127.0.0.1:7420:7420 -v genaryx:/var/lib/stack \
  ghcr.io/taipanbox/genaryx:v0.4.0
echo 'a-long-passphrase' | docker exec -i genaryx genaryx-web set-password --username ops
```

Then open <http://127.0.0.1:7420> and sign in as `ops`. The password is stored
as an Argon2id hash, on the volume.

**With the whole stack behind it**, on one machine:
[stack-single](https://github.com/TAIPANBOX/stack-single). On Kubernetes:
[stack-k8s](https://github.com/TAIPANBOX/stack-k8s). Both start this console
already connected to every service.

## What it gives you

| | |
|---|---|
| **Money** | spend per run against its cap, unit budgets, what one run cost by component (tokenfuse 1.38.0 or later), and kill, cap and replay on the row ([TokenFuse](https://github.com/TAIPANBOX/tokenfuse)) |
| **Policy** | each allow, deny and hold as it happens, and the queue of calls waiting for a person ([Wardryx](https://github.com/TAIPANBOX/wardryx)) |
| **Identity** | which agent acts for whom, as a graph, with findings and the risk level of each agent (idryx 1.6.0 or later) ([Idryx](https://github.com/TAIPANBOX/idryx)) |
| **Delegation** | revoke a compromised delegation from the console ([Vouchryx](https://github.com/TAIPANBOX/vouchryx)) |
| **Incidents** | one incident with its cause, its case file and a remedy checked before it is applied |
| **Quality, drills, memory** | cost per outcome ([Verdryx](https://github.com/TAIPANBOX/verdryx)), rehearsed attacks ([Mockryx](https://github.com/TAIPANBOX/mockryx)), agent memory ([Engram](https://github.com/TAIPANBOX/engram)) |
| **Assure** | crypto posture ([Qryx](https://github.com/TAIPANBOX/qryx)), key custody ([Keyryx](https://github.com/TAIPANBOX/keyryx)), the sealed record ([Trailryx](https://github.com/TAIPANBOX/trailryx)), the mail that went out ([Heraldyx](https://github.com/TAIPANBOX/heraldyx)) |
| **Felyx** | a copilot that reads all of it, explains and proposes, and holds no key to act |

Every feature with its date and its test: [docs/FEATURES.md](docs/FEATURES.md).

## What it can and cannot do

- **It runs inside your perimeter.** Runs, spend and identities are not sent
  anywhere to be displayed. The console is reached over your own WireGuard
  tunnel, and its default bind is loopback.
- **It never writes another service's store.** It changes things only by asking
  the service that owns them, with a signed or bearer-keyed command.
- **A sensitive command needs a passkey.** Kill, approval, budget and the rest
  are refused to a caller with no enrolled passkey.
- **Its own actions are on the record.** Every action that changes governance state is written as a
  `console_command` event to a hash-chained log beside the agents' own.
- **Felyx proposes, a person confirms.** Local or your own model; nothing remote
  unless you allow it.

<div align="center">

<img src="assets/diagram.svg" alt="Genaryx architecture: the browser console reaches a self-hosted Cloud plane from inside the operator's own WireGuard tunnel, so the control plane never faces the internet; kills and budget changes land fleet-wide, and Felyx reads and proposes with no signing key" width="960">

<sub>The console as its room on <a href="https://it-rat.com/genaryx.html">it-rat.com</a> draws it: the
control plane never faces the internet, and Felyx holds no signing key.</sub>

<img src="docs/console.svg" alt="genaryx console: it reads each plane the way that plane exposes itself, writes only signed or bearer-keyed commands, with a passkey confirming a sensitive one wherever the operator has enrolled one, emits its own console_command onto the shared bus, and groups twenty-three tabs by how an operator works" width="960">

<sub>How the console is put together. How it sits among the other services:
<a href="docs/STACK.md">docs/STACK.md</a>.</sub>

</div>

## Documentation

| | |
|---|---|
| [docs/WEB-SHELL.md](docs/WEB-SHELL.md) | running the console: first run, where to bind, sign-in, roles, settings |
| [docs/FEATURES.md](docs/FEATURES.md) | what each part does, in detail |
| [docs/STACK.md](docs/STACK.md) | what it reads, what it writes, and the diagram of the whole stack |
| [docs/CONSOLE-IDP.md](docs/CONSOLE-IDP.md) | sign-in through your identity provider, roles, passkeys |
| [docs/ONBOARD.md](docs/ONBOARD.md) | the wizard that registers a new agent |
| [docs/RELEASES.md](docs/RELEASES.md) | how an image is built, signed and verified; the current digest |
| [docs/ROUTINES.md](docs/ROUTINES.md) | scheduled governance runs |
| [docs/HISTORY.md](docs/HISTORY.md) | how the repository was opened, and how to read the older design documents |
| [live-campaign/](live-campaign/) | the campaign on a real box: runbook, records, shots |
| [CLAUDE.md](CLAUDE.md) | the invariants and the gate or test that holds each one |
| [SECURITY.md](SECURITY.md) | reporting a vulnerability |

## Layout

```
crates/
  core/         genaryx-core - all console logic (ingest, store, conform,
                commands, signing, evidence, ToolRunner, MCP).
  api/          genaryx-api - the command layer the web shell calls.
  web/          genaryx-web - the console served over HTTP from the box.
  connectors/   environment/service connectors (FS, SSH, Cloud SSE, cloud inventory).
  copilot/      Felyx (D13): read + propose, never act.
  signing/      canonical-string ceremonies (ES256 sign/verify, ML-DSA verify).
apps/
  web/          genaryx-web-ui, the browser frontend (React + Vite + TS +
                Tailwind), served by crates/web.
provisioning/   box-side WireGuard provisioner; issues device configs.
live-campaign/  the live-validation campaign: runbooks, records, shots, open work.
docs/           PHASE0-6 scopes and exit-gate results, WEB-SHELL.md.
```

Golden truth for the event contract is vendored under
`crates/core/src/schemas/` (byte-exact copies of the open `agent-passport`
schemas) and `crates/core/tests/fixtures/` (real campaign NDJSON).

## Build

```sh
cargo build            # workspace (core + api + connectors + signing + copilot + web)
cargo test             # unit + golden conformance tests
cargo fmt --all        # formatting (pinned toolchain, see rust-toolchain.toml)
cargo clippy --all-targets --all-features
```

Web console (browser UI bundle, then the server):

```sh
cd apps/web && pnpm build     # -> apps/web/dist
cd ../..    && cargo build -p genaryx-web --release
```

## License

Apache-2.0, like every other repository in the stack. See [LICENSE](LICENSE).
