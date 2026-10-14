Write nonblank `meeting.md` and `decision.json` in your output directory. Open
`meeting.md` with `## Front page`: the headline and first sentence the desk wants
to run, written as prose. Follow them with the understanding the page gives a
stranger and the question the reporting must answer.

The pitches directory contains the available assignment files; recommendation is the
reporter's accompanying note. Pitch reporting is the reporter's whole pitch output,
including any preliminary reporting left beside the pitches. Observation is a
baseline manifest: its `source_ref` paths lead to bare Git repositories and its
`evidence_ref` paths to captured responses, relative to the newsroom containing
`baselines/`. Observation comparison links the current and previous baselines and
their differences, or marks an initial survey. Beat notes holds the reporter's
saved memory. Delivered coverage lists published stories and versions, with
references relative to the newsroom containing `coverage.json`; only its retained
articles establish what readers have been given. A second meeting also receives
your first `meeting.md` as first meeting note.

Write exactly one of these decision objects, without extra fields:

- `{"decision":"assign","pitch":"<pitch filename>"}`
- `{"decision":"send_back"}`
- `{"decision":"hold"}`

For an assignment, use an existing pitch's filename, including `.md`, without its
directory. That pitch becomes the assignment. For an assignment, `meeting.md` travels with
it to the reporter, writer and finishing editor as the meeting account. Put a
send-back's instructions in `meeting.md`; that file goes to the reporter. For task `editor-meeting-2` in your
output path, only `assign` or `hold` is accepted. A mechanical repair keeps the
same task's choices. Keep all your writes inside the output directory.
