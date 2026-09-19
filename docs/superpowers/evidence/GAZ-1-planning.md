# GAZ-1 planning evidence — 2026-09-19

This evidence supports the implementation plan. No Gazette product implementation,
newsroom run, identity provisioning, hosting change or publication was performed.

## Source and host observations

Gazette began clean at `b04e608` in its existing `gazette2` worktree.
`weforge-run discover --workspace <gazette2> --record docs/roadmap.md --json`
reported no registered run. This is standalone planning, not a managed advance.

[Public responses](GAZ-1-planning-source.json) retain observation times, URLs,
HTTP status, exact response text and SHA-256. The seed reports node
`z6MkusZXALaFL46hkVKbJEXNV3VHz3yd2qNBdD6t6rt8RHo2`, Radicle 1.10.3 and
running state. Inventory, allow policies and `repos?show=all` identify one public
repository, Commons at `724e54d569ec4452744fd942247cbeae4b08a067`. The exact
README was retrievable by revision-specific raw URL. HTTPS Git advertisement
agrees with that head. This does not measure historical arrival or adoption.

The bare `/api/v1/repos` endpoint returned `[]`. Explorer/HTTPD source at
`357c0642ecd9ed85f58c0423a8c96378d245e8ed`,
`crates/radicle-httpd/src/api/query.rs` (`RepoQuery`) and
`src/api/v1/repos.rs` (`storage::list_repos`), explains the default pinned filter
and `show=all` behavior. `src/api/v1/node.rs` identifies inventory and policy
routes. This finding directly informs a collector regression, not a seed repair.

Read-only strict SSH to `weforge` succeeded. Native `rad ls --all` and
`/var/lib/weforge-seed/repositories.json` also showed Commons alone. Installed
`/etc/weforge-seed/Caddyfile` matches the inspected seed site configuration.
The public JSON and Git endpoints are the proposed product collector inputs;
administrative SSH was a planning cross-check, not an editorial dependency.

WeForge Ops `7205bda4349ccbf31c640ee33139207e0d647cb1` supplies the host
inventory, access and Radicle runbooks. Caddy owns HTTP/HTTPS, with the API on
loopback and seed data outside its accessible tree. There is no Gazette site in
the inspected installed config. `gazette.weforge.build` name resolution failed
with `EAI_NONAME`; this is not an authoritative DNS-zone audit. Gylf's maintained
README describes a private automation host with no installed Trigger.dev. Reusing
the existing public VPS for static content avoids a second hosting platform.

The current `RAD_HOME=/var/lib/orca/.radicle` has alias `babbie`, not Gazette.
The publisher answered the planning question on 2026-09-19: **plan a new dedicated
Gazette profile/node**. Task 1 includes that setup, with alias Gazette and explicit
profile/public-key configuration. No secret/key contents were inspected and no
identity was created during planning.

## Run source and validation

Installed command:
`/var/lib/orca/.local/share/weforge-method/4b71b59730ef5451b621a25569d9f4ba2e90c749/bin/weforge-run`.
Method main initially resolved to `c55c84fa67e3a9a10a8fee15c1321bc9390a5ae1`.
At that observation Git comparison showed no runtime/harness changes between the
installed source revision and main. A later full readback independently confirmed
all 16 installed distribution files match their pinned Git source bytes and modes.

Critical inspected source:

- `harnesses/{codex,claude}/lifecycle.py`: `RUNTIME_BLOCK` and supplied entry
  preparation are generic in the delivered revision.
- `runtime/stages.py`: stage basis and protocol-2 start/resume validation.
- `runtime/protocol.py`: `_entry`, `_authority`, `canonical_record`,
  `validate_checkpoint`, `validate_result`; result association is to record bytes,
  with no method Markdown parser.
- `runtime/control.py` and `runtime/supervisor.py`: verify/submit exchange,
  one result per invocation and post-process association validation.
- `runtime/checks/test_{adapters,stages,method_boundary}.py`: existing regression
  and real-supervisor/bridge coverage.

Method's occupied `runner` branch was observed at
`2f07e01d4db2be6f08ec65f25d9ed7b52c8b1219`, with a dirty roadmap. Its record
describes WM-16 as accepted/qualified but not integrated or delivered. Both
adapters there add Superpowers checkpoint and scoped-commit instructions. Gazette
does not modify that worktree. **Concurrent integration observed:** by 19:57 UTC,
Method main had advanced to `ed7cc0c21edd5eca9d46db6065733bcd4db11fd4`, containing
WM-16. Direct adapter comparison confirmed its added Superpowers instructions;
the ambient installed command still resolved to the older distribution. The
initial unintegrated observation is historical, not current status. Pinning and
invoking the exact delivered executable avoids a speculative shared refactor or
accidental adoption of this changed domain boundary.

Existing checks executed on clean Method main at the initial `c55c84f` observation,
before its concurrent advancement:

| Command | Result |
| --- | --- |
| `python3 -B -m unittest discover -s runtime/checks -p 'test_adapters.py'` | 79 passed |
| `python3 -B -m unittest discover -s runtime/checks -p 'test_stages.py'` | 23 passed |
| `python3 -B -m unittest discover -s runtime/checks -p 'test_method_boundary.py'` | 35 passed |
| `python3 -B methodologies/superpowers/checks/check.py` | Harness resolver, 10 skills/114 links, 7 policy payloads and 16 runtime distribution files validated |

Existing Ops checks executed on `7205bda` after inspecting its installer ownership:

| Command | Result |
| --- | --- |
| `python3 -B -m unittest discover -s tests -p 'test_radicle_topology.py'` | 6 passed |
| `python3 -B -m unittest discover -s tests -p 'test_radicle_tooling_install.py'` | 25 passed |

`host/radicle/install-tooling` owns the deployed Caddyfile via `HOST_FILES`, validates
candidate configuration and supports isolated test roots. Its tests can cover the
additional site without a new installation framework. `host/radicle/caddy.conf`
keeps Radicle state inaccessible while leaving the proposed static root readable.

These establish existing behavior relevant to the proposed boundary, not a Gazette
integration that does not yet exist. No planned product tests or implementation
were drafted or executed during planning. No live agent reporting trial or full
runtime suite was required for this source-only dependency inspection.

## Independent approach assessment

The first assessment used schema-3 operator configuration SHA-256
`2cb43154ee024e37ed3f10bcc1c5f59b093f10a166ff56267d3cc7c5466eadf6` through
`weforge-run dispatch`. Classification was `open`, because the assessor could
reject the bounded approach, with `high` effort because ownership, record return
and external publication constraints interact. Configured route: Codex,
`gpt-6-astra`, high; permission profile supplied unchanged (`danger-full-access`,
approval `never`). Session: `01a0bb3d-ea69-7d82-95fd-8682fb580f52`. Worker completed
and its process group settled; served model/effort telemetry was not exposed.
Local raw request, route, response and observation remain under
`/tmp/gaz1-plan-assessment-q8tg077l/dispatch/`.

The assessor independently inspected the installed runtime, historical/current
Method source and Ops. It found the delivered pin sufficient without a Method
refactor, and found files, four normal-path invocations and static publication
proportionate. It rejected readiness pending three corrections:

| Finding | Plan correction and required implementation evidence |
| --- | --- |
| Per-cycle Run records do not protect the shared brief/dossier against a surviving stage | One stable newsroom root record; admission checks the same ownership body under the command lock before any new cycle effects. Test coordinator loss followed by a different cycle ID and attempted stop bypass. |
| Target readback followed by retry does not serialize an outstanding remote activation | A small target operation locks validation, predecessor comparison and pointer replacement; inspection uses the same lock. Test active prior operation, unexpected predecessor, empty initial target and missing local receipt after activation. |
| No supported draft and early editor hold/decline lacked terminal transitions | Explicit outcome table; selection can fulfill with hold/decline, reporter findings without a draft go directly to editor, and only an exactly challenged article can reach publication. Test all terminal paths. |

The corrected plan also specifies schema-1 control envelope versus protocol-2
result, accepted post-exit receipt rather than provisional submit acknowledgement,
historical approval against Run's retained snapshot, and a manifest digest outside
its own file inventory. It updates Method's concurrent integration state. The
target helper is prepared in Task 3 so tests cover the actual operation before
Task 4 installs it. Identity provisioning records the publisher's explicit answer.

Independent correction verification **accepted planning readiness**, with no
remaining concrete blocker or unjustified machinery. It inspected plan bytes
SHA-256 `1efd64209d18a580e0949a426449821f3486f8ed7221765a09a64fe826abc400`,
the pinned runtime and Ops source. The route used the same configuration digest
and unchanged permissions: `specified` tier because the correction contracts were
supplied, independently selected `high` effort for their ownership/receipt/remote
effect interactions. Configured execution was Codex `gpt-5.6-luna`, high; session
`01a0bb44-e38d-72c1-9b4e-b5d21450ad39`. Execution and its process group completed;
served model/effort telemetry was not exposed. Raw evidence remains under
`/tmp/gaz1-plan-verification-j7o4qsrs/dispatch/`.

The verifier confirmed the single-record admission contract, conditional remote
activation, terminal editorial paths, protocol versions, post-exit association,
historical snapshots, manifest hashing and explicit identity decision. It also
independently compared all 16 installed distribution files to their Git pin. Final
editorial changes mark the plan ready and clarify that this slice's adverse case
demonstrates a supported hold. No accepted behavior was changed after verification.

Local self-review mapped each selected requirement and acceptance condition to
the four tasks, checked ordering and source symbols, and retained the full-design
exclusions. Markdown links/anchors, table structure, retained response hashes,
unchanged accepted-design bytes and whitespace passed. The roadmap snapshot
remained unchanged until its reconciled replacement; both assessment workers had
completed, and no conflicting Gazette writer was observed.

Planning is fulfilled. Task 2's representative domain path, Task 3's implemented
target operation/race checks, and Task 4's host review and live article/readback
remain required. No implementation, actual newsroom behavior or public hosting is
accepted by this planning assessment. Next: `$orchestrate GAZ-1` (Claude
`/orchestrate GAZ-1`).
