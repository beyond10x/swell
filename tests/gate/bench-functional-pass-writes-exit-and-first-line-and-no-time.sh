#!/bin/sh
# Planted engine in `sh bench/run.sh functional CONFIG DIR`: one process per benchmark of
# bench/suites/iterations.tsv (one iteration each) and one of the empty script. It writes
# DIR/functional.tsv, a header and one line per benchmark: its name, the engine's exit status
# and, when the benchmark failed, the engine's first line that is not a stack line ("-" when it
# ran). No time is written: the measuring tool's line is planted with a wall time and a peak
# memory that must appear nowhere in the file or the output, and the file has three columns.
# The engine, the measuring tool (swell-bench-exec), cargo, unshare, taskset and prlimit are
# stubs under the script's directory and the image is planted under HOME, so nothing is
# fetched, compiled or measured, and no namespace is made.
# Run from the repository root: sh tests/gate/bench-functional-pass-writes-exit-and-first-line-and-no-time.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-functional-pass-writes-exit-and-first-line-and-no-time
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
  'are-we-fast-yet Bounce bounce 5 7' \
  'are-we-fast-yet Mandelbrot mandelbrot 5 500' \
  'are-we-fast-yet NBody nbody 5 250000' \
  'are-we-fast-yet Sieve sieve 5 30' > "$dir/tree/bench/suites/iterations.tsv" ||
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
echo "wall_us=123456 maxrss_kib=7654321 exit=$? signal=- timed_out=0"
EOF
chmod +x "$dir/bin/unshare" "$dir/bin/taskset" "$dir/bin/prlimit" "$dir/bin/cargo" "$dir/bin/swell-bench-exec" ||
  fail "cannot plant the stubs"

digest=$(cd "$dir/tree" && cat bench/image/engines.tsv bench/suites/suites.tsv bench/suites/files.tsv | sha256sum | cut -c1-16)
image=$abs/home/.cache/swell-bench/image-$digest
suite=$image/suites/are-we-fast-yet
mkdir -p "$image/engines/swell" "$suite" || fail "cannot make the planted image"
echo planted > "$image/manifest.tsv" || fail "cannot plant the manifest"
for module in benchmark som bounce mandelbrot nbody sieve; do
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
    echo "    at <eval> ($last:9:5)" >&2
    exit 1 ;;
  *Sieve.js)
    echo "iteration 0 0 1"
    exit 0 ;;
  *Bounce.js)
    echo "iteration 0 0 12.5"
    echo "clock Date.now"
    echo "done Bounce"
    exit 0 ;;
esac
exit 0
EOF
chmod +x "$image/engines/swell/swell" || fail "cannot plant the engine"

mkdir -p "$dir/out" || fail "cannot make $dir/out"
(cd "$dir/tree" && HOME="$abs/home" PATH="$abs/bin:$PATH" sh bench/run.sh functional swell "$abs/out") \
  > "$dir/functional.out" 2>&1 || fail "the functional pass failed ($dir/functional.out)"
tsv=$dir/out/functional.tsv
[ -s "$tsv" ] || fail "no $tsv ($dir/functional.out)"

tab=$(printf '\t')
expect() { # NAME EXIT FIRST-LINE
  got=$(awk -F '\t' -v n="$1" '$1 == n { print $2 "|" $3 }' "$tsv")
  [ "$got" = "$2|$3" ] || fail "$1: \"$got\", expected \"$2|$3\" ($tsv)"
}
[ "$(sed -n 1p "$tsv")" = "benchmark${tab}exit${tab}first_line" ] || fail "line 1 of $tsv is not the header"
expect are-we-fast-yet/Bounce 0 "-"
expect are-we-fast-yet/Mandelbrot 2 "swell: SyntaxError: class is not supported before slice 8 (12:1)"
expect are-we-fast-yet/NBody 1 "swell: uncaught ReferenceError: Float64Array is not defined at 9:5"
expect are-we-fast-yet/Sieve 0 "no done line"
expect start/empty-script 0 "-"
[ "$(wc -l < "$tsv")" -eq 6 ] || fail "$tsv has $(wc -l < "$tsv") lines, expected 6"
[ "$(awk -F '\t' 'NF != 3' "$tsv" | wc -l)" -eq 0 ] || fail "a line of $tsv does not have three columns"
if grep -q -e 123456 -e 7654321 -e wall_us -e maxrss "$tsv" "$dir/functional.out"; then
  fail "a time or a memory figure of the tool reached the file or the output ($tsv, $dir/functional.out)"
fi

echo "$name: ok"
