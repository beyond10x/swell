#!/bin/sh
# `sh bench/image/build.sh` for swell-head with a given file that changes after its first sha256
# is read (a planted sha256sum rewrites the file after the first read of it). The sha256 of the
# file is part of the image's digest: the directory image-<digest> must hold the binary of that
# sha256, or the build must fail. A build that ends well with the other binary under the directory
# of the first sha256 is a cache the next run with the first file takes for its own.
# Run from the repository root: sh tests/gate/bench-image-refuses-a-binary-that-changes-while-it-is-copied.sh
# Works only under .out/gate-tests/<name>/; prints "<name>: ok" or "<name>: FAIL <why>".

unset CI GITHUB_ACTIONS FORCE_COLOR CLICOLOR_FORCE BENCH_SWELL_HEAD_BIN BENCH_SWELL_HEAD_COMMIT BENCH_ENGINES
export NO_COLOR=1 CARGO_TERM_COLOR=never
name=bench-image-refuses-a-binary-that-changes-while-it-is-copied
dir=.out/gate-tests/$name
fail() { echo "$name: FAIL $*"; exit 1; }

rm -rf "$dir" && mkdir -p "$dir/tree/bench/image" "$dir/tree/bench/suites" "$dir/root" "$dir/bin" || fail "cannot make $dir"
cp bench/image/build.sh "$dir/tree/bench/image/" || fail "cannot copy build.sh"
printf '%s\n' 'engine version archive sha256 binary loads url' 'swell-head head bin - swell swell -' \
  > "$dir/tree/bench/image/engines.tsv" || fail "cannot plant engines.tsv"
printf '%s\n' 'suite repo commit dir' > "$dir/tree/bench/suites/suites.tsv" || fail "cannot plant suites.tsv"
printf '%s\n' 'suite file sha256 licence' > "$dir/tree/bench/suites/files.tsv" || fail "cannot plant files.tsv"
printf 'first binary\n' > "$dir/first" || fail "cannot plant a binary"
abs=$(cd "$dir" && pwd) || fail "cannot resolve $dir"
want=$(sha256sum "$abs/first" | cut -d' ' -f1)
real=$(command -v sha256sum)

printf '%s\n' '#!/bin/sh' \
  "if [ \"\$1\" = '$abs/first' ] && [ ! -f '$abs/bin/read' ]; then" \
  "  : > '$abs/bin/read'; '$real' \"\$@\"; code=\$?; printf 'second binary\\n' > '$abs/first'; exit \$code" \
  'fi' "exec '$real' \"\$@\"" > "$dir/bin/sha256sum" || fail "cannot plant sha256sum"
chmod +x "$dir/bin/sha256sum" || fail "cannot make sha256sum executable"

digest=$(cd "$dir/tree" && { cat bench/image/engines.tsv bench/suites/suites.tsv bench/suites/files.tsv; printf 'swell-head %s\n' "$want"; } | sha256sum | cut -c1-16)
if (cd "$dir/tree" && PATH="$abs/bin:$PATH" BENCH_SWELL_HEAD_BIN="$abs/first" sh bench/image/build.sh "$abs/root") > "$dir/build.log" 2>&1; then
  image=$(tail -n 1 "$dir/build.log")
  got=$(sha256sum "$image/engines/swell-head/swell" | cut -d' ' -f1)
  case $image in
    */image-$digest) [ "$got" = "$want" ] ||
      fail "the image of the digest of sha256 $want holds a binary of sha256 $got ($dir/build.log)" ;;
  esac
fi

echo "$name: ok"
