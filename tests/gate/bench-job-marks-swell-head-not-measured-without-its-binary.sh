#!/bin/sh
# Planted `sh bench/run.sh job swell-head <suite> 0 <origin> 1` without the binary the run must be
# given: with BENCH_SWELL_HEAD_BIN and BENCH_SWELL_HEAD_COMMIT both unset, with only one of them,
# and with a BIN that names no file, every row of swell-head (K2 per benchmark and the geomean,
# K3, both K4, K5) is `not-measured` with one reason that names both variables (or, for a path
# that is no file, the variable); nothing is built, fetched or run for it. The configuration
# swell in the same tree is not changed: its job still measures. The engine, the measuring tool,
# cargo, unshare, taskset and prlimit are stubs under the script's directory and the image of
# swell is planted under HOME.
# Run from the repository root: sh tests/gate/bench-job-marks-swell-head-not-measured-without-its-binary.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE BENCH_SWELL_HEAD_BIN BENCH_SWELL_HEAD_COMMIT BENCH_ENGINES
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-job-marks-swell-head-not-measured-without-its-binary
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/tree/bench/tool" "$dir/home" "$dir/bin" || fail "cannot make $dir"
abs=$(cd "$dir" && pwd) || fail "cannot resolve $dir"
cp -R bench/image bench/suites bench/run.sh "$dir/tree/bench/" || fail "cannot copy bench/"
: > "$dir/tree/bench/tool/Cargo.lock" || fail "cannot plant Cargo.lock"

printf '%s\n' 'engine version archive sha256 binary loads url' \
  'swell 1 bin 0000000000000000000000000000000000000000000000000000000000000000 swell swell file:///nonexistent' \
  'swell-head head bin - swell swell -' \
  > "$dir/tree/bench/image/engines.tsv" || fail "cannot plant engines.tsv"
printf '%s\n' 'config engine mode flags env verified' \
  'swell swell interpreter --steps,max - yes' \
  'swell-head swell-head interpreter --steps,max - yes' \
  > "$dir/tree/bench/image/configs.tsv" || fail "cannot plant configs.tsv"
printf '%s\n' 'suite benchmark file iterations inner' \
  'bench-v8 Splay splay.js 2 -' \
  'bench-v8 Richards richards.js 2 -' \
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

# The image of swell: a planted directory at the digest of the pin files (the engine swell-head
# has no binary in these runs, so it adds nothing to the digest).
digest=$(cd "$dir/tree" && cat bench/image/engines.tsv bench/suites/suites.tsv bench/suites/files.tsv | sha256sum | cut -c1-16)
image=$abs/home/.cache/swell-bench/image-$digest
mkdir -p "$image/engines/swell" "$image/suites/bench-v8" || fail "cannot make the planted image"
echo planted > "$image/manifest.tsv" || fail "cannot plant the manifest"
for f in base.js splay.js richards.js; do echo "// planted $f" > "$image/suites/bench-v8/$f" || fail "cannot plant $f"; done
printf '#!/bin/sh\necho "iteration 0 0 1.5"\necho "iteration 0 1 1.5"\necho "clock Date.now"\necho "done planted"\n' > "$image/engines/swell/swell" ||
  fail "cannot plant the engine"
chmod +x "$image/engines/swell/swell" || fail "cannot plant the engine"
echo "binary the run was given" > "$dir/given-swell" || fail "cannot plant a binary"

reason_of_both="swell-head is not measured: set BENCH_SWELL_HEAD_BIN (the path of the binary) and BENCH_SWELL_HEAD_COMMIT (the full commit id it was built from)"

# job CASE SUITE [VARIABLE=VALUE...]: the rows of one job of swell-head into $dir/CASE.SUITE.jsonl.
job() {
  case_name=$1
  suite=$2
  shift 2
  (cd "$dir/tree" && env HOME="$abs/home" PATH="$abs/bin:$PATH" "$@" sh bench/run.sh job swell-head "$suite" 0 not-this-machine 1) \
    > "$dir/$case_name.$suite.out" 2>&1 || fail "$case_name: the job $suite did not end with rows ($dir/$case_name.$suite.out)"
  sed -n '/^== rows begin$/,/^== rows end$/p' "$dir/$case_name.$suite.out" | sed '1d;$d' > "$dir/$case_name.$suite.jsonl"
  [ -s "$dir/$case_name.$suite.jsonl" ] || fail "$case_name: the job $suite printed no rows ($dir/$case_name.$suite.out)"
}

# all_not_measured CASE SUITE REASON COUNT: COUNT rows, each of swell-head, not-measured, with
# REASON and no value, and none with an image digest or a binary's sha256.
all_not_measured() {
  jq -e -s --arg reason "$3" --argjson count "$4" '
    length == $count
    and all(.[]; .engine == "swell-head" and .config == "swell-head" and .status == "not-measured"
                 and .reason == $reason and .median == null and .values == [] and .binary_sha256 == ""
                 and (has("image_digest") | not))' "$dir/$1.$2.jsonl" > /dev/null ||
    fail "$1 $2: not $4 rows of swell-head, not-measured, with the reason \"$3\": $(jq -c '[.status, .reason]' "$dir/$1.$2.jsonl" | sort | uniq -c | head -n 3)"
}

# Neither variable: K2 of the two benchmarks and the geomean (3 rows), and K3, K4, K4, K5 (4 rows).
job none bench-v8
job none start
all_not_measured none bench-v8 "$reason_of_both" 3
all_not_measured none start "$reason_of_both" 4
jq -e -s '[.[] | .measurement] | sort == ["bench-v8/Richards", "bench-v8/Splay", "bench-v8/geomean"]' \
  "$dir/none.bench-v8.jsonl" > /dev/null || fail "none: the K2 rows are not the two benchmarks and the geomean"
jq -e -s '[.[] | .kpi + " " + .measurement] | sort == ["K3 empty-script", "K4 bench-v8/Splay", "K4 empty-script", "K5 shell-as-distributed"]' \
  "$dir/none.start.jsonl" > /dev/null || fail "none: the start rows are not K3, both K4 and K5"

# One variable of the two.
job bin-only start BENCH_SWELL_HEAD_BIN="$abs/given-swell"
all_not_measured bin-only start "$reason_of_both" 4
job commit-only start BENCH_SWELL_HEAD_COMMIT=0123456789abcdef0123456789abcdef01234567
all_not_measured commit-only start "$reason_of_both" 4

# A path that is no file.
job no-file start BENCH_SWELL_HEAD_BIN="$abs/nothing-here" BENCH_SWELL_HEAD_COMMIT=0123456789abcdef0123456789abcdef01234567
all_not_measured no-file start "swell-head is not measured: BENCH_SWELL_HEAD_BIN names no file" 4

# The configuration swell in the same tree is not changed: it measures.
(cd "$dir/tree" && HOME="$abs/home" PATH="$abs/bin:$PATH" sh bench/run.sh job swell bench-v8 0 not-this-machine 1) \
  > "$dir/swell.out" 2>&1 || fail "the job of swell did not end with rows ($dir/swell.out)"
sed -n '/^== rows begin$/,/^== rows end$/p' "$dir/swell.out" | sed '1d;$d' > "$dir/swell.jsonl"
jq -e -s 'length == 3 and all(.[]; .engine == "swell" and .status == "measured" and (has("build") | not))' "$dir/swell.jsonl" > /dev/null ||
  fail "the rows of swell changed: $(jq -c '[.engine, .status, .measurement]' "$dir/swell.jsonl")"

echo "$name: ok"
