# scan.awk: every case of slice 18 by the story of slice 18 that holds it, or "later <n>" for a case that needs
# a part of slice <n>, delivered after slice 18.
# Usage: LC_ALL=C awk -v root=<test262 checkout> -f docs/plan/slice-18/scan.awk <cases>
# where <cases> is "path<TAB>detail" of each case of slice 18, the detail the cause of its first failing run or
# "passed" when every run passes, from the run lines of a full run (taskfiles/test262.yml, "test262-run"):
#   awk -F'\t' '$2 == "18" { if (!($3 in s)) { s[$3] = "passed"; o[++n] = $3 } if ($5 != "Passed" && s[$3] == "passed") s[$3] = $6 } END { for (i = 1; i <= n; i++) print o[i] "\t" s[o[i]] }' <runs.tsv> | LC_ALL=C sort
# The rules, the first that matches decides:
#   1. the text of the case names IsHTMLDDA (the [[IsHTMLDDA]] slot of $262.IsHTMLDDA): htmldda; a case whose path
#      is under built-ins/TypedArrayConstructors needs binary data and takes "later 13";
#   2. test/annexB/language/comments/, test/annexB/language/expressions/template-literal/ (the lexer: legacy octal
#      escapes) and test/annexB/built-ins/Function/createdynfn-*html*: comments;
#   3. test/annexB/language/statements/labeled/: iffn (if-clause and labelled function declarations);
#   4. test/annexB/language/statements/for-in/, .../try/ and test/annexB/language/expressions/assignmenttargettype/:
#      targets (the for-in initializer, a call as an assignment target, the catch-parameter redeclarations);
#   5. test/annexB/language/function-code/: fncode; test/annexB/language/global-code/: global;
#      test/annexB/language/eval-code/: eval (B.3.2 in function, global and eval code);
#   6. test/annexB/built-ins/String/, .../escape/ and .../unescape/: string;
#   7. test/annexB/built-ins/Date/: date; test/annexB/built-ins/RegExp/: regexp;
#   8. test/built-ins/Object/prototype/__*, test/language/expressions/object/__proto__*,
#      test/language/expressions/class/poisoned-underscore-proto.js, test/built-ins/Proxy/set/*dunder-proto*, and
#      the cases of class/elements that read __lookupGetter__ or __lookupSetter__: proto;
#   9. test/built-ins/Function/15.3.5.4_* and test/language/arguments-object/10.6-13-a-*: caller.
# A case that no rule holds takes "unassigned" and the check of lists.sh fails on it.
# Keys, the stories of slice 18:
#   comments  story:annexb-html-like-comments
#   targets   story:annexb-for-in-initializer-and-call-targets
#   string    story:annexb-string-and-escape-functions
#   date      story:annexb-date-methods
#   regexp    story:annexb-regexp-compile
#   proto     story:annexb-object-proto-and-accessors
#   iffn      story:annexb-if-and-labelled-functions
#   caller    story:annexb-function-caller
#   htmldda   story:annexb-html-dda
#   fncode    story:annexb-function-code-hoisting
#   global    story:annexb-global-code-hoisting
#   eval      story:annexb-eval-code-hoisting
# Output, tab separated: path, key, evidence, later part ("-" for none), "passed" or "failed".
# scan.tsv is this output over the 1,138 cases of slice 18 in the full run of the base of the wave (its line
# "test262-slice 18 1138 1459 0 0 1138 172 966 0" equals the line of conformance/test262/expected.txt).
# The lists, each sorted (LC_ALL=C sort), read from scan.tsv; lists.sh checks that they partition the slice:
#   story-<key>.cases.txt, for each key above:
#     LC_ALL=C awk -F'\t' '$2 == "<key>" { print $1 }' docs/plan/slice-18/scan.tsv
#   close-later.tsv, path, the later slice and the part, the cases the close moves:
#     LC_ALL=C awk -F'\t' '$2 ~ /^later / { s = $2; sub(/^later /, "", s); print $1 "\t" s "\t" $4 }' docs/plan/slice-18/scan.tsv
# The guards, the cases outside slice 18 whose every run passes in that run (<passing>: LC_ALL=C awk -F'\t'
# '$2 != "18" { n[$3]++; if ($5 == "Passed") p[$3]++ } END { for (k in n) if (p[k] == n[k]) print k }' <runs.tsv>
# | LC_ALL=C sort), under the directories whose code the stories change:
#   guard-statements.cases.txt (1,787), the statements and the scopes that the stories of the hoisting and of the
#   statement forms change:
#     grep -E '^test/language/(block-scope|statements/(function|labeled|if|switch|try|for-in|block)|function-code|global-code|eval-code|comments)/' <passing>
#   guard-builtins.cases.txt (2,656), the builtins whose files the builtin stories write:
#     grep -E '^test/built-ins/(String/prototype/(trim|trimStart|trimEnd|split|replace|match|search|slice|substring|at|charAt|indexOf)|Date/prototype/(getFullYear|setFullYear|toString|toUTCString|toISOString)|RegExp/prototype/(exec|test|flags|source|global)|Object/(prototype/(hasOwnProperty|toString|valueOf|isPrototypeOf)|getPrototypeOf|setPrototypeOf|defineProperty|getOwnPropertyDescriptor)|parseInt|parseFloat|encodeURIComponent|decodeURIComponent)/' <passing>
#   guard-functions.cases.txt (870), the function objects whose own keys and bytes the story of `caller` changes:
#     grep -E '^test/(built-ins/(Function|Object/(getOwnPropertyNames|getOwnPropertyDescriptors|keys))/|language/arguments-object/)' <passing>
function slurp(f,   s, save) { save = RS; RS = "^$"; s = ""; if ((getline s < f) <= 0) s = ""; close(f); RS = save; return s }
BEGIN { FS = "\t"; OFS = "\t" }
{ p = $1; failed = ($2 != "passed"); t = slurp(root "/" p); key = "unassigned"; ev = "no rule"; later = "-"
  if (t ~ /IsHTMLDDA/) {
    key = "htmldda"; ev = "IsHTMLDDA in the text"
    if (p ~ /^test\/annexB\/built-ins\/TypedArrayConstructors\//) { key = "later 13"; ev = "TypedArrayConstructors"; later = "binary data" }
  }
  else if (p ~ /^test\/annexB\/language\/(comments|expressions\/template-literal)\// || p ~ /^test\/annexB\/built-ins\/Function\/createdynfn-[a-z-]*html/) { key = "comments"; ev = "HTML-like comment" }
  else if (p ~ /^test\/annexB\/language\/statements\/labeled\//) { key = "iffn"; ev = "labelled function declaration" }
  else if (p ~ /^test\/annexB\/language\/statements\/(for-in|try)\// || p ~ /^test\/annexB\/language\/expressions\/assignmenttargettype\//) { key = "targets"; ev = "dir" }
  else if (p ~ /^test\/annexB\/language\/function-code\//) { key = "fncode"; ev = "dir" }
  else if (p ~ /^test\/annexB\/language\/global-code\//) { key = "global"; ev = "dir" }
  else if (p ~ /^test\/annexB\/language\/eval-code\//) { key = "eval"; ev = "dir" }
  else if (p ~ /^test\/annexB\/built-ins\/(String|escape|unescape)\//) { key = "string"; ev = "dir" }
  else if (p ~ /^test\/annexB\/built-ins\/Date\//) { key = "date"; ev = "dir" }
  else if (p ~ /^test\/annexB\/built-ins\/RegExp\//) { key = "regexp"; ev = "dir" }
  else if (p ~ /^test\/built-ins\/Object\/prototype\/__/ || p ~ /^test\/language\/expressions\/object\/__proto__/ || p ~ /^test\/language\/expressions\/class\/poisoned-underscore-proto/ || p ~ /^test\/built-ins\/Proxy\/set\/[a-z-]*dunder-proto/) { key = "proto"; ev = "path" }
  else if ((p ~ /^test\/language\/(expressions|statements)\/class\/elements\//) && t ~ /__lookup(Getter|Setter)__/) { key = "proto"; ev = "__lookupGetter__ or __lookupSetter__" }
  else if (p ~ /^test\/built-ins\/Function\/15\.3\.5\.4_/ || p ~ /^test\/language\/arguments-object\/10\.6-13-a-/) { key = "caller"; ev = "caller" }
  print p, key, ev, later, (failed ? "failed" : "passed") }
