#!/bin/sh
# Build the benchmark image: the pinned engines of bench/image/engines.tsv and the pinned suite
# files of bench/suites/, each checked against its sha256, in one directory per pin set.
#
# Usage, from the repository root: sh bench/image/build.sh [ROOT]
# ROOT defaults to $HOME/.cache/swell-bench. The image is ROOT/image-<digest of the pin files>;
# an image that exists is kept. Prints the image's directory as its last line. The image's
# manifest.tsv lists every file with its sha256; its own sha256 is the image digest.
# BENCH_ENGINES, a list of engine names (blank or comma separated), builds the image of those
# engines only (the suite files are always in it): its directory and its digest name the list,
# so that it is another image than the one of every engine.
# An engine with "-" as its url (swell-head) is a file the run is given, not a download:
# BENCH_SWELL_HEAD_BIN names it; the file's sha256 is part of the image's digest.
#
# Downloads happen here and nowhere else: a measurement runs in a network namespace without a
# network (bench/run.sh). A container runtime is not used: on the build node the docker daemon
# does not run for the pool's user and rootless podman is refused (newuidmap has no setuid).
set -eu

pins="bench/image/engines.tsv bench/suites/suites.tsv bench/suites/files.tsv"
for pin in $pins; do
  [ -f "$pin" ] || { echo "image: $pin is missing; run from the repository root" >&2; exit 1; }
done
only=$(echo "${BENCH_ENGINES:-}" | tr "," " ")

root=${1:-$HOME/.cache/swell-bench}
mkdir -p "$root"
tmp=$root/tmp-$$
rm -rf "$tmp"
mkdir -p "$tmp/dl" "$tmp/engines" "$tmp/suites"
trap 'rm -rf "$tmp"' EXIT

check() {
  got=$(sha256sum "$1" | cut -d' ' -f1)
  if [ "$got" != "$2" ]; then
    echo "image: $3: sha256 $got, pinned $2" >&2
    exit 1
  fi
}

# An engine whose url column is "-" is not downloaded: the run is given its binary, a file named
# by BENCH_<ENGINE>_BIN (the engine's name in capitals, "-" as "_": BENCH_SWELL_HEAD_BIN). One
# read decides what the image holds: the file is copied into dl/ first, and the sha256 of the
# copy is what names the image (it is part of the image's digest) and what the image's binary is
# checked against. The file is read once before the copy as well: a file that changed before the
# copy was made, or a copy that is not the file, ends the build with both digests named, and no
# image is left. Without the variable the engine is not in the image.
given_var() {
  echo "BENCH_$(echo "$1" | tr 'a-z-' 'A-Z_')_BIN"
}
given_engines=$(tail -n +2 bench/image/engines.tsv \
  | awk -v only="$only" '$7 == "-" && (only == "" || index(" " only " ", " " $1 " ")) { print $1 }')
given_pins=
for e in $given_engines; do
  f=$(printenv "$(given_var "$e")" || true)
  [ -n "$f" ] || continue
  [ -f "$f" ] || { echo "image: $e: $(given_var "$e") names no file" >&2; exit 1; }
  before=$(sha256sum "$f" | cut -d' ' -f1)
  cp "$f" "$tmp/dl/$e"
  copy=$(sha256sum "$tmp/dl/$e" | cut -d' ' -f1)
  if [ "$before" != "$copy" ]; then
    echo "image: $e: the file changed or was not copied whole: sha256 $before before the copy, $copy for the copy" >&2
    exit 1
  fi
  given_pins="$given_pins$e $copy
"
done
digest=$({ cat $pins; [ -z "$only" ] || echo "engines $only"; printf '%s' "$given_pins"; } | sha256sum | cut -c1-16)
dest=$root/image-$digest
if [ -f "$dest/manifest.tsv" ]; then
  echo "image: $dest exists"
  echo "$dest"
  exit 0
fi

tail -n +2 bench/image/engines.tsv \
  | awk -v only="$only" 'only == "" || index(" " only " ", " " $1 " ") { print }' > "$tmp/engines.list"
while read -r engine version archive sha binary loads url; do
  [ -n "$engine" ] || continue
  if [ "$url" = - ]; then
    if [ ! -f "$tmp/dl/$engine" ]; then
      echo "image: $engine: $(given_var "$engine") is not set; $engine is not in the image"
      continue
    fi
    sha=$(sha256sum "$tmp/dl/$engine" | cut -d' ' -f1)
  else
    curl -fsSL --retry 3 -o "$tmp/dl/$engine" "$url"
    check "$tmp/dl/$engine" "$sha" "$engine $version ($url)"
  fi
  mkdir -p "$tmp/engines/$engine"
  case $archive in
    zip) unzip -q -d "$tmp/engines/$engine" "$tmp/dl/$engine" ;;
    tar.gz) tar -xzf "$tmp/dl/$engine" -C "$tmp/engines/$engine" ;;
    bin) cp "$tmp/dl/$engine" "$tmp/engines/$engine/$binary" ;;
    *) echo "image: $engine: unknown archive kind $archive" >&2; exit 1 ;;
  esac
  [ -f "$tmp/engines/$engine/$binary" ] || { echo "image: $engine: no $binary in $url" >&2; exit 1; }
  chmod +x "$tmp/engines/$engine/$binary"
  if [ "$url" = - ]; then
    check "$tmp/engines/$engine/$binary" "$sha" "$engine (the binary of the image)"
  fi
  echo "image: $engine $version: sha256 $sha"
done < "$tmp/engines.list"

tail -n +2 bench/suites/suites.tsv > "$tmp/suites.list"
while read -r suite repo commit dir; do
  [ -n "$suite" ] || continue
  raw=https://raw.githubusercontent.com/${repo#https://github.com/}/$commit/$dir
  mkdir -p "$tmp/suites/$suite"
  awk -v s="$suite" 'NR > 1 && $1 == s { print $2, $3 }' bench/suites/files.tsv > "$tmp/files.list"
  [ -s "$tmp/files.list" ] || { echo "image: $suite: no file in bench/suites/files.tsv" >&2; exit 1; }
  while read -r file sha; do
    # A name with a leading / is a path from the suite repository's root (a licence file
    # beside the suite's directory); it is stored under its base name.
    case $file in
      /*) url=https://raw.githubusercontent.com/${repo#https://github.com/}/$commit$file ;;
      *) url=$raw/$file ;;
    esac
    curl -fsSL --retry 3 -o "$tmp/suites/$suite/${file##*/}" "$url"
    check "$tmp/suites/$suite/${file##*/}" "$sha" "$suite $file ($url)"
  done < "$tmp/files.list"
  echo "image: $suite at $commit: $(wc -l < "$tmp/files.list") file(s)"
done < "$tmp/suites.list"

rm -rf "$tmp/dl" "$tmp/engines.list" "$tmp/suites.list" "$tmp/files.list"
(
  cd "$tmp"
  find engines suites -type f | LC_ALL=C sort | while read -r file; do sha256sum "$file"; done
  find engines suites -type l | LC_ALL=C sort | while read -r link; do echo "link $link -> $(readlink "$link")"; done
) > "$tmp/manifest.tsv.part"
mv "$tmp/manifest.tsv.part" "$tmp/manifest.tsv"
trap - EXIT
if ! mv -T "$tmp" "$dest" 2>/dev/null; then
  rm -rf "$tmp"
fi
[ -f "$dest/manifest.tsv" ] || { echo "image: $dest has no manifest" >&2; exit 1; }
echo "image: $dest, digest sha256:$(sha256sum "$dest/manifest.tsv" | cut -d' ' -f1)"
echo "$dest"
