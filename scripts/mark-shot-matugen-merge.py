#!/usr/bin/env python3
"""Merge a matugen-rendered mark-shot TOML snippet into config.toml.

Only keys present in the snippet are updated. Other sections, keys, comments
and blank lines in the destination file are preserved. The result is validated
with tomllib and replaced atomically.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import tempfile
import tomllib
from pathlib import Path

SECTION_RE = re.compile(r"^\s*\[([^\[\]]+)\]\s*(?:#.*)?$")
KEY_RE = re.compile(r"^\s*([A-Za-z0-9_.-]+)\s*=")


def default_paths() -> tuple[Path, Path]:
    config_home = Path(os.environ.get("XDG_CONFIG_HOME") or (Path.home() / ".config"))
    cache_home = Path(os.environ.get("XDG_CACHE_HOME") or (Path.home() / ".cache"))
    target = Path(
        os.environ.get("MARK_SHOT_CONFIG_FILE") or (config_home / "mark-shot" / "config.toml")
    )
    snippet = Path(os.environ.get("MARK_SHOT_MATUGEN_SNIPPET") or (cache_home / "matugen" / "mark-shot.toml"))
    return snippet, target


def format_value(value: object) -> str:
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return repr(value)
    if isinstance(value, list):
        return "[" + ", ".join(format_value(item) for item in value) + "]"
    raise TypeError(f"unsupported TOML value in snippet: {value!r}")


def section_span(lines: list[str], section: str) -> tuple[int, int] | None:
    start = None
    for index, line in enumerate(lines):
        match = SECTION_RE.match(line)
        if not match:
            continue
        if start is not None:
            return start, index
        if match.group(1).strip() == section:
            start = index
    if start is None:
        return None
    return start, len(lines)


def flatten_tables(table: dict[str, object], prefix: str = ""):
    scalars: dict[str, object] = {}
    children: list[tuple[str, dict[str, object]]] = []
    for key, value in table.items():
        if isinstance(value, dict):
            children.append((key, value))
        else:
            scalars[key] = value
    if scalars and prefix:
        yield prefix, scalars
    for key, value in children:
        yield from flatten_tables(value, f"{prefix}.{key}" if prefix else key)


def merge_text(destination: str, snippet: dict[str, object]) -> str:
    lines = destination.splitlines()
    for section, values in flatten_tables(snippet):
        span = section_span(lines, section)
        if span is None:
            if lines and lines[-1].strip():
                lines.append("")
            lines.append(f"[{section}]")
            for key, value in values.items():
                lines.append(f"{key} = {format_value(value)}")
            continue
        start, end = span
        body = lines[start + 1 : end]
        for key, value in values.items():
            formatted = f"{key} = {format_value(value)}"
            found = False
            rewritten: list[str] = []
            for line in body:
                match = KEY_RE.match(line)
                if match and match.group(1) == key:
                    if not found:
                        rewritten.append(formatted)
                        found = True
                    continue
                rewritten.append(line)
            if not found:
                # Keep a trailing blank line before the next section.
                insert_at = len(rewritten)
                while insert_at > 0 and not rewritten[insert_at - 1].strip():
                    insert_at -= 1
                rewritten.insert(insert_at, formatted)
            body = rewritten
        lines[start + 1 : end] = body
    return "\n".join(lines) + "\n"


def main() -> int:
    snippet_default, target_default = default_paths()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snippet", nargs="?", type=Path, default=snippet_default)
    parser.add_argument("target", nargs="?", type=Path, default=target_default)
    args = parser.parse_args()

    try:
        snippet = tomllib.loads(args.snippet.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as error:
        print(f"mark-shot-matugen-merge: cannot read snippet {args.snippet}: {error}", file=sys.stderr)
        return 1

    if not snippet:
        print(f"mark-shot-matugen-merge: empty snippet {args.snippet}", file=sys.stderr)
        return 1

    target = args.target.expanduser()
    try:
        destination = target.read_text(encoding="utf-8") if target.exists() else ""
    except OSError as error:
        print(f"mark-shot-matugen-merge: cannot read {target}: {error}", file=sys.stderr)
        return 1

    merged = merge_text(destination, snippet)
    try:
        tomllib.loads(merged)
    except tomllib.TOMLDecodeError as error:
        print(f"mark-shot-matugen-merge: merged TOML is invalid ({error}); {target} unchanged", file=sys.stderr)
        return 1

    target.parent.mkdir(parents=True, exist_ok=True)
    if not target.exists():
        legacy = target.with_name("config.json")
        if legacy.exists():
            backup = legacy.with_name("config.json.bak-before-mark-shot-toml")
            try:
                if not backup.exists():
                    backup.write_bytes(legacy.read_bytes())
                print(
                    f"mark-shot-matugen-merge: legacy {legacy.name} kept; backed up to {backup.name}",
                    file=sys.stderr,
                )
            except OSError as error:
                print(
                    f"mark-shot-matugen-merge: cannot back up {legacy}: {error}",
                    file=sys.stderr,
                )
    mode = target.stat().st_mode & 0o777 if target.exists() else 0o644
    fd, temporary = tempfile.mkstemp(prefix=".config-", suffix=".toml", dir=target.parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write(merged)
        os.chmod(temporary, mode)
        os.replace(temporary, target)
    except OSError as error:
        try:
            os.unlink(temporary)
        except OSError:
            pass
        print(f"mark-shot-matugen-merge: cannot write {target}: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
