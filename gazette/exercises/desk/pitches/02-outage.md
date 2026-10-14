# Vellumquay's faster builds left jobs behind

This is a hypothetical pitch about Vellumquay, an invented open-source build library
and hosted build service.

Vellumquay's hosted service reported a drop in build times while silently discarding
jobs that ran for more than twenty minutes. Teams saw a faster service on the
dashboard even as their longest builds disappeared before finishing. The
dashboard calculated its average from completed jobs; discarded jobs left
neither a failure notice nor a place in that average.

The project's incident account identifies a worker cleanup rule that removed
these jobs for nine days. Its retained worker logs show 640 discarded jobs
across 38 accounts. Two teams have posted job identifiers alongside release
announcements they postponed while waiting for builds. Those accounts connect
the missing work to delayed releases; the records do not establish what all
38 teams lost.

The rule is disabled and the dashboard carries a notice about the missing
jobs. I would trace the two teams' jobs through the worker logs and establish
which can be recovered. A comparison of submitted, completed and discarded
jobs would let readers see how less work came to look like faster work.

## Headline

Vellumquay reported faster builds while dropping the slowest jobs
