#!/bin/sh
# Planted `sh bench/run.sh job swell-head start 0 <origin> 1` with BENCH_SWELL_HEAD_COMMIT of 39 and of 41 hex digits, in
# upper case, with a digit that is not hex and a short id of 16 digits: every row of swell-head is not-measured with
# the reason "BENCH_SWELL_HEAD_COMMIT is not a full commit id (40 hex digits)" and none has a build. The engine, the
# measuring tool, cargo, unshare, taskset and prlimit are stubs; the image is planted under HOME.
# Run from the repository root: sh tests/gate/bench-job-refuses-a-commit-that-is-not-40-hex-digits.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE BENCH_SWELL_HEAD_BIN BENCH_SWELL_HEAD_COMMIT BENCH_ENGINES
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-job-refuses-a-commit-that-is-not-40-hex-digits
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
  > "$dir/tree/bench/suites/iterations.tsv" || fail "cannot plant iterations.tsv"

printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/bin/unshare"
printf '#!/bin/sh\nshift 2\nexec "$@"\n' > "$dir/bin/taskset"
printf '#!/bin/sh\nshift\nexec "$@"\n' > "$dir/bin/prlimit"
printf '#!/bin/sh\necho %s\n' "'{\"reason\":\"compiler-artifact\",\"executable\":\"$abs/bin/swell-bench-exec\"}'" > "$dir/bin/cargo"
printf '%s\n' '#!/bin/sh' \
  'while [ "$1" != -- ]; do case $1 in --stdout) out=$2 ;; --stderr) err=$2 ;; esac; shift 2; done' \
  'shift' '"$@" > "$out" 2> "$err"' \
  'echo "wall_us=1000 maxrss_kib=1024 exit=$? signal=- timed_out=0"' > "$dir/bin/swell-bench-exec"
chmod +x "$dir/bin/"* || fail "cannot plant the stubs"

printf '%s\n' '#!/bin/sh' 'echo "iteration 0 0 1.5"' 'echo "done planted"' > "$dir/given-swell" || fail "cannot plant a binary"
sha=$(sha256sum "$dir/given-swell" | cut -d' ' -f1)
digest=$(cd "$dir/tree" && { cat bench/image/engines.tsv bench/suites/suites.tsv bench/suites/files.tsv; printf 'swell-head %s\n' "$sha"; } | sha256sum | cut -c1-16)
image=$abs/home/.cache/swell-bench/image-$digest
mkdir -p "$image/engines/swell-head" "$image/suites/bench-v8" || fail "cannot make the planted image"
echo planted > "$image/manifest.tsv" || fail "cannot plant the manifest"
cp "$dir/given-swell" "$image/engines/swell-head/swell" && chmod +x "$image/engines/swell-head/swell" || fail "cannot plant the engine"
for f in base.js splay.js; do echo "// planted $f" > "$image/suites/bench-v8/$f" || fail "cannot plant $f"; done

for bad in 0123456789abcdef0123456789abcdef0123456 0123456789abcdef0123456789abcdef012345678 0123456789ABCDEF0123456789ABCDEF01234567 0123456789abcdef0123456789abcdef0123456g 0123456789abcdef; do
  (cd "$dir/tree" && HOME="$abs/home" PATH="$abs/bin:$PATH" BENCH_SWELL_HEAD_BIN="$abs/given-swell" \
    BENCH_SWELL_HEAD_COMMIT=$bad sh bench/run.sh job swell-head start 0 not-this-machine 1) \
    > "$dir/job.out" 2>&1 || fail "$bad: the job did not end with rows ($dir/job.out): $(tail -n 1 "$dir/job.out")"
  sed -n "/^== rows begin\$/,/^== rows end\$/p" "$dir/job.out" | sed "1d;\$d" > "$dir/rows.jsonl"
  jq -e -s 'length == 4 and all(.[]; .status == "not-measured" and (.reason | contains("BENCH_SWELL_HEAD_COMMIT is not a full commit id")) and (has("build") | not))' "$dir/rows.jsonl" > /dev/null ||
    fail "the commit $bad was taken: $(jq -c '[.status, .version]' "$dir/rows.jsonl" | sort | uniq -c | head -n 2)"
done

echo "$name: ok"
