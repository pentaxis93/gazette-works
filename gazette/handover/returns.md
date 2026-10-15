Write `returns.json` when the first finish returns work, and put the sharper
question in `finish.md`. This hypothetical finish asks for more reporting on a
new client and another writing pass on the briefs:

```json
{"returns":[{"shift":"report","story":"client-arrives"},{"shift":"write","story":"briefs"}]}
```

A `report` return names an assignment the conference made or a new
`assignments/<slug>.md` beside the file. A `write` return names a story, a new
`budget-stories/<slug>.md` beside the file, or `briefs` when the day has briefs.
Name at least one return, with each pair of shift and story appearing once.
The file goes only in the first finish. The second finish makes up the edition.
