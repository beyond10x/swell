# scan.awk: every case of slice 13 by the story of slice 13 that is the first to hold every part of slice 13 the
# case reads, "joint" when no one story holds them all, or "later <n>" for a case that needs a part of slice <n>,
# delivered after slice 13.
# Usage: LC_ALL=C gawk -v root=<test262 checkout> -v meta=.cache/inventory/meta.tsv -f docs/plan/slice-13/scan.awk <cases>
# where <cases> is "path<TAB>detail" of each case of slice 13, the detail the cause of its first failing run or
# "passed" when every run passes, from the run lines of a full run (taskfiles/test262.yml, "test262-run"):
#   awk -F'\t' '$2 == "13" { if (!($3 in s)) { s[$3] = "passed"; o[++n] = $3 } if ($5 != "Passed" && s[$3] == "passed") s[$3] = $6 } END { for (i = 1; i <= n; i++) print o[i] "\t" s[o[i]] }' <runs.tsv> | LC_ALL=C sort
# meta.tsv is the inventory of the checkout, one line per case; its sixth field is the comma-separated list of
# harness files the case includes.
# The text scanned is the case with its comments taken out; the harness files it includes are not scanned for
# method names (testTypedArray.js, testBigIntTypedArray.js, resizableArrayBufferUtils.js, detachArrayBuffer.js,
# byteConversionValues.js and nans.js name no method of a typed array, a DataView or an ArrayBuffer that a case
# reaches beyond the part the include itself stands for); testTypedArray.js, testBigIntTypedArray.js and
# resizableArrayBufferUtils.js stand for ta, detachArrayBuffer.js for ab.
# Parts, each read from the directory of the case and from tokens of its text:
#   ab        the ArrayBuffer record, its constructor, accessors (byteLength, maxByteLength, resizable, detached),
#             resize, slice, transfer, transferToFixedLength, isView, @@species, @@toStringTag and detach
#             ($262.detachArrayBuffer): the word ArrayBuffer, detachArrayBuffer.js, $DETACHBUFFER, the directory
#             built-ins/ArrayBuffer/
#   f16       Float16 conversion and the element codecs: the word f16round, the directory built-ins/Math/f16round/
#   ta        %TypedArray%, the constructors in every form, the integer-indexed internal methods, the accessors,
#             values, keys, entries and @@iterator: a word that ends in Array and starts with a typed array name,
#             TypedArray, the includes above; the directories of built-ins/TypedArray and
#             built-ins/TypedArrayConstructors that no method part below owns
#   dv        the DataView constructor and the accessors buffer, byteLength, byteOffset: the word DataView, the
#             directory built-ins/DataView/ but its get and set directories
#   dvgs      the get and set methods of DataView (getInt8 ... setBigUint64): the directories
#             built-ins/DataView/prototype/get* and set*, a call of one of the 22 names
#   <method parts>, each the methods of one story of order 3, read from the directory of the case and from a call
#   .name( of the text (a directory or call of the case's own part is not another part):
#     from        from and of
#     search      at, includes, indexOf, lastIndexOf, join (toString and toLocaleString by directory only: the
#                 call is too common)
#     callbacks   every, some, forEach, reduce, reduceRight
#     finders     find, findIndex, findLast, findLastIndex
#     mapfilter   map, filter
#     slicesub    slice, subarray
#     set         set
#     fillcopy    fill, copyWithin, reverse
#     sortcopy    sort, toSorted, toReversed, with
#     b64         fromBase64, fromHex, toBase64, toHex, setFromBase64, setFromHex; the directory built-ins/Uint8Array
#     other       the directories that no part above owns (Array.prototype, Object.*, class, for-of ... with a typed
#                 array)
# A call .slice( in a case of built-ins/ArrayBuffer/ is the ArrayBuffer's own (part ab) and names no part. A call on
# Array, Reflect, Object, Map, Set, WeakMap, WeakSet, Math, JSON, Promise or Symbol (Array.from(, Reflect.set( ...) and
# a call on an array literal or an indexed value ([...].forEach(, a[0].at() name no part: no typed array is their
# receiver. A call whose receiver is a plain identifier that the case binds to an array (var, let or const X = [ ...),
# to byteConversionValues.values, or that is the NaNs of nans.js, names no part either (values.forEach(, keys.forEach(,
# illegal.forEach(); a .slice( on an identifier bound to new ArrayBuffer( or to a class that extends ArrayBuffer is the
# ArrayBuffer's own. Strings and template literals are emptied before the calls are read.
# The ten method stories hold dv: the cases that call a method on a DataView (this-is-not-typedarray-instance) go to
# the story of the method.
# Keys, the stories in the order of their edges; a story holds the parts of the stories it depends on:
#   array-buffer                          holds ab
#   float16-and-element-codecs            holds f16
#   typed-array-ground                    holds ab, f16, ta
#   data-view-ground                      holds ab, f16, dv
#   data-view-get-and-set                 holds ab, f16, ta, dv, dvgs
#   typed-array-from-and-of               holds ab, f16, ta, dv, from
#   typed-array-search-and-join           holds ab, f16, ta, dv, search
#   typed-array-callback-methods          holds ab, f16, ta, dv, callbacks
#   typed-array-find-methods              holds ab, f16, ta, dv, finders
#   typed-array-map-and-filter            holds ab, f16, ta, dv, mapfilter
#   typed-array-slice-and-subarray        holds ab, f16, ta, dv, slicesub
#   typed-array-set                       holds ab, f16, ta, dv, set
#   typed-array-fill-copywithin-reverse   holds ab, f16, ta, dv, fillcopy
#   typed-array-sort-and-copies           holds ab, f16, ta, dv, sortcopy
#   uint8-array-base64-and-hex            holds ab, f16, ta, dv, b64
#   typed-arrays-in-other-builtins        holds ab, f16, ta, dv, other
# A case takes the first story of this list whose parts hold every part of the case; "joint" when none does.
# Later parts, "later <n>": SharedArrayBuffer or Atomics (14), Iterator helpers or DisposableStack (15), WeakRef,
# FinalizationRegistry or $262.gc (16), in the text of the case without the guards typeof X.
# Output, tab separated: path, key, evidence, later parts ("-" for none), parts, "passed" or "failed".
# The lists, each sorted (LC_ALL=C sort), read from scan.tsv; lists.sh checks that they partition the slice:
#   story-<key>.cases.txt, for each key above:
#     LC_ALL=C awk -F'\t' '$2 == "<key>" { print $1 }' docs/plan/slice-13/scan.tsv
#   close-joint.cases.txt, the cases that read parts of two stories of order 3 (the close checks them):
#     LC_ALL=C awk -F'\t' '$2 == "joint" { print $1 }' docs/plan/slice-13/scan.tsv
#   close-later.tsv, path, the later slice and the later parts, the cases the close moves:
#     LC_ALL=C awk -F'\t' '$2 ~ /^later / { s = $2; sub(/^later /, "", s); print $1 "\t" s "\t" $4 }' docs/plan/slice-13/scan.tsv
# The guard lists, the cases outside slice 13 that pass on the base (the run of the base, the paths without the
# slice 13 cases), each sorted; a story that changes a path shared with other builtins runs them and no case may
# regress (check.sh):
#   guard-objects.cases.txt   test/built-ins/Object/, Reflect/, Proxy/
#   guard-arrays.cases.txt    test/built-ins/Array/, ArrayIteratorPrototype/
#   guard-numbers.cases.txt   test/built-ins/Math/, Number/, BigInt/
#   guard-realm.cases.txt     test/built-ins/Function/, global/, Symbol/, ThrowTypeError/ and test/harness/
#   the set of passing cases outside slice 13 (every run of the case passes):
#     awk -F'\t' '$2 != "13" { if ($5 != "Passed") bad[$3] = 1; seen[$3] = 1 } END { for (c in seen) if (!(c in bad)) print c }' <runs.tsv> | LC_ALL=C sort -u
#   and each list is the lines of it under the directories named above (grep -E '^test/built-ins/(Object|Reflect|Proxy)/' ...).
function slurp(f,   s, save) { save = RS; RS = "^$"; s = ""; if ((getline s < f) <= 0) s = ""; close(f); RS = save; return s }
function note(part, ev) { if (!(part in has)) { has[part] = 1; evid = evid part " " ev ";" } }
BEGIN { FS = "\t"; OFS = "\t"
  while ((getline line < meta) > 0) { split(line, m, "\t"); inc[m[1]] = m[6] }
  nst = split("array-buffer float16-and-element-codecs typed-array-ground data-view-ground data-view-get-and-set typed-array-from-and-of typed-array-search-and-join typed-array-callback-methods typed-array-find-methods typed-array-map-and-filter typed-array-slice-and-subarray typed-array-set typed-array-fill-copywithin-reverse typed-array-sort-and-copies uint8-array-base64-and-hex typed-arrays-in-other-builtins", st, " ")
  hold["array-buffer"] = " ab "
  hold["float16-and-element-codecs"] = " f16 "
  hold["typed-array-ground"] = " ab f16 ta "
  hold["data-view-ground"] = " ab f16 dv "
  hold["data-view-get-and-set"] = " ab f16 ta dv dvgs "
  hold["typed-array-from-and-of"] = " ab f16 ta dv from "
  hold["typed-array-search-and-join"] = " ab f16 ta dv search "
  hold["typed-array-callback-methods"] = " ab f16 ta dv callbacks "
  hold["typed-array-find-methods"] = " ab f16 ta dv finders "
  hold["typed-array-map-and-filter"] = " ab f16 ta dv mapfilter "
  hold["typed-array-slice-and-subarray"] = " ab f16 ta dv slicesub "
  hold["typed-array-set"] = " ab f16 ta dv set "
  hold["typed-array-fill-copywithin-reverse"] = " ab f16 ta dv fillcopy "
  hold["typed-array-sort-and-copies"] = " ab f16 ta dv sortcopy "
  hold["uint8-array-base64-and-hex"] = " ab f16 ta dv b64 "
  hold["typed-arrays-in-other-builtins"] = " ab f16 ta dv other "
  split("at includes indexOf lastIndexOf join", a, " "); for (i in a) mp[a[i]] = "search"
  split("every some forEach reduce reduceRight", a, " "); for (i in a) mp[a[i]] = "callbacks"
  split("find findIndex findLast findLastIndex", a, " "); for (i in a) mp[a[i]] = "finders"
  mp["map"] = "mapfilter"; mp["filter"] = "mapfilter"
  mp["slice"] = "slicesub"; mp["subarray"] = "slicesub"
  mp["set"] = "set"
  split("fill copyWithin reverse", a, " "); for (i in a) mp[a[i]] = "fillcopy"
  split("sort toSorted toReversed with", a, " "); for (i in a) mp[a[i]] = "sortcopy"
  mp["from"] = "from"; mp["of"] = "from"
  split("fromBase64 fromHex toBase64 toHex setFromBase64 setFromHex", a, " "); for (i in a) mp[a[i]] = "b64"
  taw = "(Int8|Uint8|Uint8Clamped|Int16|Uint16|Int32|Uint32|Float16|Float32|Float64|BigInt64|BigUint64|Typed)Array" }
{ p = $1; failed = ($2 != "passed"); t = slurp(root "/" p); delete has; evid = ""
  c = t; gsub(/\/\*([^*]|\*+[^*\/])*\*+\//, " ", c); gsub(/(^|\n)[ \t]*\/\/[^\n]*/, "\n", c); gsub(/[ \t]\/\/[^\n]*/, " ", c)
  s = c
  gsub(/"([^"\\\n]|\\.)*"/, "\"\"", s); gsub(/\047([^\047\\\n]|\\.)*\047/, "\047\047", s); gsub(/`[^`]*`/, "``", s)
  gsub(/(^|[^A-Za-z0-9_$.])(Array|Reflect|Object|Map|Set|WeakMap|WeakSet|Math|JSON|Promise|Symbol)\.[A-Za-z0-9]+[ \t]*\(/, " ", s)
  gsub(/\][ \t]*\.[A-Za-z0-9]+[ \t]*\(/, "] (", s)
  n = split(inc[p], a, ",")
  for (i = 1; i <= n; i++) {
    if (a[i] == "testTypedArray.js" || a[i] == "resizableArrayBufferUtils.js" || a[i] == "testBigIntTypedArray.js") note("ta", "include " a[i])
    if (a[i] == "detachArrayBuffer.js") note("ab", "include detachArrayBuffer.js")
  }
  # parts of the directory
  if (p ~ /^test\/built-ins\/ArrayBuffer\//) note("ab", "dir")
  else if (p ~ /^test\/built-ins\/DataView\/prototype\/(get|set)[A-Z][A-Za-z0-9]*\//) note("dvgs", "dir")
  else if (p ~ /^test\/built-ins\/DataView\//) note("dv", "dir")
  else if (p ~ /^test\/built-ins\/Uint8Array\//) note("b64", "dir")
  else if (p ~ /^test\/built-ins\/Math\/f16round\//) note("f16", "dir")
  else if (p ~ /^test\/built-ins\/(TypedArray|TypedArrayConstructors)\//) {
    q = p; sub(/^test\/built-ins\/(TypedArray|TypedArrayConstructors)\//, "", q)
    if (q ~ /^(from|of)\//) note("from", "dir")
    else if (q ~ /^prototype\//) {
      sub(/^prototype\//, "", q); sub(/[\/.].*$/, "", q)
      if (q in mp) { split(mp[q], pp, " "); note(pp[1], "dir " q) }
      else if (q == "toString" || q == "toLocaleString") note("search", "dir " q)
      else note("ta", "dir")
    }
    else note("ta", "dir")
  }
  else if (p ~ /^test\/harness\/detachArrayBuffer/) note("ab", "dir")
  else if (p ~ /^test\/harness\/testTypedArray/) note("ta", "dir")
  else note("other", "dir")
  # tokens
  if (c ~ /ArrayBuffer/) note("ab", "ArrayBuffer")
  if (c ~ /\$DETACHBUFFER|detachArrayBuffer/) note("ab", "detach")
  if (c ~ taw) note("ta", "typed array name")
  if (c ~ /DataView/) note("dv", "DataView")
  if (c ~ /f16round/) note("f16", "f16round")
  if (s ~ /\.(getInt8|getUint8|getInt16|getUint16|getInt32|getUint32|getFloat16|getFloat32|getFloat64|getBigInt64|getBigUint64|setInt8|setUint8|setInt16|setUint16|setInt32|setUint32|setFloat16|setFloat32|setFloat64|setBigInt64|setBigUint64)\(/) note("dvgs", "call")
  abcls = ""
  if (match(c, /class[ \t]+[A-Za-z0-9_$]+[ \t]+extends[ \t]+ArrayBuffer/)) { abcls = substr(c, RSTART, RLENGTH); sub(/^class[ \t]+/, "", abcls); sub(/[ \t]+extends.*$/, "", abcls) }
  tmp = s
  while (match(tmp, /\.[A-Za-z0-9]+[ \t]*\(/)) {
    nm = substr(tmp, RSTART + 1, RLENGTH - 2); sub(/[ \t]+$/, "", nm)
    pre = substr(tmp, 1, RSTART - 1); tmp = substr(tmp, RSTART + RLENGTH)
    if (nm == "slice" && p ~ /^test\/built-ins\/ArrayBuffer\//) continue
    # a receiver that is a plain identifier bound to an array in the file, to byteConversionValues.values or to
    # the NaNs of nans.js is no typed array
    if (match(pre, /(^|[^A-Za-z0-9_$.])[A-Za-z_$][A-Za-z0-9_$]*[ \t]*$/)) {
      rv = substr(pre, RSTART, RLENGTH); sub(/^[^A-Za-z_$]/, "", rv); sub(/[ \t]+$/, "", rv)
      if (nm == "slice" && rv !~ /\$/ && c ~ ("(var|let|const)[ \t]+" rv "[ \t]*=[ \t]*new[ \t]+(ArrayBuffer" (abcls == "" ? "" : "|" abcls) ")[ \t]*\\(")) continue
      if (rv !~ /\$/ && (c ~ ("(var|let|const)[ \t]+" rv "[ \t]*=[ \t]*\\[") || c ~ ("(var|let|const)[ \t]+" rv "[ \t]*=[ \t]*byteConversionValues\\.values") || (rv == "NaNs" && inc[p] ~ /nans\.js/))) continue
    }
    if (nm in mp) { split(mp[nm], pp, " "); mine = 0
      for (i in pp) if (pp[i] in has) mine = 1
      if (!mine) for (i in pp) note(pp[i], "call ." nm "(") }
  }
  # the later parts
  late = 0; later = ""
  z = c; gsub(/typeof[ \t]+(SharedArrayBuffer|Atomics)/, " ", z)
  if (z ~ /SharedArrayBuffer|(^|[^A-Za-z0-9_$.])Atomics($|[^A-Za-z0-9_$])/) { later = later "later 14 (shared memory) "; if (14 > late) late = 14 }
  if (z ~ /(^|[^A-Za-z0-9_$])Iterator\.|DisposableStack/) { later = later "later 15 (Iterator or disposable) "; if (15 > late) late = 15 }
  if (z ~ /(^|[^A-Za-z0-9_$])WeakRef($|[^A-Za-z0-9_$])|FinalizationRegistry|\$262\.gc/) { later = later "later 16 (WeakRef) "; if (16 > late) late = 16 }
  # a case reads parts that hold the ArrayBuffer through the typed array or DataView
  key = "joint"
  for (i = 1; i <= nst; i++) {
    ok = 1
    for (pt in has) if (index(hold[st[i]], " " pt " ") == 0) { ok = 0; break }
    if (ok) { key = st[i]; break }
  }
  if (late > 0) key = "later " late
  parts = ""; for (pt in has) parts = parts (parts == "" ? "" : ",") pt
  print p, key, evid, (later == "" ? "-" : later), parts, (failed ? "failed" : "passed") }
