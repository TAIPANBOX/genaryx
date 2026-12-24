# Where Genaryx fits in the stack

Genaryx is the console plane of the TAIPANBOX agent-governance stack, and it is
the operator's way IN: the counterpart to heraldyx, which is the stack's way out
to a mailbox and is explicitly a view that never acts. This one acts, which is
why every write it makes is a command, signed or bearer-keyed, rather than a store edit.

```mermaid
flowchart TB
  Agent["AI agent (any framework)"] -->|"LLM call (base-URL swap)"| TF["TokenFuse proxy: spend + enforcement"]
  TF -->|"POST /v1/decide (PEP)"| WX["Wardryx: policy PDP"]
  WX -.->|"allow / deny / hold"| TF
  TF -->|"cheapest model, budget OK"| LLM[("LLM provider")]
  TF -->|"CallRecords"| CL["TokenFuse Cloud: control plane, incidents, replay, evidence, kill-switch"]
  VCX["Vouchryx: delegation proved, and endable"] -->|"short-lived token: act + cnf"| TF
  TF -.->|"polls /v1/revocations"| VCX
  VCX ==>|"delegation_issued / denied / revoked"| BUS
  TF ==>|"agent-event NDJSON"| BUS{{"agent-event bus + Agent Passport"}}
  WX ==> BUS
  Agent -->|"web fetch: MCP tools/call"| BRK["TokenFuse MCP broker: the scopyx key from its vault, the run labelled from the act"]
  BRK -->|"last hop"| SCX["Scopyx: governed web egress"]
  BRK -->|"observed act"| TF
  Agent -.->|"or direct, key in a header"| SCX
  SCX -->|"POST /v1/decide"| WX
  SCX ==>|"web_fetch / web_blocked"| BUS
  ENG["Engram: memory"] -->|"reflect via base_url"| TF
  ENG ==> BUS
  BUS ==> IDX["Idryx: identity graph, detectors, Agent-BOM"]
  IDX ==>|"identity_finding"| BUS
  BUS ==> QX["Qryx: crypto / PQC, passport + hash-chain scan"]
  QX ==>|"crypto events"| BUS
  BUS ==> VX["Verdryx: quality / drift"]
  VX ==>|"quality events"| BUS
  VX ==>|"slo_burn: a policy can hold the agent"| WX
  TF -->|"outcome-tagged traces"| VX
  MX["Mockryx: pre-prod safety rehearsal"] -->|"hostile scenarios"| TF
  MX ==>|"sim events"| BUS
  BILL[("cloud, SaaS and model bills")] --> CC["CostCrew: the bill, worked by a crew of agents"]
  CC ==>|"spend_spike / budget_threshold / crew moves"| BUS
  BUS ==> TRX["Trailryx: the record plane, sealed and packed"]
  BUS ==> HX["reads the log, mails you (heraldyx)"]
  HX -->|"one mail, a view and never an action"| OPS["your mailbox"]
  HX ==>|"alert_sent"| HJ[("heraldyx's own hash-chained journal, not this bus")]
  YOU(["you, in a browser over your own tunnel"]) --> GX[["Genaryx: the console over all of it"]]
  GX -->|"commands: the kill, an approval, a policy"| CL
  GX -->|"signed commands"| WX
  GX ==>|"console_command"| BUS
  GX -.->|"reads it"| IDX
  GX -.->|"reads it"| QX
  GX -.->|"reads it"| VX
  GX -.->|"reads it"| MX
  GX -.->|"reads it"| ENG
  GX -.->|"reads it"| SCX
  GX -.->|"reads it"| CC
  TFP["terraform-provider-taipan"] -->|"budgets + passports as code"| CL
  ASG[["agent-stack-go: shared Go contract"]] -.->|imported by| IDX
  ASG -.->|imported by| WX
  ASG -.->|imported by| MX
  ASG -.->|imported by| TFP
  ASG -.->|imported by| HX
  ASG -.->|imported by| QX
  SPEC[["agent-passport: the spec"]] -.->|governs| BUS
```

- **Consumes**: each plane the way that plane actually exposes itself, which is
  deliberately not one mechanism. **Wardryx** and **Idryx** over their HTTP APIs
  (`:8090`, `:8081`); **Qryx** and **Mockryx** by running their JSON-emitting
  CLIs; **Engram** over MCP on stdio, typed against five tools; **Verdryx** by
  opening its SQLite store `SQLITE_OPEN_READ_ONLY`, because Verdryx prints human
  text on every subcommand and its store is the only machine-readable surface it
  has; and **TokenFuse Cloud** over REST and a live SSE stream.
- **Produces**: `console_command`, and nothing else. The console is itself an
  agent of the stack, so a privileged action of the operator's own lands on the
  same bus the Bus Explorer displays instead of being a UI-only side effect: one
  fixed-shape event, `source: "console"` on schema v0.2, registered in the
  agent-passport spec (SPEC 6.2) and appended to the console's own hash-chained
  NDJSON. What journals is what changes governance state: a kill, a budget
  change, an incident acknowledgement, an approval decision, a lifecycle block on
  an agent, a unit or a user, an evidence build, and a WireGuard peer issued or
  revoked. Actions whose effect lands outside that (a drill firing crafted
  traffic, an admission baseline) and the read-only planes (Identity, Quality,
  Memory) write nothing, each saying so in its own module. About the planes it
  reads it emits nothing at all: it is a surface, not a plane that emits. What it
  writes outward are signed commands (the kill, an approval decision) and, through
  the lifecycle block and unblock, a policy put or delete at Wardryx, sent with a
  bearer key rather than a signature.
- **Talks to**: everything above, and the rule that shapes all of it is that
  **the console never writes another service's store.** It mutates planes only
  through signed commands to Cloud and Wardryx, never by touching a database
  another service owns. That is why the diagram shows one solid edge to each of
  those two and dotted reads to the rest.

The full stack is TokenFuse (spend), Wardryx (policy), Vouchryx (delegation), Engram (memory), Idryx (access), Qryx (crypto), Verdryx (quality), Mockryx (pre-prod), scopyx (governed web egress), CostCrew (the bill), Trailryx (the record) and heraldyx (the mail out), on the shared Agent Passport + agent-event contract (agent-stack-go / agent-passport), configured via terraform-provider-taipan and driven from Genaryx, the console over all of it.

Run the whole open stack locally with one command via [**stack-up**](https://github.com/TAIPANBOX/stack-up); the stack's home on the web is [**it-rat.com**](https://it-rat.com).

<div align="center">

<img src="console.svg" alt="genaryx console: it reads each plane the way that plane exposes itself, writes only signed or bearer-keyed commands, with a passkey confirming a sensitive one wherever the operator has enrolled one, emits its own console_command onto the shared bus, and groups twenty-three tabs by how an operator works" width="960">

<sub>How the console is put together, next to the four tabs below.</sub>

</div>
