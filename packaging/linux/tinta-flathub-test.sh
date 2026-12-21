#!/usr/bin/env bash
# Tinta PDF and Tinta Texto: test build of the Flathub (from-source) manifests on a Linux machine
# with flatpak and flatpak-builder (written for Vilna OS, where flatpak-builder is a Flatpak).
#
#   curl -fsSL https://raw.githubusercontent.com/StDenis1980/pdfcraft/claude/project-thread-pbsp5q/packaging/linux/tinta-flathub-test.sh | bash
#
# What it does, per app:
#   1. clones StDenis1980/pdfcraft and wordcraft into ~/tinta-flathub-test/src and checks out the
#      branch claude/project-thread-pbsp5q (PRs pdfcraft#70, wordcraft#86);
#   2. writes packaging/linux/flatpak/cargo-sources.json (the vendored Rust crates) with
#      flatpak-cargo-generator, in a Python venv under ~/tinta-flathub-test/venv;
#   3. builds the from-source manifest with flatpak-builder (runtime, SDK and the Rust extension
#      come from Flathub, per user) into ~/tinta-flathub-test/build-<app>;
#   4. checks the result inside the build sandbox WITHOUT installing it, so your Preview 4
#      Flatpaks (same app ids) stay as they are: CLI --version, desktop entry, metainfo, icons,
#      OCR models (PDF) or dictionaries (Texto); runs appstreamcli if the SDK has it;
#   5. writes a test bundle ~/tinta-flathub-test/out/<app>-flathub-test.flatpak (not installed,
#      not for publishing).
# Nothing is pushed or published. Logs: ~/tinta-flathub-test/logs/. Summary at the end and in
# ~/tinta-flathub-test/summary.txt.
#
# Time and space: each app compiles in release mode, roughly 20-60 minutes per app on a laptop,
# and needs about 15 GB free in your home folder. The first run also downloads the Flathub
# runtime and SDK (about 1.5 GB).
set -u
BRANCH="${BRANCH:-claude/project-thread-pbsp5q}"
WORK="$HOME/tinta-flathub-test"
SRC="$WORK/src"
LOGS="$WORK/logs"
OUT="$WORK/out"
SUMMARY="$WORK/summary.txt"
GENERATOR_URL=https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/master/cargo/flatpak-cargo-generator.py
mkdir -p "$SRC" "$LOGS" "$OUT"
: >"$SUMMARY"
say() { echo "$*" | tee -a "$SUMMARY"; }

# flatpak-builder: the ~/bin wrapper around org.flatpak.Builder, else the Flatpak itself.
if command -v flatpak-builder >/dev/null; then
  FB=(flatpak-builder)
elif [ -x "$HOME/bin/flatpak-builder" ]; then
  FB=("$HOME/bin/flatpak-builder")
elif flatpak info org.flatpak.Builder >/dev/null 2>&1; then
  FB=(flatpak run org.flatpak.Builder)
else
  echo "error: no flatpak-builder (expected ~/bin/flatpak-builder or the org.flatpak.Builder Flatpak)" >&2
  exit 1
fi
say "flatpak-builder: ${FB[*]} ($("${FB[@]}" --version 2>/dev/null))"
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo

# Python for flatpak-cargo-generator (needs aiohttp and tomlkit), in its own venv.
if [ ! -x "$WORK/venv/bin/python" ]; then
  python3 -m venv "$WORK/venv" || { echo "error: python3 -m venv failed (is python3 there?)" >&2; exit 1; }
fi
"$WORK/venv/bin/python" -m pip install -q --upgrade aiohttp tomlkit >"$LOGS/pip.log" 2>&1 \
  || { echo "error: pip install aiohttp tomlkit failed, see $LOGS/pip.log" >&2; exit 1; }
curl -fsSL --retry 3 -o "$WORK/flatpak-cargo-generator.py" "$GENERATOR_URL" \
  || { echo "error: could not download flatpak-cargo-generator.py" >&2; exit 1; }

fail=0
for pair in pdfcraft:tintapdf:pdf wordcraft:tintatexto:texto; do
  IFS=: read -r repo id_tail slug <<<"$pair"
  app_id="io.github.stdenis1980.$id_tail"
  repo_dir="$SRC/$repo"
  manifest="packaging/linux/flatpak/$app_id.yaml"
  build="$WORK/build-$slug"
  say ""
  say "==== $repo ($app_id), $(date +%T)"

  if [ ! -d "$repo_dir/.git" ]; then
    git clone -q "https://github.com/StDenis1980/$repo" "$repo_dir" || { say "FAIL $repo: git clone"; fail=1; continue; }
  fi
  if ! git -C "$repo_dir" fetch -q origin "$BRANCH" || ! git -C "$repo_dir" checkout -q --detach FETCH_HEAD; then
    say "FAIL $repo: git fetch of $BRANCH"; fail=1; continue
  fi
  say "commit: $(git -C "$repo_dir" rev-parse --short HEAD)"

  # Start each run from the branch's files (an earlier run may have left generated ones).
  git -C "$repo_dir" clean -fdq packaging/linux/flatpak 2>/dev/null
  # The manifests are generated: check they match the scripts (python3 3.11+ needed for tomllib).
  if ! (cd "$repo_dir" && bash packaging/linux/tinta-flatpak.sh check) >"$LOGS/$slug-check.log" 2>&1; then
    say "WARN $repo: tinta-flatpak.sh check failed (see $LOGS/$slug-check.log); building the committed manifest anyway"
  fi

  # cargo-sources: the generator (needs the venv's python) and the vendor-folder fix.
  if ! (cd "$repo_dir" && mkdir -p target && cp "$WORK/flatpak-cargo-generator.py" target/ \
      && PATH="$WORK/venv/bin:$PATH" bash packaging/linux/tinta-flatpak.sh cargo-sources) \
      >"$LOGS/$slug-cargo-sources.log" 2>&1; then
    say "FAIL $repo: cargo-sources.json (see $LOGS/$slug-cargo-sources.log)"; tail -n 5 "$LOGS/$slug-cargo-sources.log"; fail=1; continue
  fi
  say "cargo-sources.json: $(grep -c '"type"' "$repo_dir/packaging/linux/flatpak/cargo-sources.json") sources"

  start=$(date +%s)
  if ! (cd "$repo_dir" && "${FB[@]}" --user --install-deps-from=flathub --force-clean \
      --disable-rofiles-fuse --repo="$WORK/repo" --state-dir="$WORK/state-$slug" \
      "$build" "$manifest") >"$LOGS/$slug-build.log" 2>&1; then
    say "FAIL $repo: flatpak-builder (see $LOGS/$slug-build.log); last lines:"
    tail -25 "$LOGS/$slug-build.log" | tee -a "$SUMMARY"
    fail=1; continue
  fi
  say "built in $(( ($(date +%s) - start) / 60 )) min"

  # Checks inside the finished build, without installing it.
  if [ "$repo" = pdfcraft ]; then extra=/app/share/pdfcraft/models; else extra=/app/share/wordcraft/dictionaries; fi
  if (cd "$repo_dir" && "${FB[@]}" --run "$build" "$manifest" sh -c "
      set -e
      /app/bin/$repo-cli --version
      test -x /app/bin/$repo
      grep -x 'StartupWMClass=$app_id' /app/share/applications/$app_id.desktop
      ls /app/share/metainfo/$app_id.metainfo.xml /app/share/mime/packages/$app_id.xml
      ls /app/share/icons/hicolor/*/apps/$app_id.* | head -3
      echo 'files in $extra:'; ls $extra | head -40
      test -n \"\$(ls $extra)\"
      if command -v appstreamcli >/dev/null; then appstreamcli validate --no-net /app/share/metainfo/$app_id.metainfo.xml; fi
      if command -v desktop-file-validate >/dev/null; then desktop-file-validate /app/share/applications/$app_id.desktop && echo desktop entry OK; fi
    ") >"$LOGS/$slug-smoke.log" 2>&1; then
    say "OK $repo: smoke checks passed ($(head -1 "$LOGS/$slug-smoke.log"))"
  else
    say "FAIL $repo: smoke checks (see $LOGS/$slug-smoke.log)"; tail -15 "$LOGS/$slug-smoke.log" | tee -a "$SUMMARY"; fail=1
  fi

  if flatpak build-bundle "$WORK/repo" "$OUT/$slug-flathub-test.flatpak" "$app_id" master >"$LOGS/$slug-bundle.log" 2>&1; then
    say "test bundle: $OUT/$slug-flathub-test.flatpak ($(du -h "$OUT/$slug-flathub-test.flatpak" | cut -f1))"
  else
    say "WARN $repo: no test bundle (see $LOGS/$slug-bundle.log)"
  fi
done

say ""
if [ "$fail" = 0 ]; then say "ALL OK"; else say "SOME FAILED"; fi
say "Send me $SUMMARY (and the logs of anything that failed)."
