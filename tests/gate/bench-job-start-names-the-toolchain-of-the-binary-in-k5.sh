#!/bin/sh
# Planted `sh bench/run.sh job swell start 0 <origin> 1`: the K5 row of the engine swell is the
# size of its binary, and names the target, the profile and the toolchain that built it (the
# rustc line of the binary's .comment section, read with readelf) and says that the binary is
# not stripped when `file` says so; a row of another engine has no toolchain when readelf finds
# no rustc line. The engine, the measuring tool (swell-bench-exec), cargo, unshare, taskset,
# prlimit, readelf and file are stubs under the script's directory and the image is planted
# under HOME, so nothing is fetched, compiled or measured, and no namespace is made.
# Run from the repository root: sh tests/gate/bench-job-start-names-the-toolchain-of-the-binary-in-k5.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-job-start-names-the-toolchain-of-the-binary-in-k5
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/tree/bench/tool" "$dir/home" "$dir/bin" || fail "cannot make $dir"
abs=$(cd "$dir" && pwd) || fail "cannot resolve $dir"
cp -R bench/image bench/suites bench/run.sh "$dir/tree/bench/" || fail "cannot copy bench/"
: > "$dir/tree/bench/tool/Cargo.lock" || fail "cannot plant Cargo.lock"

printf '%s\n' 'engine version archive sha256 binary loads url' \
  'swell 1 bin 0000000000000000000000000000000000000000000000000000000000000000 dist/swell dist/swell file:///nonexistent' \
  'other 1 bin 0000000000000000000000000000000000000000000000000000000000000000 other other file:///nonexistent' \
  > "$dir/tree/bench/image/engines.tsv" || fail "cannot plant engines.tsv"
printf '%s\n' 'config engine mode flags env verified' 'swell swell interpreter --steps,max - yes' \
  'other other interpreter - - yes' > "$dir/tree/bench/image/configs.tsv" || fail "cannot plant configs.tsv"
printf '%s\n' 'suite benchmark file iterations inner' 'bench-v8 Splay splay.js 2 -' \
  > "$dir/tree/bench/suites/iterations.tsv" || fail "cannot plant iterations.tsv"

printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/bin/unshare"
printf '#!/bin/sh\nshift 2\nexec "$@"\n' > "$dir/bin/taskset"
printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/bin/prlimit"
printf '#!/bin/sh\necho %s\n' "'{\"reason\":\"compiler-artifact\",\"executable\":\"$abs/bin/swell-bench-exec\"}'" > "$dir/bin/cargo"
printf '#!/bin/sh\necho "$1: ELF 64-bit LSB pie executable, x86-64, not stripped"\n' > "$dir/bin/file"
cat > "$dir/bin/readelf" <<'EOF' || fail "cannot plant readelf"
#!/bin/sh
case $3 in
  */dist/swell)
    echo "String dump of section '.comment':"
    echo "  [     1]  rustc version 1.99.1 (58cf8f9c3 2026-10-13)"
    echo "  [    2d]  Linker: LLD 23.1.1" ;;
  *) echo "readelf: Warning: Section '.comment' was not dumped because it does not exist!" >&2 ;;
esac
EOF
cat > "$dir/bin/swell-bench-exec" <<'EOF' || fail "cannot plant the tool stub"
#!/bin/sh
while [ "$1" != -- ]; do
  case $1 in
    --stdout) out=$2 ;;
    --stderr) err=$2 ;;
  esac
  shift 2
done
shift
"$@" > "$out" 2> "$err"
echo "wall_us=1000 maxrss_kib=1024 exit=$? signal=- timed_out=0"
EOF
chmod +x "$dir/bin/"* || fail "cannot plant the stubs"

digest=$(cd "$dir/tree" && cat bench/image/engines.tsv bench/suites/suites.tsv bench/suites/files.tsv | sha256sum | cut -c1-16)
image=$abs/home/.cache/swell-bench/image-$digest
mkdir -p "$image/engines/swell/dist" "$image/engines/other" "$image/suites/bench-v8" || fail "cannot make the planted image"
echo planted > "$image/manifest.tsv" || fail "cannot plant the manifest"
for f in base.js splay.js; do echo "// planted $f" > "$image/suites/bench-v8/$f" || fail "cannot plant $f"; done
for e in swell/dist/swell other/other; do
  printf '#!/bin/sh\necho "done planted"\n' > "$image/engines/$e" || fail "cannot plant $e"
  chmod +x "$image/engines/$e" || fail "cannot plant $e"
done

for config in swell other; do
  (cd "$dir/tree" && HOME="$abs/home" PATH="$abs/bin:$PATH" sh bench/run.sh job "$config" start 0 not-this-machine 1) \
    > "$dir/$config.out" 2>&1 || fail "the job of $config did not end with rows ($dir/$config.out)"
  sed -n '/^== rows begin$/,/^== rows end$/p' "$dir/$config.out" | sed '1d;$d' > "$dir/$config.jsonl"
done

jq -e -s '[.[] | select(.kpi == "K5")] | length == 1 and .[0].status == "measured"
  and .[0].toolchain == "rustc version 1.99.1 (58cf8f9c3 2026-10-13)"
  and .[0].target == "x86_64-unknown-linux-gnu" and .[0].stripped == "not stripped"
  and (.[0].profile | startswith("release: cargo build --release --locked"))
  and .[0].files == ["dist/swell"]' "$dir/swell.jsonl" > /dev/null ||
  fail "the K5 row of swell is not the planted binary with its toolchain: $(jq -c 'select(.kpi == "K5")' "$dir/swell.jsonl")"
jq -e -s '[.[] | select(.kpi == "K5")] | length == 1 and (.[0] | has("toolchain") | not) and .[0].profile == "as distributed"' \
  "$dir/other.jsonl" > /dev/null ||
  fail "the K5 row of the other engine has a toolchain or another profile: $(jq -c 'select(.kpi == "K5")' "$dir/other.jsonl")"

echo "$name: ok"
