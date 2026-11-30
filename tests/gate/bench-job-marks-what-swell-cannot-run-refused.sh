#!/bin/sh
# Planted failure in `sh bench/run.sh job` of the configuration swell: the shell ends two
# benchmarks with its own message (a syntax error of a construct of a later slice, an uncaught
# ReferenceError) and runs a third. `refused` is the engine's own refusal line only ("... is not
# supported before slice N", a normal non-zero exit): that row is `refused` with the shell's
# message in the reason. The ReferenceError is a failure that is no refusal: `not-measured`.
# The benchmark that ran is `measured`; the geomean of the suite is `not-measured`, since one
# benchmark that did not run is no refusal. A planted engine of another name has no refusal at
# all (bench-job-names-the-engine-error-of-a-failed-benchmark.sh). The
# engine, the measuring tool (swell-bench-exec), cargo, unshare, taskset and prlimit are stubs
# under the script's directory and the image is planted under HOME, so nothing is fetched,
# compiled or measured, and no namespace is made.
# Run from the repository root: sh tests/gate/bench-job-marks-what-swell-cannot-run-refused.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-job-marks-what-swell-cannot-run-refused
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/tree/bench/tool" "$dir/home" "$dir/bin" || fail "cannot make $dir"
abs=$(cd "$dir" && pwd) || fail "cannot resolve $dir"
cp -R bench/image bench/suites bench/run.sh "$dir/tree/bench/" || fail "cannot copy bench/"
: > "$dir/tree/bench/tool/Cargo.lock" || fail "cannot plant Cargo.lock"

printf '%s\n' 'engine version archive sha256 binary loads url' \
  'swell 1 bin 0000000000000000000000000000000000000000000000000000000000000000 swell swell file:///nonexistent' \
  > "$dir/tree/bench/image/engines.tsv" || fail "cannot plant engines.tsv"
printf '%s\n' 'config engine mode flags env verified' 'swell swell interpreter --steps,max - yes' \
  > "$dir/tree/bench/image/configs.tsv" || fail "cannot plant configs.tsv"
printf '%s\n' 'suite benchmark file iterations inner' \
  'are-we-fast-yet Bounce bounce 2 7' \
  'are-we-fast-yet Mandelbrot mandelbrot 1 500' \
  'are-we-fast-yet NBody nbody 1 250000' > "$dir/tree/bench/suites/iterations.tsv" ||
  fail "cannot plant iterations.tsv"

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
chmod +x "$dir/bin/unshare" "$dir/bin/taskset" "$dir/bin/prlimit" "$dir/bin/cargo" "$dir/bin/swell-bench-exec" ||
  fail "cannot plant the stubs"

digest=$(cd "$dir/tree" && cat bench/image/engines.tsv bench/suites/suites.tsv bench/suites/files.tsv | sha256sum | cut -c1-16)
image=$abs/home/.cache/swell-bench/image-$digest
suite=$image/suites/are-we-fast-yet
mkdir -p "$image/engines/swell" "$suite" || fail "cannot make the planted image"
echo planted > "$image/manifest.tsv" || fail "cannot plant the manifest"
for module in benchmark som bounce mandelbrot nbody; do
  echo "// planted $module" > "$suite/$module.js" || fail "cannot plant $module.js"
done
cat > "$image/engines/swell/swell" <<'EOF' || fail "cannot plant the engine"
#!/bin/sh
for last in "$@"; do :; done
case $last in
  *Mandelbrot.js)
    echo "swell: SyntaxError: class is not supported before slice 8 (12:1)" >&2
    exit 2 ;;
  *NBody.js)
    echo "swell: uncaught ReferenceError: Float64Array is not defined at 9:5" >&2
    exit 1 ;;
  *Bounce.js)
    echo "iteration 0 0 12.5"
    echo "iteration 0 1 12.5"
    echo "clock Date.now"
    echo "done Bounce"
    exit 0 ;;
esac
exit 0
EOF
chmod +x "$image/engines/swell/swell" || fail "cannot plant the engine"

(cd "$dir/tree" && HOME="$abs/home" PATH="$abs/bin:$PATH" sh bench/run.sh job swell are-we-fast-yet 0 not-this-machine 1) \
  > "$dir/job.out" 2>&1 || fail "the job did not end with rows ($dir/job.out)"
sed -n '/^== rows begin$/,/^== rows end$/p' "$dir/job.out" | sed '1d;$d' > "$dir/rows.jsonl"
[ -s "$dir/rows.jsonl" ] || fail "the job printed no rows ($dir/job.out)"

expect() { # BENCHMARK STATUS REASON
  got=$(jq -r --arg m "are-we-fast-yet/$1" 'select(.measurement == $m) | "\(.status)|\(.reason)"' "$dir/rows.jsonl")
  [ "$got" = "$2|$3" ] || fail "$1: \"$got\", expected \"$2|$3\" ($dir/rows.jsonl)"
}
expect Mandelbrot refused "failed: exit 2, signal -, timed out 0: swell: SyntaxError: class is not supported before slice 8 (12:1)"
expect NBody not-measured "failed: exit 1, signal -, timed out 0: swell: uncaught ReferenceError: Float64Array is not defined at 9:5"
expect Bounce measured ""
jq -e -s '[.[] | select(.measurement == "are-we-fast-yet/geomean")] | length == 1 and .[0].status == "not-measured" and (.[0].reason | test("failed: Mandelbrot NBody$"))' \
  "$dir/rows.jsonl" > /dev/null || fail "the geomean row is not one not-measured row naming Mandelbrot and NBody ($dir/rows.jsonl)"
jq -e -s 'all(.[]; .flags == ["--steps", "max"])' "$dir/rows.jsonl" > /dev/null ||
  fail "a row does not carry the flags --steps max ($dir/rows.jsonl)"

echo "$name: ok"
