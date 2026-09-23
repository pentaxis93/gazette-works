"""Which newsroom artifacts outlive the commission that produced them.

Gazette's durable record is its publications and the material that supports
them, plus the observation and beat memory a later cycle reads.  Everything
else a commission writes -- dossiers, articles, previews, assessments, reader
passes, requests, returns, assignments, invocations, selections, coverage
snapshots and superseded beat revisions -- is working material that the
commission's own lifecycle removes.

One predicate answers that question for packaging a publication, for the
references beat state may keep, and for cleanup.  It classifies a reference by
its canonical shape alone, so it needs no filesystem access and gives the same
answer before and after the file exists.
"""

from __future__ import annotations

from pathlib import PurePosixPath
import re


_DIGEST = re.compile(r"[0-9a-f]{64}\Z")
_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,127}\Z")


def is_durable(reference: object) -> bool:
    """Return whether a newsroom-relative reference names durable material.

    Durable kinds are retained source bytes (``evidence/<digest>``), a story's
    public source descriptors, the descriptors a story-finding return captured
    without a story, observation baselines, change contexts, and any file inside
    a publication package.  A reference that is not a canonical
    relative path is never durable.
    """
    if not isinstance(reference, str) or not reference:
        return False
    path = PurePosixPath(reference)
    if path.is_absolute() or any(part in ("", ".", "..") for part in path.parts):
        return False
    parts = path.parts
    if len(parts) == 2 and parts[0] == "evidence":
        return bool(_DIGEST.fullmatch(parts[1]))
    if len(parts) == 4 and parts[0] == "stories" and parts[2] == "sources":
        return bool(_NAME.fullmatch(parts[1]) and parts[3].endswith(".json"))
    if len(parts) == 4 and parts[0] == "selections" and parts[2] == "sources":
        return bool(_NAME.fullmatch(parts[1]) and parts[3].endswith(".json"))
    if len(parts) == 2 and parts[0] in {"baselines", "contexts"}:
        return parts[1].endswith(".json") and bool(_NAME.fullmatch(parts[1]))
    if len(parts) >= 3 and parts[0] == "publications":
        return bool(_NAME.fullmatch(parts[1]))
    return False
