#!/usr/bin/env bash
# Tinta Office: build the five .flatpak bundles of a published preview from its Linux tarballs.
#
#   curl -fsSLO https://raw.githubusercontent.com/StDenis1980/pdfcraft/<branch>/packaging/linux/tinta-flatpak-release.sh
#   bash tinta-flatpak-release.sh            build and smoke-test (installs each bundle per user)
#   bash tinta-flatpak-release.sh --upload   then attach the bundles to the GitHub releases (needs gh, signed in)
#
# Per app: clones StDenis1980/<repo> into ~/tinta-flatpak/src, checks out the release's commit,
# downloads tinta-<slug>-<version>-linux-x86_64.tar.gz from that GitHub release, and runs the
# repo's own bundle script (tinta-flatpak.sh bundle, or flatpak-bundle.sh for Correo).
# Result: ~/tinta-flatpak/<NAME>/*.flatpak, SHA256SUMS-flatpak.txt, logs/.
# Needs flatpak, flatpak-builder (on Vilna OS the ~/bin wrapper around org.flatpak.Builder works),
# git, curl and the network (the freedesktop runtime comes from Flathub).
# ONLY="pdfcraft wordcraft" limits the run to those repos (bundles already built stay).
# RELEASES lines: repo slug version commit. The default is Preview 5 (2026-12-15).
set -u
NAME="${NAME:-preview5}"
ONLY="${ONLY:-}"
RELEASES="${RELEASES:-pdfcraft pdf 0.23.1 7c17b3e9
wordcraft texto 0.20.2 522e43c9
gridcraft calculo 0.20.0 70be5d74
deckcraft presenta 0.20.0 9a76eae5
ibercorreo correo 0.4.0 156a8267}"
UPLOAD=0
[ "${1:-}" = --upload ] && UPLOAD=1
export PATH="$HOME/bin:$PATH"
WORK="$HOME/tinta-flatpak"
SRC="$WORK/src"
OUT="$WORK/$NAME"
mkdir -p "$SRC" "$OUT/logs" "$OUT/tarballs"
for tool in git curl flatpak flatpak-builder; do
  command -v "$tool" >/dev/null || { echo "error: $tool not found" >&2; exit 1; }
done
fail=0
while read -r repo slug ver sha; do
  [ -z "$repo" ] && continue
  if [ -n "$ONLY" ] && [[ " $ONLY " != *" $repo "* ]]; then continue; fi
  echo "==== $repo $ver ($(date +%T))"
  if [ ! -d "$SRC/$repo/.git" ]; then
    git clone -q "https://github.com/StDenis1980/$repo" "$SRC/$repo" || { echo "GIT FAIL $repo"; fail=1; continue; }
  fi
  if ! { git -C "$SRC/$repo" fetch -q origin && git -C "$SRC/$repo" checkout -q --force --detach "$sha"; }; then
    echo "GIT FAIL $repo $sha"; fail=1; continue
  fi
  file="tinta-$slug-$ver-linux-x86_64.tar.gz"
  tarball="$OUT/tarballs/$file"
  if [ ! -s "$tarball" ]; then
    if ! { curl -fL --retry 3 -o "$tarball.part" "https://github.com/StDenis1980/$repo/releases/download/v$ver/$file" \
      && mv "$tarball.part" "$tarball"; }; then
      echo "DOWNLOAD FAIL $file (is release v$ver published?)"; fail=1; continue
    fi
  fi
  if [ "$repo" = ibercorreo ]; then script=packaging/linux/flatpak-bundle.sh; args=("$tarball")
  else
    script=packaging/linux/tinta-flatpak.sh; args=(bundle "$tarball")
    # bundle refuses committed manifests that drifted from the scripts (a sync can leave the
    # Flathub from-source one behind); regenerate them in this throwaway checkout first.
    (cd "$SRC/$repo" && bash "$script" generate) >"$OUT/logs/$repo.generate.log" 2>&1 \
      || { echo "GENERATE FAIL $repo (see $OUT/logs/$repo.generate.log)"; tail -15 "$OUT/logs/$repo.generate.log"; fail=1; continue; }
  fi
  if (cd "$SRC/$repo" && DIST="$OUT" bash "$script" "${args[@]}") >"$OUT/logs/$repo.log" 2>&1; then
    echo "OK $repo"
  else
    echo "FAIL $repo (see $OUT/logs/$repo.log)"; tail -15 "$OUT/logs/$repo.log"; fail=1
  fi
done <<<"$RELEASES"
(cd "$OUT" && sha256sum ./*.flatpak >SHA256SUMS-flatpak.txt 2>/dev/null)
echo; ls -la "$OUT"/*.flatpak 2>/dev/null
if [ "$fail" != 0 ]; then echo "SOME FAILED: nothing uploaded"; exit 1; fi
echo "ALL OK"
if [ "$UPLOAD" = 1 ]; then
  command -v gh >/dev/null || { echo "gh not found: upload the .flatpak files by hand"; exit 1; }
  while read -r repo slug ver sha; do
    [ -z "$repo" ] && continue
    for f in "$OUT"/*.flatpak; do
      case "$(basename "$f")" in *"$slug"*|*"$repo"*) gh release upload "v$ver" "$f" --repo "StDenis1980/$repo" --clobber && echo "uploaded $(basename "$f") to $repo v$ver" ;; esac
    done
  done <<<"$RELEASES"
fi
