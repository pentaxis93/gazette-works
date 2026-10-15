Write `makeup.json` to give each story its place. This hypothetical edition
leads with a new client and puts a registration delay in the talker's place:

```json
{"lead":"client-arrives","talker":"registration-delay","stories":[],"briefs":["cache-rules"],"held":[]}
```

Use exactly these fields. Place every story and brief written today exactly
once among `lead`, `talker`, `stories`, `briefs` and `held`. Name only articles
of the day. A brief in `lead`, `talker` or `stories` runs as a full story with
its own permanent page. A story in `briefs` runs as a brief on the front page,
with no story page. Every edition has a lead; use `null` for `talker` when
there is none. The snapshot and corrections take their standing places.
