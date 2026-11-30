#!/bin/sh
# Planted inputs of taskfiles/site.yml, task site-data: a result file of format swell-bench/1 under
# bench/results whose rows name the engine swell-head (the shell built from a commit, beside the
# release swell). site-data must give the page a configuration swell-head, labelled "swell, built
# from a commit", with a measured cell for each of its rows K2 to K5 (median, runs, min and max, the
# file as source, the engine's version "commit <id>" in the source's revision, and the row's profile
# "not a release: ..." in the source's method when its build says release: false), a not-measured cell
# with the row's reason for a refused row, and "no run yet" without a result file; the configuration
# swell keeps its own rows and gets no value of swell-head. A row whose engine names no
# configuration still fails with the script's line.
# Run from the repository root: sh tests/gate/site-data-reads-a-swell-head-result-file.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

# The same output from task on any machine: no colour, and no "::error" line that go-task adds
# under GITHUB_ACTIONS (gate-selftest-is-colour-proof.sh checks this).
unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=site-data-reads-a-swell-head-result-file
dir=.out/gate-tests/$name
unset SITE_DATA_FILE SITE_DATA_OUT SITE_DATA_EXPECTED SITE_DATA_DELIVERED SITE_DATA_REQUIREMENTS \
  SITE_DATA_MOVES SITE_DATA_DESIGN SITE_DATA_MANIFEST SITE_DATA_LOCK SITE_DATA_CRATES \
  SITE_DATA_ENGINES SITE_DATA_CATALOG SITE_DATA_PUBLISHED SITE_DATA_RESULTS SITE_DATA_PIN \
  SITE_DATA_LIMITS SITE_DATA_INTERRUPT
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/none" "$dir/one" "$dir/stranger" || fail "cannot make $dir"

write() {
  # $1 the results directory to read, $2 the engines.json to write.
  task -d . -t taskfiles/site.yml site-data SITE_DATA_OUT="$dir/out" SITE_DATA_FILE="$dir/status.json" \
    SITE_DATA_ENGINES="$2" SITE_DATA_RESULTS="$1"
}
cell() {
  # $1 engines.json, $2 configuration id, $3 row id: the cell as one line of JSON.
  jq -c --arg c "$2" --arg r "$3" '.engines[] | select(.id == $c) | .values[$r]' "$1"
}

write "$dir/none" "$dir/none.json" > "$dir/none.out" 2>&1 || fail "site-data refused an empty results directory ($dir/none.out)"
jq -e '[.engines[] | select(.id == "swell-head")] | length == 1' "$dir/none.json" > /dev/null ||
  fail "the configuration swell-head is not in the data ($dir/none.json)"
[ "$(cell "$dir/none.json" swell-head K2)" = '{"status":"not-measured","reason":"no run yet"}' ] ||
  fail "with no result file swell-head's K2 is not \"not measured\", \"no run yet\" ($dir/none.json)"

row() {
  # engine version kpi measurement unit status median values reason [extra fields, as JSON members]
  printf '{"engine":"%s","version":"%s","mode":"interpreter","flags":[],"kpi":"%s","measurement":"%s","unit":"%s","runs":3,"values":[%s],"median":%s,"status":"%s","reason":"%s"%s}' \
    "$1" "$2" "$3" "$4" "$5" "$8" "$7" "$6" "$9" "${10:-}"
}
not_release=',"build":{"commit":"89abcdef","release":false},"profile":"not a release: planted build at commit 89abcdef"'
result() {
  printf '{"format":"swell-bench/1","date":"2026-11-30","commit":"0123456789abcdef","host":{"arch":"x86_64","cpus":4,"runner":"build-node"},"rows":[%s]}\n' "$1"
}
head=commit-89abcdef
rows="$(row swell-head "$head" K2 bench-v8/Richards ms measured 120 '110,120,130' ''),$(row swell-head "$head" K3 start/empty-script µs measured 1500 '1490,1500,1510' ''),$(row swell-head "$head" K4 bench-v8/Splay bytes measured 9000 '8900,9000,9100' ''),$(row swell-head "$head" K5 binary/swell bytes measured 4701032 '4701032,4701032,4701032' '' "$not_release"),$(row swell-head "$head" K2 bench-v8/Crypto ms refused 0 '' 'planted refusal'),$(row swell 0.12.0 K2 bench-v8/Richards ms measured 140 '139,140,141' '')"
result "$rows" > "$dir/one/run.json" || fail "cannot plant the result file"
write "$dir/one" "$dir/one.json" > "$dir/one.out" 2>&1 || fail "site-data refused the planted result file ($dir/one.out)"

jq -e '.engines[] | select(.id == "swell-head") | .label == "swell, built from a commit" and .engine == "swell-head" and .mode == "interpreter"' \
  "$dir/one.json" > /dev/null || fail "swell-head has not the label \"swell, built from a commit\" ($dir/one.json)"
for id in K2.bench-v8/Richards K3.start/empty-script K4.bench-v8/Splay K5.binary/swell; do
  c=$(cell "$dir/one.json" swell-head "$id")
  echo "$c" | jq -e '.status == "measured" and .runs == 3 and (.value | type) == "number" and (.min | type) == "number" and (.max | type) == "number"
    and (.source.url | endswith("/one/run.json")) and (.source.revision | contains("swell-head commit-89abcdef"))' > /dev/null ||
    fail "swell-head's cell $id is not a measured cell of the file naming the commit: $c"
done
c=$(cell "$dir/one.json" swell-head K2.bench-v8/Richards)
echo "$c" | jq -e '.value == 120 and .min == 110 and .max == 130' > /dev/null || fail "swell-head's K2 cell is not median 120, 110 to 130: $c"
c=$(cell "$dir/one.json" swell-head K5.binary/swell)
echo "$c" | jq -e '.source.method | contains("not a release: planted build at commit 89abcdef")' > /dev/null ||
  fail "swell-head's K5 cell does not say that the binary is not a release: $c"
c=$(cell "$dir/one.json" swell-head K2.bench-v8/Richards)
echo "$c" | jq -e '.source.method | contains("not a release") | not' > /dev/null || fail "a row without a build that is no release says \"not a release\": $c"
c=$(cell "$dir/one.json" swell-head K2.bench-v8/Crypto)
[ "$c" = '{"status":"not-measured","reason":"planted refusal"}' ] || fail "the refused row of swell-head reads $c"
c=$(cell "$dir/one.json" swell K2.bench-v8/Richards)
echo "$c" | jq -e '.status == "measured" and .value == 140' > /dev/null || fail "swell's cell took another engine's row: $c"
c=$(cell "$dir/one.json" swell K3.start/empty-script)
echo "$c" | jq -e '.status == "not-measured"' > /dev/null || fail "swell has a value from a row of swell-head: $c"

result "$(row no-such-engine 1 K3 empty ms measured 5 '5' '')" > "$dir/stranger/run.json" || fail "cannot plant the unknown engine"
if write "$dir/stranger" "$dir/stranger.json" > "$dir/stranger.out" 2>&1; then
  fail "site-data accepted a row of an engine the catalog does not have ($dir/stranger.out)"
fi
grep -q 'engine no-such-engine, mode interpreter) names no configuration' "$dir/stranger.out" ||
  grep -q 'engine no-such-engine, mode interpreter names no configuration' "$dir/stranger.out" ||
  fail "site-data did not name the unknown engine ($dir/stranger.out)"

echo "$name: ok"
