#!/bin/sh
# Planted `sh bench/run.sh job swell-head are-we-fast-yet|start 0 <origin> 1` with
# BENCH_SWELL_HEAD_BIN and BENCH_SWELL_HEAD_COMMIT set. Every row of swell-head names the commit
# (version "commit <first 8 of the id>", and a `build` object with the full id, the build command,
# release: false and the commit's page), the sha256 of the binary it ran (sha256 and
# binary_sha256, the sha256 of the file the run was given); the K5 row says it is not a release
# and names the commit. A benchmark its shell refuses is `refused` with the shell's own line, as
# for swell, and the suite's geomean is `refused`. The engine, the measuring tool, cargo, unshare,
# taskset and prlimit are stubs under the script's directory; the image is planted under HOME, at
# the digest that includes the sha256 of the given file.
# Run from the repository root: sh tests/gate/bench-job-names-the-commit-of-swell-head-and-marks-its-refusals.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE BENCH_SWELL_HEAD_BIN BENCH_SWELL_HEAD_COMMIT BENCH_ENGINES
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-job-names-the-commit-of-swell-head-and-marks-its-refusals
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/tree/bench/tool" "$dir/home" "$dir/bin" || fail "cannot make $dir"
abs=$(cd "$dir" && pwd) || fail "cannot resolve $dir"
cp -R bench/image bench/suites bench/run.sh "$dir/tree/bench/" || fail "cannot copy bench/"
: > "$dir/tree/bench/tool/Cargo.lock" || fail "cannot plant Cargo.lock"

printf '%s\n' 'engine version archive sha256 binary loads url' \
  'swell-head head bin - swell swell -' \
  > "$dir/tree/bench/image/engines.tsv" || fail "cannot plant engines.tsv"
printf '%s\n' 'config engine mode flags env verified' \
  'swell-head swell-head interpreter --steps,max - yes' \
  > "$dir/tree/bench/image/configs.tsv" || fail "cannot plant configs.tsv"
printf '%s\n' 'suite benchmark file iterations inner' \
  'bench-v8 Splay splay.js 2 -' \
  'are-we-fast-yet Bounce bounce 2 7' \
  'are-we-fast-yet Mandelbrot mandelbrot 1 500' \
  > "$dir/tree/bench/suites/iterations.tsv" || fail "cannot plant iterations.tsv"

printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/bin/unshare"
printf '#!/bin/sh\nshift 2\nexec "$@"\n' > "$dir/bin/taskset"
printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/bin/prlimit"
printf '#!/bin/sh\necho %s\n' "'{\"reason\":\"compiler-artifact\",\"executable\":\"$abs/bin/swell-bench-exec\"}'" > "$dir/bin/cargo"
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

# The binary the run is given: a stub shell that refuses Mandelbrot and runs the rest.
cat > "$dir/given-swell" <<'EOF' || fail "cannot plant the given binary"
#!/bin/sh
for last in "$@"; do :; done
case $last in
  *Mandelbrot.js)
    echo "swell: SyntaxError: class is not supported before slice 8 (12:1)" >&2
    exit 2 ;;
esac
echo "iteration 0 0 12.5"
echo "iteration 0 1 12.5"
echo "clock Date.now"
echo "done planted"
exit 0
EOF
sha=$(sha256sum "$dir/given-swell" | cut -d' ' -f1)
commit=0123456789abcdef0123456789abcdef01234567

digest=$(cd "$dir/tree" && { cat bench/image/engines.tsv bench/suites/suites.tsv bench/suites/files.tsv; printf 'swell-head %s\n' "$sha"; } | sha256sum | cut -c1-16)
image=$abs/home/.cache/swell-bench/image-$digest
suite=$image/suites/are-we-fast-yet
mkdir -p "$image/engines/swell-head" "$suite" "$image/suites/bench-v8" || fail "cannot make the planted image"
echo planted > "$image/manifest.tsv" || fail "cannot plant the manifest"
cp "$dir/given-swell" "$image/engines/swell-head/swell" || fail "cannot plant the engine"
chmod +x "$image/engines/swell-head/swell" || fail "cannot plant the engine"
for module in benchmark som bounce mandelbrot; do
  echo "// planted $module" > "$suite/$module.js" || fail "cannot plant $module.js"
done
for f in base.js splay.js; do echo "// planted $f" > "$image/suites/bench-v8/$f" || fail "cannot plant $f"; done

for suite_name in are-we-fast-yet start; do
  (cd "$dir/tree" && HOME="$abs/home" PATH="$abs/bin:$PATH" BENCH_SWELL_HEAD_BIN="$abs/given-swell" \
    BENCH_SWELL_HEAD_COMMIT=$commit sh bench/run.sh job swell-head "$suite_name" 0 not-this-machine 1) \
    > "$dir/$suite_name.out" 2>&1 || fail "the job $suite_name did not end with rows ($dir/$suite_name.out)"
  sed -n '/^== rows begin$/,/^== rows end$/p' "$dir/$suite_name.out" | sed '1d;$d' > "$dir/$suite_name.jsonl"
  [ -s "$dir/$suite_name.jsonl" ] || fail "the job $suite_name printed no rows ($dir/$suite_name.out)"
done
cat "$dir/are-we-fast-yet.jsonl" "$dir/start.jsonl" > "$dir/rows.jsonl"

jq -e -s --arg sha "$sha" --arg commit "$commit" '
  length == 7
  and all(.[]; .engine == "swell-head" and .config == "swell-head" and .version == "commit 01234567"
               and .sha256 == $sha and .binary_sha256 == $sha
               and .build == {commit: $commit, release: false,
                              command: "cargo build --release --locked -p swell-cli --target x86_64-unknown-linux-gnu",
                              source: ("https://github.com/beyond10x/swell/commit/" + $commit)})' \
  "$dir/rows.jsonl" > /dev/null ||
  fail "a row does not name the commit, the binary or the build: $(jq -c '[.measurement, .version, .binary_sha256, .build]' "$dir/rows.jsonl" | head -n 3)"

expect() { # MEASUREMENT STATUS REASON
  got=$(jq -r --arg m "$1" 'select(.measurement == $m) | "\(.status)|\(.reason)"' "$dir/rows.jsonl")
  [ "$got" = "$2|$3" ] || fail "$1: \"$got\", expected \"$2|$3\" ($dir/rows.jsonl)"
}
expect are-we-fast-yet/Mandelbrot refused "failed: exit 2, signal -, timed out 0: swell: SyntaxError: class is not supported before slice 8 (12:1)"
expect are-we-fast-yet/Bounce measured ""
expect are-we-fast-yet/geomean refused "not every benchmark measured; failed: Mandelbrot"
jq -e -s '[.[] | select(.kpi == "K5")] | length == 1 and .[0].status == "measured"
  and (.[0].profile | startswith("not a release: cargo build --release --locked -p swell-cli"))
  and (.[0].profile | contains("at commit 0123456789abcdef0123456789abcdef01234567"))
  and .[0].files == ["swell"]' "$dir/rows.jsonl" > /dev/null ||
  fail "the K5 row does not say it is not a release at the commit: $(jq -c 'select(.kpi == "K5")' "$dir/rows.jsonl")"

echo "$name: ok"
