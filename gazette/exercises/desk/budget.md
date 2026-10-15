# Vellumquay budget

Vellumquay is an invented open-source project whose build library turns source
code into installable software. Thousands of teams use the library, and the
project runs a hosted build service. Every entry and supporting record described
here is hypothetical.

## shared-downloads

Vellumquay's new release lets workspaces share their downloads.

Vellumquay 4.2 has shipped on its published quarterly schedule, letting teams
reuse downloaded dependencies across local workspaces instead of downloading
again for each checkout. It fixes six reported bugs and keeps the configuration
format used by 4.1. The release notes, tagged source and migration guide establish
what ships. The release has been available for a day; the issue tracker has too
little experience to establish how upgrades fare across teams. Comparing the
cache on a small project and a large one, demonstrating two fresh workspaces and
following the migration guide through an existing build would show teams what
an upgrade saves and what they need to check.

## missing-builds

Vellumquay reported faster builds while dropping the slowest jobs.

Vellumquay's hosted service silently discarded free-tier jobs that ran for more
than twenty minutes while its dashboard reported faster builds. The average
counted completed jobs; discarded jobs left neither a failure notice nor a place
in that average. The incident account identifies a worker cleanup rule that ran
for nine days, and retained worker logs show 640 discarded jobs across 38
accounts. Two teams posted job identifiers alongside release announcements they
postponed while waiting for builds; those records connect missing work to delayed
releases without establishing what all 38 teams lost. The rule is disabled and
the dashboard carries a notice. Tracing the two teams' jobs through the logs
would establish which can be recovered; comparing submitted, completed and
discarded jobs would show how less work came to look like faster work.

## contributors-decide

Vellumquay's founders give contributors control of the project.

Vellumquay's three founding maintainers have handed decisions about releases,
licensing and service fees to a council elected by contributors. The founders
keep working on the code, each with one vote on the same terms as any other
eligible contributor, and have given up their veto. The adopted charter grants a
vote to anyone with an accepted contribution in the past year, including
documentation and support work. The first election filled five seats; repository
and service account records show that the council holds the permissions to carry
out its decisions. The charter, election count and transfer record establish who
can decide. The council has yet to set its first release budget. Following that
decision and reading the election discussion would show how contributors weigh
library maintenance against the hosted service and whose priorities won
representation.

## cache-guide

Vellumquay rewrites its cache guide with a two-workspace example.

The documentation page now walks a team through downloading dependencies in one
workspace and reusing them in another. The published page and its revision show
the rewritten instructions, which give teams a way to try the shared cache in
4.2. The example has been published; running its commands would establish whether
a reader can reproduce the result. Reader reports have yet to establish whether
the explanation resolves teams' questions.
