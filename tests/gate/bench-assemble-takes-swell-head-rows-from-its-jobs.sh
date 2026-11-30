#!/bin/sh
# Planted job logs of bench/run.sh with rows of the engine swell-head. `sh bench/run.sh assemble`
# must write a result file that holds to swell-bench/1 (task bench-schema-check) with the planted
# rows of swell-head (a measured K3 row, a refused K2 geomean row), no placeholder row of swell
# beside them (a file of swell-head alone must not replace the rows of swell 0.12.0 on the
# compare page), and an entry of swell-head in `engines` that names its commit's page and the
# sha256 of the binary the rows carry. A second run holds only the not-measured rows of a swell-head
# without its binary: the file holds to the schema, has no entry of swell-head in `engines` (no
# binary was run) and no image digest. No network, no engine run, no pool job.
# Run from the repository root: sh tests/gate/bench-assemble-takes-swell-head-rows-from-its-jobs.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-assemble-takes-swell-head-rows-from-its-jobs
dir=.out/gate-tests/$name
unset BENCH_RESULTS BENCH_SCHEMA
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/run/logs" "$dir/result" "$dir/none/logs" "$dir/none-result" || fail "cannot make $dir"
digest='"image_digest":"sha256:0000000000000000000000000000000000000000000000000000000000000000"'
sha=1111111111111111111111111111111111111111111111111111111111111111
commit=0123456789abcdef0123456789abcdef01234567
build='"build":{"commit":"'$commit'","release":false,"command":"cargo build --release --locked -p swell-cli --target x86_64-unknown-linux-gnu","source":"https://github.com/beyond10x/swell/commit/'$commit'"}'
head='"engine":"swell-head","config":"swell-head","version":"commit 01234567","mode":"interpreter","flags":["--steps","max"]'
host='== host {"arch":"x86_64","cpus":4,"cpu_model":"planted","kernel":"planted"}'
{
  echo "$host"
  echo '== rows begin'
  echo '{'"$head"',"kpi":"K3","measurement":"empty-script","unit":"µs","runs":3,"values":[900,1000,1100],"median":1000,"min":900,"max":1100,"status":"measured","reason":"","sha256":"'$sha'","binary_sha256":"'$sha'",'"$digest,$build"'}'
  echo '{'"$head"',"kpi":"K2","measurement":"are-we-fast-yet/geomean","unit":"ms","runs":5,"values":[],"median":null,"status":"refused","reason":"not every benchmark measured; failed: Mandelbrot","sha256":"'$sha'","binary_sha256":"'$sha'",'"$digest,$build"'}'
  echo '== rows end'
} > "$dir/run/logs/swell-head.start.log" || fail "cannot plant the job log"

sh bench/run.sh assemble "$dir/run" "$dir/result/run.json" > "$dir/assemble.out" 2>&1 ||
  fail "assemble refused the planted job log ($dir/assemble.out)"
task -d . -t taskfiles/bench.yml bench-schema-check BENCH_RESULTS="$dir/result" > "$dir/schema.out" 2>&1 ||
  fail "the assembled file does not hold to swell-bench/1 ($dir/schema.out)"

one() { # KPI MEASUREMENT STATUS
  jq -e --arg k "$1" --arg m "$2" --arg s "$3" \
    '[.rows[] | select(.engine == "swell-head" and .kpi == $k and .measurement == $m)] | length == 1 and .[0].status == $s' \
    "$dir/result/run.json" > /dev/null ||
    fail "swell-head $1 $2: not one row with status $3: $(jq -c --arg k "$1" --arg m "$2" '[.rows[] | select(.engine == "swell-head" and .kpi == $k and .measurement == $m) | [.status, .reason]]' "$dir/result/run.json")"
}
one K3 empty-script measured
one K2 are-we-fast-yet/geomean refused
jq -e '[.rows[] | select(.engine == "swell")] | length == 0' "$dir/result/run.json" > /dev/null ||
  fail "the file of swell-head alone has rows of swell: $(jq -c '[.rows[] | select(.engine == "swell") | [.kpi, .measurement, .status]]' "$dir/result/run.json")"
jq -e --arg sha "$sha" --arg commit "$commit" '[.engines[] | select(.engine == "swell-head")]
  == [{engine: "swell-head", version: "commit 01234567", sha256: $sha,
       url: ("https://github.com/beyond10x/swell/commit/" + $commit)}]' "$dir/result/run.json" > /dev/null ||
  fail "engines does not name the commit and the binary of swell-head: $(jq -c '[.engines[] | select(.engine == "swell-head")]' "$dir/result/run.json")"

{
  echo "$host"
  echo '== rows begin'
  echo '{'"$head"',"kpi":"K3","measurement":"empty-script","unit":"µs","runs":0,"values":[],"median":null,"status":"not-measured","reason":"swell-head is not measured: set BENCH_SWELL_HEAD_BIN (the path of the binary) and BENCH_SWELL_HEAD_COMMIT (the full commit id it was built from)","sha256":"","binary_sha256":""}'
  echo '== rows end'
} > "$dir/none/logs/swell-head.start.log" || fail "cannot plant the job log"
sh bench/run.sh assemble "$dir/none" "$dir/none-result/run.json" > "$dir/none.out" 2>&1 ||
  fail "assemble refused the log of a swell-head without its binary ($dir/none.out)"
task -d . -t taskfiles/bench.yml bench-schema-check BENCH_RESULTS="$dir/none-result" > "$dir/none-schema.out" 2>&1 ||
  fail "the file of a swell-head without its binary does not hold to swell-bench/1 ($dir/none-schema.out)"
jq -e '[.engines[] | select(.engine == "swell-head")] | length == 0' "$dir/none-result/run.json" > /dev/null ||
  fail "engines has swell-head though no binary was run: $(jq -c '[.engines[] | select(.engine == "swell-head")]' "$dir/none-result/run.json")"
jq -e 'has("image_digest") | not' "$dir/none-result/run.json" > /dev/null || fail "the file has an image digest though no image was built"

echo "$name: ok"
