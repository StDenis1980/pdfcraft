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

  tinta-flatpak-cargo.py dedupe-vendor FILE
      Run on the cargo-sources.json that flatpak-cargo-generator wrote. It names each vendored
      git crate's folder after the crate only, so two git revisions of one crate (winprint at two
      commits) share one folder, and the second copy fails on the first's read-only git files.
      This gives every repeated crate its own folder (`<name>-2`, ...). Cargo takes the crate
      from Cargo.toml inside the folder, so the folder's name does not matter.
"""
import json
import re
import sys
from pathlib import Path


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


def dedupe_vendor(path: str) -> None:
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
        if used[name] == 1:
            continue
        new = f"{name}-{used[name]}"
        item["commands"] = [f'{prefix}"{parent}/{new}"']
        for follower in sources[i + 1:i + 3]:
            if isinstance(follower, dict) and follower.get("type") == "inline" and follower.get("dest") == f"{parent}/{name}":
                follower["dest"] = f"{parent}/{new}"
        renamed += 1
    Path(path).write_text(json.dumps(sources, indent=4) + "\n", encoding="utf-8")
    print(f"{path}: {renamed} repeated git crate folders renamed")


def main() -> None:
    args = sys.argv[1:]
    if args == ["drop-unused-patches"]:
        drop_unused_patches()
    elif len(args) == 2 and args[0] == "dedupe-vendor":
        dedupe_vendor(args[1])
    else:
        fail("usage: tinta-flatpak-cargo.py drop-unused-patches | dedupe-vendor FILE")


if __name__ == "__main__":
    main()
