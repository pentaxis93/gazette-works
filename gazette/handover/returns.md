Write `returns.json` when the first finish returns work, and put the sharper
question in `finish.md`. This hypothetical finish asks for more reporting on a
new client and another writing pass on the briefs:

```json
{"returns":[{"shift":"report","story":"client-arrives"},{"shift":"write","story":"briefs"}]}
```

A `report` return names an assignment of the day: one from the conference or
a new `assignments/<slug>.md` beside this file. Its writer follows the reporting
automatically. A `write` return names a full story of the day, a new
`budget-stories/<slug>.md` beside this file, or `briefs`.

The `briefs` return sends every brief of the day to the briefs writer together,
including any new `briefs/<slug>.md` filed beside `returns.json`. Use it when
the day already has a brief or you commission one here. Return briefs by
`briefs`, never by an individual slug.

Give each new assignment a `report` return and each new budget story a `write`
return. New briefs need the `briefs` write return. Choose a new slug for each
commission, unused today and unique across the three folders.

Name at least one return, with each pair of shift and story appearing once.
The file goes only in the first finish. The second finish makes up the edition.
