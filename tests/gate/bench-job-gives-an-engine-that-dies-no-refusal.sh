#!/bin/sh
# Planted `sh bench/run.sh job swell-head bench-v8 0 <origin> 1` with a given binary that fails
# in six ways, one per benchmark: no "done" line at exit 0, a TypeError at exit 1, a SyntaxError at
# exit 2, a kill by a signal, a run over the bound, and a first line of 10,000 characters with a
# quote, a tab, a backslash and bytes that are not UTF-8. Every row that is not measured has no
# value and no median, and the rows are valid JSON. The rows of a benchmark the engine REFUSES
# (its own SyntaxError of a construct it lacks) may be `refused`; a crash by a signal and a run over
# the bound are the engine's defects and are not a refusal, which reads as the engine's choice.
# The tool is a stub that reports a signal and a timeout the way swell-bench-exec does.
# Run from the repository root: sh tests/gate/bench-job-gives-an-engine-that-dies-no-refusal.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE BENCH_SWELL_HEAD_BIN BENCH_SWELL_HEAD_COMMIT BENCH_ENGINES
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-job-gives-an-engine-that-dies-no-refusal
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
  'bench-v8 Richards richards.js 2 -' \
  'bench-v8 DeltaBlue deltablue.js 2 -' \
  'bench-v8 Crypto crypto.js 2 -' \
  'bench-v8 RayTrace raytrace.js 2 -' \
  'bench-v8 EarleyBoyer earley-boyer.js 2 -' \
  > "$dir/tree/bench/suites/iterations.tsv" || fail "cannot plant iterations.tsv"

printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/bin/unshare"
printf '#!/bin/sh\nshift 2\nexec "$@"\n' > "$dir/bin/taskset"
printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/bin/prlimit"
printf '#!/bin/sh\necho %s\n' "'{\"reason\":\"compiler-artifact\",\"executable\":\"$abs/bin/swell-bench-exec\"}'" > "$dir/bin/cargo"
# The tool: exit 137 stands for a kill by signal 9, exit 124 for a run over the bound.
printf '%s\n' '#!/bin/sh' \
  'while [ "$1" != -- ]; do case $1 in --stdout) out=$2 ;; --stderr) err=$2 ;; esac; shift 2; done' \
  'shift' '"$@" > "$out" 2> "$err"' 'code=$?' \
  'case $code in' \
  '  137) echo "wall_us=1000 maxrss_kib=1024 exit=- signal=9 timed_out=0" ;;' \
  '  124) echo "wall_us=600000000 maxrss_kib=1024 exit=- signal=9 timed_out=1" ;;' \
  '  *) echo "wall_us=1000 maxrss_kib=1024 exit=$code signal=- timed_out=0" ;;' \
  'esac' > "$dir/bin/swell-bench-exec"
chmod +x "$dir/bin/"* || fail "cannot plant the stubs"

# The given binary: the benchmark's name picks the way it fails.
cat > "$dir/given-swell" <<'EOF' || fail "cannot plant the given binary"
#!/bin/sh
for last in "$@"; do :; done
case $last in
  *Splay.js) echo "iteration 0 0 1.5"; exit 0 ;;
  *Richards.js) echo "TypeError: x is not a function" >&2; exit 1 ;;
  *DeltaBlue.js) echo "SyntaxError: class is not supported before slice 8 (1:1)" >&2; exit 2 ;;
  *Crypto.js) echo "swell: out of memory" >&2; exit 137 ;;
  *RayTrace.js) echo "stuck" >&2; exit 124 ;;
  *EarleyBoyer.js)
    printf 'Error: quote " tab \t backslash \\ and bytes \377\376 then ' >&2
    i=0; while [ $i -lt 1000 ]; do printf 'xxxxxxxxxx' >&2; i=$((i + 1)); done
    echo >&2
    exit 1 ;;
esac
exit 0
EOF
sha=$(sha256sum "$dir/given-swell" | cut -d' ' -f1)
commit=0123456789abcdef0123456789abcdef01234567
digest=$(cd "$dir/tree" && { cat bench/image/engines.tsv bench/suites/suites.tsv bench/suites/files.tsv; printf 'swell-head %s\n' "$sha"; } | sha256sum | cut -c1-16)
image=$abs/home/.cache/swell-bench/image-$digest
mkdir -p "$image/engines/swell-head" "$image/suites/bench-v8" || fail "cannot make the planted image"
echo planted > "$image/manifest.tsv" || fail "cannot plant the manifest"
cp "$dir/given-swell" "$image/engines/swell-head/swell" && chmod +x "$image/engines/swell-head/swell" || fail "cannot plant the engine"
for f in base.js splay.js richards.js deltablue.js crypto.js raytrace.js earley-boyer.js; do
  echo "// planted $f" > "$image/suites/bench-v8/$f" || fail "cannot plant $f"
done

(cd "$dir/tree" && HOME="$abs/home" PATH="$abs/bin:$PATH" BENCH_SWELL_HEAD_BIN="$abs/given-swell" \
  BENCH_SWELL_HEAD_COMMIT=$commit sh bench/run.sh job swell-head bench-v8 0 not-this-machine 1) \
  > "$dir/job.out" 2>&1 || fail "the job did not end with rows ($dir/job.out): $(tail -n 1 "$dir/job.out")"
sed -n '/^== rows begin$/,/^== rows end$/p' "$dir/job.out" | sed '1d;$d' > "$dir/rows.jsonl"
jq -e -s 'length == 7' "$dir/rows.jsonl" > /dev/null ||
  fail "the rows are not 7 lines of JSON ($dir/rows.jsonl): $(wc -l < "$dir/rows.jsonl") lines"

jq -e -s 'all(.[]; .status == "measured" or (.median == null and .values == [] and .min == null and .max == null))' \
  "$dir/rows.jsonl" > /dev/null || fail "a row that is not measured carries a value or a sample"
jq -e -s 'all(.[] | select(.measurement | endswith("/Richards") or endswith("/Splay") or endswith("/EarleyBoyer")); .status != "measured")' \
  "$dir/rows.jsonl" > /dev/null || fail "a failed benchmark is measured"
jq -e -s '[.[] | select(.measurement | endswith("/EarleyBoyer")) | .reason | length] | .[0] <= 400' \
  "$dir/rows.jsonl" > /dev/null || fail "the reason of a first line of 10,000 characters is not cut"

# The defects of the engine: an end without a result, a kill by a signal, a run over the bound.
for b in Splay Crypto RayTrace; do
  st=$(jq -r --arg m "bench-v8/$b" 'select(.measurement == $m) | .status' "$dir/rows.jsonl")
  [ "$st" != refused ] || fail "bench-v8/$b: the engine ended without its result (no done line, a kill, a run over the bound) and the row is refused: $(jq -c --arg m "bench-v8/$b" 'select(.measurement == $m) | [.status, .reason]' "$dir/rows.jsonl")"
done

echo "$name: ok"
