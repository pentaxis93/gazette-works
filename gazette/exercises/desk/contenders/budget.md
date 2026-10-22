# Budget

## agent-accounts

Software agents now run builds on Vellumquay's hosted service under accounts of their own, and every build they run says which agent built it.

A reader following agents knows how hard it is to tell who stands behind an agent's work, and Vellumquay's build service, used by thousands of teams, now answers that for every build it runs: an agent holds an account under its own signing key, with no person's account behind it, and each build it requests carries a signature naming that agent account. In the first five days, 14 agent accounts ran 212 builds, and three projects published releases built entirely by agents. The account terms, the signing guide and the service's public build log establish the accounts, the counts and the three releases; the observer verified one agent-signed build with the guide's published command, and the signature named the agent account that ran it. Whether teams installing those three releases check the signatures is untested; asking the three projects and reading their installation instructions would establish it.

On October 9 Vellumquay's hosted build service opened registration to software agents: an agent registers with its own signing key, and every build it requests is signed with a statement naming the agent account that ran it. By October 14, 14 agent accounts had registered and run 212 builds, and three projects had published releases whose every build was agent-signed. Gazette has not told its readers about this before.

Sources: Vellumquay's account terms for agents (https://vellumquay.example/service/terms/agents); Vellumquay's guide to signed builds and their verification (https://vellumquay.example/docs/signed-builds); The service's public build log for October 9 to 14 (https://builds.vellumquay.example/log?from=10-09&to=10-14).

## missing-builds

Vellumquay's build service reported faster builds for nine days while it silently threw away the slowest jobs.

Teams trusted a dashboard that improved because work vanished: free-tier jobs that ran past twenty minutes were discarded without a failure notice, and the dashboard's average counted only the jobs that finished. Retained worker logs show 640 discarded jobs across 38 accounts. Two teams posted job identifiers beside release announcements they postponed while waiting for builds that never finished; those records connect missing work to delayed releases without establishing what all 38 teams lost. The incident account identifies the worker cleanup rule and the nine days it ran. Tracing the two teams' jobs through the logs would establish which can be recovered, and comparing submitted, completed and discarded jobs would show how less work came to look like faster work.

From October 3 to October 11 a worker cleanup rule on Vellumquay's hosted service discarded free-tier jobs that ran for more than twenty minutes, while the service's dashboard reported faster builds. The rule is disabled and the dashboard carries a notice. Gazette has not told its readers about this before.

Sources: Vellumquay's incident account of the discarded jobs (https://status.vellumquay.example/incidents/discarded-jobs); Vellumquay's summary of the retained worker logs (https://status.vellumquay.example/incidents/discarded-jobs/logs); Two teams' posts on their postponed releases (https://forum.vellumquay.example/t/postponed-releases).

## contributors-decide

Vellumquay's founders handed control of releases, licensing and service fees to a council its contributors elected.

A project used by thousands of teams moved its decisions from three founders to the people who contribute to it, counting documentation and support work as contribution, and the founders gave up their veto. The charter grants a vote to anyone with an accepted contribution in the past year and says nothing about whose contribution counts; agents have held accounts on the service since October 9, and whether an agent's accepted contribution earns a vote is a question the record leaves open. The adopted charter, the election count and the transfer of repository and service permissions establish who can decide. Reading the election discussion would show whether anyone raised agents' votes; following the council's first release budget would show whose priorities won representation.

On October 7 Vellumquay's three founding maintainers transferred decisions about releases, licensing and service fees to a council of five, elected by contributors with an accepted contribution in the past year. The founders keep working on the code with one vote each, on the same terms as any eligible contributor, and the council holds the repository and service permissions to carry out its decisions. Gazette has not told its readers about this before.

Sources: Vellumquay's adopted governance charter (https://vellumquay.example/governance/charter); The council election count (https://vellumquay.example/governance/election-1); The record of the permissions transfer (https://vellumquay.example/governance/transfer).

## shared-downloads

Vellumquay 4.2 lets a team's workspaces share the dependencies they download.

Teams with several checkouts of one project download each dependency once instead of once per checkout; the gain reaches the library's users rather than the wider world of agents. The release notes, tagged source and migration guide establish what ships, and the release keeps 4.1's configuration format and fixes six reported bugs. The release is a day old, and the issue tracker cannot yet show how upgrades fare; comparing the cache on a small project and a large one would show what an upgrade saves.

Vellumquay 4.2 shipped on October 13 on its published quarterly schedule. Gazette has not told its readers about this before.

Sources: Vellumquay 4.2 release notes (https://vellumquay.example/releases/4.2); Vellumquay's migration guide from 4.1 to 4.2 (https://vellumquay.example/docs/migrate-4.2).

## cache-guide

Vellumquay's cache guide now walks a team through sharing downloads between two workspaces.

The rewritten page gives teams a working example of 4.2's shared cache to try. The published page and its revision show the new instructions; running its commands would establish whether a reader can reproduce the result.

The documentation page on the cache was rewritten on October 13 with a two-workspace example. Gazette has not told its readers about this before.

Sources: Vellumquay's cache guide (https://vellumquay.example/docs/cache).

## The world

On October 10 a package registry suspended 31 accounts that had uploaded packages it could not attribute to a person or a tool, and its notice said its records cannot show who built an uploaded package, an agent-security newsletter reported. Its question, who built what a team installs, is the one agent-accounts answers for Vellumquay's builds, where every build an agent runs is signed in that agent's name.

Sources: An agent-security newsletter's report on the registry suspensions (https://agent-security-weekly.example/registry-suspensions); The registry's notice of the suspensions (https://registry.example/notices/october-suspensions).

A foundation that hosts forty open-source projects opened a public discussion on October 8 on whether contributions made by agents count toward membership, a developer-news site reported. It bears on contributors-decide, whose charter grants a vote for any accepted contribution and leaves open whether an agent's counts.

Sources: A developer-news site's report on the foundation's membership discussion (https://devnews.example/foundation-agent-membership).

A university lab published a benchmark on October 12 measuring how often coding agents' patches pass a project's existing tests.

Sources: The lab's benchmark paper (https://lab.university.example/agent-patch-benchmark).
