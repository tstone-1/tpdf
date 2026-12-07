"""Drive tpdf without a shell or a GUI; requires the tpdf CLI installed separately.

Install from a checkout: uv pip install ./api/python

    from tpdf_client import Tpdf
    pdf = Tpdf()  # or Tpdf('/path/to/tpdf-cli')
    result = pdf.edit('input.pdf', 'output.pdf', [
        {'op': 'rotate', 'page': 1, 'degrees': 90},
        {'op': 'insert_blank', 'after': 1, 'width': 595, 'height': 842},
    ])
    assert result['written']
    assert len(pdf.info('output.pdf')['files']) == 1

The client uses the same versioned JSON and exit codes as the CLI. run() exposes
all commands, including new commands a newer executable adds. Nonzero exits raise
CommandError by default; use check=False to examine negative verification results
or a partial split. A timeout may occur after an output was published: it is not a
rollback and must never be interpreted as proof that nothing was written.
"""

from __future__ import annotations

import json
import math
import os
import signal
import subprocess
import sys
from collections.abc import Mapping, Sequence
from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from . import reports

__all__ = ["CommandError", "CommandTimeout", "ProtocolError", "Result", "Tpdf", "reports"]


@dataclass(frozen=True)
class Result:
    """The report and actual process status, including partial/negative results."""

    report: dict[str, Any]
    exit_code: int
    stderr: str

    @property
    def typed(self) -> Any:
        """The report, for a method that names its shape in `tpdf_client.reports`.

        The shape is the CLI's promise, held against its committed samples by
        `test_reports.py`; nothing here checks a report against it at run time.
        """
        return self.report


class CommandError(RuntimeError):
    """A CLI refusal, failed verification, or internal failure; report is retained."""

    def __init__(self, result: Result, *, advice: str = ""):
        self.result = result
        self.report = result.report
        self.exit_code = result.exit_code
        error = result.report.get("error")
        message = error.get("message") if isinstance(error, dict) else None
        reason = message or result.stderr.strip() or f"tpdf exited {result.exit_code}"
        super().__init__(f"{reason}. {advice}" if advice else reason)


class _AnnotationRefused(CommandError, ValueError):
    """An unusable annotation plan, including matches without usable geometry."""


class ProtocolError(RuntimeError):
    """The executable did not return the supported JSON contract.

    `stderr` keeps what the executable said, which is usually why: a tool
    that could not start its engine writes its reason there and no report.
    `exit_code` is its exit status. The message ends with that stderr too.
    """

    def __init__(self, message: str, *, stderr: str = "", exit_code: int | None = None):
        self.stderr = stderr
        self.exit_code = exit_code
        detail = stderr.strip()
        super().__init__(f"{message}: {detail}" if detail else message)


def _on_path(name: str) -> str | None:
    """`name` as the first executable file of that name in a PATH directory.

    Not `shutil.which`, which on Windows looks in the current directory first:
    a script started in a folder of received documents would run a
    `tpdf-cli.bat` planted beside them. Python 3.12 lets an environment
    variable turn that off, and this client supports 3.10. A PATH entry that
    is not absolute names a folder relative to the current one, the same
    place, and is passed over too.
    """
    suffixes = [""]
    if os.name == "nt":
        # The published CLI is native. A batch launcher can reinterpret
        # literal document paths even when Popen receives an argument list.
        suffixes = [""] if name.lower().endswith(".exe") else [".exe"]
    for entry in os.environ.get("PATH", os.defpath).split(os.pathsep):
        folder = entry.strip().strip('"')
        if not folder or not os.path.isabs(folder):
            continue
        for suffix in suffixes:
            candidate = os.path.join(folder, name + suffix)
            if os.path.isfile(candidate) and os.access(candidate, os.X_OK):
                return candidate
    return None


class CommandTimeout(TimeoutError):
    """The timeout expired. Outputs may exist; this does not imply rollback."""


def _stop(process: subprocess.Popen[bytes]) -> None:
    # The group belongs to this invocation, never to the calling test runner.
    # On Windows taskkill must see the live parent to enumerate its descendants.
    if os.name == "nt":
        import ctypes

        directory = ctypes.create_unicode_buffer(32768)
        size = ctypes.windll.kernel32.GetSystemDirectoryW(directory, len(directory))
        if not 0 < size < len(directory):
            raise OSError("could not resolve the Windows system directory")
        subprocess.run(
            [os.path.join(directory.value, "taskkill.exe"), "/PID", str(process.pid), "/T", "/F"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
            timeout=10,
        )
    else:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass


@contextmanager
def _command_stdin(command: str, payload: bytes | None):
    """Lend the foreground terminal to Linux key prompts across setsid()."""
    if sys.platform != "linux" or command != "sign" or payload is not None:
        yield subprocess.PIPE if payload is not None else subprocess.DEVNULL
        return
    import fcntl
    import termios

    try:
        # Opened inside the try so only a failed open falls back to DEVNULL;
        # the `with terminal:` below closes it.
        terminal = open("/dev/tty", "r+b", buffering=0)  # noqa: SIM115
    except OSError:
        yield subprocess.DEVNULL
        return
    with terminal:
        if os.tcgetpgrp(terminal.fileno()) != os.getpgrp():
            yield subprocess.DEVNULL
            return
        # A controlling terminal belongs to one session. Independent opens of
        # its proc directory contend even across clients in separate processes.
        session = os.open(f"/proc/{os.getsid(0)}", os.O_RDONLY | os.O_DIRECTORY)
        try:
            try:
                fcntl.flock(session, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise RuntimeError("another signing request is using the terminal") from None
            saved = termios.tcgetattr(terminal)
            try:
                yield terminal
            finally:
                # The CLI normally restores echo. A timeout can kill it mid-prompt.
                if termios.tcgetattr(terminal) != saved:
                    termios.tcsetattr(terminal, termios.TCSAFLUSH, saved)
        finally:
            os.close(session)


def _search_options(
    texts: Sequence[str],
    patterns: Sequence[str],
    pages: str | None,
    case_sensitive: bool,
    whole_word: bool,
) -> list[str]:
    args = []
    for flag, queries in [("--text", texts), ("--pattern", patterns)]:
        if isinstance(queries, (str, bytes)):
            raise TypeError(f"{flag} queries must be a sequence of strings, not one string")
        for query in queries:
            if not isinstance(query, str):
                raise TypeError(f"{flag} queries must be strings")
            args += [flag, query]
    if not args:
        raise ValueError("search needs something to find: texts= or patterns=")
    if pages is not None:
        args += ["--pages", pages]
    for enabled, flag in [(case_sensitive, "--case-sensitive"), (whole_word, "--whole-word")]:
        if enabled:
            args.append(flag)
    return args


def _check_plan(plan: Any) -> None:
    if (
        not isinstance(plan, dict)
        or type(plan.get("schema")) is not int
        or plan["schema"] != 1
        or not isinstance(plan.get("operations"), list)
        or not plan["operations"]
        or not isinstance(plan.get("source_sha256"), str)
        or len(plan["source_sha256"]) != 64
    ):
        raise ProtocolError(
            "expected a revision-checked annotation plan; use a CLI built from the same checkout"
        )


class Tpdf:
    """A stateless client. Each call runs an isolated CLI process and its workers.

    Relative document paths are resolved against cwd, when supplied. Passwords
    are passed in a child-only environment variable, never on the command line.
    No server is started and no global environment variable is changed.
    """

    def __init__(
        self,
        executable: str | os.PathLike[str] | None = None,
        *,
        timeout: float = 120,
        cwd: str | os.PathLike[str] | None = None,
    ):
        if not math.isfinite(timeout) or timeout <= 0:
            raise ValueError("timeout must be a finite positive number of seconds")
        found = (
            os.fspath(executable)
            if executable is not None
            else (_on_path("tpdf-cli") or (_on_path("tpdf") if sys.platform == "darwin" else None))
        )
        if not found:
            raise FileNotFoundError("tpdf CLI not found; pass executable= or install it on PATH")
        # A bare name given as executable= is looked up on PATH, never in the
        # current directory; a path with a folder in it, `./tpdf-cli` among
        # them, is the caller's choice.
        if os.name == "nt" and Path(found).suffix.lower() in {".bat", ".cmd"}:
            raise ValueError("use the native tpdf CLI .exe on Windows")
        if os.path.dirname(found) == "":
            on_path = _on_path(found)
            if on_path is None:
                raise FileNotFoundError(
                    f"{found} is not on PATH; give its path, such as ./{found}, to run one elsewhere"
                )
            found = on_path
        # Resolve a caller-supplied relative executable before changing the child cwd.
        resolved = Path(found).resolve()
        if os.name == "nt" and resolved.suffix.lower() != ".exe":
            raise ValueError("use the native tpdf CLI .exe on Windows")
        self.executable = str(resolved)
        self.timeout = timeout
        self.cwd = os.fspath(cwd) if cwd is not None else None

    def run(
        self,
        command: str,
        *arguments: str | os.PathLike[str],
        input_json: Any = None,
        password: str | None = None,
        new_password: str | None = None,
        check: bool = True,
    ) -> Result:
        """Run any JSON-capable command with literal arguments (never shell syntax).

        Use input_json with commands accepting stdin: edit --plan -, fill --values -.
        Keep reports on stdout; text -o/--output is rejected because it redirects
        that report into a file. Read text through text() and write it in the caller.
        """
        if not command or command.startswith("-"):
            raise ValueError("command must be a subcommand name, such as info or edit")
        args = [os.fspath(arg) for arg in arguments]
        flags = set()
        if command in ("search", "text"):
            # These parsers accept any next token as an option value, including
            # '--'. Only a separator in option position introduces paths.
            rest = iter(args)
            for arg in rest:
                if arg == "--":
                    break
                flags.add(arg)
                if arg in (
                    "--text",
                    "--pattern",
                    "--pages",
                    "--password-env",
                    "--annotate",
                    "--color",
                    "-o",
                    "--output",
                    "--page",
                ):
                    next(rest, None)
        if command == "text" and flags.intersection(("-o", "--output")):
            raise ValueError("text output must remain on stdout for the API")
        payload = (
            None
            if input_json is None
            else json.dumps(
                input_json,
                ensure_ascii=False,
                allow_nan=False,
                separators=(",", ":"),
            ).encode("utf-8")
        )
        exit_code, stdout, said = self._invoke(
            command, ["--json", *args], password, new_password, payload
        )
        plan_mode = command == "search" and "--annotate" in flags
        if plan_mode and exit_code == 1 and not stdout:
            result = Result({}, exit_code, said)
            if check:
                raise CommandError(result)
            return result
        try:
            report = json.loads(stdout.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as error:
            raise ProtocolError(
                f"tpdf {command} exited {exit_code} without a valid JSON report",
                stderr=said,
                exit_code=exit_code,
            ) from error
        if (
            not isinstance(report, dict)
            or type(report.get("schema")) is not int
            or report["schema"] != 1
        ):
            raise ProtocolError(
                "unsupported or missing tpdf report schema; expected 1",
                stderr=said,
                exit_code=exit_code,
            )
        help_only = (
            exit_code == 0
            and any(arg in ("--help", "-h") for arg in args)
            and password is None
            and new_password is None
            and all(arg in ("--help", "-h", "--json") for arg in args)
        )
        if plan_mode and exit_code == 0 and "command" not in report:
            _check_plan(report)
            return Result(report, exit_code, said)
        if report.get("command") != ("help" if help_only else command):
            raise ProtocolError(
                f"tpdf report command does not match {command}", stderr=said, exit_code=exit_code
            )
        result = Result(report, exit_code, said)
        if check and result.exit_code != 0:
            raise CommandError(result)
        return result

    def _invoke(
        self,
        command: str,
        args: list[str],
        password: str | None,
        new_password: str | None = None,
        payload: bytes | None = None,
    ) -> tuple[int, bytes, str]:
        """Run a native command with the client's password, timeout and cleanup rules."""
        env = os.environ.copy()
        options = []
        if password is not None:
            env["TPDF_API_DOCUMENT_PASSWORD"] = password
            options += ["--password-env", "TPDF_API_DOCUMENT_PASSWORD"]
        if new_password is not None:
            env["TPDF_API_NEW_PASSWORD"] = new_password
            options += ["--new-password-env", "TPDF_API_NEW_PASSWORD"]
        with _command_stdin(command, payload) as stdin:
            process = subprocess.Popen(
                [self.executable, command, *options, *args],
                stdin=stdin,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                env=env,
                cwd=self.cwd,
                start_new_session=os.name != "nt",
                creationflags=subprocess.CREATE_NEW_PROCESS_GROUP if os.name == "nt" else 0,
            )
            try:
                stdout, stderr = process.communicate(payload, timeout=self.timeout)
            except (subprocess.TimeoutExpired, KeyboardInterrupt) as error:
                try:
                    _stop(process)
                except (OSError, subprocess.SubprocessError):
                    # Keep cleanup bounded even if taskkill is unavailable or denied.
                    pass
                finally:
                    process.kill()
                    try:
                        process.communicate(timeout=5)
                    except subprocess.TimeoutExpired:
                        # Windows communicate() owns the pipe readers. Closing a
                        # buffered stream here waits on its thread's read lock
                        # until the last descendant releases its inherited handle.
                        if os.name != "nt":
                            for stream in (process.stdin, process.stdout, process.stderr):
                                if stream is not None:
                                    stream.close()
                        process.wait(timeout=5)
                if isinstance(error, KeyboardInterrupt):
                    raise
                raise CommandTimeout(
                    f"tpdf {command} exceeded {self.timeout} seconds; outputs may already exist"
                ) from None
        said = stderr.decode("utf-8", errors="replace")
        return process.returncode, stdout, said

    def help(self, command: str | None = None) -> reports.HelpReport:
        """Discover the executable's commands and application version.

        With command, the report lists that command alone.
        """
        if command is None:
            return self.run("help").typed
        if not command or command.startswith("-"):
            raise ValueError("command must be a subcommand name, such as info or edit")
        return self.run("help", command).typed

    def info(
        self, *paths: str | os.PathLike[str], password: str | None = None
    ) -> reports.InfoReport:
        """Read document information."""
        return self.run("info", "--", *paths, password=password).typed

    def text(
        self, path: str | os.PathLike[str], *, password: str | None = None
    ) -> reports.TextReport:
        """Extract text and its reading order."""
        return self.run("text", "--", path, password=password).typed

    def search(
        self,
        *paths: str | os.PathLike[str],
        texts: Sequence[str] = (),
        patterns: Sequence[str] = (),
        pages: str | None = None,
        case_sensitive: bool = False,
        whole_word: bool = False,
        password: str | None = None,
    ) -> reports.SearchReport:
        """Find text or regex matches, as the viewer's find and redact() find them.

        Returns one entry per document in report['files'], each with its matches
        (page, before, hit, after) and pages_without_text: a scanned page has
        nothing to search. pages_with_guessed_encoding and pages_with_unknown_encoding
        identify pages on which visible words may be missed. Older CLIs omit these lists.

        Finding nothing is an answer, not an error: the CLI's exit 1 is returned
        as a report whose files have empty matches. A document that could not be
        read raises CommandError, and the report keeps the other documents.
        """
        if not paths:
            raise ValueError("search needs at least one document")
        args = _search_options(texts, patterns, pages, case_sensitive, whole_word)
        result = self.run("search", *args, "--", *paths, password=password, check=False)
        if result.exit_code not in (0, 1):
            raise CommandError(result)
        return result.typed

    def fields(
        self, path: str | os.PathLike[str], *, password: str | None = None
    ) -> reports.FieldsReport:
        """Inspect form fields and the answers they accept."""
        return self.run("fields", "--", path, password=password).typed

    def comments(
        self, path: str | os.PathLike[str], *, password: str | None = None
    ) -> reports.CommentsReport:
        """Read annotations; incomplete scans raise CommandError with their report."""
        return self.run("comments", "--", path, password=password).typed

    def text_runs(
        self, path: str | os.PathLike[str], *, page: int = 1, password: str | None = None
    ) -> reports.TextRunsReport:
        """Inspect original text runs and the revision required for replacement."""
        return self.run("text-runs", "--page", str(page), "--", path, password=password).typed

    def compare(
        self,
        old: str | os.PathLike[str],
        new: str | os.PathLike[str],
        *,
        password: str | None = None,
    ) -> reports.CompareReport:
        """Words are equal when changes and uncompared words on both sides are zero.

        Each entry of report['changes'] has its kind (removed, added or
        replaced), the words on each side, the page each is on and where.
        Each side reports its count in words_not_compared. Exit 1 returns a
        report for either differences or a partial comparison. A document with no selectable words raises CommandError.
        """
        result = self.run("compare", "--", old, new, password=password, check=False)
        if result.exit_code not in (0, 1):
            raise CommandError(result)
        return result.typed

    def hidden(
        self,
        path: str | os.PathLike[str],
        *,
        pages: str | None = None,
        password: str | None = None,
    ) -> reports.HiddenReport:
        """List text that is in a document and not visible on its pages.

        The check for a document redacted elsewhere: words under a black box,
        under an annotation, in the background's colour, never painted, or
        outside the page. Each entry of report['found'] has the page, the words
        and where they are.

        Finding something is an answer, not an error: the CLI's exit 1 is
        returned as a report whose found is not empty. An empty found means
        nothing was found, not that the document is clean: without_text lists
        the pages that have no text and were not compared, and unjudged counts
        the characters that could not be decided.
        """
        args = [] if pages is None else ["--pages", pages]
        result = self.run("hidden", *args, "--", path, password=password, check=False)
        if result.exit_code not in (0, 1):
            raise CommandError(result)
        return result.typed

    def render(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        page: int = 1,
        dpi: int = 144,
        force: bool = False,
        password: str | None = None,
    ) -> reports.RenderReport:
        """Render one page to PNG for visual assertions, without opening a window."""
        args = ["-o", os.fspath(output), "--page", str(page), "--dpi", str(dpi)]
        if force:
            args.append("--force")
        return self.run("render", *args, "--", source, password=password).typed

    def print(
        self,
        source: str | os.PathLike[str],
        printer: str,
        *,
        pages: str | None = None,
    ) -> reports.PrintReport:
        """Print a document, or the pages listed, to the named printer, with no dialog."""
        args = ["--printer", printer]
        if pages is not None:
            args += ["--pages", pages]
        return self.run("print", *args, "--", source).typed

    def ocr(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        pages: str | None = None,
        languages: Sequence[str] = (),
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.OcrReport:
        """Write a copy whose scanned pages can be searched and selected.

        The operating system's text recogniser reads pages without text and
        scanned pages with some typed text. It adds the words those pages
        lack and leaves other pages alone. Pass a single BCP-47 tag such as
        "de-DE" or a sequence of tags in order of preference.
        """
        args = ["-o", os.fspath(output)]
        if pages is not None:
            args += ["--pages", pages]
        tags = (languages,) if isinstance(languages, str) else languages
        for language in tags:
            args += ["--language", language]
        if force:
            args.append("--force")
        if invalidate_signatures:
            args.append("--invalidate-signatures")
        return self.run("ocr", *args, "--", source, password=password).typed

    def images(
        self,
        pictures: Sequence[str | os.PathLike[str]],
        output: str | os.PathLike[str],
        *,
        paper: str | None = None,
        dpi: int | None = None,
        force: bool = False,
    ) -> reports.ImagesReport:
        """Write a document with one page for each PNG or JPEG picture, in order.

        A page is the picture's own size unless `paper` is "a4" or "letter";
        `dpi` replaces the resolution each file states.
        """
        if isinstance(pictures, (str, bytes, os.PathLike)):
            raise TypeError("pictures must be a sequence of paths, not one path")
        args = ["-o", os.fspath(output)]
        if paper is not None:
            args += ["--paper", paper]
        if dpi is not None:
            args += ["--dpi", str(dpi)]
        if force:
            args.append("--force")
        return self.run("images", *args, "--", *pictures).typed

    def protect(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        new_password: str,
        *,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.ProtectReport:
        """Write a copy that needs `new_password` to open, encrypted with AES-256.

        `password` opens a source that already has one; the copy gets the new
        one instead. Neither password is put on the command line.
        """
        args = ["-o", os.fspath(output)]
        if force:
            args.append("--force")
        if invalidate_signatures:
            args.append("--invalidate-signatures")
        return self.run(
            "protect",
            *args,
            "--",
            source,
            password=password,
            new_password=new_password,
        ).typed

    def page_numbers(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        text: str | None = None,
        position: str | None = None,
        size: float | None = None,
        start: int | None = None,
        pages: str | None = None,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.TextAddedReport:
        """Write a copy with a page number on every page, `Page 1 of 3` at the bottom center.

        `text` may hold {page} and {pages}; `pages="2-10"` numbers those pages
        alone. {page} is the current number and {pages} the final printed number.
        """
        args = ["-o", os.fspath(output)]
        for flag, value in [
            ("--text", text),
            ("--position", position),
            ("--size", size),
            ("--start", start),
            ("--pages", pages),
        ]:
            if value is not None:
                args += [flag, str(value)]
        if force:
            args.append("--force")
        if invalidate_signatures:
            args.append("--invalidate-signatures")
        return self.run("page-numbers", *args, "--", source, password=password).typed

    def watermark(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        text: str,
        *,
        position: str | None = None,
        size: float | None = None,
        angle: float | None = None,
        opacity: float | None = None,
        pages: str | None = None,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.TextAddedReport:
        """Write a copy with `text` across every page: grey, at 45 degrees, a third opaque."""
        args = ["-o", os.fspath(output), "--text", text]
        for flag, value in [
            ("--position", position),
            ("--size", size),
            ("--angle", angle),
            ("--opacity", opacity),
            ("--pages", pages),
        ]:
            if value is not None:
                args += [flag, str(value)]
        if force:
            args.append("--force")
        if invalidate_signatures:
            args.append("--invalidate-signatures")
        return self.run("watermark", *args, "--", source, password=password).typed

    def compress(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str] | None = None,
        *,
        pictures: str | None = None,
        dpi: int | None = None,
        quality: int | None = None,
        jpeg: bool = True,
        preview: str | os.PathLike[str] | None = None,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.CompressReport:
        """Write a smaller copy, or with no `output` say what one would come to.

        On its own nothing a reader sees changes. `pictures` names a preset
        (`screen`, `balanced`, `print`) that scales pictures down and stores
        photographs as JPEG; `dpi` and `quality` set those numbers directly,
        and `jpeg=False` keeps lossless pictures lossless. `preview` writes one
        part of one page before and after as a PNG. A copy that would not be
        smaller is refused.
        """
        args: list[str] = ["--dry-run"] if output is None else ["-o", os.fspath(output)]
        if pictures is not None:
            args += ["--pictures", pictures]
        for flag, number in (("--dpi", dpi), ("--quality", quality)):
            if number is not None:
                if isinstance(number, bool) or not isinstance(number, int):
                    raise TypeError(f"{flag[2:]} is a whole number")
                args += [flag, str(number)]
        if not jpeg:
            args.append("--no-jpeg")
        if preview is not None:
            args += ["--preview", os.fspath(preview)]
        if force:
            args.append("--force")
        if invalidate_signatures:
            args.append("--invalidate-signatures")
        return self.run("compress", *args, "--", source, password=password).typed

    def add_fields(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        fields: Sequence[Mapping[str, Any]],
        *,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.FormReport:
        """Write a copy with form fields added, which `fill` can then answer.

        Each field has a `name`, a `kind` (`text`, `multiline`, `checkbox`,
        `dropdown`, `radio` or `signature`), a `page` counted from 1 and a
        `rect` of [left, top, width, height] in points from the displayed
        page's top-left corner. A dropdown's `options` lists its choices.
        A radio button uses its group's name and has one value in `options`.
        A signature field starts unsigned. Optional properties are `tooltip`,
        `required`, `max_length`, `border`, `text_size` and `default_value`.
        A field that cannot be added prevents the whole list from being added.
        """
        args = ["-o", os.fspath(output), "--fields", "-"]
        if force:
            args.append("--force")
        if invalidate_signatures:
            args.append("--invalidate-signatures")
        return self.run(
            "form",
            *args,
            "--",
            source,
            input_json=[dict(field) for field in fields],
            password=password,
        ).typed

    def unprotect(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        password: str,
        *,
        force: bool = False,
        invalidate_signatures: bool = False,
    ) -> reports.ProtectReport:
        """Write a copy that opens without a password, from a source that needs one.

        Refused for a source that opens without a password: restrictions such a
        document carries are left in place.
        """
        args = ["-o", os.fspath(output)]
        if force:
            args.append("--force")
        if invalidate_signatures:
            args.append("--invalidate-signatures")
        return self.run("unprotect", *args, "--", source, password=password).typed

    def fill(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        values: Mapping[str, Any],
        *,
        force: bool = False,
        password: str | None = None,
    ) -> reports.FillReport:
        """Fill fields from a Python mapping without an intermediate JSON file."""
        args = ["-o", os.fspath(output), "--values", "-"]
        if force:
            args.append("--force")
        return self.run(
            "fill", *args, "--", source, input_json=dict(values), password=password
        ).typed

    def edit(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        operations: Sequence[Mapping[str, Any]],
        *,
        dry_run: bool = False,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
        source_sha256: str | None = None,
    ) -> reports.EditReport:
        """Apply ordered schema-1 edits, optionally requiring a specific source SHA-256."""
        args = ["--plan", "-", "-o", os.fspath(output)]
        if dry_run:
            args.append("--dry-run")
        if force:
            args.append("--force")
        if invalidate_signatures:
            args.append("--invalidate-signatures")
        args += ["--", os.fspath(source)]
        plan: dict[str, Any] = {
            "schema": 1,
            "operations": [dict(operation) for operation in operations],
        }
        if source_sha256 is not None:
            plan["source_sha256"] = source_sha256
        return self.run(
            "edit",
            *args,
            input_json=plan,
            password=password,
        ).typed

    def mark_matches(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        texts: Sequence[str] = (),
        patterns: Sequence[str] = (),
        kind: str = "highlight",
        color: Sequence[float] | None = None,
        pages: str | None = None,
        case_sensitive: bool = False,
        whole_word: bool = False,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.EditReport | None:
        """Highlight, underline, strike out or squiggle every match, into output.

        The CLI prepares a revision-checked search annotation plan for edit().
        Returns the edit report, or None when nothing matched. A zero-match
        search leaves an existing output untouched.
        color is red, green and blue from 0 to 1; without it edit's default applies.

        A match with wholly or partly missing character positions raises ValueError
        before anything is written. Turned text can only be highlighted.
        """
        if kind not in ("highlight", "underline", "strikeout", "squiggly"):
            raise ValueError("kind must be highlight, underline, strikeout or squiggly")
        if color is not None:
            color = [float(channel) for channel in color]
            if len(color) != 3 or not all(0 <= channel <= 1 for channel in color):
                raise ValueError("color must be red, green and blue from 0 to 1")
        args = _search_options(texts, patterns, pages, case_sensitive, whole_word)
        args += ["--annotate", kind, "--json"]
        if color is not None:
            args += ["--color", ",".join(map(str, color))]
        # This method accepts a source file. Bare '-' means stdin to search.
        path = os.fspath(source)
        args += ["--", os.path.join(".", path) if path == "-" else path]
        exit_code, stdout, stderr = self._invoke("search", args, password)
        if exit_code == 1 and not stdout:
            return None
        if exit_code:
            try:
                failure = json.loads(stdout) if stdout else {}
            except (ValueError, UnicodeDecodeError) as error:
                raise ProtocolError(
                    "invalid search failure report", stderr=stderr, exit_code=exit_code
                ) from error
            if not isinstance(failure, dict):
                raise ProtocolError(
                    "invalid search failure report", stderr=stderr, exit_code=exit_code
                )
            detail = failure.get("error")
            error_type = (
                _AnnotationRefused
                if isinstance(detail, dict) and detail.get("kind") == "annotation"
                else CommandError
            )
            raise error_type(Result(failure, exit_code, stderr))
        try:
            plan = json.loads(stdout)
        except (ValueError, UnicodeDecodeError) as error:
            raise ProtocolError(
                "invalid search annotation plan", stderr=stderr, exit_code=exit_code
            ) from error
        _check_plan(plan)
        try:
            return self.edit(
                source,
                output,
                plan["operations"],
                force=force,
                source_sha256=plan["source_sha256"],
                invalidate_signatures=invalidate_signatures,
                password=password,
            )
        except CommandError as error:
            if "unknown field `source_sha256`" in str(error):
                raise CommandError(
                    error.result,
                    advice=(
                        "This CLI cannot check the source revision. Use a CLI built from the same "
                        "checkout as the Python client."
                    ),
                ) from error
            raise

    def verify(
        self,
        *paths: str | os.PathLike[str],
        strict: bool = False,
        fetch_roots: bool = False,
        accept_timestamps: bool = False,
    ) -> reports.VerifyReport:
        """Inspect signatures. With strict=True, unsigned/untrusted files raise CommandError.

        Older schema-1 CLIs omit signatures_complete. Use file.get('signatures_complete')
        to distinguish unknown completeness (None) from True or False.
        The exception retains the full verification report and exit code. Use
        run('verify', '--strict', '--', *paths, check=False) for a Result instead.
        fetch_roots=True lets Windows fetch a missing root first, which contacts Microsoft.
        accept_timestamps=True, only with strict=True, lets a file with no signature pass
        when its document timestamps all pass as a signature would and nothing after the
        first of them changes a page.
        """
        if accept_timestamps and not strict:
            raise ValueError("accept_timestamps changes what strict passes, so give strict=True")
        args = ["--strict"] if strict else []
        if accept_timestamps:
            args.append("--accept-timestamps")
        if fetch_roots:
            args.append("--fetch-roots")
        return self.run("verify", *args, "--", *paths).typed

    def _pages(
        self,
        command: str,
        sources: Sequence[str | os.PathLike[str]],
        output: str | os.PathLike[str],
        options: Sequence[str],
        *,
        force: bool,
        invalidate_signatures: bool,
        password: str | None,
    ) -> reports.PagesReport:
        args = ["-o", os.fspath(output), *options]
        if force:
            args.append("--force")
        if invalidate_signatures:
            args.append("--invalidate-signatures")
        return self.run(command, *args, "--", *sources, password=password).typed

    def merge(
        self,
        sources: Sequence[str | os.PathLike[str]],
        output: str | os.PathLike[str],
        *,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.PagesReport:
        """Combine at least two documents in order. Only the first may be encrypted."""
        if isinstance(sources, (str, bytes, os.PathLike)):
            raise TypeError("sources must be a sequence of document paths, not one path")
        return self._pages(
            "merge",
            sources,
            output,
            [],
            force=force,
            invalidate_signatures=invalidate_signatures,
            password=password,
        )

    def extract(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        pages: str,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.PagesReport:
        """Copy a page range (e.g. '1-3,7'), in document order, each page once."""
        return self._pages(
            "extract",
            [source],
            output,
            ["--pages", pages],
            force=force,
            invalidate_signatures=invalidate_signatures,
            password=password,
        )

    def split(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        every: int = 1,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.PagesReport:
        """Write groups as output-1.pdf, output-2.pdf, etc.; report lists actual paths.

        A publication failure can leave some parts written. CommandError.report
        retains those paths; do not interpret an exception as a rollback.
        """
        return self._pages(
            "split",
            [source],
            output,
            ["--every", str(every)],
            force=force,
            invalidate_signatures=invalidate_signatures,
            password=password,
        )

    def rotate(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        degrees: int,
        pages: str | None = None,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.PagesReport:
        """Turn selected pages clockwise by 90, 180 or 270 degrees; default all pages."""
        options = ["--degrees", str(degrees)]
        if pages is not None:
            options += ["--pages", pages]
        return self._pages(
            "rotate",
            [source],
            output,
            options,
            force=force,
            invalidate_signatures=invalidate_signatures,
            password=password,
        )

    def reverse(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.PagesReport:
        """Write every page in reverse order, the last page first."""
        return self._pages(
            "reverse",
            [source],
            output,
            [],
            force=force,
            invalidate_signatures=invalidate_signatures,
            password=password,
        )

    def crop(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        rect: Sequence[float],
        pages: str | None = None,
        force: bool = False,
        invalidate_signatures: bool = False,
        password: str | None = None,
    ) -> reports.PagesReport:
        """Set visible x,y,width,height in display points from top-left.

        Cropping hides content; it does not redact it. The CLI validates geometry.
        """
        if isinstance(rect, (str, bytes)) or len(rect) != 4:
            raise ValueError("rect must contain four numbers: x, y, width, height")
        options = ["--rect", ",".join(str(value) for value in rect)]
        if pages is not None:
            options += ["--pages", pages]
        return self._pages(
            "crop",
            [source],
            output,
            options,
            force=force,
            invalidate_signatures=invalidate_signatures,
            password=password,
        )

    def redact(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str] | None = None,
        *,
        texts: Sequence[str] = (),
        patterns: Sequence[str] = (),
        regions: Sequence[Mapping[str, Any]] | None = None,
        pages: str | None = None,
        case_sensitive: bool = False,
        dry_run: bool = False,
        force: bool = False,
        invalidate_signatures: bool = False,
        fill: str = "black",
        password: str | None = None,
        check: bool = True,
    ) -> reports.RedactReport:
        """Remove text, regex matches or rectangles, using the CLI's verified writer.

        Regions are {'page': 1, 'rect': [x, y, width, height]} in display points
        from top-left, sent through stdin. pages limits searches only; regions
        name their own pages. Matching ignores case unless case_sensitive=True.
        A text or pattern search raises CommandError with exit_code=3 if a selected
        page has extracted characters whose mapping is guessed or unknown.
        A dry run (output optional) writes nothing and has verified=None.
        fill is the colour of the boxes drawn over what went: 'black', 'white'
        or 'red'. White boxes cannot be seen on white paper.

        A written but unverified copy raises CommandError with exit_code=1;
        its report and file remain available. check=False returns that report
        directly: inspect written, verified and reasons. Other failures still
        raise CommandError. Exit 0 alone does not
        prove a redaction: no matches also writes nothing with verified=None.
        """
        if fill not in ("black", "white", "red"):
            raise ValueError("fill must be 'black', 'white' or 'red'")
        args = []
        if output is not None:
            args += ["-o", os.fspath(output)]
        if fill != "black":
            args += ["--fill", fill]
        for flag, queries in [("--text", texts), ("--pattern", patterns)]:
            if isinstance(queries, (str, bytes)):
                raise TypeError(f"{flag} queries must be a sequence of strings, not one string")
            for query in queries:
                if not isinstance(query, str):
                    raise TypeError(f"{flag} queries must be strings")
                args += [flag, query]
        payload = None
        if regions is not None:
            if isinstance(regions, (str, bytes, Mapping)):
                raise TypeError("regions must be a sequence of page/rect mappings")
            payload = [dict(region) for region in regions]
            args += ["--regions", "-"]
        if pages is not None:
            args += ["--pages", pages]
        for enabled, flag in [
            (case_sensitive, "--case-sensitive"),
            (dry_run, "--dry-run"),
            (force, "--force"),
            (invalidate_signatures, "--invalidate-signatures"),
        ]:
            if enabled:
                args.append(flag)
        result = self.run(
            "redact", *args, "--", source, input_json=payload, password=password, check=check
        )
        if result.exit_code not in (0, 1):
            raise CommandError(result)
        return result.typed

    def identities(self) -> reports.IdentitiesReport:
        """List usable signing certificates and rejected ones with reasons.

        Enumeration does not sign. Pass a chosen certificate's id to sign(); the
        client never chooses the first available identity automatically.
        """
        return self.run("identities").typed

    def sign(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        identity: str,
        rect: Sequence[float] | None = None,
        page: int | None = None,
        anchor: str | None = None,
        size: Sequence[float] | None = None,
        offset: Sequence[float] | None = None,
        anchor_match: int | None = None,
        no_image: bool = False,
        image: str | os.PathLike[str] | None = None,
        lines: Sequence[str] | None = None,
        text: Sequence[str] | None = None,
        date_format: str | None = None,
        reason: str | None = None,
        location: str | None = None,
        contact: str | None = None,
        hide: Sequence[str] | None = None,
        timestamp: str | None = None,
        long_term: bool = False,
        lock: bool = False,
        force: bool = False,
    ) -> reports.SignReport:
        """Sign with an explicitly selected certificate.

        Use identities()['usable'] to select its SHA-256 id (or its sha1
        thumbprint, or exact subject).
        rect=[x,y,width,height] creates a visible signature, in display points
        from top-left; page defaults to 1. anchor with size=[width, height]
        creates one beside text on the page instead: its top-left corner is the
        text's, moved by offset=[dx, dy]; text found more than once is refused
        unless anchor_match says which, counted from 1. rect and anchor
        together are refused. Other appearance options require rect;
        reason, location and contact do not.
        lines selects any of 'label', 'name', 'date'; [] hides all three.
        Visible signatures use the saved image unless no_image=True. image names
        a PNG or JPEG file to draw instead, for this signature only: the saved
        image is neither read nor changed. image and no_image=True together are
        refused. A file that is missing or is not a usable image is a refusal,
        before any certificate or key is asked for.

        text gives the lines to draw instead of the standard three, one string
        a line: '{name}', '{date}', '{reason}' and '{location}' are filled in,
        and '{{' and '}}' are a brace each. text and lines together are refused,
        and so are text and hide. date_format writes the date with the tokens
        YYYY, MM, DD, HH, mm and ss; the time is UTC.

        reason, location and contact are written to the signature, visible or
        not. A visible signature draws the reason and location as lines of it;
        with text they are drawn only where the text asks for them. contact is
        never drawn. hide names which of 'reason', 'location' are written without being
        drawn; nothing is hidden unless it is named.

        timestamp selects a CLI authority name or URL and explicitly enables its
        network request. long_term requires timestamp and asks certificate
        authorities for revocation evidence. Neither is enabled by default.
        lock=True writes into the signature that nothing may change after it:
        a program that checks signatures then reports a later change, a further
        signature is refused, and validation data can still be added. A
        certified document is refused with lock=True. The report's signature
        carries 'lock': 1 when it read back.
        Encrypted inputs are refused. macOS and Windows may prompt for key access.
        On Linux, run from a terminal for a token PIN or certificate-file password.
        Set the timeout to allow time to answer.
        """
        if not isinstance(identity, str) or not identity.strip():
            raise ValueError("identity must name an explicitly selected certificate")
        args = ["-o", os.fspath(output), "--identity", identity]
        if rect is not None:
            if isinstance(rect, (str, bytes)) or len(rect) != 4:
                raise ValueError("rect must contain four numbers: x, y, width, height")
            args += ["--visible", "--rect", ",".join(str(value) for value in rect)]
        if anchor is not None:
            if rect is not None:
                raise ValueError(
                    "rect says where the signature goes and anchor finds where; give one"
                )
            if size is None or isinstance(size, (str, bytes)) or len(size) != 2:
                raise ValueError("anchor needs size: two numbers, width and height")
            args += [
                "--visible",
                "--anchor",
                anchor,
                "--size",
                ",".join(str(value) for value in size),
            ]
            if offset is not None:
                if isinstance(offset, (str, bytes)) or len(offset) != 2:
                    raise ValueError("offset must contain two numbers: dx, dy")
                args += ["--offset", ",".join(str(value) for value in offset)]
            if anchor_match is not None:
                args += ["--anchor-match", str(anchor_match)]
        elif size is not None or offset is not None or anchor_match is not None:
            raise ValueError(
                "size, offset and anchor_match describe a signature placed with anchor"
            )
        if page is not None:
            args += ["--page", str(page)]
        if image is not None and no_image:
            raise ValueError("image names the image to draw and no_image draws none; give one")
        if no_image:
            args.append("--no-image")
        if image is not None:
            args += ["--image", os.fspath(image)]
        if lines is not None:
            if isinstance(lines, (str, bytes)):
                raise TypeError("lines must be a sequence of label, name, date")
            args += ["--lines", ",".join(lines)]
        if hide is not None:
            if isinstance(hide, (str, bytes)):
                raise TypeError("hide must be a sequence of reason, location")
            args += ["--hide", ",".join(hide)]
        if text is not None:
            if isinstance(text, (str, bytes)):
                raise TypeError("text must be a sequence of lines")
            for line in text:
                args += ["--text", line]
        if date_format is not None:
            args += ["--date-format", date_format]
        for flag, value in [
            ("--reason", reason),
            ("--location", location),
            ("--contact", contact),
            ("--timestamp", timestamp),
        ]:
            if value is not None:
                args += [flag, value]
        if long_term:
            args.append("--long-term")
        if lock:
            args.append("--lock")
        if force:
            args.append("--force")
        return self.run("sign", *args, "--", source).typed

    def long_term(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        timestamp: str,
        force: bool = False,
    ) -> reports.LongTermReport:
        """Add long-term validation data to a document that is already signed.

        No identity and no key: the document was signed by somebody, with
        anything. The copy at output is source with the certificate
        authorities' answers about every signature's and timestamp's
        certificates, and an archive timestamp over the whole from timestamp,
        a CLI authority name or URL. timestamp is required and explicitly
        enables the network requests: to that authority, and to the revocation
        hosts the document's certificates name, which are asked only for
        certificates that chain to a root this computer trusts.

        Every signature in the document is covered or nothing is written. A
        refusal raises CommandError and names the signature and the reason: no
        signature, an encrypted document, a signature that does not verify, a
        certification with no changes permitted, a signer or authority this
        computer does not trust, or revocation data that cannot be had or says
        a certificate is revoked. report['covered'] lists the fields the data
        was added for and report['archive'] the new timestamp's field.

        Running it again on its own result adds a further archive timestamp.
        That works only while every certificate involved is still valid: once
        one has expired the run is refused.
        """
        if not isinstance(timestamp, str) or not timestamp.strip():
            raise ValueError("timestamp must name the timestamp authority to ask")
        args = ["-o", os.fspath(output), "--timestamp", timestamp]
        if force:
            args.append("--force")
        return self.run("long-term", *args, "--", source).typed

    def timestamp(
        self,
        source: str | os.PathLike[str],
        output: str | os.PathLike[str],
        *,
        timestamp: str,
        long_term: bool = False,
        force: bool = False,
    ) -> reports.TimestampCommandReport:
        """Add a document timestamp over the whole of a document nobody has signed.

        No identity and no key. The copy at output is source with one document
        timestamp from timestamp, a CLI authority name or URL, which is required
        and explicitly enables the request to that authority. An authority this
        computer does not trust for timestamps is refused. A document that
        already holds a signature or a timestamp raises CommandError: long_term()
        is what adds to it. long_term=True goes on, in the same run, to what
        long_term() adds; report['archive'] then names the archive timestamp's
        field, and is None otherwise. report['timestamp'] names the new
        timestamp's field.
        """
        if not isinstance(timestamp, str) or not timestamp.strip():
            raise ValueError("timestamp must name the timestamp authority to ask")
        args = ["-o", os.fspath(output), "--timestamp", timestamp]
        if long_term:
            args.append("--long-term")
        if force:
            args.append("--force")
        return self.run("timestamp", *args, "--", source).typed
