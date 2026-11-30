#!/bin/sh
# `sh bench/image/build.sh` with an engine whose url column is "-" (swell-head): the image holds a
# copy of the file BENCH_SWELL_HEAD_BIN names, byte for byte, listed in the manifest with its
# sha256 (computed before the copy); another file is another image (the sha256 is part of the
# image's digest); without the variable the engine is not in the image and the build still
# succeeds; a variable that names no file fails the build and names the variable. Nothing is
# downloaded: the planted pin files list no suite and no other engine.
# Run from the repository root: sh tests/gate/bench-image-copies-the-swell-head-binary-and-checks-its-sha.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE BENCH_SWELL_HEAD_BIN BENCH_SWELL_HEAD_COMMIT BENCH_ENGINES
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-image-copies-the-swell-head-binary-and-checks-its-sha
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/tree/bench/image" "$dir/tree/bench/suites" "$dir/root" || fail "cannot make $dir"
cp bench/image/build.sh "$dir/tree/bench/image/" || fail "cannot copy build.sh"
printf '%s\n' 'engine version archive sha256 binary loads url' 'swell-head head bin - swell swell -' \
  > "$dir/tree/bench/image/engines.tsv" || fail "cannot plant engines.tsv"
printf '%s\n' 'suite repo commit dir' > "$dir/tree/bench/suites/suites.tsv" || fail "cannot plant suites.tsv"
printf '%s\n' 'suite file sha256 licence' > "$dir/tree/bench/suites/files.tsv" || fail "cannot plant files.tsv"
printf 'first binary\n' > "$dir/first" || fail "cannot plant a binary"
printf 'second binary\n' > "$dir/second" || fail "cannot plant a binary"
abs=$(cd "$dir" && pwd) || fail "cannot resolve $dir"

build() { # LOG [VARIABLE=VALUE...]: the image's directory is the last line of LOG
  log=$1
  shift
  (cd "$dir/tree" && env "$@" sh bench/image/build.sh "$abs/root") > "$dir/$log" 2>&1
}

build one.log BENCH_SWELL_HEAD_BIN="$abs/first" || fail "the build with a given binary failed ($dir/one.log)"
one=$(tail -n 1 "$dir/one.log")
cmp "$abs/first" "$one/engines/swell-head/swell" || fail "the image's binary is not a copy of the given file ($dir/one.log)"
[ -x "$one/engines/swell-head/swell" ] || fail "the image's binary is not executable"
want=$(sha256sum "$abs/first" | cut -d' ' -f1)
grep -q "^$want  engines/swell-head/swell\$" "$one/manifest.tsv" || fail "the manifest does not list the binary with its sha256: $(cat "$one/manifest.tsv")"
grep -q "swell-head head: sha256 $want" "$dir/one.log" || fail "the build does not print the sha256 of the copy ($dir/one.log)"

build two.log BENCH_SWELL_HEAD_BIN="$abs/second" || fail "the build with another binary failed ($dir/two.log)"
two=$(tail -n 1 "$dir/two.log")
[ "$one" != "$two" ] || fail "two binaries, one image: $one"
cmp "$abs/second" "$two/engines/swell-head/swell" || fail "the second image's binary is not a copy of the second file"

build again.log BENCH_SWELL_HEAD_BIN="$abs/first" || fail "the build of the same file again failed ($dir/again.log)"
[ "$(tail -n 1 "$dir/again.log")" = "$one" ] || fail "the same file gave another image: $(tail -n 1 "$dir/again.log")"

build none.log || fail "the build without the variable failed ($dir/none.log)"
none=$(tail -n 1 "$dir/none.log")
[ ! -e "$none/engines/swell-head" ] || fail "swell-head is in the image though no binary was given"
grep -q 'BENCH_SWELL_HEAD_BIN is not set' "$dir/none.log" || fail "the build does not say why swell-head is not in the image ($dir/none.log)"

if build nofile.log BENCH_SWELL_HEAD_BIN="$abs/nothing-here"; then
  fail "the build succeeded with a variable that names no file ($dir/nofile.log)"
fi
grep -q 'BENCH_SWELL_HEAD_BIN names no file' "$dir/nofile.log" || fail "the failure does not name the variable ($dir/nofile.log)"

echo "$name: ok"
