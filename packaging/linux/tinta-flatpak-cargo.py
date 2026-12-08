#!/usr/bin/env python3
"""Two fixes for the offline cargo build of the from-source Flatpak (Flathub).

  tinta-flatpak-cargo.py drop-unused-patches
      Run inside the build, in the source folder, before `cargo --offline build --locked`.
      Cargo.lock lists `[[patch.unused]]` entries: patches in Cargo.toml that no dependency uses
      (egui_demo_lib, egui_inspection, ...). flatpak-cargo-generator vendors only the packages
      Cargo.lock lists, so the vendored egui checkout has no `egui_demo_lib`, and cargo stops with
      "patch location ... does not contain packages matching `egui_demo_lib`". This removes the
      unused patches from Cargo.toml and their entries from Cargo.lock, which stay consistent
      with each other, so `--locked` still holds. Nothing the build compiles changes.

  tinta-flatpak-cargo.py dedupe-vendor FILE [CARGO.LOCK]
      Run on the cargo-sources.json that flatpak-cargo-generator wrote. It has two faults when
      one git repository is locked at two revisions (winprint.rs at 5f80b9b and 8ae097e):
      1. It names each vendored git crate's folder after the crate only, so both revisions share
         one folder, and the second copy fails on the first's read-only git files. Every repeated
         crate gets its own folder (`<name>-2`, ...); cargo takes the crate from the Cargo.toml
         inside the folder, so the folder's name does not matter.
      2. Its cargo config has one `[source."<repo url>"]` table per repository, so the second
         revision's table replaces the first's and cargo, offline, cannot find the first. With
         CARGO.LOCK the config's git tables are rewritten with one table per locked revision.
"""
import json
import re
import sys
import tomllib
from pathlib import Path
from urllib.parse import parse_qs, urlparse


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    sys.exit(1)


def drop_unused_patches() -> None:
    lock_path, toml_path = Path("Cargo.lock"), Path("Cargo.toml")
    if not lock_path.is_file() or not toml_path.is_file():
        fail("run this in the source folder (Cargo.toml and Cargo.lock)")
    blocks = re.split(r"\n(?=\[\[)", lock_path.read_text(encoding="utf-8"))
    names, kept = set(), []
    for block in blocks:
        if block.startswith("[[patch.unused]]"):
            found = re.search(r'^name = "([^"]+)"', block, re.M)
            if found:
                names.add(found.group(1))
            continue
        kept.append(block)
    if not names:
        print("no unused patches")
        return
    text = "\n".join(kept)
    if not text.endswith("\n"):
        text += "\n"
    lock_path.write_text(text, encoding="utf-8")
    out, in_patch, removed = [], False, 0
    for line in toml_path.read_text(encoding="utf-8").splitlines(keepends=True):
        header = re.match(r"\s*\[([^\]]+)\]", line)
        if header:
            in_patch = header.group(1).strip().startswith("patch.")
        key = re.match(r'\s*"?([A-Za-z0-9_.-]+)"?\s*=', line)
        if in_patch and key and key.group(1) in names:
            removed += 1
            continue
        out.append(line)
    toml_path.write_text("".join(out), encoding="utf-8")
    print(f"dropped {len(names)} unused patch entries from Cargo.lock and {removed} from Cargo.toml: {', '.join(sorted(names))}")


COPY = re.compile(r'^(cp -r --reflink=auto "[^"]*" )"(.*)/([^"/]+)"$')


def canonical_url(url: str) -> str:
    """The repository URL as flatpak-cargo-generator writes it (and cargo compares it)."""
    parsed = urlparse(url.replace("git+https://", "https://"))
    path = parsed.path.rstrip("/")
    scheme = parsed.scheme
    if parsed.netloc == "github.com":
        scheme, path = "https", path.lower()
    if path.endswith(".git"):
        path = path[: -len(".git")]
    return f"{scheme}://{parsed.netloc}{path}"


def quote(value: str) -> str:
    return json.dumps(value)


def git_source_tables(lock_path: str) -> list[tuple[str, dict[str, str]]]:
    """One (name, table) per distinct git repository and revision in Cargo.lock."""
    lock = tomllib.loads(Path(lock_path).read_text(encoding="utf-8"))
    tables: dict[str, dict[str, str]] = {}
    for package in lock.get("package", []):
        source = package.get("source", "")
        if not source.startswith("git+"):
            continue
        repo = canonical_url(source)
        table = {"git": repo}
        query = parse_qs(urlparse(source).query)
        for key in ("rev", "tag", "branch"):
            if query.get(key):
                table[key] = query[key][0]
                break
        name = repo + "".join(f"?{k}={v}" for k, v in table.items() if k != "git")
        tables[name] = {**table, "replace-with": "vendored-sources"}
    return sorted(tables.items())


def rewrite_config(sources: list, lock_path: str) -> int:
    for item in sources:
        if isinstance(item, dict) and item.get("type") == "inline" and item.get("dest-filename") == "config":
            break
    else:
        fail("no cargo config entry in the sources file")
    config = tomllib.loads(item["contents"]).get("source", {})
    keep = {name: table for name, table in config.items() if "git" not in table}
    lines = []
    for name, table in keep.items():
        lines.append(f"[source.{quote(name)}]")
        lines += [f"{key} = {quote(value)}" for key, value in table.items()]
        lines.append("")
    git = git_source_tables(lock_path)
    for name, table in git:
        lines.append(f"[source.{quote(name)}]")
        lines += [f"{key} = {quote(value)}" for key, value in table.items()]
        lines.append("")
    item["contents"] = "\n".join(lines)
    return len(git)


def dedupe_vendor(path: str, lock_path: str | None = None) -> None:
    sources = json.loads(Path(path).read_text(encoding="utf-8"))
    used: dict[str, int] = {}
    renamed = 0
    for i, item in enumerate(sources):
        if not isinstance(item, dict) or item.get("type") != "shell":
            continue
        commands = item.get("commands") or []
        match = COPY.match(commands[0]) if len(commands) == 1 else None
        if not match:
            continue
        prefix, parent, name = match.groups()
        used[name] = used.get(name, 0) + 1
        if name == "harfbuzz-subset-sys":
            # Its build script compiles ../../src/harfbuzz-subset.cc, outside the crate folder:
            # the repository's src goes where that path points, next to the vendor folder.
            src = re.search(r'"([^"]*)" $', prefix).group(1)
            commands.append(f'cp -r --reflink=auto "{src}/../../src" "{parent}/../src"')
        if used[name] == 1:
            continue
        new = f"{name}-{used[name]}"
        item["commands"] = [f'{prefix}"{parent}/{new}"'] + commands[1:]
        for follower in sources[i + 1:i + 3]:
            if isinstance(follower, dict) and follower.get("type") == "inline" and follower.get("dest") == f"{parent}/{name}":
                follower["dest"] = f"{parent}/{new}"
        renamed += 1
    tables = rewrite_config(sources, lock_path) if lock_path else None
    Path(path).write_text(json.dumps(sources, indent=4) + "\n", encoding="utf-8")
    print(f"{path}: {renamed} repeated git crate folders renamed" + (f", {tables} git source tables" if tables is not None else ""))


def main() -> None:
    args = sys.argv[1:]
    if args == ["drop-unused-patches"]:
        drop_unused_patches()
    elif args[:1] == ["dedupe-vendor"] and len(args) in (2, 3):
        dedupe_vendor(*args[1:])
    else:
        fail("usage: tinta-flatpak-cargo.py drop-unused-patches | dedupe-vendor FILE [CARGO.LOCK]")


if __name__ == "__main__":
    main()
