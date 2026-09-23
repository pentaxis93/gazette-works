"""Launch one editorial agent process and wait for it to settle.

Gazette runs no supervisor.  The coordinator starts the configured harness in
its own process group behind a small wrapper that cannot exec the harness until
the coordinator has saved the child's pid and OS start token in the invocation
directory.  Everything volatile about the process stays in that directory; the
root record only names it.  Exit status is recorded as evidence and never
accepts an editorial result.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import threading
import time


class LaunchError(RuntimeError):
    """The configured harness could not be started for this invocation."""


class Interrupted(RuntimeError):
    """The coordinator received SIGTERM or SIGINT and terminated the agent group."""


class ProcessGroupStillRunning(RuntimeError):
    """Termination attempts did not settle the agent process group."""


# The wrapper runs as the new process group's leader.  It holds the release FIFO
# open for reading before publishing its pid, so the coordinator's release byte
# cannot be lost.  If the coordinator's write end closes first (it died), the read
# sees EOF and the wrapper exits without ever running the harness.
_WRAPPER = r"""
import os, sys
directory = sys.argv[1]
fd = os.open(os.path.join(directory, "release"), os.O_RDONLY | os.O_NONBLOCK)
os.set_blocking(fd, True)
temporary = os.path.join(directory, "child.pid.tmp")
with open(temporary, "w") as handle:
    handle.write(str(os.getpid()))
    handle.flush()
    os.fsync(handle.fileno())
os.replace(temporary, os.path.join(directory, "child.pid"))
data = b""
while not data.endswith(b"\n"):
    block = os.read(fd, 64)
    if not block:
        sys.exit(111)
    data += block
os.close(fd)
if data != b"release\n":
    sys.exit(111)
try:
    os.execvp(sys.argv[2], sys.argv[2:])
except OSError as exc:
    print(f"gazette agent wrapper: cannot execute {sys.argv[2]}: {exc}", file=sys.stderr)
    sys.exit(127)
"""

RELEASE = "release"
CHILD_PID = "child.pid"
PROCESS = "process.json"
EXIT = "exit.json"
LAUNCH = "launch.json"
PROMPT = "prompt.txt"
STDOUT = "stdout.jsonl"
STDERR = "stderr.log"
LAST_MESSAGE = "last-message.txt"
OUTCOME = "outcome.json"


def build_argv(agent, directory: Path) -> list[str]:
    """Return the harness argv, unrestricted by caller decision; the prompt goes on stdin."""
    if agent.harness == "codex":
        return ["codex", "exec", "--dangerously-bypass-approvals-and-sandbox", "--model", agent.model,
                "-c", f'model_reasoning_effort="{agent.effort}"', "--json",
                "--output-last-message", str(Path(directory) / LAST_MESSAGE)]
    if agent.harness == "claude":
        return ["claude", "--print", "--dangerously-skip-permissions", "--model", agent.model,
                "--effort", agent.effort, "--output-format", "stream-json", "--verbose"]
    raise LaunchError(f"unknown agent harness {agent.harness!r}")


def _boot_id() -> str:
    return Path("/proc/sys/kernel/random/boot_id").read_text(encoding="ascii").strip()


def start_token(pid: int) -> str | None:
    """Return the process's boot-qualified start time, or None when it is gone."""
    try:
        stat = Path(f"/proc/{pid}/stat").read_text(encoding="ascii", errors="replace")
    except OSError:
        return None
    # Field 2 (comm) may contain spaces; the fields after its closing parenthesis are fixed.
    fields = stat[stat.rindex(")") + 2:].split()
    if fields[0] == "Z":
        return None
    return f"{_boot_id()}:{fields[19]}"


def _group_present(pgid: int) -> bool:
    try:
        os.killpg(pgid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def _write_json(path: Path, value: dict) -> None:
    temporary = path.with_name(path.name + ".tmp")
    with temporary.open("w", encoding="utf-8") as handle:
        json.dump(value, handle, sort_keys=True, indent=2)
        handle.write("\n")
        handle.flush()
        os.fsync(handle.fileno())
    os.replace(temporary, path)


def read_json(path: Path) -> dict | None:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    return value if isinstance(value, dict) else None


def invocation_liveness(directory: Path) -> str | None:
    """Describe a still-running process of this invocation, or None when it is settled.

    A saved pid only counts while its start token matches, so a reused pid is not
    mistaken for the agent.  Remaining members of the agent's process group also
    count as live.  A wrapper that never received its release exits on its own.
    """
    directory = Path(directory)
    process = read_json(directory / PROCESS)
    if process is not None:
        pid, token, pgid = process.get("pid"), process.get("start_token"), process.get("pgid")
        if isinstance(pid, int) and token and start_token(pid) == token:
            return f"agent pid {pid} is still running"
        if isinstance(pgid, int) and isinstance(pid, int) and start_token(pid) is None and _group_present(pgid):
            return f"agent process group {pgid} still has running members"
        return None
    try:
        pid = int((directory / CHILD_PID).read_text(encoding="ascii"))
    except (OSError, ValueError):
        return None  # No child ever published itself, so none ran.
    try:
        cmdline = Path(f"/proc/{pid}/cmdline").read_bytes()
    except OSError:
        return None
    if start_token(pid) is not None and str(directory).encode() in cmdline:
        return f"unreleased agent wrapper pid {pid} is still exiting"
    return None


def _claude_last_message(directory: Path) -> None:
    last = None
    try:
        lines = (directory / STDOUT).read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return
    for line in lines:
        try:
            event = json.loads(line)
        except ValueError:
            continue
        if isinstance(event, dict) and event.get("type") == "result" and isinstance(event.get("result"), str):
            last = event["result"]
    if last is not None:
        (directory / LAST_MESSAGE).write_text(last, encoding="utf-8")


def _settle_group(pgid: int, grace: float) -> tuple[bool, bool]:
    """Return ``(termination_attempted, group_gone)`` after waiting for all members."""
    deadline = time.monotonic() + grace
    while _group_present(pgid):
        if time.monotonic() >= deadline:
            for sig, wait in ((signal.SIGTERM, 5.0), (signal.SIGKILL, 5.0)):
                try:
                    os.killpg(pgid, sig)
                except ProcessLookupError:
                    return True, True
                limit = time.monotonic() + wait
                while _group_present(pgid) and time.monotonic() < limit:
                    time.sleep(0.05)
                if not _group_present(pgid):
                    return True, True
            return True, False
        time.sleep(0.05)
    return False, True


class _Interruption:
    """SIGTERM/SIGINT handling for one launch: terminate the agent's group, never orphan it."""

    def __init__(self):
        self.child: subprocess.Popen | None = None
        self.received: list[int] = []
        self.original: dict = {}

    def _handle(self, signum, _frame):
        self.received.append(signum)
        if self.child is not None:
            try:
                os.killpg(self.child.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass

    def __enter__(self):
        if threading.current_thread() is threading.main_thread():
            for sig in (signal.SIGTERM, signal.SIGINT):
                self.original[sig] = signal.signal(sig, self._handle)
        return self

    def __exit__(self, *_exc):
        for sig, handler in self.original.items():
            signal.signal(sig, handler)


def launch(agent, newsroom: Path, directory: Path, prompt: str, *, env: dict[str, str] | None = None,
           facts: dict | None = None, handshake_timeout: float = 30.0, settle_grace: float = 10.0) -> dict:
    """Run one stage agent to completion and return its saved exit facts.

    ``agent`` supplies the effective harness, model and effort.  ``facts`` (the
    stage's semantic type and catalog snapshot) are saved with the exact argv in
    launch.json before the harness is released; they are requested settings, not
    evidence of the model a provider served.

    Raises LaunchError when the harness is unavailable or the wrapper never
    published itself, and Interrupted after terminating the agent's group on
    SIGTERM/SIGINT.  The caller owns every record decision.
    """
    newsroom, directory = Path(newsroom), Path(directory)
    environment = dict(os.environ if env is None else env)
    argv = build_argv(agent, directory)
    executable = shutil.which(argv[0], path=environment.get("PATH"))
    if executable is None:
        raise LaunchError(f"agent harness {agent.harness} is not an executable on PATH")
    argv[0] = executable
    (directory / PROMPT).write_text(prompt, encoding="utf-8")
    _write_json(directory / LAUNCH, dict(facts or {}) | {
        "harness": agent.harness, "model": agent.model, "effort": agent.effort,
        "argv": argv, "cwd": str(newsroom), "stdin": PROMPT})
    fifo = directory / RELEASE
    os.mkfifo(fifo, 0o600)
    with _Interruption() as interruption:
        # Held read-write so the wrapper's read blocks until release, and sees EOF if we die.
        gate = os.open(fifo, os.O_RDWR | os.O_CLOEXEC)
        try:
            with (directory / PROMPT).open("rb") as stdin, (directory / STDOUT).open("wb") as stdout, \
                    (directory / STDERR).open("wb") as stderr:
                child = subprocess.Popen([sys.executable, "-c", _WRAPPER, str(directory), *argv], cwd=newsroom,
                                         stdin=stdin, stdout=stdout, stderr=stderr, env=environment,
                                         start_new_session=True, close_fds=True)
            interruption.child = child
            deadline = time.monotonic() + handshake_timeout
            while not (directory / CHILD_PID).exists() and not interruption.received:
                if child.poll() is not None or time.monotonic() >= deadline:
                    if child.poll() is None:
                        os.killpg(child.pid, signal.SIGKILL)
                    child.wait()
                    raise LaunchError(f"agent wrapper did not start (status {child.returncode}); see {STDERR}")
                time.sleep(0.01)
            if not interruption.received:
                pid = int((directory / CHILD_PID).read_text(encoding="ascii"))
                token = start_token(pid)
                if pid != child.pid or token is None:
                    os.killpg(child.pid, signal.SIGKILL)
                    child.wait()
                    raise LaunchError("agent wrapper published an unexpected pid")
                _write_json(directory / PROCESS, {"pid": pid, "pgid": pid, "start_token": token})
            # An interruption before this point leaves the harness unreleased: the
            # wrapper then reads EOF and exits without running it.
            if not interruption.received:
                os.write(gate, b"release\n")
                fifo.unlink()
        finally:
            os.close(gate)
        return _wait(child, directory, settle_grace, interruption.received)


def _wait(child: subprocess.Popen, directory: Path, settle_grace: float, received: list[int]) -> dict:
    returncode = child.wait()
    group_killed, group_gone = _settle_group(child.pid, 5.0 if received else settle_grace)
    if not group_gone:
        raise ProcessGroupStillRunning(
            f"agent process group {child.pid} is still running after termination attempts")
    if (directory / STDOUT).exists() and not (directory / LAST_MESSAGE).exists():
        _claude_last_message(directory)
    facts = {"returncode": returncode, "group_killed": group_killed,
             "interrupted_by": received[0] if received else None}
    _write_json(directory / EXIT, facts)
    if received:
        raise Interrupted(f"coordinator received signal {received[0]}; agent process group terminated")
    return facts
