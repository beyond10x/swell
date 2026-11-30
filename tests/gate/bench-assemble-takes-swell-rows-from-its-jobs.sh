#!/bin/sh
# Planted job logs of bench/run.sh with rows of the engine swell: a measured K3 row and a
# refused K2 geomean row. `sh bench/run.sh assemble` must write a result file that holds to
# swell-bench/1 (task bench-schema-check) and has exactly one row of swell for each of those
# two measurements, the planted one, without the placeholder row "not in this run" beside it;
# the four measurements of swell that no log has keep their placeholder
# (bench-assemble-names-why-swell-is-not-measured.sh holds the case of no swell log at all).
# No network, no engine run, no pool job.
# Run from the repository root: sh tests/gate/bench-assemble-takes-swell-rows-from-its-jobs.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-assemble-takes-swell-rows-from-its-jobs
dir=.out/gate-tests/$name
unset BENCH_RESULTS BENCH_SCHEMA
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/run/logs" "$dir/result" || fail "cannot make $dir"
digest='"image_digest":"sha256:0000000000000000000000000000000000000000000000000000000000000000"'
{
  echo '== host {"arch":"x86_64","cpus":4,"cpu_model":"planted","kernel":"planted"}'
  echo '== rows begin'
  echo '{"engine":"swell","config":"swell","version":"0.12.0","mode":"interpreter","flags":["--steps","max"],"kpi":"K3","measurement":"empty-script","unit":"µs","runs":3,"values":[900,1000,1100],"median":1000,"min":900,"max":1100,"status":"measured","reason":"",'"$digest"'}'
  echo '{"engine":"swell","config":"swell","version":"0.12.0","mode":"interpreter","flags":["--steps","max"],"kpi":"K2","measurement":"are-we-fast-yet/geomean","unit":"ms","runs":5,"values":[],"median":null,"status":"refused","reason":"not every benchmark measured; failed: NBody",'"$digest"'}'
  echo '== rows end'
} > "$dir/run/logs/swell.start.log" || fail "cannot plant the job log"

sh bench/run.sh assemble "$dir/run" "$dir/result/run.json" > "$dir/assemble.out" 2>&1 ||
  fail "assemble refused the planted job log ($dir/assemble.out)"
task -d . -t taskfiles/bench.yml bench-schema-check BENCH_RESULTS="$dir/result" > "$dir/schema.out" 2>&1 ||
  fail "the assembled file does not hold to swell-bench/1 ($dir/schema.out)"

one() { # KPI MEASUREMENT STATUS
  jq -e --arg k "$1" --arg m "$2" --arg s "$3" \
    '[.rows[] | select(.engine == "swell" and .kpi == $k and .measurement == $m)] | length == 1 and .[0].status == $s' \
    "$dir/result/run.json" > /dev/null ||
    fail "swell $1 $2: not one row with status $3: $(jq -c --arg k "$1" --arg m "$2" '[.rows[] | select(.engine == "swell" and .kpi == $k and .measurement == $m) | [.status, .reason]]' "$dir/result/run.json")"
}
one K3 empty-script measured
one K2 are-we-fast-yet/geomean refused
jq -e '[.rows[] | select(.engine == "swell" and .reason == "not in this run; swell gets its configuration with story swell-in-the-benchmarks")] | length == 4' \
  "$dir/result/run.json" > /dev/null ||
  fail "swell does not have four placeholder rows: $(jq -c '[.rows[] | select(.engine == "swell") | [.kpi, .measurement, .status]]' "$dir/result/run.json")"

echo "$name: ok"
