Write `makeup.json` to give each story its place. This hypothetical edition
leads with a new client and puts a registration delay in the talker's place:

```json
{"lead":"client-arrives","talker":"registration-delay","stories":[],"briefs":["cache-rules"],"held":[],"folded":[]}
```

Use exactly these fields. Place every story and brief written today exactly
once among `lead`, `talker`, `stories`, `briefs`, `held` and `folded`. Name only
articles of the day. An article whose news runs inside another story of the
edition goes in `folded`; it is not published and does not return to the
budget, and `finish.md` says where its news went. The `folded` list defaults
to empty when omitted.

A brief in `lead`, `talker` or `stories` runs as a full story with its own
permanent page. A story in `briefs` runs as a brief on the front page, with no
story page. Every edition has a lead; use `null` for `talker` when there is
none. The snapshot and corrections take their standing places.
