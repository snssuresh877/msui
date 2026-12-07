#!/usr/bin/env python3
"""Interactive XDG application picker ('Open With...') for Yazi."""

from __future__ import annotations

import configparser
import os
import shlex
import shutil
import subprocess
import sys
from pathlib import Path


def get_mime_type(target: str) -> str:
    """Detect the MIME content-type for a file or directory via gio."""
    try:
        res = subprocess.run(
            ["gio", "info", "-a", "standard::content-type", target],
            capture_output=True,
            text=True,
            timeout=2,
        )
        for line in res.stdout.splitlines():
            if "standard::content-type:" in line:
                return line.split("standard::content-type:", 1)[-1].strip()
    except Exception:
        pass
    return "application/octet-stream"


def get_recommended_desktop_ids(mime: str) -> tuple[str | None, list[str]]:
    """Return (default_id, recommended_ids) for a MIME type using gio mime."""
    default_id: str | None = None
    recommended: list[str] = []
    if not mime:
        return default_id, recommended
    try:
        res = subprocess.run(
            ["gio", "mime", mime],
            capture_output=True,
            text=True,
            timeout=2,
        )
        in_section = False
        for raw in res.stdout.splitlines():
            line = raw.strip()
            if line.startswith("Default application"):
                candidate = line.split(":", 1)[-1].strip()
                if candidate.endswith(".desktop"):
                    default_id = candidate
            elif line.startswith(("Registered applications:", "Recommended applications:")):
                in_section = True
            elif in_section:
                if line.endswith(".desktop") and line not in recommended:
                    recommended.append(line)
                elif line.endswith(":"):
                    in_section = False
    except Exception:
        pass
    return default_id, recommended


def collect_desktop_entries() -> dict[str, dict[str, str]]:
    """Scan standard XDG application dirs (highest priority dir wins per ID)."""
    home = Path.home()
    app_dirs = [
        home / ".local/share/applications",
        home / ".local/share/flatpak/exports/share/applications",
        Path("/var/lib/flatpak/exports/share/applications"),
        Path("/usr/local/share/applications"),
        Path("/usr/share/applications"),
    ]
    entries: dict[str, dict[str, str]] = {}
    for app_dir in app_dirs:
        if not app_dir.is_dir():
            continue
        for desktop_file in sorted(app_dir.glob("*.desktop")):
            desktop_id = desktop_file.name
            if desktop_id in entries:
                continue
            parser = configparser.ConfigParser(interpolation=None)
            try:
                parser.read(desktop_file, encoding="utf-8")
            except Exception:
                continue
            if not parser.has_section("Desktop Entry"):
                continue
            sec = parser["Desktop Entry"]
            if sec.get("Type", "").strip() != "Application":
                continue
            if sec.get("NoDisplay", "").strip().lower() == "true":
                continue
            if sec.get("Hidden", "").strip().lower() == "true":
                continue
            name = sec.get("Name", "").strip()
            exec_cmd = sec.get("Exec", "").strip()
            if not name or not exec_cmd:
                continue
            desc = (sec.get("GenericName") or sec.get("Comment") or desktop_id).strip()
            terminal = sec.get("Terminal", "").strip().lower() == "true"
            entries[desktop_id] = {
                "id": desktop_id,
                "path": str(desktop_file),
                "name": name,
                "desc": desc,
                "exec": exec_cmd,
                "terminal": "1" if terminal else "0",
            }
    return entries


def build_fzf_rows(
    entries: dict[str, dict[str, str]],
    default_id: str | None,
    recommended_ids: list[str],
) -> list[str]:
    """Order recommended apps first, then remaining apps alphabetically."""
    ordered: list[tuple[int, str, dict[str, str]]] = []
    rec_rank = {did: idx for idx, did in enumerate(recommended_ids)}
    for did, info in entries.items():
        if did == default_id:
            badge = "* [Default]     "
            tier = 0
            sort_key = ""
        elif did in rec_rank:
            badge = "+ [Recommended] "
            tier = 1
            sort_key = f"{rec_rank[did]:04d}_{info['name'].lower()}"
        else:
            badge = "  "
            tier = 2
            sort_key = info["name"].lower()
        label = f"{badge}{info['name']:<26}  {info['desc']}"
        row = "\t".join([label, info["path"], info["terminal"], info["exec"]])
        ordered.append((tier, sort_key, {"row": row}))

    ordered.sort(key=lambda item: (item[0], item[1]))
    return [item[2]["row"] for item in ordered]


def strip_exec_placeholders(exec_str: str) -> list[str]:
    """Parse Exec command line and strip freedesktop field codes."""
    tokens = shlex.split(exec_str)
    return [t for t in tokens if t not in {"%f", "%F", "%u", "%U", "%i", "%c", "%k", "@@u", "@@f", "@@"}]


def launch_selection(desktop_path: str, is_terminal: bool, exec_str: str, files: list[str]) -> None:
    """Launch chosen application detached on the target files."""
    if is_terminal:
        cmd_tokens = strip_exec_placeholders(exec_str)
        if not cmd_tokens:
            return
        term = os.environ.get("TERMINAL") or shutil.which("foot") or shutil.which("kitty")
        if term:
            subprocess.Popen(
                [term, "-e", *cmd_tokens, *files],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                start_new_session=True,
            )
            return

    subprocess.Popen(
        ["gio", "launch", desktop_path, *files],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )


def main() -> int:
    files = sys.argv[1:]
    if not files:
        return 0

    mime = get_mime_type(files[0])
    default_id, rec_ids = get_recommended_desktop_ids(mime)
    entries = collect_desktop_entries()
    if not entries:
        return 1

    rows = build_fzf_rows(entries, default_id, rec_ids)
    target_label = Path(files[0]).name if len(files) == 1 else f"{len(files)} selected items"
    header = f"Open With ({mime}) -> {target_label}"

    fzf = subprocess.run(
        [
            "fzf",
            "--prompt=Open with > ",
            "--header",
            header,
            "--with-nth=1",
            "--delimiter=\t",
            "--layout=reverse",
            "--height=85%",
            "--border=rounded",
            "--info=inline",
        ],
        input="\n".join(rows),
        stdout=subprocess.PIPE,
        text=True,
    )
    if fzf.returncode != 0 or not fzf.stdout.strip():
        return 0

    parts = fzf.stdout.rstrip("\n").split("\t")
    if len(parts) < 4:
        return 1
    _, desktop_path, term_flag, exec_str = parts[:4]
    launch_selection(desktop_path, term_flag == "1", exec_str, files)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
