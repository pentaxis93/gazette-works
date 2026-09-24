#!/usr/bin/env python3
"""Deterministic file-writing stand-in for Gazette's configured harness."""

from __future__ import annotations

import base64
import json
import os
from pathlib import Path
import sys


NEWSROOM = Path.cwd()
prompt = sys.stdin.read()
record = json.loads((NEWSROOM / "record.json").read_text())
task = record["invocation"]["task"]


def family(value: str) -> str:
    for name in ("reporter-pitch", "reporter-report", "editor-meeting", "editor-finish",
                 "editor-correction", "writer", "standards", "readers-editor"):
        if value.startswith(name): return name
    return value


def path(label: str) -> Path:
    prefix = f"- {label}: "
    for line in prompt.splitlines():
        if line.startswith(prefix): return Path(line[len(prefix):])
    raise RuntimeError(f"prompt lacks {label}")


def optional_path(label: str) -> Path | None:
    prefix = f"- {label}: "
    for line in prompt.splitlines():
        if line.startswith(prefix): return Path(line[len(prefix):])
    return None


def path_list(label: str) -> list[Path]:
    prefix = f"- {label}: "
    for line in prompt.splitlines():
        if line.startswith(prefix):
            return [Path(value) for value in json.loads(line[len(prefix):])]
    raise RuntimeError(f"prompt lacks {label}")


counts_path = NEWSROOM / "work" / ".fake-counts.json"
counts = json.loads(counts_path.read_text()) if counts_path.exists() else {}
name = family(task); index = counts.get(name, 0); counts[name] = index + 1
counts_path.parent.mkdir(parents=True, exist_ok=True)
counts_path.write_text(json.dumps(counts))
plan = json.loads(os.environ.get("GAZETTE_FAKE_PLAN", "{}"))
choice = plan.get(name, "default")
mode = choice[min(index, len(choice) - 1)] if isinstance(choice, list) else choice
out = path("output directory"); out.mkdir(parents=True, exist_ok=True)


def write_json(name: str, value: object) -> None:
    (out / name).parent.mkdir(parents=True, exist_ok=True)
    (out / name).write_text(json.dumps(value), encoding="utf-8")


def writer_article() -> dict:
    descriptors = path_list("held source descriptors")
    citation = descriptors[0].relative_to(NEWSROOM).as_posix() if descriptors else None
    element = {"type": "paragraph", "text": "In this hypothetical move between software hosts, every code file arrives, but the review discussions stay behind. The exported project keeps the chosen changes and loses the arguments that explain them."}
    if citation: element["citations"] = [citation]
    return {"title": "The code moves house. Its memory stays behind.", "standfirst": "A trial export leaves the reasons for code changes on the old host.",
            "body": [element], "uncertainty": "The trial covers one export; whether the discussions can travel separately is still unknown.",
            "disclosure": "Gazette reports on the forge of which it is a part."}


def corrupt_article(value: dict, selected_mode: str) -> None:
    if selected_mode == "type-array":
        value["body"] = [{"type": []}]
    elif selected_mode == "bad-paragraph":
        value["body"] = [{"type": "paragraph"}]
    elif selected_mode == "bad-list":
        value["body"] = [{"type": "list", "style": "ordered", "items": "bad"}]
    elif selected_mode == "bad-comparison":
        value["body"] = [
            {"type": "comparison", "headers": [{"text": "A"}], "rows": [[]]}
        ]
    elif selected_mode == "bad-citation":
        value["body"][0]["citations"] = ["evidence/sources/missing.json"]
    elif selected_mode == "bad-figure":
        value["body"] = [{
            "type": "figure",
            "asset": "evidence/assets/missing.png",
            "alt": "Missing",
            "caption": "Missing.",
        }]


MEETING_NOTE = "The meeting compared both pitches."


def require_direction() -> None:
    if MEETING_NOTE not in path("meeting account").read_text():
        raise RuntimeError(f"{task} lacks the meeting account")
    coverage = path("delivered coverage")
    if coverage != NEWSROOM / "coverage.json":
        raise RuntimeError(f"{task} lacks the delivered coverage")
    json.loads(coverage.read_text())


def require_observation() -> None:
    if not path("observation").is_file() or not path("observation comparison").is_file():
        raise RuntimeError(f"{task} lacks the observation")
    if path("beat notes") != NEWSROOM / "beats":
        raise RuntimeError(f"{task} lacks the beat notes")


if mode == "crash":
    sys.exit(7)
if mode == "missing":
    sys.exit(0)

if name == "reporter-pitch":
    (out / "pitches").mkdir()
    (out / "pitches" / "pitch-a.md").write_text("# The containing story\n\nReport the bounded observation.\n")
    (out / "pitches" / "pitch-b.md").write_text("# The alternate story\n\nReport the visible detail.\n")
    (out / "recommendation.md").write_text("Recommend pitch-a.md.\n")
elif name == "editor-meeting":
    if mode == "require-context" or mode.startswith("coverage-"):
        require_observation()
        reporting = path("pitch reporting")
        if not (reporting / "recommendation.md").is_file() or reporting / "pitches" != path("pitches"):
            raise RuntimeError("meeting lacks the pitch reporting")
        stories = json.loads(path("delivered coverage").read_text())["stories"]
        if mode.startswith("coverage-") and len(stories) != int(mode.removeprefix("coverage-")):
            raise RuntimeError(f"meeting sees {len(stories)} delivered stories")
        mode = "default"
    note = MEETING_NOTE
    if task.endswith("-1") and mode == "send_back":
        note += " The reporter must compare the public consequences of both pitches."
    if task.endswith("-2") and mode == "require-prior":
        if "compare the public consequences of both pitches" not in path("first meeting note").read_text():
            raise RuntimeError("second meeting lacks its prior challenge")
        note += " The revised comparison answers that challenge."
    (out / "meeting.md").write_text(note + "\n")
    decision = {"decision": "assign", "pitch": "pitch-b.md" if mode == "alternate" else "pitch-a.md"}
    if mode == "send_back": decision = {"decision": "send_back"}
    if mode == "hold": decision = {"decision": "hold"}
    if mode == "unknown": decision = {"decision": "assign", "pitch": "absent.md"}
    if mode == "decision-array": decision = {"decision": []}
    write_json("decision.json", decision)
elif name == "reporter-report":
    if mode == "require-direction":
        require_direction(); path("observation"); path("beat notes")
    (out / "reporting.md").write_text("The retained source supports the assigned account.\n")
    (out / "beat.md").write_text("The beat remembers the bounded observation and its source.\n")
    (out / "sources").mkdir()
    (out / "sources" / "source.txt").write_text("retained public source\n")
    source_url = ("https://[" if mode == "bad-source-url"
                  else os.environ.get("GAZETTE_FAKE_SOURCE_URL", "https://source.invalid/item"))
    write_json("sources/source.json", {"public_url": source_url,
        "captured_at": "2026-09-23T00:00:00+00:00", "description": "retained public source",
        "revision": "abc123", "file": "sources/source.txt"})
    if mode == "png":
        png = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=")
        (out / "sources" / "figure.png").write_bytes(png)
        write_json("sources/figure.json", {
            "public_url": "https://source.invalid/figure.png",
            "captured_at": "2026-09-23T00:00:00+00:00",
            "description": "retained public figure",
            "file": "sources/figure.png",
        })
elif name == "writer":
    if mode == "require-direction":
        require_direction()
    current_article = optional_path("current article")
    value = (json.loads(current_article.read_text())
             if current_article is not None else writer_article())
    try:
        if "alternate" in path("assignment").read_text().lower():
            value["title"] = "The alternate account"
    except RuntimeError:
        pass
    descriptors = path_list("held source descriptors")
    if descriptors:
        value["body"][0]["citations"] = [descriptors[0].relative_to(NEWSROOM).as_posix()]
    corrupt_article(value, mode)
    if mode == "null-list":
        value["body"] = [{"type": "list", "style": "ordered", "items": None}]
    if mode == "figure":
        figure = next(json.loads(item.read_text())["file"] for item in descriptors
                      if json.loads(item.read_text())["file"].endswith(".png"))
        value["body"].append({"type": "figure", "asset": figure,
                              "alt": "One pixel", "caption": "A retained chart."})
    if mode == "mixed":
        figure = next(json.loads(item.read_text())["file"] for item in descriptors
                      if json.loads(item.read_text())["file"].endswith(".png"))
        citation = descriptors[0].relative_to(NEWSROOM).as_posix()
        value["body"] = [
            {"type": "paragraph", "text": "Supported opening.",
             "citations": [citation]},
            {"type": "list", "style": "unordered",
             "items": [{"text": "One"}, {"text": "Two"}]},
            {"type": "comparison", "headers": [{"text": "Before"}, {"text": "After"}],
             "rows": [[{"text": "A"}, {"text": "B"}]]},
            {"type": "figure", "asset": figure, "alt": "One pixel",
             "caption": "A retained chart."},
        ]
    if mode == "revise-current":
        if current_article is None:
            raise RuntimeError("returning writer lacks current article")
        current_page = path("current page")
        if value["title"] not in current_page.read_text():
            raise RuntimeError("current page does not render the current article")
        value["standfirst"] = "The returning writer made the requested narrow revision."
    if mode == "note":
        (out / "note.md").write_text("The assignment keeps the reader outside.\n")
    write_json("article.json", value)
elif name == "standards":
    (out / "findings.md").write_text("The page was read first and its source was examined.\n")
elif name == "editor-finish":
    if mode.startswith("require-context"):
        mode = mode.removeprefix("require-context").removeprefix("-") or "default"
        require_direction()
        if path("beat notes") != NEWSROOM / "beats" or not (NEWSROOM / "beats" / "beat.md").is_file():
            raise RuntimeError("finishing editor lacks the beat notes")
    note = "The finished page answers the assignment."
    if task.endswith("-1") and mode in {"send_reporter", "send_writer"}:
        note += " The next version must make the central consequence visible."
    if task.endswith("-2") and mode == "require-prior":
        if "make the central consequence visible" not in path("first finishing note").read_text():
            raise RuntimeError("second finish lacks its prior challenge")
        note += " The next version now makes that consequence visible."
    if mode == "require-writer-note":
        if "keeps the reader outside" not in path("writer's note").read_text():
            raise RuntimeError("finishing editor lacks the writer's note")
    (out / "finish.md").write_text(note + "\n")
    value = json.loads(path("writer article").read_text())
    if mode in {"edit-title", "edit-title-send-writer", "edit-title-send-reporter"}:
        value["title"] = "A carefully edited account"
    corrupt_article(value, mode)
    write_json("article.json", value)
    decision = {"decision": "approve"}
    if mode == "send_reporter": decision = {"decision": "send_back", "target": "reporter"}
    if mode == "send_writer": decision = {"decision": "send_back", "target": "writer"}
    if mode == "edit-title-send-writer": decision = {"decision": "send_back", "target": "writer"}
    if mode == "edit-title-send-reporter": decision = {"decision": "send_back", "target": "reporter"}
    if mode == "spike": decision = {"decision": "spike"}
    if mode == "send_again": decision = {"decision": "send_back", "target": "writer"}
    if mode == "decision-array": decision = {"decision": []}
    write_json("decision.json", decision)
elif name == "readers-editor":
    if mode == "require-review-inputs":
        outcome = json.loads(path("cycle outcome").read_text())
        if outcome.get("outcome") != "approved":
            raise RuntimeError("reader's editor lacks the current outcome")
        require_observation()
    (out / "critique.md").write_text("The cycle's consequential choices were reviewed.\n")
    learning = {"craft": {}, "corrections": []}
    if mode == "revise":
        (out / "craft").mkdir()
        (out / "craft" / "reporter.md").write_text(
            "# Reporter\n\nA learned fixture lesson.\n"
        )
        learning["craft"] = {"reporter": "craft/reporter.md"}
    if mode == "correct":
        coverage = json.loads(path("delivered coverage").read_text())
        (out / "corrections").mkdir(); (out / "corrections" / "notice.md").write_text("A material statement needs correction.\n")
        learning["corrections"] = [{"story_id": coverage["stories"][0]["story_id"],
                                     "notice": "corrections/notice.md"}]
    if mode == "malformed-learning":
        learning["corrections"] = [{"story_id": [], "notice": None}]
    write_json("learning.json", learning)
elif name == "editor-correction":
    article_path = path("published article")
    value = json.loads(article_path.read_text())
    corrupt_article(value, mode)
    write_json("article.json", value)
    (out / "notice.md").write_text("Gazette corrected the material statement.\n")
else:
    raise RuntimeError(f"unknown task {task}")
