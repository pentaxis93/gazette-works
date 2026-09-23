Write nonblank `meeting.md` and `decision.json` in your output directory. The
pitches directory contains the available assignment files; recommendation is the
reporter's accompanying note. Delivered coverage lists published stories and
versions, with references relative to the newsroom containing `coverage.json`.
A second meeting also receives your first `meeting.md` as first meeting note.

Write exactly one of these decision objects, without extra fields:

- `{"decision":"assign","pitch":"<pitch filename>"}`
- `{"decision":"send_back"}`
- `{"decision":"hold"}`

For an assignment, use an existing pitch's filename, including `.md`, without its
directory. That pitch becomes the assignment. Put a send-back's instructions in
`meeting.md`; that file goes to the reporter. For task `editor-meeting-2` in your
output path, only `assign` or `hold` is accepted. A mechanical repair keeps the
same task's choices. Keep all your writes inside the output directory.
