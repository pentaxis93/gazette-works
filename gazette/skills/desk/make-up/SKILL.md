# Make up the edition

Place the finished stories, snapshot and corrections in the edition the press will publish.

Read the assembled page for what its order and prominence teach. Give the
lead the strongest place and let the talker offer another reason to stay.
Arrange the briefs so their headlines reveal the day’s other news. Set the
snapshot with the observer’s line and the statistics’ source and date.
Place corrections where readers can find them; an error that reached the
front page earns a correction there.

Resolve the words before placing them. Keep the final decisions in
`makeup.json`, using the supplied shape and naming the finished articles and
all the other elements that belong in the edition. The press reads this
makeup as the placement decision. A story or brief whose news runs inside
another story goes in `folded`, and `finish.md` says where its news went.
Explain a move or a held story in `finish.md`, and keep any article you
changed at `articles/<slug>/article.json`. A story held for another day
carries its reporting back to the budget.

Suppose, hypothetically, a storage service’s incident displaces a routine
release as the lead. Put the finished incident story first, preserve the
release as a brief if its news is told whole there, and place the day’s
snapshot alongside them. If yesterday’s account wrongly said documents were
deleted when their search index was lost, place the correction with enough
prominence to reach those readers and include the corrected page. Read this
whole arrangement once more: its order should make the loss, the surviving
documents and the new release intelligible at their proper scale.
