# scan.awk: every case of slice 15 by the story of slice 15 whose list it is on.
# Usage: LC_ALL=C awk -v root=<test262 checkout> -f docs/plan/slice-15/scan.awk <cases>
# where <cases> is "path<TAB>detail" of each case of slice 15, the detail the cause of its first failing run or
# "passed" when every run passes, from the run lines of a full run (taskfiles/test262.yml, "test262-run"):
#   awk -F'\t' '$2 == "15" { if (!($3 in s)) { s[$3] = "passed"; o[++n] = $3 } if ($5 != "Passed" && s[$3] == "passed") s[$3] = $6 } END { for (i = 1; i <= n; i++) print o[i] "\t" s[o[i]] }' <runs.tsv> | LC_ALL=C sort
# One rule places a case, by its path and, under the three directories of the `using` family, by the
# frontmatter of its file (a `negative:` block with `phase: parse` is a syntax case). The rules are applied in
# this order and the first that matches decides; nothing reads the body of a case, because the stories of one
# order have no case in common (a case whose body names a method of another story, `.toArray(` in the cases of
# `from`, is a case of its own directory's story: the other method is in the base of that story by an edge or is
# the one test262 itself calls on an Array):
#   gone        no story; the case the close of slice 12 took out of slice 15 (its `return-val.js` of `Symbol.iterator` passes in every run and
#               counts in slice 12 from that close on): it is the line of gone.tsv, which lists.sh counts as listed while a run still counts
#               it in slice 15 and ignores otherwise. The 1,094 cases of the base run are 1,093 after the close, the 2,170 runs 2,168.
#   joint       no story; the 11 cases that need the methods of two stories (the path list is the first field of close-later.tsv):
#               built-ins/Iterator/concat/result-is-iterator-helper.js (concat and map) and the ten
#               this-does-not-have-internal-*state-*.js cases of DisposableStack and AsyncDisposableStack (each constructs the other
#               stack). They are close-later.tsv lines that the close checks once both stories have landed; they are
#               on no story list, so the acceptance of a story never needs a method of another story.
#   core        story:resources-symbols-suppressed-error-and-disposal-core
#               built-ins/Symbol/dispose and asyncDispose, built-ins/SuppressedError,
#               built-ins/Iterator/prototype/Symbol.dispose, built-ins/AsyncIteratorPrototype/Symbol.asyncDispose
#   ground      story:iterator-constructor-helper-objects-and-from
#               built-ins/Iterator/from, the files directly under built-ins/Iterator (the constructor),
#               built-ins/Iterator/prototype/constructor, Symbol.iterator and Symbol.toStringTag, the file
#               built-ins/Iterator/prototype/initial-value.js, and the four
#               built-ins/Object/prototype/toString/symbol-tag-*-builtin.js (the class string of Iterator.prototype)
#   lazy        story:iterator-lazy-helpers
#               built-ins/Iterator/prototype/map, filter, take, drop, flatMap
#   consumers   story:iterator-consumers
#               built-ins/Iterator/prototype/reduce, toArray, forEach, some, every, find, includes
#   statics     story:iterator-concat-zip-chunks-and-windows
#               built-ins/Iterator/concat, zip, zipKeyed, built-ins/Iterator/prototype/chunks, windows
#   dstack      story:disposable-stack            built-ins/DisposableStack
#   astack      story:async-disposable-stack      built-ins/AsyncDisposableStack
#   syntax      story:using-declarations-syntax-and-early-errors
#               a parse-negative case under language/statements/using, language/statements/await-using,
#               language/statements/for-of (head-using and head-await-using) and language/statements/for-await-of
#               (head-using)
#   using       story:using-declarations-run
#               the other cases of language/statements/using, language/statements/for-of/head-using-*,
#               language/statements/for-await-of/head-using-*
#   awaitusing  story:await-using-declarations-run
#               the other cases of language/statements/await-using, language/statements/for-of/head-await-using-*,
#               language/statements/for-await-of/head-await-using-*
# Output, tab separated: path, key, "passed" or "failed".
# scan.tsv is this output over the 1,094 cases of slice 15 in the full run on ce8b09cb (its line
# "test262-slice 15 1094 2170 0 0 1094 87 1007 0" equals the line of conformance/test262/expected.txt there).
# The lists, each sorted (LC_ALL=C sort), read from scan.tsv; lists.sh checks that they partition the slice:
#   story-<name>.cases.txt: LC_ALL=C awk -F'\t' '$2 == "<key>" { print $1 }' docs/plan/slice-15/scan.tsv
# The guards, the cases outside slice 15 whose every run passes in that run (<passing>: LC_ALL=C awk -F'\t'
# '$2 != "15" { n[$3]++; if ($5 == "Passed") p[$3]++ } END { for (k in n) if (p[k] == n[k]) print k }' <runs.tsv>
# | LC_ALL=C sort), under the directories whose code the stories change:
#   guard-builtins.cases.txt (503 cases), the Symbol, the iterator prototypes, the Error family and the class string of
#   Object.prototype.toString, which the stories of the Iterator and of the resources share:
#     grep -E '^test/built-ins/(Symbol|ArrayIteratorPrototype|StringIteratorPrototype|MapIteratorPrototype|SetIteratorPrototype|GeneratorPrototype|AsyncIteratorPrototype|AsyncFromSyncIteratorPrototype|AsyncGeneratorPrototype|Error|NativeErrors|AggregateError|Object/prototype/toString)/' <passing>
#   guard-language.cases.txt (4,984 cases), the statements and the scopes that the parser and the compiler change for `using`:
#     grep -E '^test/language/(statements/(for|for-in|for-of|for-await-of|let|const|variable|try|block|switch|labeled|generators|async-generator|async-function)/|block-scope/|module-code/|eval-code/)' <passing>
function keyof(p,   ph, line, neg, rest) {
  rest = p; sub(/^test\//, "", rest)
  if (rest ~ /^built-ins\/Iterator\/prototype\/Symbol\.iterator\/return-val\.js$/) return "gone"
  if (rest ~ /^built-ins\/Iterator\/concat\/result-is-iterator-helper\.js$/) return "joint"
  if (rest ~ /^built-ins\/(Async)?DisposableStack\/prototype\/[a-zA-Z]+\/this-does-not-have-internal-(async)?disposablestate-(throws|rejects)\.js$/) return "joint"
  if (rest ~ /^built-ins\/Symbol\/(dispose|asyncDispose)\//) return "core"
  if (rest ~ /^built-ins\/SuppressedError\//) return "core"
  if (rest ~ /^built-ins\/Iterator\/prototype\/Symbol\.dispose\//) return "core"
  if (rest ~ /^built-ins\/AsyncIteratorPrototype\/Symbol\.asyncDispose\//) return "core"
  if (rest ~ /^built-ins\/Iterator\/from\//) return "ground"
  if (rest ~ /^built-ins\/Iterator\/[^\/]+$/) return "ground"
  if (rest ~ /^built-ins\/Iterator\/prototype\/(constructor|Symbol\.iterator|Symbol\.toStringTag)\//) return "ground"
  if (rest ~ /^built-ins\/Iterator\/prototype\/[^\/]+$/) return "ground"
  if (rest ~ /^built-ins\/Object\/prototype\/toString\/symbol-tag-[a-z]+-builtin\.js$/) return "ground"
  if (rest ~ /^built-ins\/Iterator\/prototype\/(map|filter|take|drop|flatMap)\//) return "lazy"
  if (rest ~ /^built-ins\/Iterator\/prototype\/(reduce|toArray|forEach|some|every|find|includes)\//) return "consumers"
  if (rest ~ /^built-ins\/Iterator\/(concat|zip|zipKeyed)\//) return "statics"
  if (rest ~ /^built-ins\/Iterator\/prototype\/(chunks|windows)\//) return "statics"
  if (rest ~ /^built-ins\/DisposableStack\//) return "dstack"
  if (rest ~ /^built-ins\/AsyncDisposableStack\//) return "astack"
  if (rest ~ /^language\/statements\/(using|await-using|for-of\/head-(await-)?using|for-await-of\/head-(await-)?using)/) {
    ph = ""; neg = 0
    while ((getline line < (root "/" p)) > 0) {
      if (line ~ /^---\*\//) break
      if (line ~ /^negative:/) neg = 1
      if (neg && line ~ /phase:[ \t]*parse/) ph = "parse"
    }
    close(root "/" p)
    if (ph == "parse") return "syntax"
    if (rest ~ /^language\/statements\/await-using\// || rest ~ /^language\/statements\/for-of\/head-await-using/ || rest ~ /^language\/statements\/for-await-of\/head-await-using/) return "awaitusing"
    return "using"
  }
  return "unplaced"
}
BEGIN { FS = "\t"; OFS = "\t" }
{ print $1, keyof($1), ($2 == "passed" ? "passed" : "failed") }
