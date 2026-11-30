#!/bin/sh
# The sources of the planted scripts of gate-selftest (tests/gate/*.sh): the one reader of their
# list, for the tasks gate-selftest-check, gate-selftest-digest and slow-gate-selftest
# (Taskfile.yml).
#
#   sh taskfiles/gate-selftest-sources.sh [-C <root>] [-l <list>] [-x <digest file>] digest <out dir>
#   sh taskfiles/gate-selftest-sources.sh [-l <list>] touches <file of paths, one per line>
#   sh taskfiles/gate-selftest-sources.sh [-l <list>] workflow <workflow file>
#
# The list (default tests/gate/sources.txt, read under <root>, default .) holds one path per
# line relative to the root: a file, or a directory ending in "/" that stands for every file
# under it. No other line is allowed: a line that is empty, starts with "#", "/" or "-", holds
# ".." or a blank or a glob character is refused, naming it. The list is a source itself.
#
# digest: the sources are the files git lists of the root (tracked, or untracked and not
# ignored) that a line names, the list among them, and not the digest file (-x, default
# tests/gate/selftest.digest), which holds their digest. A tracked file deleted from the work
# tree is listed as "deleted <path>". It writes "<sha256>  <path>" for each, in byte order of
# the paths, to <out dir>/sources.txt, and prints "<list> <sha256>", the SHA-256 of that file:
# the line the digest file holds. It fails, naming the cause, when the list is missing or holds
# a line it refuses, when a line names nothing git lists, and when git cannot list the files.
#
# touches: prints "touches <path>" for the first path of the file that a line of the list names
# (the path itself, or a path under a directory line) and exits 0; prints "touches nothing:
# <n> path(s)" and exits 1 when none does. A path is read as git diff --name-only writes it.
#
# workflow: each line of the list must be a path of each "paths:" block of the workflow (a
# file as itself, a directory "<dir>/" as "<dir>/**", each in double quotes after "- ", or under
# a directory glob "<dir>/**" of the block), and the workflow must have at least one such block. Prints "workflow: <n> line(s) of <list> in
# each of the <k> paths block(s) of <workflow>" and exits 0, or one line "workflow: <workflow>
# has no path <glob> for the line <line> of <list> in its paths block <i>" for each line
# missing and exits 1.
set -u
root=.
list=tests/gate/sources.txt
digest_file=tests/gate/selftest.digest
usage() {
  echo "gate-selftest-sources: usage: gate-selftest-sources.sh [-C <root>] [-l <list>] [-x <digest file>] digest <out dir> | touches <file> | workflow <file>" >&2
  exit 2
}
while getopts C:l:x: opt; do
  case $opt in
    C) root=$OPTARG ;;
    l) list=$OPTARG ;;
    x) digest_file=$OPTARG ;;
    *) usage ;;
  esac
done
shift $((OPTIND - 1))
[ $# -eq 2 ] || usage
mode=$1
arg=$2

[ -f "$root/$list" ] || { echo "gate-selftest-sources: no list $list under $root"; exit 1; }
bad=$(LC_ALL=C awk '$0 == "" || /^[#\/-]/ || /\.\./ || /[ \t*?\[\]]/ { print NR ": " $0; exit }' "$root/$list")
[ -z "$bad" ] || { echo "gate-selftest-sources: $list holds a line it cannot read, line $bad"; exit 1; }

case $mode in
  digest)
    out=$arg
    mkdir -p "$out" || { echo "gate-selftest-sources: cannot make $out"; exit 1; }
    files=$out/files.txt
    printf "%s\n" "$list" > "$files"
    while IFS= read -r line; do
      named=$(git -C "$root" ls-files -co --exclude-standard -- "$line" 2>/dev/null) ||
        { echo "gate-selftest-sources: git cannot list the files of $root"; exit 1; }
      [ -n "$named" ] || { echo "gate-selftest-sources: the line $line of $list names no file git lists"; exit 1; }
      printf '%s\n' "$named" >> "$files"
    done < "$root/$list"
    LC_ALL=C sort -u "$files" | grep -vxF "$digest_file" > "$out/paths.txt"
    (cd "$root" && while IFS= read -r path; do [ -f "$path" ] && printf '%s\n' "$path"; done) < "$out/paths.txt" > "$out/present.txt"
    if [ -s "$out/present.txt" ]; then
      (cd "$root" && tr '\n' '\0' | xargs -0 sha256sum --) < "$out/present.txt" > "$out/sums.txt" ||
        { echo "gate-selftest-sources: cannot read the sources listed in $out/present.txt"; exit 1; }
    else
      : > "$out/sums.txt"
    fi
    LC_ALL=C awk -v sums="$out/sums.txt" '
      BEGIN { while ((getline line < sums) > 0) { p = index(line, "  "); s[substr(line, p + 2)] = substr(line, 1, p - 1) } }
      { if ($0 in s) print s[$0] "  " $0; else print "deleted  " $0 }
    ' "$out/paths.txt" > "$out/sources.txt" || { echo "gate-selftest-sources: cannot write $out/sources.txt"; exit 1; }
    [ -s "$out/sources.txt" ] || { echo "gate-selftest-sources: no source"; exit 1; }
    sum=$(sha256sum < "$out/sources.txt")
    echo "$list ${sum%% *}"
    ;;
  touches)
    [ -r "$arg" ] || { echo "gate-selftest-sources: cannot read $arg"; exit 2; }
    LC_ALL=C awk -v listfile="$root/$list" '
      BEGIN { while ((getline line < listfile) > 0) l[++n] = line }
      $0 != "" {
        paths++
        for (i = 1; i <= n; i++) {
          d = l[i]
          if ($0 == d || (substr(d, length(d)) == "/" && substr($0, 1, length(d)) == d)) { print "touches " $0; found = 1; exit }
        }
      }
      END { if (!found) { print "touches nothing: " paths + 0 " path(s)"; exit 1 } }
    ' "$arg"
    ;;
  workflow)
    [ -r "$arg" ] || { echo "gate-selftest-sources: cannot read $arg"; exit 2; }
    LC_ALL=C awk -v listfile="$root/$list" -v listname="$list" -v wf="$arg" '
      BEGIN { while ((getline line < listfile) > 0) l[++n] = line }
      /^[ \t]*paths:[ \t]*$/ { blocks++; inblock = 1; ind = match($0, /[^ \t]/); next }
      inblock && /^[ \t]*- "/ { g = $0; sub(/^[ \t]*- "/, "", g); sub(/".*$/, "", g); has[blocks, g] = 1; next }
      inblock && /^[ \t]*$/ { next }
      inblock { inblock = 0 }
      END {
        if (!blocks) { print "workflow: " wf " has no paths block"; exit 1 }
        bad = 0
        for (b = 1; b <= blocks; b++) for (i = 1; i <= n; i++) {
          g = l[i]
          if (substr(g, length(g)) == "/") g = g "**"
          ok = ((b, g) in has)
          for (k in has) {
            if (ok) break
            split(k, kb, SUBSEP)
            if (kb[1] != b || substr(kb[2], length(kb[2]) - 2) != "/**") continue
            pre = substr(kb[2], 1, length(kb[2]) - 2)
            if (substr(l[i], 1, length(pre)) == pre) ok = 1
          }
          if (!ok) { print "workflow: " wf " has no path \"" g "\" (or a directory glob above it) for the line " l[i] " of " listname " in its paths block " b; bad = 1 }
        }
        if (bad) exit 1
        print "workflow: " n " line(s) of " listname " in each of the " blocks " paths block(s) of " wf
      }
    ' "$arg"
    ;;
  *) usage ;;
esac
