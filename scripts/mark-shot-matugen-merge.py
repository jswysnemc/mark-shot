#!/usr/bin/env python3
"""Merge a matugen-rendered TOML snippet into Mark Shot's config atomically."""

from __future__ import annotations

import argparse
import fcntl
import json
import os
import re
import sys
import tempfile
import time
import tomllib
from pathlib import Path


def default_paths() -> tuple[Path, Path]:
    """【主题合并】【默认路径】读取环境变量并返回片段和目标文件路径"""
    config_home = Path(os.environ.get("XDG_CONFIG_HOME") or (Path.home() / ".config"))
    cache_home = Path(os.environ.get("XDG_CACHE_HOME") or (Path.home() / ".cache"))
    target = config_home / "mark-shot/config.toml"
    legacy = target.with_suffix(".json")
    if directory := os.environ.get("MARK_SHOT_CONFIG_DIR", "").strip():
        target = Path(directory) / "config.json"
    elif not target.exists() and legacy.exists():
        target = legacy
    target = Path(os.environ.get("MARK_SHOT_CONFIG_FILE") or target)
    snippet = Path(os.environ.get("MARK_SHOT_MATUGEN_SNIPPET") or cache_home / "matugen/mark-shot.toml")
    return snippet, target


def format_value(value: object) -> str:
    """【主题合并】【值编码】将片段中的标量和数组编码为 TOML，拒绝不支持的值"""
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False).replace("\x7f", "\\u007f")
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return repr(value)
    if isinstance(value, list):
        return "[" + ", ".join(format_value(item) for item in value) + "]"
    raise ValueError(f"unsupported TOML value in snippet: {value!r}")


def key_text(path: tuple[str, ...]) -> str:
    """【主题合并】【键名编码】按路径逐段转义，区分含点号的字符串键与嵌套键"""
    return ".".join(k if re.fullmatch(r"[\w-]+", k, re.ASCII) else format_value(k) for k in path)


def leaves(table: dict, prefix=()):
    """【主题合并】【键路径】遍历 table 下的叶子值，返回完整路径和值"""
    for key, value in table.items():
        path = (*prefix, key)
        if isinstance(value, dict):
            yield from leaves(value, path)
        else:
            yield path, value


def statements(lines: list[str]):
    """【主题合并】【语句边界】在已校验的 lines 中按完整 TOML 语句返回行范围与正文，跳过注释和空行"""
    start = 0
    for end, line in enumerate(lines, 1):
        if start == end - 1 and (not line.strip() or line.lstrip().startswith("#")):
            start = end
            continue
        text = "".join(lines[start:end])
        try:
            tomllib.loads(text)
        except tomllib.TOMLDecodeError:
            # 1. 【主题合并】【跨行读取】多行字符串和数组内部的键或节标题属于当前值
            continue
        yield start, end, text
        start = end
    if start != len(lines):
        raise ValueError("cannot locate TOML statement boundary")


def assignment(text: str) -> tuple[tuple[str, ...], str, str]:
    """【主题合并】【字段定位】按完整赋值语句返回解析后的键路径及原值两侧的格式和注释"""
    for match in re.finditer(r"=[ \t]*", text):
        prefix = text[:match.end()]
        try:
            marker = tomllib.loads(prefix + "0")
        except tomllib.TOMLDecodeError:
            continue
        path, _ = next(leaves(marker))
        # 1. 【主题合并】【注释边界】仅在井号之前的值能够完整解析时保留后续注释
        for comment in re.compile("#").finditer(text, match.end()):
            try:
                tomllib.loads(text[:comment.start()])
            except tomllib.TOMLDecodeError:
                continue
            return path, prefix, text[len(text[:comment.start()].rstrip()):]
        return path, prefix, text[len(text.rstrip()):]
    raise ValueError("cannot locate TOML assignment")


def merge_text(destination: str, snippet: dict) -> str:
    """【主题合并】【配置更新】按 snippet 替换 destination 中的目标值，验证完整语义后返回原格式文本"""
    expected = tomllib.loads(destination)
    pending = dict(leaves(snippet))
    if not pending:
        raise ValueError("empty snippet")
    for path, value in pending.items():
        table = expected
        for name in path[:-1]:
            table = table.setdefault(name, {})
            if not isinstance(table, dict):
                raise ValueError(f"not a table: {key_text(path[:-1])}")
        if isinstance(table.get(path[-1]), dict):
            raise ValueError(f"cannot replace a table: {key_text(path)}")
        table[path[-1]] = value

    # 1. 【主题合并】【原位更新】按解析路径匹配，远离表数组中的同名字段
    newline = "\r\n" if "\r\n" in destination else "\n"
    lines = destination.splitlines(keepends=True)
    section = ()
    first_header = len(lines)
    insertions = {(): len(lines)}
    for start, end, text in statements(lines):
        if text.lstrip().startswith("["):
            first_header = min(first_header, start)
            node = tomllib.loads(text)
            section = ()
            while isinstance(node, dict) and node:
                name, node = next(iter(node.items()))
                section += (name,)
            if isinstance(node, list):
                section = None
            else:
                insertions.setdefault(section, end)
        elif section is not None:
            insertions[section] = end
            path, before, after = assignment(text)
            full = section + path
            if full in pending:
                lines[start] = before + format_value(pending.pop(full)) + after
                for index in range(start + 1, end):
                    lines[index] = ""
    insertions[()] = first_header

    # 2. 【主题合并】【新增字段】已有表直接插入，缺失表按完整路径追加为显式表
    additions: dict[int, list[str]] = {}
    new_sections: dict[tuple[str, ...], list[tuple[tuple[str, ...], object]]] = {}
    for path, value in pending.items():
        parent = path[:-1]
        if parent in insertions and parent:
            key = key_text((path[-1],))
            additions.setdefault(insertions[parent], []).append(
                f"{key} = {format_value(value)}{newline}"
            )
        elif not parent:
            additions.setdefault(insertions[()], []).append(
                f"{key_text(path)} = {format_value(value)}{newline}"
            )
        else:
            new_sections.setdefault(parent, []).append((path, value))

    for index, fields in sorted(additions.items(), reverse=True):
        if index and lines[index - 1].strip() and not lines[index - 1].endswith("\n"):
            fields.insert(0, newline)
        lines[index:index] = fields

    if new_sections:
        blocks: list[str] = []
        for section, fields in new_sections.items():
            if blocks or (lines and lines[-1].strip()):
                blocks.append(newline)
            blocks.append(f"[{key_text(section)}]{newline}")
            blocks.extend(
                f"{key_text(path[len(section):])} = {format_value(value)}{newline}"
                for path, value in fields
            )
        lines.extend(blocks)
    merged = "".join(lines)
    if tomllib.loads(merged) != expected:
        raise ValueError("unexpected changes outside the snippet")
    return merged


PALETTE_FIELDS = {
    ("ui",): {"theme"},
    ("theme",): {
        "background", "foreground", "muted", "hover", "accent", "on_accent",
        "error", "border", "border_on_light", "field", "track", "caret", "text_selection",
    },
    ("toolbar",): {"separator", "icon_to"},
    ("settings_panel",): {"separator"},
    ("selection",): {"dim", "border"},
    ("annotations", "handles"): {"color"},
}


def validate_palette(palette: dict) -> None:
    """【Matugen】【片段校验】检查 palette 仅含支持的颜色和模式，不接受普通偏好字段"""
    fields = list(leaves(palette))
    if not fields:
        raise ValueError("empty palette")
    for path, value in fields:
        if path[-1] not in PALETTE_FIELDS.get(path[:-1], ()):
            raise ValueError(f"unsupported palette field: {key_text(path)}")
        if path == ("ui", "theme"):
            valid = isinstance(value, str) and value in {"light", "dark", "system"}
        else:
            valid = isinstance(value, str) and re.fullmatch(r"#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{8})", value)
        if not valid:
            raise ValueError(f"invalid palette value: {key_text(path)}")


def stage_palette(target: Path, palette: dict) -> None:
    """【Matugen】【生成配色写入】在应用共享锁内更新 target 的 Matugen 分组，保留原配置格式与用户偏好"""
    target.parent.mkdir(parents=True, exist_ok=True)
    # 1. 【Matugen】【共享锁】沿用设置保存的锁路径，避免壁纸更新覆盖刚保存的开关
    lock_path = target.with_suffix(".toml.history.lock")
    descriptor = os.open(lock_path, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)
    with os.fdopen(descriptor, "rb") as lock:
        deadline = time.monotonic() + 1
        while True:
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                if time.monotonic() >= deadline:
                    raise
                time.sleep(0.008)
        # 2. 【Matugen】【主题隔离】只写生成配色，壁纸变化可以在开关关闭时继续准备最新颜色
        exists = target.exists()
        is_json = target.suffix.lower() == ".json"
        destination = target.read_bytes().decode("utf-8") if exists else ("{}" if is_json else "")
        if is_json or destination.lstrip().startswith("{"):
            root = json.loads(destination)
            if not isinstance(root, dict) or ("matugen" in root and not isinstance(root["matugen"], dict)):
                raise ValueError("configuration and Matugen section must be objects")
            if root.get("matugen") == palette:
                return
            root["matugen"] = palette
            merged = json.dumps(root, ensure_ascii=False, indent=2) + "\n"
        else:
            merged = merge_text(destination, {"matugen": palette})
        if merged != destination:
            write_config(target, merged, target.stat().st_mode & 0o777 if exists else 0o600)


def write_config(target: Path, merged: str, mode: int) -> None:
    """【主题合并】【原子写入】按原权限 mode 写入 merged，完成后替换 target 并清理临时文件"""
    with tempfile.NamedTemporaryFile(dir=target.parent, prefix=".config-", delete=False) as handle:
        try:
            handle.write(merged.encode("utf-8"))
            handle.flush()
            os.fchmod(handle.fileno(), mode)
            os.replace(handle.name, target)
        finally:
            Path(handle.name).unlink(missing_ok=True)


def main() -> int:
    """【主题合并】【命令行】解析片段与目标路径，校验和写入成功返回零，失败返回一"""
    snippet_default, target_default = default_paths()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snippet", nargs="?", type=Path, default=snippet_default)
    parser.add_argument("target", nargs="?", type=Path, default=target_default)
    args = parser.parse_args()
    target = args.target.expanduser()
    try:
        snippet = tomllib.loads(args.snippet.expanduser().read_text(encoding="utf-8"))
        validate_palette(snippet)
        stage_palette(target, snippet)
    except (OSError, ValueError) as error:
        print(f"mark-shot-matugen-merge: {error} ({target} unchanged)", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
