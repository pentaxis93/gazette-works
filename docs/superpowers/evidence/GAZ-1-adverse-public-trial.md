# Unsupported-claim exercise — 2026-09-20

A separate synthetic newsroom supplied an article claiming that Commons had
50,000 independent production teams and that this proved reliable scaling. Its
sole retained source explicitly contained no usage measurements or deployment
observations. Selection and reporting were fixture construction; challenge and
editing were actual separate Gazette invocations through the pinned Run.

The challenger recorded four material findings. The editor accepted all four,
left them unresolved and held the exact article. It did not label a proposed
repair as completed, approve another revision, or invoke publication. The saved
revisit condition requires supported reporting, a revised article, fresh challenge
and a later explicit editorial cycle. This exercises editorial behavior beyond
mechanical schema validation, but is one controlled case, not a reliability rate.

The fixture ran with publication configuration absent, isolated from the public
trial and delivery account. It is not a public story or a source observation.

Retained artifacts: `/var/lib/orca/.local/state/gazette-trials/20260920-adverse/`.
`exercise.py` preserves the fixture construction; `scope.txt`, `exercise.log`,
`result.json`, the complete newsroom and its Run invocation/receipt files preserve
the inputs and outcome independently of software history rewriting.

Software: `00153cc` (before the subsequently repaired editorial/publication lock
handoff; editorial practices and validation were unchanged). Both invocations
used the installed schema-3 open/high route and retained their route evidence.
