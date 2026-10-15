Write `makeup.json` to give each story its place. This hypothetical edition
leads with a new client and puts a registration delay in the talker's place:

```json
{"lead":"client-arrives","talker":"registration-delay","stories":[],"briefs":["cache-rules"],"held":[]}
```

Use exactly these fields. Place every written story once among `lead`, `talker`,
`stories` and `held`, and every brief once among `briefs` and `held`. Name only
stories and briefs of the day, keeping briefs in `briefs` or `held`. Every
edition has a lead; use `null` for `talker` when there is none. The snapshot and
corrections take their standing places.
