# Hand-overs filed through tools

## Intent

A role files the structured parts of its work through tools the runtime
provides for the shift, and reads the structured files the runtime hands it
with an introduction in prose. The tool's signature is the type the runtime
parses, generated from that type, so one description of each hand-over exists
and the agent sees it where its harness shows tool signatures. The tool
answers while the shift is still working: either the filing is accepted or
every problem with it is named at once. What the runtime already knows, such
as the moment a source was captured, the runtime writes itself.

Markdown stays where markdown is the journalism. Budgets, reporting, findings,
the front page, memos and skills are prose for roles to read, and the roles
keep writing them as files.

## Why

A reporter's attention belongs on the story. Asking the reporter to reproduce
a file format it has only seen by example, and checking the result after the
shift has ended, puts the edition at the mercy of a guess about field names.
A shift that cannot file wrong, and hears at once when it files incompletely,
spends its whole effort on establishing the news.

The reference library's two books on the question agree on the mechanism.
Baksh sets the rule for when a tool server earns its place: "Use an MCP
server when multiple clients need the same tool interface", and "Add it when
it gives you a cleaner tool contract, better reuse, and a safer path for
multiple clients to call the same tools" (Building AI Agents for Network
Operations, §Deciding when MCP is useful, read in full). Gazette has two
harnesses calling the same hand-overs. He names the design faults to avoid:
"Avoid silent failures. Return structured error dictionaries that clients can
inspect", "Avoid unbounded arguments. Validate values before tool execution",
and "In production, log tool name, arguments, result status, and duration"
(§Avoiding common MCP design mistakes, read in full). On the data itself:
"each workflow should know what it expects before the model responds. That
expectation is what lets us validate the output instead of just hoping it
looks right" (§Understanding why structured output matters, read in full), and
"Valid JSON can still be wrong JSON ... Check the shape before you treat the
data as trustworthy" (§Validating structured output before using it, read in
full). Shahani describes what the protocol itself carries: "The protocol
handles schema validation and error formatting" (Building Reliable AI Systems,
§7.3 The solution: MCP, §§7.1–7.3 read in full).

## Goals

- Every structured hand-over an agent produces is filed through a tool whose
  input schema is generated from the Rust type that parses it.
- The agent learns the shape from the tool signature and from nothing else.
  No prose describes a field.
- A filing is checked when it is made, and the tool's answer names every
  problem found, each in one sentence a role can act on.
- The runtime supplies what it knows: capture times, derived file names, the
  returns a new commission implies.
- Every structured file the runtime hands a role is introduced in one
  sentence of prose beside its path.
- A shift that ends without an acceptable hand-over gets one repair, and the
  repair lists every problem and names the tool that files the hand-over. A
  shift whose harness never finished is relaunched once instead.
- An accepted filing's answer says what the shift still owes, so a role
  never ends a shift believing complete what the acceptance will find
  incomplete.
- The clerical part of retaining a source, copying the file, deriving the
  revision and stamping the time, is the tool's work, not the reporter's.
- A day that fails exits non-zero, with an exit code distinct from waiting
  and from an error of the command itself.
- A tool server that never started is a failure of Gazette, reported as such,
  never as the role's fault.
- Both harnesses, as Gazette launches them, start the tool server for one
  shift and stop it with the shift.

## Non-goals

- Turning prose hand-overs into structured ones. The budget, the snapshot,
  the notebook, reporting, findings, the finish note, the front page,
  commissions, the notice, the memo, the reader page and skill proposals stay
  markdown files named as they are today.
- Offering the interview as a tool. `gazette interview` stays a command the
  observer and reporter run; it takes minutes and fits a shell.
- Changing which shifts exist, their order, or what each may decide.
- The copy desk. It is the next piece of work and is recorded at the end of
  this document.

## Anti-goals

- A second description of any shape. If a skill, a prompt or a document
  states a field, the design has failed.
- A tool so broad it becomes a file writer. Each tool files one hand-over.
- A silent degradation. A shift that runs without its tools because the
  server died must not look like a shift that chose to file nothing.
- Machinery for its own sake. The server is the gazette binary with one more
  subcommand, speaking the smallest protocol subset both harnesses need.

## Constraints

- Production reporting runs without development tools. The server is the
  installed `gazette` binary, found by the runtime as its own executable.
- Roles run on two harnesses, bound in `gazette/agents.toml`: Codex for the
  observer, desk, reporter, writer and interview; Claude Code for standards
  and the reader's editor. Both must be launched with the same server.
- Everything in the repository is public copy, including doc comments that
  become tool descriptions. The publisher's prose rules apply to them.
- The repository's tests run with a fake harness. The fake must exercise the
  tool path, so the launch flags and the server are tested, not only the
  parsers.

## The design

### The tool server

The gazette binary gains a subcommand that serves a shift's tools over
standard input and output, speaking the protocol both harnesses use for tool
servers (the Model Context Protocol, over stdio). The harness starts it when
the shift starts and closes it when the shift ends. It takes the newsroom
root and the invocation directory, reads the invocation record to learn the
task, the shift kind and the output directory, and offers only that shift's
tools. Every file it writes lands inside the shift's output directory, in the
same place and shape the shift's acceptance already reads, so the collector
and the press are unchanged.

The protocol subset is what the harnesses were observed to send: initialize,
the initialized notification, tools/list, tools/call and ping. Anything else
gets a method-not-found error. Whether this is written by hand or with a
crate is the builder's choice; the subset is small enough for either.

The server appends one line per request and response to `tools.jsonl` in the
invocation directory: method, tool name, arguments, outcome and duration.
That file is the record of what the role filed and when, and it is how the
runtime knows whether the server ever started.

### The tools

Each tool has an argument type: a Rust struct holding exactly what the role
gives, declared beside the persisted type it becomes. The tool's input schema
is generated from the argument type with the `schemars` crate, and the
server converts the arguments into the persisted type by adding what the
runtime supplies. Where a tool takes a slug and an article, the argument type
nests the article as a field rather than flattening it, since a flattened
struct cannot refuse unknown fields. Unknown fields are refused in the schema
as they are in the type. Doc comments on the argument types and their fields
become the tool and field descriptions the agent reads, so the sentence that
tells a reporter what a description is for lives on the field itself. Where
a type wraps a string with rules, such as `Slug`, the schema states the rule.
The conversion is the single point where the two types meet: a test asserts
that every field of each persisted type is either an argument or supplied by
the runtime, so neither type can gain a field the other does not know. A
test exercises each tool with an accepted payload and asserts the file it
writes parses with the persisted type; another asserts that a payload with an
unknown field is refused by the tool with a message naming the field.

| Shift | Tool | The role gives | The runtime adds or checks | Files |
| --- | --- | --- | --- | --- |
| observer, reporter | `record_source` | `public_url`, `description`, `file` (a path the role can read: inside the output directory, or anywhere else such as the newsroom's capture checkout), optional `revision` | copies a file from outside the output directory into `sources/` under a name that stays distinct when two files share a basename; derives `revision` from a file inside a git checkout when the role gave none; stamps `captured_at` in UTC; checks the URL is HTTPS with a host and no credentials, the file is a regular file, is not interview material, and is a valid PNG when it ends in `.png`; names the descriptor file | `sources/<name>.json`, the retained copy |
| writer | `file_article` | the article | parses, renders a preview, resolves every citation to a held descriptor and every figure to a held asset | `article.json`, `preview/` |
| writer | `file_brief` | `slug`, the article | as above, for a brief | `briefs/<slug>/article.json` |
| desk finish | `revise_article` | `slug`, the article | as above, for a story or brief being revised | `articles/<slug>/article.json` |
| desk finish | `make_up` | the makeup | checks every story and brief written today is placed exactly once and no other slug appears; the answer lists every misplaced and unplaced slug | `makeup.json` |
| desk finish, first round | `return_work` | the returns for work that already exists, possibly none | checks each pair appears once and fits the work it names; says in its answer that new commissions get their returns without being named | `returns.json` |
| corrections | `file_article` | the article | as for the writer | `article.json` |

A tool called twice replaces its earlier filing. In the first finish,
`make_up` and `return_work` are alternatives, and the later call supersedes
the earlier one: it removes the other tool's file and says so in its result,
so a desk that changes its mind mid-shift is served without touching a file
by hand (the designer's call). The result of an accepted call says what was
filed and where, in one line; for an article it also gives the preview path.
It then says what the shift still owes, when the runtime knows: `file_brief`
names the commissioned briefs not yet filed, and `record_source` names any
file under `sources/` that no descriptor yet records, as a reminder rather
than a refusal. A role therefore cannot finish a shift believing a filing
complete that the acceptance will find incomplete. The result of a refused
call lists every problem found, one sentence each, and files nothing.

New commissions are markdown files the desk writes at any point in the
shift, so the returns they imply are added at acceptance, after the shift
ends, when the directory is complete: a new assignment returns to report, a
new budget story to write, new briefs to the briefs write. The acceptance
then checks the combined list is nonempty and consistent, names every
problem, and hands the combined list on as the shift's returns, so the
collector reads the full list and is unchanged.

The conference, standards and the reader's editor file prose and named
markdown files, and get no tools. Their acceptance still names every problem
at once. The parts of markdown the runtime reads cannot fail: the snapshot
line is the first line of `snapshot.md` that is not a source line, and a
skill proposal's description is its first line of prose. A file name that
must be a slug, a role or a story id is checked at acceptance.

The `render command` input disappears from prompts, since the tools render.
The `gazette render` subcommand may stay for the runtime's own use.

### What the role sees

The prompt's filing line names the files to write and the tools to file with,
generated from the shift's declaration. For the reporter it reads, in
substance: write `reporting.md` in the output directory, and record each
source with the `record_source` tool. The prose shape files under
`gazette/handover/` and the `Shape` enum are removed.

Skills say what a hand-over is for and which tool files it. Where a skill
now says to keep sources in a directory, it says to record each source with
the tool; where it says to file the article in the supplied shape, it names
the tool. Skill text is written by the most capable tier under the
publisher's prose rules.

Every structured input the runtime hands a role is introduced on its line in
the concrete paths, in the form `- <label>, <what it is>: <path>`. The
sentence lives beside the input's declaration in the code. The inputs to
introduce are the capture, the changes, the site capture, the statistics
series, the delivered coverage, the edition file for standards and the
finish, the held source descriptors, the held evidence, the held stories, the
makeup, and the current, published and earlier articles. The files themselves
stay files.

### Feedback and the repair

A filing is checked when the tool is called, with the same parsers the
acceptance uses. The acceptance at the end of the shift still runs, collects
every problem instead of stopping at the first, and judges the shift. The one
repair stays. Its prompt lists every problem and, for each hand-over that is
missing or wrong, names the tool that files it.

### When the server does not start

The launch tells each harness that the server is required, where the harness
allows it: Codex is given `required = true` for the server, so the harness
refuses to start without it. Claude Code names a server that failed to load
in the first event of its stream, and the runtime reads that field. In
addition, an attempt that exited 0 while its `tools.jsonl` holds no
initialize record ran its shift without tools. In these cases the runtime
records the day as failed with a message saying the tool server did not
start for the task, and does not offer the role a repair. This is a fault in
Gazette or its installation, not in the role's work.

An attempt that exits non-zero, or dies by a signal, is a launch failure,
not a filing problem: the role never finished its work, and a prompt asking
it to fix a hand-over would describe nothing it did. The runtime relaunches
the shift once with the same prompt, in a fresh attempt directory and with
no repair text. If the relaunch also fails to exit 0, the day fails with the
harness's exit status, adding that the tool server was never initialized
when neither attempt's `tools.jsonl` holds an initialize record. The one
repair, with its problem list, is reserved for an attempt that exited 0 and
left an unacceptable hand-over (the designer's call, replacing the repair of
a non-zero exit).

### Exit codes

`gazette day` exits 0 when the day progressed or published, 1 when it is
waiting, 2 when the command itself failed, and a distinct non-zero code when
the day's outcome is failed. The result file is written as today. Run again
for a date whose result is already failed, the command exits with the failed
code again: the exit code reports the day's outcome whenever it is asked, so
a timer unit stays red until the date changes (the designer's call).

### Harness launch

The invocation directory holds the harness's server configuration. For
Claude Code the runtime writes a JSON file naming the server's command and
arguments and passes `--mcp-config <file> --strict-mcp-config`. For Codex it
passes `-c` overrides for the server's `command`, `args` and `required`. The
command is the gazette binary's own path; the arguments are the subcommand,
the newsroom root and the invocation directory. The test that pins each
harness's argument list is updated to the new lines. The default tool
timeout of each harness is ample for rendering an article; the builder may
raise it explicitly if a test shows otherwise.

### The fake harness

The fake harness used by the tests reads the server configuration from its
arguments the way a real harness would, starts the server, and files through
the tools for at least the reporter, the writer and the desk finish. Scenarios
cover: an accepted filing; a refused filing whose answer lists two problems;
an accepted filing whose answer names the work still owed; a shift that files
nothing and is repaired with a prompt naming the tool; a launch failure
relaunched once without repair text; a server that cannot start, ending in a
failed day with the distinct exit code; and the generated schema refusing an
unknown field.

## Two craft fixes that ride with this patch

Both belong to the desk's skills and need no machinery.

- The front page's brief slot carries the brief as the reader will meet it:
  its headline and its standfirst. What the writer should fold into it, and
  from where, belongs in the brief's commission.
- A commission says what the piece says and where its facts come from. It
  does not list what the piece must not claim; the limits of the record are
  stated once, as facts about the subject, in the commission's account of the
  sources.

## Left to the builder

- Hand-written protocol loop or a crate.
- The subcommand's name and the failed day's exit code value.
- The exact wording of each input introduction and each tool and field
  description, under the publisher's prose rules.
- How `Slug` and other wrapped strings state their rules in the schema.
- Whether `gazette render` stays.

## The next piece of work: the copy desk

After an edition shows the tools working, Gazette gets a copy desk. The
record of USA Today places it as the last hand before the press, after the
editors: one desk for all news, copy editors grouped around a single desk
under four television sets, between the editors and production (Seelye, CJR
March/April 1983). Its remit is form. The documented failure of USA Today's
editing is editors reaching into substance: "the facts the reporters felt
were important got lost in the editing" (Prichard, The Making of McPaper,
p. 179), a wire lead purged of its negative finding before page one (CJR
May/June 1985), and the "whomp-up factor", an editor adding sentences for
impact that can be wrong (AJR 2004). The copy desk's test is that after its
pass every sentence still says what the writer's sentence said.

In Gazette the copy desk is a role bound to the standard tier, with one
shift per edition after the desk's finish and before the press, and one after
a correction. It may add a link to a repository or page the article names,
a caption, a figure where a retained image fits, and consistency of names and
numbers. It never adds a fact, moves the lead or writes a headline. The
article gains a link element and the figure keeps its caption. Presentation
as a deliberate decision, which USA Today made story by story, "Should some
be put in a graphic? Should some be put in a list? Should some be packaged in
a sidebar" (Prichard, p. 308), becomes a skill for the desk and the writer.
The production editor's job, the liaison between news and production
(Prichard, p. 75), becomes the press's own checks: a page with a dead link, a
missing asset or an uncaptioned figure does not go out, and the copy desk
hears why.

## Sources

- Sif Baksh, *Building AI Agents for Network Operations* (2026),
  `buildingaiagentsfornetworkoperations.epub`, sha256 e9b645a6…:
  `EPUB/Chapter_8.xhtml#h1_180` Deciding when MCP is useful, `#h1_182`
  Designing stable MCP tool contracts, `#h1_183` Avoiding common MCP design
  mistakes, each read in full; `EPUB/Chapter_4.xhtml#h1_83` Understanding why
  structured output matters for NetOps and `#h1_89` Validating structured
  output before using it, each read in full.
- Rush Shahani, *Building Reliable AI Systems* (2026),
  `Building_Reliable_AI_Systems.epub`, sha256 f7a4a2e0…:
  `OEBPS/Text/chapter-7.html#p10` through `#p45`, sections 7.1 to 7.3, read
  in full.
- Peter Prichard, *The Making of McPaper* (1987), pp. 75, 179, 308, 311.
- Katharine Seelye, "Neuharth's technicolor baby", *Columbia Journalism
  Review*, March/April 1983.
- McNichol and Carlson, "Neuharth's technicolor baby, Part II", *Columbia
  Journalism Review*, May/June 1985.
- Rachel Smolkin, "The Next Generation", *American Journalism Review*,
  April/May 2004.
