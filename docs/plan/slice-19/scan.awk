# scan.awk: every case of slice 19 by the list it is on: the parts of slices 13 to 18 that a failing case reads, the
# story that owns a failing case no later part explains, or "passing".
# Usage: LC_ALL=C gawk -v root=<test262 checkout> -v meta=.cache/inventory/meta.tsv -v taken=docs/plan/slice-19/taken.tsv -v not14=docs/plan/slice-19/not-14.tsv \
#          -v hand=docs/plan/slice-19/annexb-by-hand.tsv -v kinds=docs/plan/slice-19/kinds.tsv \
#          -f docs/plan/slice-19/scan.awk <cases>
# where <cases> is "path<TAB>detail" of each case of slice 19, the detail the cause of its first failing run or
# "passed" when every run passes, from the run lines of a full run (taskfiles/test262.yml, "test262-run"):
#   awk -F'\t' '$2 == "19" { if (!($3 in s)) { s[$3] = "passed"; o[++n] = $3 } if ($5 != "Passed" && s[$3] == "passed") s[$3] = $6 } END { for (i = 1; i <= n; i++) print o[i] "\t" s[o[i]] }' <runs.tsv> | LC_ALL=C sort
# <meta> is one line per test262 file (path, flags, features, negative phase, negative type, includes; tabs),
# the inventory of the pinned checkout (the head of .cache/inventory/meta.awk of the main checkout says how it is made).
# The text scanned is the case with comments taken out; the names of slices 13 to 16 are looked for with the contents of
# quoted strings blanked, the Annex B names with them kept (code is evaluated from strings), and the features and the
# harness files the case includes are read from <meta>.
# Parts, each a slice delivered after the base of this decomposition (13 to 18 merge before slice 19 closes):
#   13  binary data: ArrayBuffer, DataView, a typed array constructor, TypedArray, Math.f16round, base64 and hex of
#       Uint8Array, detachArrayBuffer, a feature of that slice, or a harness file that builds typed arrays
#       (sm/non262-TypedArray-shell.js, sm/non262-Math-shell.js, testTypedArray.js, resizableArrayBufferUtils.js,
#       detachArrayBuffer.js)
#   14  shared memory: Atomics, SharedArrayBuffer (a case whose text only guards the name, listed in not-14.tsv, does not read it)
#   15  Iterator helpers (the feature iterator-helpers and the others of the slice, the name Iterator), explicit
#       resource management (the feature, DisposableStack, AsyncDisposableStack, SuppressedError, a using declaration)
#   16  weak references: WeakRef, FinalizationRegistry, the feature host-gc-required ($262.gc)
#   17  tail calls: the feature tail-call-optimization, tcoHelper.js (no case of slice 19 reads it)
#   18  Annex B: the accessor __proto__ of Object.prototype, __defineGetter__, __defineSetter__, __lookupGetter__,
#       __lookupSetter__, a function's .caller or .arguments, escape, unescape, substr, the HTML methods of
#       String.prototype, trimLeft, trimRight, getYear, setYear, toGMTString, RegExp.prototype.compile,
#       $262.IsHTMLDDA, HTML-like comments, and the refusals of the parser "not supported before slice 18"
#       (function declaration as an if clause, labelled function declaration, initializer in a for-in head);
#       the cases no token marks (B.3.3 function in a block, a refusal counted without its text, a __proto__
#       pattern) are named in annexb-by-hand.tsv with the reason
# A failing case that reads one or more parts takes the key "later-<n>" with n the last part in the order of delivery
# (13, 14, ..., 18): it can first pass once that slice is delivered. A failing case that reads none takes the key
# its line in kinds.tsv gives (path, key, cause), or "unsorted" (none: lists.sh refuses it). A passing case takes
# "passing", or "taken-12" when it is a line of taken.tsv (a case the close of slice 12 took out of slice 19: it passes and is on no list). Output, tab separated: path, key, parts ("-" for none), evidence, detail, "passed" or "failed".
# scan.tsv is this output over the 1,072 cases of slice 19 in the full run on ce8b09cb (its line
# "test262-slice 19 1072 1994 0 0 1072 617 453 2" equals the line of conformance/test262/expected.txt there); after the close of
# slice 12 took the 9 cases of taken.tsv out of slice 19 the slice counts 1,063 cases, 1,977 runs and 608 passing.
# The lists, each sorted (LC_ALL=C sort), read from scan.tsv:
#   <key>.cases.txt for each key:  LC_ALL=C awk -F'\t' '$2 == "<key>" { print $1 }' docs/plan/slice-19/scan.tsv
#   with the key "passing" written to close-passing.cases.txt and "close-decided" to close-decided.cases.txt, and the
#   keys "story-<name>" to story-<name>.cases.txt, "later-<n>" to later-<n>.cases.txt.
# The guards, the cases outside slice 19 whose every run passes in that run (<passing>: LC_ALL=C awk -F'\t'
# '$2 != "19" { n[$3]++; if ($5 == "Passed") p[$3]++ } END { for (k in n) if (p[k] == n[k]) print k }' <runs.tsv>
# | LC_ALL=C sort), under the directories whose code a story changes:
#   guard-optional-chain.cases.txt, the calls and chains: grep -E '^test/language/expressions/(optional-chaining|call|delete|tagged-template|coalesce)/' <passing>
#   guard-parameters.cases.txt, function declarations and function code: grep -E '^test/language/(statements/function|function-code)/' <passing>
#   guard-strings.cases.txt, the builders of Strings: grep -E '^test/(built-ins/(String/prototype/(repeat|padStart|padEnd|concat|replace|replaceAll|split)|RegExp/prototype/Symbol.replace)|language/expressions/addition)/' <passing>
#   guard-statements.cases.txt, blocks, labels and indirect eval: grep -E '^test/language/(statements/(block|labeled|empty)|block-scope|eval-code/indirect)/' <passing>
function slurp(f,   s, save) { save = RS; RS = "^$"; s = ""; if ((getline s < f) <= 0) s = ""; close(f); RS = save; return s }
function note(part, ev) { if (!(part in has)) { has[part] = 1; evid = evid part " " ev ";" } }
BEGIN { FS = "\t"; OFS = "\t"
  while ((getline line < meta) > 0) { split(line, m, "\t"); inc[m[1]] = m[6]; feat[m[1]] = m[3] }
  while (hand != "" && (getline line < hand) > 0) { split(line, h, "\t"); if (h[1] != "") by_hand[h[1]] = h[2] }
  while (kinds != "" && (getline line < kinds) > 0) { split(line, k, "\t"); if (k[1] != "") kind[k[1]] = k[2] }
  while (taken != "" && (getline line < taken) > 0) { split(line, k, "\t"); if (k[1] != "") tk[k[1]] = k[2] }
  while (not14 != "" && (getline line < not14) > 0) { split(line, k, "\t"); if (k[1] != "") n14[k[1]] = 1 }
  tshell["sm/non262-TypedArray-shell.js"] = 1; tshell["sm/non262-Math-shell.js"] = 1; tshell["testTypedArray.js"] = 1
  tshell["resizableArrayBufferUtils.js"] = 1; tshell["detachArrayBuffer.js"] = 1 }
$2 == "passed" { print $1, (($1 in tk) ? "taken-" tk[$1] : "passing"), "-", "", "passed", "passed"; next }
{ p = $1; delete has; evid = ""
  t = slurp(root "/" p)
  c = t; gsub(/\/\*([^*]|\*+[^*\/])*\*+\//, " ", c); gsub(/(^|\n)[ \t]*\/\/[^\n]*/, "\n", c)
  gsub(/[ \t]\/\/[^\n]*/, " ", c)
  c2 = c; gsub(/"([^"\\\n]|\\.)*"/, "\"\"", c2); gsub(/\047([^\047\\\n]|\\.)*\047/, "\047\047", c2)
  cb = c; gsub(/Atomics\.(sub|add|and|or|xor)\(/, "", cb)
  n = split(inc[p], a, ",")
  for (i = 1; i <= n; i++) if (a[i] in tshell) note("13", "include " a[i])
  n = split(feat[p], f, ",")
  for (i = 1; i <= n; i++) {
    if (f[i] ~ /^(TypedArray|ArrayBuffer|DataView|Float16Array|Float32Array|Float64Array|resizable-arraybuffer|arraybuffer-transfer|uint8array-base64|BigInt64Array)$/) note("13", "feature " f[i])
    if (f[i] ~ /^(SharedArrayBuffer|Atomics|Atomics.waitAsync|Atomics.pause)$/) note("14", "feature " f[i])
    if (f[i] ~ /^(iterator-helpers|iterator-sequencing|iterator-chunking|iterator-includes|joint-iteration|explicit-resource-management)$/) note("15", "feature " f[i])
    if (f[i] ~ /^(WeakRef|FinalizationRegistry|host-gc-required)$/) note("16", "feature " f[i])
    if (f[i] == "tail-call-optimization") note("17", "feature " f[i])
    if (f[i] == "IsHTMLDDA") note("18", "feature IsHTMLDDA")
  }
  if (c2 ~ /ArrayBuffer|DataView|(Int8|Uint8|Uint8Clamped|Int16|Uint16|Int32|Uint32|Float16|Float32|Float64|BigInt64|BigUint64)Array|TypedArray|f16round|fromBase64|toBase64|setFromBase64|toHex|fromHex/) note("13", "name in text")
  if (!(p in n14) && c2 ~ /(^|[^A-Za-z0-9_$])(Atomics|SharedArrayBuffer)($|[^A-Za-z0-9_$])/) note("14", "name in text")
  if (c2 ~ /(^|[^A-Za-z0-9_$.])Iterator($|[^A-Za-z0-9_$])|DisposableStack|SuppressedError|(^|[^A-Za-z0-9_$.])(await +)?using +[A-Za-z_]/) note("15", "name in text")
  if (c2 ~ /WeakRef|FinalizationRegistry|\$262\.gc|(^|[^A-Za-z0-9_$.])gc\(/) note("16", "name in text")
  if (c ~ /tcoHelper/) note("17", "include tcoHelper.js")
  if (cb ~ /__defineGetter__|__defineSetter__|__lookupGetter__|__lookupSetter__|(^|[^A-Za-z0-9_$.])(un)?escape\(|\.substr\(|\.(anchor|big|blink|bold|fixed|fontcolor|fontsize|italics|link|small|strike|sub|sup)\(|\.trim(Left|Right)([^A-Za-z0-9_$]|$)|\.(getYear|setYear|toGMTString)([^A-Za-z0-9_$]|$)|\.compile\(|IsHTMLDDA|<!--|(^|\n)[ \t]*-->/) note("18", "Annex B name in text")
  if (c ~ /\.__proto__|\[["']__proto__["']\]|"__proto__"\)|(^|[^A-Za-z0-9_$])__proto__ *[,}]/) note("18", "__proto__ accessor")
  if (c ~ /[A-Za-z0-9_$)\]]\.[ \t]*(caller|arguments)([^A-Za-z0-9_$]|$)/) note("18", "caller or arguments of a function")
  if ($2 ~ /not supported before slice 18/) note("18", "refusal of the parser")
  if (p in by_hand) note("18", by_hand[p])
  later = ""; last = ""
  for (i = 13; i <= 18; i++) if ((i "") in has) { later = later (later == "" ? "" : ",") i; last = i }
  if (later != "") key = "later-" last
  else if (p in kind) key = kind[p]
  else key = "unsorted"
  print p, key, (later == "" ? "-" : later), evid, $2, "failed"
}
