"""The Gazette newspaper day: launch roles, route decisions, deliver and learn."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile

from . import agents
from .craft import CraftError, ROLES, apply_learning
from .handover import (HandoverError, assemble_prompt, citation_refs,
                       finish_decision, learning, meeting_decision, safe_relative,
                       source_descriptor)
from .observe import ObservationError, capture_baseline, change_context, read_baseline, verify_seed
from .publish import publish_selected, stage_candidate
from .records import (canonical_json_bytes, create_newsroom, newsroom_lock, read_record,
                      replace_record, validate_cycle_id, write_cycle,
                      write_immutable_artifact, write_immutable_json)
from .render import RenderError, render_to_directory, validate_png
from .routing import RoutingError, launch_facts, load_snapshot, verify_executables


class CycleError(RuntimeError):
    pass


def _save(newsroom: Path, record: dict, **values) -> dict:
    replacement = dict(record)
    replacement.update(values)
    replace_record(newsroom, replacement, record["revision"])
    return read_record(newsroom)


def _atomic_json(path: Path, value: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    descriptor, temporary = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent)
    try:
        with os.fdopen(descriptor, "wb") as handle:
            handle.write(canonical_json_bytes(value))
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(temporary, path)
        parent = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
        try:
            os.fsync(parent)
        finally:
            os.close(parent)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def _prose(path: Path, label: str) -> str:
    if path.is_symlink() or not path.is_file():
        raise HandoverError(f"{label} is missing")
    try:
        value = path.read_text(encoding="utf-8")
    except UnicodeDecodeError as exc:
        raise HandoverError(f"{label} is not UTF-8") from exc
    if not value.strip():
        raise HandoverError(f"{label} is empty")
    return value


def _relative_to(newsroom: Path, path: Path) -> str:
    try:
        return path.relative_to(newsroom).as_posix()
    except ValueError as exc:
        raise CycleError("newsroom output escaped the newsroom") from exc


def _task_role(task: str) -> tuple[str, str]:
    if task.startswith("reporter-pitch"):
        return "reporter", "reporter-pitch"
    if task.startswith("reporter-report"):
        return "reporter", "reporter-report"
    if task.startswith("editor-meeting"):
        return "editor", "editor-meeting"
    if task.startswith("editor-finish"):
        return "editor", "editor-finish"
    if task.startswith("editor-correction"):
        return "editor", "editor-correction"
    if task.startswith("writer"):
        return "writer", "writer"
    if task.startswith("standards"):
        return "standards", "standards"
    if task == "readers-editor":
        return "readers-editor", "readers-editor"
    raise CycleError(f"unknown role task {task}")


def _render_handover(config, output: Path, progress: dict, *, notice: str | None = None) -> dict:
    story_id = progress.get("story_id") or progress.get("correction_story")
    if not isinstance(story_id, str):
        raise HandoverError("article task has no saved story ID")
    try:
        return render_to_directory(
            config.newsroom,
            output / "article.json",
            story_id,
            output / "preview",
            config.publication.public_base_url,
            correction_notice=notice,
        )
    except (RenderError, HandoverError) as exc:
        raise HandoverError(str(exc)) from exc


def _validate_output(config, task: str, output: Path, progress: dict) -> dict:
    if task.startswith("reporter-pitch"):
        _prose(output / "recommendation.md", "reporter recommendation")
        pitches = {
            path.name
            for path in (output / "pitches").glob("*.md")
            if path.is_file() and not path.is_symlink() and _prose(path, "pitch")
        }
        if not pitches:
            raise HandoverError("reporter returned no pitch files")
        return {"pitches": sorted(pitches)}
    if task.startswith("editor-meeting"):
        _prose(output / "meeting.md", "story meeting")
        decision = meeting_decision(output / "decision.json", set(progress["pitches"]),
                                    send_back_used=bool(progress.get("meeting_sendback")))
        return {"decision": decision}
    if task.startswith("reporter-report"):
        _prose(output / "reporting.md", "reporting")
        _prose(output / "beat.md", "beat memory")
        sources = []
        source_dir = output / "sources"
        if source_dir.exists():
            for descriptor in sorted(source_dir.glob("*.json")):
                value = source_descriptor(descriptor)
                body = output / safe_relative(value["file"], "captured source file")
                if body.is_symlink() or not body.is_file():
                    raise HandoverError(f"captured source file {value['file']} is missing")
                if body.suffix.lower() == ".png":
                    try:
                        validate_png(body.read_bytes())
                    except RenderError as exc:
                        raise HandoverError(str(exc)) from exc
                sources.append(descriptor)
        return {"sources": sources}
    if task.startswith("writer"):
        rendered = _render_handover(config, output, progress)
        note = output / "note.md"
        if note.exists() or note.is_symlink():
            _prose(note, "writer's note")
        return {"article": rendered["article"], "note": note.is_file() and not note.is_symlink()}
    if task.startswith("standards"):
        _prose(output / "findings.md", "standards findings")
        return {}
    if task.startswith("editor-finish"):
        _prose(output / "finish.md", "finishing note")
        rendered = _render_handover(config, output, progress)
        decision = finish_decision(output / "decision.json",
                                   send_back_used=bool(progress.get("finish_sendback")))
        return {"article": rendered["article"], "decision": decision}
    if task.startswith("editor-correction"):
        notice = _prose(output / "notice.md", "public correction notice")
        rendered = _render_handover(config, output, progress, notice=notice)
        return {"article": rendered["article"]}
    if task == "readers-editor":
        _prose(output / "critique.md", "reader's-editor critique")
        value = learning(output / "learning.json")
        for role, reference in value["craft"].items():
            if role not in ROLES:
                raise HandoverError(f"unknown craft replacement {role}")
            _prose(output / safe_relative(reference, "craft replacement"), f"{role} craft replacement")
        coverage = _coverage(Path(config.newsroom))
        delivered = {story["story_id"] for story in coverage["stories"]}
        for item in value["corrections"]:
            if not isinstance(item, dict) or set(item) != {"story_id", "notice"}:
                raise HandoverError("correction must name story_id and notice")
            if item["story_id"] not in delivered:
                raise HandoverError("correction names an undelivered story")
            _prose(output / safe_relative(item["notice"], "correction notice"), "correction notice")
        return {"learning": value}
    raise HandoverError(f"unknown output task {task}")


def _invoke(config, snapshot, record: dict, task: str, paths: dict[str, str],
            *, env=None) -> tuple[dict, Path, dict]:
    """Run or recover one hand-over, returning one mechanical repair at most."""
    newsroom = Path(config.newsroom)
    cycle = record["active_cycle"]
    role, note = _task_role(task)
    task_root = newsroom / "work" / cycle / "tasks" / task
    task_root.mkdir(parents=True, exist_ok=True)
    inputs_path = task_root / "inputs.json"
    if inputs_path.exists():
        if json.loads(inputs_path.read_text()) != paths:
            raise CycleError(f"saved inputs changed for {task}")
    else:
        _atomic_json(inputs_path, paths)
    progress = dict(record.get("progress") or {})
    accepted = dict(progress.get("accepted_tasks") or {})
    if task in accepted:
        output = newsroom / accepted[task]
        meta = _validate_output(config, task, output, progress)
        return record, output, meta
    failures = dict(progress.get("failed_tasks") or {})
    if task in failures:
        output = task_root / failures[task]["attempt"] / "output"
        return record, output, {"failure": failures[task]["problem"]}

    def accept(output: Path, meta: dict) -> tuple[dict, Path, dict]:
        current = read_record(newsroom)
        current_progress = dict(current.get("progress") or {})
        saved = dict(current_progress.get("accepted_tasks") or {})
        saved[task] = _relative_to(newsroom, output)
        current_progress["accepted_tasks"] = saved
        return _save(newsroom, current, invocation=None, progress=current_progress), output, meta

    def fail(output: Path, problem: str) -> tuple[dict, Path, dict]:
        current = read_record(newsroom)
        current_progress = dict(current.get("progress") or {})
        saved = dict(current_progress.get("failed_tasks") or {})
        saved[task] = {"attempt": output.parent.name, "problem": problem}
        current_progress["failed_tasks"] = saved
        return _save(newsroom, current, invocation=None, progress=current_progress), output, {"failure": problem}
    repair_count = 0
    serial = 0
    repair_problem = None
    invocation = record.get("invocation")
    if isinstance(invocation, dict) and invocation.get("task") == task:
        serial = int(invocation.get("serial", 1))
        repair_count = int(invocation.get("repair_count", 0))
        repair_problem = invocation.get("repair_problem")
    elif invocation:
        raise CycleError("another agent invocation is unresolved")
    while True:
        if serial:
            invocation = read_record(newsroom).get("invocation") or {}
            directory = newsroom / invocation["dir"]
            output = directory / "output"
            live = agents.invocation_liveness(directory)
            if live:
                raise CycleError(live)
            exit_facts = agents.read_json(directory / agents.EXIT)
            coordinator_interrupted = (
                bool(exit_facts) and exit_facts.get("interrupted_by") is not None
            )
            if exit_facts and exit_facts.get("returncode") == 0:
                try:
                    current_progress = dict(read_record(newsroom).get("progress") or {})
                    meta = _validate_output(config, task, output, current_progress)
                    return accept(output, meta)
                except (HandoverError, RenderError) as exc:
                    if not coordinator_interrupted:
                        problem = str(exc)
                        if repair_count >= 1:
                            return fail(output, problem)
                        repair_count += 1
                        repair_problem = problem
            elif exit_facts and not coordinator_interrupted:
                problem = f"agent exited with status {exit_facts.get('returncode')}"
                if repair_count >= 1:
                    return fail(output, problem)
                repair_count += 1
                repair_problem = problem
            # An incomplete interrupted launch is rerun from its saved inputs.
        serial += 1
        directory = task_root / f"attempt-{serial}"
        output = directory / "output"
        if directory.exists():
            shutil.rmtree(directory)
        output.mkdir(parents=True)
        prompt_paths = dict(paths) | {"output directory": str(output)}
        prompt = assemble_prompt(newsroom, note, prompt_paths,
                                 repair=repair_problem if repair_count else None)
        current = read_record(newsroom)
        invocation = {"task": task, "role": role, "dir": _relative_to(newsroom, directory),
                      "serial": serial, "repair_count": repair_count,
                      "repair_problem": repair_problem}
        record = _save(newsroom, current, task=task, invocation=invocation)
        try:
            agents.launch(snapshot.for_role(role), newsroom, directory, prompt,
                          facts=launch_facts(snapshot, role, note), env=env)
        except agents.Interrupted as exc:
            raise CycleError(str(exc)) from exc
        except (agents.LaunchError, agents.ProcessGroupStillRunning) as exc:
            raise CycleError(str(exc)) from exc


def _accept_sources(newsroom: Path, output: Path, descriptors: list[Path]) -> list[str]:
    accepted = []
    for path in descriptors:
        value = source_descriptor(path)
        body = output / value["file"]
        payload = body.read_bytes()
        digest = hashlib.sha256(payload).hexdigest()
        if body.suffix.lower() == ".png":
            body_ref = f"evidence/assets/{digest}.png"
        else:
            body_ref = f"evidence/held/{digest}"
        write_immutable_artifact(newsroom, body_ref, payload)
        durable = dict(value) | {"file": body_ref}
        descriptor_digest = hashlib.sha256(canonical_json_bytes(durable)).hexdigest()
        reference = f"evidence/sources/{descriptor_digest}.json"
        write_immutable_json(newsroom, reference, durable)
        accepted.append(reference)
    return accepted


def _coverage(newsroom: Path) -> dict:
    try:
        value = json.loads((Path(newsroom) / "coverage.json").read_text())
    except (OSError, ValueError) as exc:
        raise CycleError("coverage.json is unreadable") from exc
    if not isinstance(value, dict) or not isinstance(value.get("stories"), list):
        raise CycleError("coverage.json has an invalid shape")
    return value


def _write_coverage(newsroom: Path, value: dict) -> None:
    _atomic_json(Path(newsroom) / "coverage.json", value)


def _record_delivery(newsroom: Path, prepared: dict, *, correction: bool) -> None:
    coverage = _coverage(newsroom)
    selection = prepared["selection"]
    story_id = selection["story_id"]
    story = next((item for item in coverage["stories"] if item["story_id"] == story_id), None)
    if story is None:
        story = {"story_id": story_id, "current_version": None, "versions": []}
        coverage["stories"].append(story)
    version = {
        "kind": "correction" if correction else "article",
        "article": selection["article"],
        "sources": selection["sources"],
        "receipt_ref": prepared["receipt_ref"],
        "release_id": prepared["release_id"],
        "url": prepared.get("article_path"),
    }
    if not any(item.get("receipt_ref") == version["receipt_ref"] for item in story["versions"]):
        story["versions"].append(version)
    story["current_version"] = len(story["versions"]) - 1
    _write_coverage(newsroom, coverage)


def _pending_corrections(newsroom: Path) -> list[tuple[str, dict]]:
    result = []
    for path in sorted((Path(newsroom) / "corrections").glob("*.json")):
        identifier = path.stem
        if not (Path(newsroom) / "corrections" / "resolved" / f"{identifier}.json").exists():
            result.append((identifier, json.loads(path.read_text())))
    return result


def _story(newsroom: Path, story_id: str) -> dict:
    coverage = _coverage(newsroom)
    story = next((item for item in coverage["stories"] if item["story_id"] == story_id), None)
    if story is None or story.get("current_version") is None:
        raise CycleError(f"correction story {story_id} is not delivered")
    return story["versions"][story["current_version"]]


def _advance(record: dict, **progress_values) -> dict:
    progress = dict(record.get("progress") or {})
    progress.update(progress_values)
    return progress


def _progress(record: dict, *required: str) -> dict:
    progress = dict(record.get("progress") or {})
    missing = [key for key in required if key not in progress]
    if missing:
        raise CycleError(
            f"newsroom stage {record.get('stage')} is missing progress key {missing[0]}"
        )
    return progress


def _settle_completed(newsroom: Path, cycle_id: str) -> bool:
    result = newsroom / "cycles" / f"{cycle_id}.json"
    if not result.exists():
        return False
    _remove_cycle_work(newsroom, cycle_id)
    record = read_record(newsroom)
    if record.get("active_cycle") == cycle_id:
        _save(newsroom, record, active_cycle=None, stage="idle", task=None, invocation=None,
              progress=None, selection_ref=None, publication=None)
    return True


def _remove_cycle_work(newsroom: Path, cycle_id: str) -> None:
    work = newsroom / "work" / cycle_id
    shutil.rmtree(work, ignore_errors=True)
    if work.exists() or work.is_symlink():
        raise CycleError(f"cycle {cycle_id} working folder could not be removed")


def _finish_cycle(newsroom: Path, record: dict, *, review_failure: str | None = None) -> None:
    cycle = record["active_cycle"]
    progress = record.get("progress") or {}
    summary = {
        "cycle": cycle,
        "outcome": record.get("outcome"),
        "baseline_ref": progress.get("baseline_ref"),
        "delivery_ref": record.get("delivery_ref"),
        "reviewed": review_failure is None,
        "review_failure": review_failure,
    }
    write_cycle(newsroom, cycle, summary)
    _remove_cycle_work(newsroom, cycle)
    current = read_record(newsroom)
    _save(newsroom, current, active_cycle=None, stage="idle", task=None, invocation=None,
          progress=None, selection_ref=None, publication=None)


def _review(config, snapshot, record: dict, *, env=None) -> int:
    newsroom = Path(config.newsroom)
    cycle = record["active_cycle"]
    outcome_path = newsroom / "work" / cycle / "review-outcome.json"
    outcome = {"cycle": cycle, "outcome": record.get("outcome")}
    if outcome_path.exists():
        if _read_json_object(outcome_path, "saved review outcome") != outcome:
            raise CycleError("saved review outcome changed")
    else:
        _atomic_json(outcome_path, outcome)
    paths = {
        "completed cycle": str(newsroom / "work" / cycle),
        "cycle outcome": str(outcome_path),
        "delivered coverage": str(newsroom / "coverage.json"),
        "published releases": str(newsroom / "publications"),
        "newsroom craft repository": str(newsroom / "craft"),
        "beat notes": str(newsroom / "beats"),
    }
    progress = record.get("progress") or {}
    if progress.get("baseline_ref"):
        paths["observation"] = str(newsroom / progress["baseline_ref"])
    if progress.get("change_ref"):
        paths["observation comparison"] = str(newsroom / progress["change_ref"])
    record, output, meta = _invoke(config, snapshot, record, "readers-editor", paths, env=env)
    if meta.get("failure"):
        diagnostic = f"Reader's editor hand-over failed after repair: {meta['failure']}\n"
        write_immutable_artifact(newsroom, f"cycles/{cycle}-review-failure.txt", diagnostic.encode())
        _finish_cycle(newsroom, record, review_failure=meta["failure"])
        return 0
    value = meta["learning"]
    replacements = {role: output / safe_relative(reference, "craft replacement")
                    for role, reference in value["craft"].items()}
    try:
        apply_learning(newsroom, replacements)
    except CraftError as exc:
        raise CycleError(str(exc)) from exc
    for item in value["corrections"]:
        notice = (output / safe_relative(item["notice"], "correction notice")).read_bytes()
        identifier = hashlib.sha256(canonical_json_bytes({
            "cycle": cycle,
            "story_id": item["story_id"],
            "notice": notice.decode(),
        })).hexdigest()[:24]
        notice_ref = write_immutable_artifact(newsroom, f"corrections/notices/{identifier}.md", notice)
        write_immutable_json(newsroom, f"corrections/{identifier}.json",
                             {"story_id": item["story_id"], "notice_ref": notice_ref,
                              "origin_cycle": cycle})
    _finish_cycle(newsroom, record)
    return 0


def _hold(newsroom: Path, record: dict, problem: str) -> dict:
    return _save(
        newsroom,
        record,
        outcome="hold",
        stage="review",
        progress=_advance(record, failure=problem),
    )


def _stage_corrections(config, snapshot, record: dict, *, env=None) -> dict:
    newsroom = Path(config.newsroom)
    pending = _pending_corrections(newsroom)
    if not pending:
        return _save(newsroom, record, stage="observing")

    identifier, notice = pending[0]
    progress = _progress(record)
    if (progress.get("correction_id"), progress.get("correction_story")) != (
            identifier, notice["story_id"]):
        progress.update({
            "correction_id": identifier,
            "correction_story": notice["story_id"],
        })
        return _save(newsroom, record, progress=progress)

    version = _story(newsroom, notice["story_id"])
    task = f"editor-correction-{identifier}"
    paths = {
        "correction notice": str(newsroom / notice["notice_ref"]),
        "published article": str(newsroom / version["article"]["ref"]),
        "held source descriptors": json.dumps([
            str(newsroom / reference) for reference in version["sources"]
        ]),
    }
    record, output, meta = _invoke(
        config, snapshot, record, task, paths, env=env
    )
    if meta.get("failure"):
        return _hold(newsroom, record, meta["failure"])

    public_notice = _prose(output / "notice.md", "public correction notice")
    source_refs = list(dict.fromkeys(citation_refs(meta["article"])))
    selection_ref = stage_candidate(
        newsroom,
        f"correction-{identifier}",
        notice["story_id"],
        output / "article.json",
        output / "preview",
        source_refs,
        correction=True,
        notice=public_notice,
    )
    return _save(
        newsroom,
        record,
        stage="correction-delivery",
        selection_ref=selection_ref,
        publication=None,
    )


def _stage_correction_delivery(config, record: dict) -> dict | int:
    newsroom = Path(config.newsroom)
    progress = _progress(record, "correction_id")
    result = publish_selected(config, _locked=True)
    if result.get("status") != "delivered":
        return 1
    _record_delivery(newsroom, result, correction=True)
    write_immutable_json(
        newsroom,
        f"corrections/resolved/{progress['correction_id']}.json",
        {"receipt_ref": result["receipt_ref"], "release_id": result["release_id"]},
    )
    return _save(
        newsroom,
        read_record(newsroom),
        stage="corrections",
        selection_ref=None,
        publication=None,
        delivery_ref=result["receipt_ref"],
    )


def _observation_checkpoint(path: Path) -> dict | None:
    if not path.exists():
        return None
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise CycleError("saved observation checkpoint is unreadable") from exc
    if not isinstance(value, dict):
        raise CycleError("saved observation checkpoint has an invalid shape")
    return value


def _read_json_object(path: Path, label: str) -> dict:
    if path.is_symlink() or not path.is_file():
        raise CycleError(f"{label} is missing")
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, json.JSONDecodeError) as exc:
        raise CycleError(f"{label} is unreadable") from exc
    if not isinstance(value, dict):
        raise CycleError(f"{label} has an invalid shape")
    return value


def _recoverable_baselines(newsroom: Path, known: set[str]) -> list[str]:
    recovered = []
    for path in (newsroom / "baselines").glob("*.json"):
        reference = path.relative_to(newsroom).as_posix()
        if reference in known:
            continue
        try:
            read_baseline(newsroom, reference)
        except ObservationError:
            continue
        recovered.append(reference)
    return sorted(recovered)


def _stage_observing(config, record: dict) -> dict:
    newsroom = Path(config.newsroom)
    cycle = record["active_cycle"]
    progress = _progress(record)
    checkpoint_path = newsroom / "work" / cycle / "observation.json"
    checkpoint = _observation_checkpoint(checkpoint_path)

    if checkpoint is None:
        checkpoint = {
            "phase": "capturing",
            "known_baselines": sorted(
                path.relative_to(newsroom).as_posix()
                for path in (newsroom / "baselines").glob("*.json")
            ),
        }
        _atomic_json(checkpoint_path, checkpoint)

    baseline_ref = checkpoint.get("baseline_ref")
    if not isinstance(baseline_ref, str):
        known_baselines = checkpoint.get("known_baselines")
        if (checkpoint.get("phase") != "capturing"
                or not isinstance(known_baselines, list)
                or any(not isinstance(reference, str) for reference in known_baselines)):
            raise CycleError("saved observation checkpoint has an invalid shape")
        known = set(known_baselines)
        recovered = _recoverable_baselines(newsroom, known)
        if len(recovered) > 1:
            raise CycleError("observation recovery found multiple unclaimed baselines")
        if recovered:
            baseline_ref = recovered[0]
        else:
            baseline_ref, _manifest = capture_baseline(config, newsroom)
        checkpoint = {"phase": "baseline", "baseline_ref": baseline_ref}
        _atomic_json(checkpoint_path, checkpoint)

    baseline_path = newsroom / baseline_ref
    if not baseline_ref.startswith("baselines/"):
        raise CycleError("saved observation baseline is invalid")
    try:
        read_baseline(newsroom, baseline_ref)
    except ObservationError as exc:
        raise CycleError(str(exc)) from exc
    if progress.get("baseline_ref") != baseline_ref:
        progress["baseline_ref"] = baseline_ref
        return _save(newsroom, record, progress=progress)

    change_ref = checkpoint.get("change_ref")
    if not isinstance(change_ref, str):
        context = change_context(newsroom, baseline_ref)
        digest = hashlib.sha256(canonical_json_bytes(context)).hexdigest()
        change_ref = write_immutable_json(
            newsroom, f"work/{cycle}/changes/{digest}.json", context
        )
        checkpoint = {
            "phase": "complete",
            "baseline_ref": baseline_ref,
            "change_ref": change_ref,
        }
        _atomic_json(checkpoint_path, checkpoint)

    if not change_ref.startswith(f"work/{cycle}/changes/"):
        raise CycleError("saved observation comparison is invalid")
    _read_json_object(newsroom / change_ref, "saved observation comparison")

    progress["change_ref"] = change_ref
    return _save(newsroom, record, stage="pitching", progress=progress)


def _stage_pitching(config, snapshot, record: dict, *, env=None) -> dict:
    newsroom = Path(config.newsroom)
    progress = _progress(record, "baseline_ref", "change_ref")
    round_number = 2 if progress.get("meeting_sendback") else 1
    paths = {
        "observation": str(newsroom / progress["baseline_ref"]),
        "observation comparison": str(newsroom / progress["change_ref"]),
        "beat notes": str(newsroom / "beats"),
        "delivered coverage": str(newsroom / "coverage.json"),
    }
    if progress.get("meeting_note"):
        paths["editor's challenge"] = str(newsroom / progress["meeting_note"])
    record, output, meta = _invoke(
        config,
        snapshot,
        record,
        f"reporter-pitch-{round_number}",
        paths,
        env=env,
    )
    if meta.get("failure"):
        return _hold(newsroom, record, meta["failure"])
    progress.update({
        "pitch_output": _relative_to(newsroom, output),
        "pitches": meta["pitches"],
    })
    return _save(newsroom, record, stage="meeting", progress=progress)


def _stage_meeting(config, snapshot, record: dict, *, env=None) -> dict:
    newsroom = Path(config.newsroom)
    progress = _progress(record, "pitch_output", "pitches", "baseline_ref", "change_ref")
    round_number = 2 if progress.get("meeting_sendback") else 1
    pitch_output = newsroom / progress["pitch_output"]
    paths = {
        "pitches": str(pitch_output / "pitches"),
        "recommendation": str(pitch_output / "recommendation.md"),
        "pitch reporting": str(pitch_output),
        "observation": str(newsroom / progress["baseline_ref"]),
        "observation comparison": str(newsroom / progress["change_ref"]),
        "beat notes": str(newsroom / "beats"),
        "delivered coverage": str(newsroom / "coverage.json"),
    }
    if round_number == 2:
        paths["first meeting note"] = str(newsroom / progress["meeting_note"])
    record, output, meta = _invoke(
        config,
        snapshot,
        record,
        f"editor-meeting-{round_number}",
        paths,
        env=env,
    )
    if meta.get("failure"):
        return _hold(newsroom, record, meta["failure"])

    decision = meta["decision"]
    meeting_ref = _relative_to(newsroom, output / "meeting.md")
    if decision["decision"] == "send_back":
        progress.update({"meeting_sendback": True, "meeting_note": meeting_ref})
        return _save(newsroom, record, stage="pitching", progress=progress)
    if decision["decision"] == "hold":
        progress["meeting"] = meeting_ref
        return _save(
            newsroom, record, outcome="hold", stage="review", progress=progress
        )

    pitch = pitch_output / "pitches" / decision["pitch"]
    progress.update({
        "assignment": _relative_to(newsroom, pitch),
        "meeting": meeting_ref,
        "story_id": record["active_cycle"],
    })
    return _save(newsroom, record, stage="reporting", progress=progress)


def _stage_reporting(config, snapshot, record: dict, *, env=None) -> dict:
    newsroom = Path(config.newsroom)
    progress = _progress(record, "assignment", "meeting", "baseline_ref")
    round_number = 2 if progress.get("finish_sendback") else 1
    paths = {
        "assignment": str(newsroom / progress["assignment"]),
        "meeting account": str(newsroom / progress["meeting"]),
        "observation": str(newsroom / progress["baseline_ref"]),
        "beat notes": str(newsroom / "beats"),
        "delivered coverage": str(newsroom / "coverage.json"),
        "held evidence": str(newsroom / "evidence"),
    }
    if progress.get("finish_note"):
        paths["editor's finishing send-back"] = str(
            newsroom / progress["finish_note"]
        )
    record, output, meta = _invoke(
        config,
        snapshot,
        record,
        f"reporter-report-{round_number}",
        paths,
        env=env,
    )
    if meta.get("failure"):
        return _hold(newsroom, record, meta["failure"])

    held = _accept_sources(newsroom, output, meta["sources"])
    beat_target = newsroom / "beats" / "beat.md"
    beat_target.parent.mkdir(exist_ok=True)
    temporary = beat_target.with_suffix(".tmp")
    temporary.write_bytes((output / "beat.md").read_bytes())
    os.replace(temporary, beat_target)
    progress.update({
        "report_output": _relative_to(newsroom, output),
        "held_sources": list(
            dict.fromkeys(progress.get("held_sources", []) + held)
        ),
    })
    return _save(newsroom, record, stage="writing", progress=progress)


def _render_command(config, newsroom: Path, story_id: str) -> str:
    return (
        f"python3 -m gazette render --newsroom {newsroom} "
        f"--article <output>/article.json --story {story_id} "
        f"--output <output>/preview --base-url "
        f"{config.publication.public_base_url}"
    )


def _stage_writing(config, snapshot, record: dict, *, env=None) -> dict:
    newsroom = Path(config.newsroom)
    progress = _progress(record, "assignment", "meeting", "report_output", "story_id")
    round_number = 2 if progress.get("finish_sendback") else 1
    paths = {
        "assignment": str(newsroom / progress["assignment"]),
        "meeting account": str(newsroom / progress["meeting"]),
        "delivered coverage": str(newsroom / "coverage.json"),
        "reporting": str(
            newsroom / progress["report_output"] / "reporting.md"
        ),
        "held source descriptors": json.dumps([
            str(newsroom / reference)
            for reference in progress.get("held_sources", [])
        ]),
        "render command": _render_command(config, newsroom, progress["story_id"]),
    }
    if progress.get("finish_note"):
        paths["editor's finishing send-back"] = str(
            newsroom / progress["finish_note"]
        )
    if progress.get("current_article"):
        paths["current article"] = str(newsroom / progress["current_article"])
        current_page = progress.get("current_page")
        if current_page and (newsroom / current_page).is_file():
            paths["current page"] = str(newsroom / current_page)
    record, output, meta = _invoke(
        config, snapshot, record, f"writer-{round_number}", paths, env=env
    )
    if meta.get("failure"):
        return _hold(newsroom, record, meta["failure"])

    preview = output / "preview"
    progress.update({
        "writer_output": _relative_to(newsroom, output),
        "writer_article": _relative_to(newsroom, output / "article.json"),
        "writer_page": _relative_to(
            newsroom,
            preview / f"stories/{progress['story_id']}/index.html",
        ),
    })
    if meta["note"]:
        progress["writer_note"] = _relative_to(newsroom, output / "note.md")
    else:
        progress.pop("writer_note", None)
    return _save(newsroom, record, stage="standards", progress=progress)


def _stage_standards(config, snapshot, record: dict, *, env=None) -> dict:
    newsroom = Path(config.newsroom)
    progress = _progress(record, "writer_page", "report_output")
    round_number = 2 if progress.get("finish_sendback") else 1
    paths = {
        "page": str(newsroom / progress["writer_page"]),
        "reporting": str(
            newsroom / progress["report_output"] / "reporting.md"
        ),
        "held evidence": str(newsroom / "evidence"),
    }
    record, output, meta = _invoke(
        config,
        snapshot,
        record,
        f"standards-{round_number}",
        paths,
        env=env,
    )
    if meta.get("failure"):
        return _hold(newsroom, record, meta["failure"])
    progress["standards_output"] = _relative_to(newsroom, output)
    return _save(newsroom, record, stage="finishing", progress=progress)


def _stage_finishing(config, snapshot, record: dict, *, env=None) -> dict:
    newsroom = Path(config.newsroom)
    progress = _progress(
        record,
        "assignment",
        "report_output",
        "writer_article",
        "writer_page",
        "standards_output",
        "meeting",
        "story_id",
    )
    round_number = 2 if progress.get("finish_sendback") else 1
    paths = {
        "assignment": str(newsroom / progress["assignment"]),
        "reporting": str(
            newsroom / progress["report_output"] / "reporting.md"
        ),
        "writer article": str(newsroom / progress["writer_article"]),
        "writer page": str(newsroom / progress["writer_page"]),
        "held source descriptors": json.dumps([
            str(newsroom / reference)
            for reference in progress.get("held_sources", [])
        ]),
        "standards findings": str(
            newsroom / progress["standards_output"] / "findings.md"
        ),
        "meeting account": str(newsroom / progress["meeting"]),
        "beat notes": str(newsroom / "beats"),
        "delivered coverage": str(newsroom / "coverage.json"),
        "render command": _render_command(config, newsroom, progress["story_id"]),
    }
    if progress.get("writer_note"):
        paths["writer's note"] = str(newsroom / progress["writer_note"])
    if round_number == 2:
        paths["first finishing note"] = str(newsroom / progress["finish_note"])
    record, output, meta = _invoke(
        config,
        snapshot,
        record,
        f"editor-finish-{round_number}",
        paths,
        env=env,
    )
    if meta.get("failure"):
        return _hold(newsroom, record, meta["failure"])

    decision = meta["decision"]
    finish_ref = _relative_to(newsroom, output / "finish.md")
    if decision["decision"] == "send_back":
        progress.update({
            "finish_sendback": True,
            "finish_note": finish_ref,
            "current_article": _relative_to(newsroom, output / "article.json"),
            "current_page": _relative_to(
                newsroom,
                output / "preview" / f"stories/{progress['story_id']}/index.html",
            ),
        })
        next_stage = "reporting" if decision["target"] == "reporter" else "writing"
        return _save(newsroom, record, stage=next_stage, progress=progress)
    if decision["decision"] == "spike":
        progress["finish"] = finish_ref
        return _save(
            newsroom, record, outcome="spike", stage="review", progress=progress
        )

    source_refs = list(dict.fromkeys(citation_refs(meta["article"])))
    key = "story-" + hashlib.sha256(
        record["active_cycle"].encode()
    ).hexdigest()[:20]
    selection_ref = stage_candidate(
        newsroom,
        key,
        progress["story_id"],
        output / "article.json",
        output / "preview",
        source_refs,
    )
    progress["finish"] = finish_ref
    return _save(
        newsroom,
        record,
        stage="delivering",
        selection_ref=selection_ref,
        publication=None,
        progress=progress,
    )


def _stage_delivering(config, record: dict) -> dict | int:
    newsroom = Path(config.newsroom)
    result = publish_selected(config, _locked=True)
    if result.get("status") != "delivered":
        return 1
    _record_delivery(newsroom, result, correction=False)
    return _save(
        newsroom,
        read_record(newsroom),
        stage="review",
        outcome="approved",
        delivery_ref=result["receipt_ref"],
    )


def _run_stage(config, snapshot, record: dict, *, env=None) -> dict | int:
    stage = record.get("stage")
    if stage == "corrections":
        return _stage_corrections(config, snapshot, record, env=env)
    if stage == "correction-delivery":
        return _stage_correction_delivery(config, record)
    if stage == "observing":
        return _stage_observing(config, record)
    if stage == "pitching":
        return _stage_pitching(config, snapshot, record, env=env)
    if stage == "meeting":
        return _stage_meeting(config, snapshot, record, env=env)
    if stage == "reporting":
        return _stage_reporting(config, snapshot, record, env=env)
    if stage == "writing":
        return _stage_writing(config, snapshot, record, env=env)
    if stage == "standards":
        return _stage_standards(config, snapshot, record, env=env)
    if stage == "finishing":
        return _stage_finishing(config, snapshot, record, env=env)
    if stage == "delivering":
        return _stage_delivering(config, record)
    if stage == "review":
        return _review(config, snapshot, record, env=env)
    raise CycleError(f"unknown newsroom stage {stage}")


def run_editorial_cycle(config, cycle_id: str, *, snapshot=None, env=None) -> int:
    validate_cycle_id(cycle_id)
    if config.agents is None:
        raise CycleError(
            "cycle requires assignments for reporter, editor, writer, standards "
            "and readers-editor"
        )
    try:
        snapshot = snapshot or load_snapshot(config.agents)
        verify_executables(snapshot, (env or os.environ).get("PATH"))
    except RoutingError as exc:
        raise CycleError(str(exc)) from exc

    newsroom = Path(config.newsroom)
    if (not newsroom.exists()
            or newsroom.is_dir() and not newsroom.is_symlink() and not any(newsroom.iterdir())):
        verify_seed(config)
        create_newsroom(newsroom)
    with newsroom_lock(newsroom):
        if _settle_completed(newsroom, cycle_id):
            return 0
        record = read_record(newsroom)
        if record.get("active_cycle") not in {None, cycle_id}:
            raise CycleError(
                f"cycle {record['active_cycle']} is unfinished; finish or abandon it first"
            )
        if record.get("active_cycle") is None:
            publication = record.get("publication") or {}
            if publication.get("status") is not None:
                raise CycleError("an unresolved publication prevents a new cycle")
            record = _save(
                newsroom,
                record,
                active_cycle=cycle_id,
                stage="corrections",
                task=None,
                invocation=None,
                outcome=None,
                publication=None,
                selection_ref=None,
                progress={"meeting_sendback": False, "finish_sendback": False},
            )
        while True:
            result = _run_stage(config, snapshot, record, env=env)
            if isinstance(result, int):
                return result
            record = result


def abandon_cycle(config, cycle_id: str, reason: str, *, snapshot=None) -> int:
    newsroom = Path(config.newsroom)
    validate_cycle_id(cycle_id)
    with newsroom_lock(newsroom):
        record = read_record(newsroom)
        if record.get("active_cycle") != cycle_id:
            raise CycleError(f"cycle {cycle_id} is not active")
        progress = record.get("progress") or {}
        accepted = progress.get("accepted_tasks") or {}
        invocation = record.get("invocation")
        review_outcome = newsroom / "work" / cycle_id / "review-outcome.json"
        if (review_outcome.exists()
                or record.get("task") == "readers-editor"
                or isinstance(invocation, dict) and invocation.get("task") == "readers-editor"
                or isinstance(accepted, dict) and "readers-editor" in accepted):
            raise CycleError("reader review has started; the cycle outcome cannot change")
        if invocation and agents.invocation_liveness(newsroom / invocation["dir"]):
            raise CycleError("a live agent prevents abandonment")
        if (record.get("publication") or {}).get("status") is not None:
            raise CycleError("an unresolved publication prevents abandonment")
        note = newsroom / "work" / cycle_id / "abandonment.md"
        note.parent.mkdir(parents=True, exist_ok=True)
        note.write_text(reason.strip() + "\n", encoding="utf-8")
        _save(newsroom, record, stage="review", outcome="abandoned", invocation=None)
    return run_editorial_cycle(config, cycle_id, snapshot=snapshot)
