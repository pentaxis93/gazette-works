//! One sentence for each structured file or address the runtime hands a
//! role, printed beside it so the role knows what it is reading.

/// The introduction of a labelled input, when the input is a structured file
/// or an address. Prose inputs carry none. A label with a parenthesised slug, such as
/// `current brief (cache-rules)`, is introduced by its stem.
pub(crate) fn introduce(label: &str) -> Option<&'static str> {
    let stem = label.split(" (").next().unwrap_or(label);
    INTRODUCTIONS
        .iter()
        .find(|(name, _)| *name == stem)
        .map(|(_, sentence)| *sentence)
}

const INTRODUCTIONS: &[(&str, &str)] = &[
    (
        "article",
        "One article the press prints today, headed by its key: its headline, its running text one text to a block exactly as a link's words are matched against it, and the sources it cites, each by its name with the address a link to it gives.",
    ),
    (
        "Gazette's own pages",
        "Gazette's own pages as paths on the site: the day's edition with each story and brief in its place, then the stories, briefs and editions of the ninety days before, newest first, each story named with its place in the edition that first printed it.",
    ),
    (
        "capture",
        "The seed as Gazette retained it today, as JSON: which repositories answered, what was fetched and where the retained copies and the source checkout live.",
    ),
    (
        "changes",
        "What moved since the last capture, as JSON: each repository's new commits with their subjects, its new tags and, under moved_tags, the tags that now name another object, and the day's statistics beside the previous day's. Its notes say what the commit lists leave out, such as a branch listed by its latest commits alone.",
    ),
    (
        "site",
        "The public site as captured today: its statistics and the pages fetched, listed in site.json with the file holding each. The note in site.json, when there is one, says the pages carry no readable text and whether scripts fill them in the reader's browser.",
    ),
    (
        "statistics series",
        "WeForge's published statistics, one JSON line per day Gazette collected them.",
    ),
    (
        "published stories",
        "Every story and brief Gazette has published, in order of publication, each with its id, the place it ran in on the front page of its date (the lead, the long view, the talker, a story under “Also today” or a brief), its headline and standfirst, and the notice of a corrected one, which keeps the place it first ran in; this is what readers have been told.",
    ),
    (
        "world reading",
        "What Gazette's earlier budgets read of the world in the sixty days before this edition: each report once, by its address, with the dates it was read, the development each budget recorded and what it was found to bear on.",
    ),
    (
        "statistics record",
        "Gazette's statistics record of WeForge, a directory read-only to you: its codebook.md describes every file, field and name in it, and the ledger and state tables are JSON Lines a query can read whole.",
    ),
    (
        "statistics counts",
        "Counts compiled from the statistics record at collection: each level on the collection day and seven and thirty days before, and the first observations of each kind by day with their totals. A count you print comes from this page or from a query of the record you can show.",
    ),
    (
        "writer's note",
        "The writer's note to the desk, saying where the piece departs from its commission and why; empty when it does not depart.",
    ),
    (
        "delivered coverage",
        "Every story Gazette has published, as JSON: each version's article, sources, receipt and page.",
    ),
    (
        "edition",
        "The day's edition as JSON: for each story and brief, the top of its page, its article, its page, its reporting and commission, the held sources behind it and the findings file standards files for it, with the snapshot, any corrected page and, under changed, the stories and briefs written in this round or revised by the desk since standards last read them.",
    ),
    (
        "revisions",
        "The stories and briefs the finish revised after standards last read them, as JSON: for each, the revised article, the page it makes for a story, the held sources behind it and the findings standards filed on it before the revision.",
    ),
    (
        "edition address",
        "The published edition's public address; read the edition there as a reader would.",
    ),
    (
        "failed corrections",
        "The corrections the desk could not make today, as JSON: each notice, the story it corrects, the notice's file, the problem that stopped it and the task folder holding the attempts. Each notice stays pending for the next day; a new notice for its story replaces it.",
    ),
    (
        "held source descriptors",
        "The held sources you may cite, as a JSON list of descriptor paths; a citation is one of these paths.",
    ),
    (
        "held evidence",
        "The newsroom's retained sources: each descriptor under sources/ names its public address, capture time and retained copy.",
    ),
    (
        "held stories",
        "Stories held from an earlier day for today's budget, one folder each, with its commission, latest reporting and article; a held long view's commission is long-view.md. Its sources.json lists the held source descriptors behind it by their paths within the newsroom; the story's reporter and writer receive those sources with it.",
    ),
    (
        "makeup",
        "Where the desk placed every story and brief of the edition, as JSON.",
    ),
    (
        "current article",
        "The article as it stands, as JSON in the article's shape.",
    ),
    (
        "current page",
        "The article as it stands, rendered as the page a reader would see.",
    ),
    (
        "current brief",
        "The brief as it stands, as JSON in the article's shape.",
    ),
    (
        "published article",
        "The article as it was published, as JSON in the article's shape.",
    ),
    (
        "earlier uncertainty",
        "The uncertainty note the published article carried, as text.",
    ),
    (
        "day folder",
        "Everything the day produced: each shift's prompt, attempts and output, under tasks/.",
    ),
    (
        "edition page",
        "The published edition's front page as a reader sees it.",
    ),
    (
        "last edition",
        "The front page Gazette published last, as a reader saw it.",
    ),
    (
        "unmerged revision",
        "How the newsroom's own revision of the craft differs from the craft as it now stands, where the developers' changes won a conflict with it; fold what it learned into the skill as it now stands, or let it go.",
    ),
];

#[cfg(test)]
mod tests {
    use super::introduce;

    #[test]
    fn every_structured_input_has_an_introduction() {
        for label in [
            "capture",
            "changes",
            "site",
            "statistics series",
            "published stories",
            "world reading",
            "statistics record",
            "statistics counts",
            "writer's note (client-arrives)",
            "delivered coverage",
            "edition",
            "revisions",
            "edition address",
            "failed corrections",
            "held source descriptors",
            "held evidence",
            "held stories",
            "makeup",
            "current article",
            "current page",
            "current brief (cache-rules)",
            "published article",
            "earlier uncertainty",
            "day folder",
            "edition page",
            "last edition",
            "unmerged revision",
        ] {
            let sentence = introduce(label).unwrap_or_else(|| panic!("{label} has none"));
            assert!(
                sentence.ends_with('.') && sentence.starts_with(char::is_uppercase),
                "{label}"
            );
        }
        for label in [
            "budget",
            "snapshot",
            "notebook",
            "front page",
            "assignment",
            "long view commission",
            "budget story",
            "brief (cache-rules)",
            "reporting",
            "desk's note",
            "first reporting",
            "standards findings",
            "first findings",
            "first finishing note",
            "finishing note",
            "closing findings",
            "correction notice",
            "earlier findings",
            "craft repository",
            "interview command",
            "copy desk report",
        ] {
            assert_eq!(introduce(label), None, "{label}");
        }
    }
}
