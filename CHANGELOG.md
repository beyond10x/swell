# Changelog

What changed in each release of swell. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). The history starts at the first
release; what came before it is in the git log and in `docs/plan/`.

A release of swell is a version of its source and, from 0.12.0 on, the `swell` shell binary for
Linux, macOS and Windows (`docs/releasing.md`, "The binary of a release").
Every number below comes from the gate, `task check`, on the released commit.

## [Unreleased]

## [0.13.0] - 2026-12-01

Ten more delivery slices pass every case of test262 they hold in every run: 4 numbers and
dates, 8 classes, 9 collections, proxy and reflect, 11 modules, 12 BigInt, 13 binary data, 15
iterator helpers and resources (`using`), 16 weak references, 17 tail calls and 18 Annex B;
17 of 19 are delivered (`conformance/slices-delivered.txt`). 44,310 of the 44,812 selected
test262 cases pass, up from 25,943 in 0.12.0 (`test262 total 53801 8982 7 44812 44310 502
0`). Open: slice 14, shared memory and `Atomics` (`test262-slice 14 598 1192 112 7 479 0 479
0`), and slice 19, the staging tests (`test262-slice 19 634 1143 0 0 634 612 22 0`). The host
interface changes; "Host interface" below names each change.

### Added

- `Math.random`, a story of the fourth slice: each realm holds a xoshiro256** generator
  (`swell_num::random::Xoshiro256`) whose four words are derived, when the realm is made, from
  the agent's `Seeds.random_seed` and the realm's creation index by SipHash-2-4. The agent
  counts every `create_realm` that gets past the check of its state, one that throws or ends
  in a termination included, so no index is used twice. A call reads nothing from the host,
  calls no hook, costs the step of the call and allocates nothing; each value is a multiple
  of 2^-53 in [0, 1 - 2^-53] with positive sign. The function is the last own key of `Math`,
  after `sumPrecise` (`story:math-random`).
- The operators `**` and `**=` (`#sec-exp-operator`, `#sec-assignment-operators`): the parser
  reads `**` right associative and tighter than `*`, `/` and `%`, and a unary expression as its
  left operand outside parentheses (`-2 ** 2`, `typeof a ** 2`, `await a ** 2`) is the
  SyntaxError "a unary expression as the left operand of ** needs parentheses"; `**=` takes the
  targets `*=` takes. The compiler emits one instruction, `Exp`, and the interpreter applies
  Number::exponentiate through `swell_num::math::exponentiate`, the function `Math.pow` calls,
  so `a ** b` and `Math.pow(a, b)` answer the same Number. The compiler folds nothing. The
  refusal "exponentiation operator is not supported before slice 4" is gone
  (`story:exponentiation-operator`).
- The close of slice 4, `numbers-and-dates` (`story:slice-04-conformance-close`): every case
  of the slice passes in every run, `test262-slice 04 1681 3320 0 0 1681 1681 0 0`. Three
  cases that need a later slice move with evidence in `conformance/test262/moves.tsv`: the
  `Proxy` cases `Array/prototype/reverse/length-exceeding-integer-limit-with-proxy` and
  `Array/prototype/slice/length-exceeding-integer-limit-proxied-array` to slice 9, and
  `Math/sumPrecise/throws-on-non-number` (`0n`) to slice 12. 72 cases of
  `test/staging/sm/` that failed at the start of the slice and pass now come into slice 4
  from slice 19 by lines of the block (`docs/plan/slice-04/close-into-4.tsv`), each read
  case by case against the full run at the start commit of the slice. A test holds the
  nine references of the first consumer to `Date` and `Math` in one script, with the
  consumer's own calls and argument values
  (`consumer_slice_04::consumer_nine_references_of_surf_resolve_as_the_standard_says`). A
  second script calls the five parts of slice 4 the consumer calls (`Date.now`,
  `Math.floor`, `Math.min`, `Math.abs`, `Math.ceil`) with arguments that tell each one
  from its absence, and that show the sign of a zero; the four functions of `Math` are told
  from the identity, and `floor` and `ceil` from their rounding neighbours. Five tests run
  it: `parts_script_answers_as_the_standard_says`,
  `parts_script_fails_without_each_part_of_slice_4` (all five parts),
  `parts_script_tells_each_math_function_from_the_identity` (the four functions of
  `Math`), `parts_script_tells_each_rounding_function_from_its_neighbours` (`floor` and
  `ceil`, each against the other three of `floor`, `ceil`, `round` and `trunc`) and
  `parts_script_sees_the_sign_of_each_zero` (the four functions of `Math`). Slice 4 is
  delivered: `conformance/slices-delivered.txt` lists it, and no host requirement is pending
  for it.
- The close of slice 8, `classes` (`story:slice-08-conformance-close`): every case of the
  slice passes in every run, `test262-slice 08 9478 18803 0 0 9478 9478 0 0`, and `8` is in
  `conformance/slices-delivered.txt`. 9 cases that need a later slice move with evidence in
  `conformance/test262/moves.tsv`: 5 to slice 13 (`ArrayBuffer` 2, `DataView` 2,
  `Uint8Array` 1: the subclasses of `class/subclass/builtin-objects/ArrayBuffer/` and
  `DataView/` and `class/subclass/builtins`) and 4 to slice 18 (`__lookupGetter__` 2,
  `__lookupSetter__` 2: the `private-getter-` and `private-setter-is-not-a-own-property`
  cases of `statements/class/` and `expressions/class/`). 148 cases of `test/staging/sm/`
  that failed at the start of the slice and pass now come into slice 8 from slice 19 by
  lines of the block (`docs/plan/slice-08/close-into-08.tsv`); 10 of them name later slices
  only behind `typeof` in `harness/deepEqual.js` (3) or `harness/propertyHelper.js` (7).
  The table of section 12 moves by them: slice 8 9,478 cases and 18,803 runs, slice 13
  3,066 and 6,088, slice 18 1,138 and 1,459, slice 19 1,085 and 2,007; the sums do not
  move. The whole run reads `test262 total 53801 8982 7 44812 37097 7713 2`: 37,097 of the
  44,812 cases that run pass.
- The close of slice 9, `collections-proxy-reflect` (`story:slice-09-conformance-close`):
  every case of the slice passes in every run, `test262-slice 09 1858 3678 0 0 1858 1858 0 0`.
  59 cases that need a later slice move with evidence in `conformance/test262/moves.tsv`:
  37 to slice 8, each refused at the start of the slice on `class` (36: subclasses and
  set-like classes of the seven set methods of `Set/prototype/`) or `new.target` (1,
  `optional-chaining/new-target-optional-call`), and 22 to slice 12 on a BigInt literal
  (`1n` 15, `0n` 7: `Map/prototype/getOrInsertComputed/this-not-object-throw` and the
  `called-with-object`, `require-internal-slot` and `size-is-a-number` cases of the set
  methods). 130 cases of `test/staging/` that failed at the start of the slice on `Proxy`,
  `Reflect`, `Map`, `Set` or `WeakMap` and pass now come into slice 9 from slice 19 by lines
  of the block (`docs/plan/slice-09/close-into-09.tsv`). Each was read case by case against
  the full run at the start commit of the slice; 31 of them name later slices only in the
  `typeof` guards of `harness/deepEqual.js`. The table of section 12 moves by them: slice 8
  9,339 cases and 18,529 runs, slice 9 1,858 and 3,678, slice 12 381 and 760, slice 19 1,233
  and 2,299; the sums do not move.
- The close of slice 11, `modules` (`story:slice-11-conformance-close`): every case of the
  slice passes in every run, `test262-slice 11 1294 1846 0 0 1294 1294 0 0`, and `11` is in
  `conformance/slices-delivered.txt` since the last story of the slice, the command-line
  loader, is merged. No case of the slice needs a later slice, so no case moves and
  `conformance/test262/moves.tsv` gains no line. 13 cases of `test/staging/` that failed at
  the start of the slice and pass now come
  into slice 11 from slice 19 by lines of the block (`docs/plan/slice-11/close-into-11.tsv`):
  12 module cases (`sm/module/` 5, `sm/fields/` 3, `sm/async-functions/` 2, `sm/expressions/`
  1, `top-level-await/` 1), which failed because no module run was made before the slice, and
  `sm/misc/future-reserved-words`, which evaluates `import` and `export` as names. The table
  of section 12 moves by them: slice 11 1,294 cases and 1,846 runs, slice 19 1,072 and 1,994;
  the sums do not move. The comments of the Map and Set modules name slice 9, their slice.
  The ESS conformance target has three tests of `import()` requests: a request of a script,
  which the model does not state, stays recorded and pending while the await of a module load
  answers the module's own request, also with one such request before and one after it; and
  a request made by a module's body is answered with that module as its referrer. The whole
  run reads `test262 total 53801 8982 7 44812 38370 6440 2`: 38,370 of the 44,812 cases that
  run pass.
- The close of slice 12, `bigint` (`story:slice-12-conformance-close`): every case of the
  slice passes in every run, `test262-slice 12 391 779 0 0 391 391 0 0`, and `12` is in
  `conformance/slices-delivered.txt`. No case of the slice needs a later slice. 10 cases (19
  runs) that failed at the start of the slice and pass now come in, 1 from slice 15 and 9 of
  `test/staging/` from slice 19 (`docs/plan/slice-12/close-into-12.tsv`). No host requirement
  is pending for the slice.
- The close of slice 17, `tail-calls` (`story:slice-17-conformance-close`): every case of the
  slice passes in every run, `test262-slice 17 35 35 0 0 35 35 0 0`, and `17` is in
  `conformance/slices-delivered.txt`. No case moves to a later slice and none comes in. The
  conformance statement has two omission lines for `sec-tail-position-calls`: a builtin as
  the callee of a tail call, and a tail call in a frame made by `new`.
- The close of slice 13, `binary-data` (`story:slice-13-conformance-close`): every case of
  the slice passes in every run, `test262-slice 13 3206 6361 0 0 3206 3206 0 0`, and `13` is
  in `conformance/slices-delivered.txt`. No case of the slice needs a later slice, so
  `conformance/test262/moves.tsv` gains no line. 140 cases (273 runs) of `test/staging/` that
  failed at the start of the slice and pass now come into slice 13 from slice 19 by 134
  lines of the block (`docs/plan/slice-13/close-into-13.tsv`): the cases of
  `test/staging/sm/ArrayBuffer/` and `test/staging/sm/DataView/` and 132 single files, whose
  features name `TypedArray`, the float arrays, `uint8array-base64` and `Symbol` only. The
  table of section 12 moves by them: slice 13 3,206 cases and 6,361 runs, slice 19 923 and
  1,704; the sums do not move. The conformance statement gains no omission line for the
  slice. Two host requirements of the slice, HOST-11 and HOST-122, are delivered and none is
  pending.
- The close of slice 18, `annex-b` (`story:slice-18-conformance-close`): every case of the
  slice passes in every run, `test262-slice 18 1201 1571 0 0 1201 1201 0 0`, and `18` is in
  `conformance/slices-delivered.txt`. No case of the slice needs a later slice. 63 cases (112
  runs) of `test/staging/sm/` that failed at the start of the slice and pass now come into
  slice 18 from slice 19, each by a file line of the block
  (`docs/plan/slice-18/close-into-18.tsv`); by the part of the slice they use: `__proto__`
  26, an Annex B method 17, a block function, `if` or label 14, `IsHTMLDDA` 6. The table of
  section 12 moves by them: slice 18 1,201 cases and 1,571 runs, slice 19 860 and 1,592; the
  sums do not move. The conformance statement loses the omission
  `var-binding-of-block-functions` and gains one,
  `arguments-named-block-function-in-arrow-function`: in an arrow function a block function
  named `arguments` is not stored when its declaration is evaluated. A real `caller` is not
  built: `f.caller` of a non-strict function is `undefined`, and the 12 cases of
  `test/staging/sm/` that need a value stay in slice 19.
- The close of slice 15, `iterator-helpers-and-resources`
  (`story:slice-15-conformance-close`): every case of the slice passes in every run,
  `test262-slice 15 1304 2589 0 0 1304 1304 0 0`, and `15` is in
  `conformance/slices-delivered.txt`. No case of the slice needs a later slice; the 11 cases
  that call the methods of two stories pass in their 22 runs. 211 cases (421 runs) of
  `test/staging/` that failed at the start of the slice and pass now come into slice 15 from
  slice 19 by 152 lines of the block (`docs/plan/slice-15/close-into-15.tsv`): 164 cases of
  `sm/Iterator/` and 47 of `explicit-resource-management/` (`await using` 24,
  `AsyncDisposableStack` 12, `DisposableStack` 7, `using` 3, `Symbol.dispose` 1). The table
  of section 12 moves by them and by the close of slice 18: slice 15 1,304 cases and 2,589
  runs, slice 19 649 and 1,171; the sums do not move. The conformance statement gains no
  omission line for the slice; `Iterator.prototype.join` stays excluded as a stage 3
  proposal. Four host requirements of the slice, HOST-280 to HOST-283, have a test and none
  is pending.
- The close of slice 16, `weak-references` (`story:slice-16-conformance-close`): every case
  of the slice passes in every run, `test262-slice 16 97 192 0 0 97 97 0 0`, and `16` is in
  `conformance/slices-delivered.txt`. No case of the slice needs a later slice. 15 cases (28
  runs) of `test/staging/sm/` that call `$262.gc` come into slice 16 from slice 19 by the
  lines of the block (`docs/plan/slice-16/close-into-16.tsv`). The table of section 12 moves
  by them: slice 16 97 cases and 192 runs, slice 19 634 and 1,143; the sums do not move. The
  conformance statement gains no omission line for the slice (`sec-weak-ref-objects`
  `complete 29 29 0`, `sec-finalization-registry-objects` `complete 47 47 0`), and no host
  requirement is pending for it. The determinism corpus
  (`crates/swell/tests/determinism.rs`) gains two entries about `WeakRef` and
  `FinalizationRegistry`: the hook keeps each cleanup job, the driver runs it, and two runs
  of the corpus compare the held values, `deref()` after a collection, `unregister` and the
  jobs. The room of the entries is read by a probe, so the test holds at any size of the
  realm (read at 20 sizes from 1 to 1,024 functions).
- `Reflect`, the first story of the ninth slice (`#sec-reflect-object`): the global `Reflect`,
  an ordinary object of `%Object.prototype%` with its 13 functions in the order of their
  clauses (`apply`, `construct`, `defineProperty`, `deleteProperty`, `get`,
  `getOwnPropertyDescriptor`, `getPrototypeOf`, `has`, `isExtensible`, `ownKeys`,
  `preventExtensions`, `set`, `setPrototypeOf`) and `Reflect[Symbol.toStringTag]` "Reflect".
  Each function calls one internal method of its target after the checks of its clause, and
  throws a TypeError for a target that is no object (for `apply` not callable, for
  `construct` no constructor) before it reads another argument. `apply` and `construct` copy
  their argument list as `Function.prototype.apply` does: a step per element, each element
  charged to the memory budget before it is kept, a re-entry per call; `ownKeys` charges the
  list of its values before it makes it and a step per element of the Array it answers
  (`story:reflect-namespace`).
- `Map` and `Set` with their prototypes, `get [Symbol.species]`, and the Map and Set Iterators
  (`#sec-map-objects`, `#sec-set-objects`), on one ordered entry table
  (`object/keyed_entries.rs`, `EntryTable`): entries in insertion order with a hole per
  deletion, an index map once the table's room passes 8 entries, keys compared by
  SameValueZero after CanonicalizeKeyedCollectionKey (`-0` as `+0`, every NaN one key, a
  String as its atom, so `"0"` and `0` stay two keys), and cursors that a compaction and
  `clear` move, so `forEach` and an iterator visit an entry added before they reach it and
  skip one deleted before it. Every operation charges its steps before its work and every
  growth its bytes; the collector drops the cursors of dead iterators. A cursor id carries a
  generation, so a stale id reaches no cursor (`story:keyed-entry-table`,
  `story:map-and-set`).
- Proxy objects (`story:proxy-objects-and-access-traps`): the global `Proxy` (a constructor of
  `length` 2 with no "prototype"; a call without `new`, or a target or handler that is not an
  object, is a TypeError) and `Proxy.revocable`, whose `{ proxy, revoke }` object holds a
  revoke function of `length` 0 and name "" that drops the Proxy's target and handler on its
  first call. Every internal method of an object has a Proxy arm: `get`, `set`, `has`,
  `deleteProperty`, `apply` and `construct` call their trap on the handler and check its
  answer against the invariants of `#sec-proxy-object-internal-methods-and-internal-slots` (a
  broken one is a TypeError that names the trap and the key), reading the target's descriptor
  and extensibility only at the step of the clause; the seven other methods check for
  revocation and forward to the target. A revoked Proxy throws a TypeError from each method.
  The walks of the prototype chain hand a key over to a Proxy parent's [[Get]],
  [[HasProperty]] or [[Set]] with the same receiver; IsArray and GetFunctionRealm follow the
  target. Every internal method of a Proxy is one re-entry for its duration and spends a step
  before it reads the handler, so a chain of proxies of any length ends in the RangeError of
  `reentry_depth`, not in a stack overflow.
- `super.x` and `super[e]` in the methods, getters and setters of object literals, plain,
  generator, async and async generator ones, and in their parameters
  (`#sec-super-keyword`, `#sec-makesuperpropertyreference`): the base is the [[Prototype]] of
  the method's [[HomeObject]] when the reference is made, the receiver is `this`, and ToObject
  of a `null` base throws a `TypeError` before a computed key is converted. Reads, calls
  (`this` is the receiver), tagged templates, `?.`, assignment, compound and logical
  assignment, `++` and `--`, destructuring targets and `for`-`in` heads work on it; `delete`
  of one throws a `ReferenceError` without converting the key. The compiler emits seven
  instructions, `SuperBase`, `GetSuperNamed`, `GetSuperIndex`, `PutSuperNamed`,
  `PutSuperIndex`, `SuperKey` and `DeleteSuper`. A SuperProperty outside a method (a plain
  function, generator, async function, its parameters, global code, an arrow at the top) is
  the early SyntaxError "super property outside a method", a SuperCall outside a derived class
  constructor is "super call outside a derived class constructor". The refusal `super is not
  supported before slice 8` is gone; `super` in an arrow function inside a method and `super`
  in eval code run since `story:derived-classes-and-super-call`
  (`story:super-property-and-super-syntax`).
- `new.target` parses and runs in functions, arrow functions, generators, `async` functions
  and direct eval code (`story:new-target-meta-property`).
- `WeakMap` and `WeakSet` (`#sec-weakmap-objects`, `#sec-weakset-objects`), a story of the ninth
  slice: the constructors with their adders `set` and `add` (the loop of `Map` and `Set`, a step
  per entry), `WeakMap.prototype.delete`, `get`, `has`, `set`, `getOrInsert` and
  `getOrInsertComputed`, `WeakSet.prototype.add`, `delete` and `has`, and their
  `@@toStringTag`. A key is an object or a Symbol that CanBeHeldWeakly (`#sec-canbeheldweakly`):
  a Symbol of `Symbol.for` is refused with a `TypeError` by `set`, `add` and `getOrInsert*`, a
  well-known Symbol is accepted. The table is the keyed hash map of `heap/map.rs` with the
  heap's hasher, each growth charged before it and credited when the object is freed; a rehash
  of the table in place, once deleted entries used up its room, is charged nothing; the box of
  the kind is charged with the object. The collector holds the entries weakly by linear
  ephemeron marking: a WeakMap's trace reports the value of an entry whose key is marked and
  puts any other entry on a pending list headed at its key's slot, which the mark phase empties
  when the key is marked; after marking, every marked weak table drops its entries whose key is
  not marked, so a key reachable only through the values of such entries is freed with them,
  in one collection (`story:weak-map-and-weak-set`).
- The set methods of `Set.prototype`, a story of the ninth slice: `union`, `intersection`,
  `difference`, `symmetricDifference`, `isSubsetOf`, `isSupersetOf` and `isDisjointFrom`, with
  GetSetRecord over a set-like (its `size`, `has` and `keys`). Each picks the side it iterates
  by the clause's size comparison, walks `this` with a cursor of its table (an entry a `has`
  callback deletes before the walk reaches it is skipped, one it adds is visited), closes the
  set-like's iterator where the clause closes it, and answers a new plain `Set` of the current
  realm (no species). One step per entry of `this` visited and per key read from the set-like,
  the result's table charged to the memory budget, every callback counted against the depth
  bounds. The own keys of `%Set.prototype%` stand in the order of the clauses
  (`story:set-methods`).

- Class declarations and class expressions without `extends`, three stories of the eighth
  slice (`#sec-class-definitions`, `#sec-runtime-semantics-classdefinitionevaluation`). The
  parser reads a class where a declaration stands and as an expression, with methods, getters,
  setters, generator, async and async generator methods, `static` or not, with literal, string,
  number or computed keys, and empty elements; a class is strict code from `class` to its `}`.
  Its early errors are answered: a second `constructor`, a `constructor` that is a special
  method, a `static` method named `prototype`, a reserved or restricted class name, the strict
  rules in its methods, and the redeclaration of its name in a block, a `switch` and a script
  (`story:class-syntax-and-early-errors`). A class runs: the class scope with its own name
  uninitialized and immutable while the computed keys run, the prototype with
  `%Object.prototype%` as [[Prototype]], the constructor F made from the constructor's template
  (or the default base constructor) with the prototype as [[HomeObject]] and its name at
  creation, `prototype` (not writable, not enumerable, not configurable) and `constructor`,
  then the methods, getters and setters in source order, non-enumerable, on the prototype or,
  for a static one, on F; a computed key is converted by ToPropertyKey once, and a static
  element keyed `prototype` throws a `TypeError`. A class constructor called without `new`
  throws a `TypeError` of its own realm; `new` makes `this` from NewTarget (through a bound
  function too). A class at the top of a script binds in the declarative record of the global
  environment; in a block and in eval code it binds lexically. The computed keys of a class in
  non-strict code run as strict mode code (`#sec-strict-mode-code`): an assignment to an
  undeclared name throws a `ReferenceError`, a write to a frozen property and `delete` of a
  non-configurable one throw a `TypeError`, a direct `eval` there keeps its `var` to itself,
  and a class, function or arrow function made there is strict; the code around the class, its
  `catch` and `finally`, and a frame resumed after a `yield` in a key keep their own
  strictness. An anonymous class under a computed key of an object literal takes the key's
  name before its elements are defined, so a static `name` method wins and `Reflect.ownKeys`
  lists `length`, `name`, `prototype` first. `Function.prototype.toString` of a class gives
  its source text from `class` to `}`, of a method its source text without a leading `static`.
  The compiler emits thirteen instructions, `ClassPrototype`, `MakeClassConstructor`,
  `DefineClassMethod`, `DefineClassGetter`, `DefineClassSetter`, their three computed forms,
  `StoreInitializer`, `MakeMethod`, `InitInstance`, `SetStrict` and `SetClassName`; a class
  constructor carries a box of its kind (`ConstructorKind::Base`) and its instance
  initializer, charged with F. The refusal `class is not supported before slice 8` is gone
  (`story:class-definition-evaluation`).
- The parser reads every other element of a class and holds it: fields, public and private,
  static or not, with or without an initializer, ending at `;`, before `}` or where a line
  terminator lets a semicolon be inserted, with `static`, `get`, `set` and `async` as field
  names; private methods and accessors (`#m() {}`, `get #x() {}`, `static async *#m() {}`);
  static blocks; the private name token (`#` and an identifier name, escapes included); the
  member forms `a.#x` and `a?.#x` and `#x in a`, whose private name stands only directly
  before `in` where a relational expression may start. The tree holds the functions of the
  elements: one `FieldInitializer` per run of consecutive static fields, one for the instance
  elements of a class with a field or a private method that is not static, one `StaticBlock`
  per static block. Their early errors are answered: a field named `constructor`, a static
  field named `prototype` or `constructor`, `#constructor`, a private name declared twice but
  for a getter and setter pair of the same placement, `arguments` in a field initializer or a
  static block (arrow functions in them included), a SuperCall there, `await` as an identifier
  and `return` in a static block (a class nested in it included), a YieldExpression or an
  AwaitExpression in a field initializer (refused at its token, a stated difference from the
  pinned draft: no runtime can run one in an initializer's own function), the var and lexical
  names of a static block, AllPrivateIdentifiersValid in a script, a function body, `Function`
  code, eval code and a class body (a class's heritage excepted), `delete` of a private
  reference, and a private name in an object literal or after `super.`. A source that has
  such an element and no early error answers its hold: `class field`, `private method`,
  `private field`, `private name in` or `class static block is not supported before slice 8`;
  a heritage answers `class heritage is not supported before slice 8`. The refusal `private
  name is not supported before slice 8` of the lexer is gone
  (`story:class-element-syntax-and-early-errors`).

- The seven traps of shape of Proxy exotic objects: `getPrototypeOf`, `setPrototypeOf`,
  `isExtensible`, `preventExtensions`, `getOwnPropertyDescriptor`, `defineProperty` and
  `ownKeys` (`#sec-proxy-object-internal-methods-and-internal-slots`, 10.5.1 to 10.5.6 and
  10.5.11). Each is called with the clause's arguments and its answer is checked against the
  target by the 21 invariants of those clauses; the target is read only at the steps of the
  clause and only under their conditions. A broken invariant throws a `TypeError` that names
  the trap, the key and the invariant's number (`I1` to `I21`). The answer of `ownKeys` is
  made a list by CreateListFromArrayLike with a step per element, each check of the clause
  spends a step per key, and the map of the answer's keys and the list of the target's
  non-configurable keys are charged to the memory budget before they are made: a trap that
  answers an array-like of length 2^32 - 1 ends at the step budget or the memory budget. A
  trap runs code and the collector may run inside it, so every value used after a trap is kept
  until its last use (`JSON.stringify` and the reviver walk of `JSON.parse`, `Object.keys`,
  `values` and `entries`, `for`-`in`, OrdinaryHasInstance and
  `Object.prototype.isPrototypeOf`); a trap's arguments are released when it returns, and no
  internal method of a Proxy keeps more than 10 values outside a charged room.
  `for`-`in` over an object whose prototype chain has a Proxy reads whether a key is still a
  property with [[GetOwnProperty]] along the chain its enumeration walked: it calls no `has`
  trap, a `getPrototypeOf` trap is called once per object, and the keys of the prototype such
  a trap answered are visited. A chain of ordinary objects costs the steps it cost before
  (`story:proxy-descriptor-prototype-and-extensibility-traps`).

- Public class fields, instance and static (`#sec-class-definitions`,
  `#sec-runtime-semantics-classfielddefinitionevaluation`, `#sec-definefield`): a computed field
  key runs once, when the class is defined, in source order with the keys of the methods, is
  converted by ToPropertyKey there and kept in a hidden binding of the class scope; each
  construction defines the instance fields in source order on the new object before the
  constructor's body runs, each initializer evaluated (or `undefined`) with the instance as
  `this` and `new.target` undefined, by CreateDataPropertyOrThrow, so a field over a prototype
  accessor is an own data property and a non-extensible object or a non-configurable property
  throws a `TypeError`; the static fields are defined on the class in source order after every
  method, each run of them a function called with the class as `this`; `super.x` in an
  initializer reads through the prototype (or the class, for a static field); an anonymous
  function or class takes the field's name. The initializers run as frames of the run loop
  (`InitInstance`, `Call(0)`), so the step budget, the interrupt and the frame depth reach
  them. No instruction is added. The refusal `class field is not supported before slice 8` is
  gone. A direct `eval` in a field initializer (an arrow in one too) runs since
  `story:eval-in-class-field-initializers`; an indirect `eval` there ran before it
  (`story:public-class-fields`).

- Derived classes and `super(...)` (`#sec-runtime-semantics-classdefinitionevaluation`,
  `#sec-super-keyword-runtime-semantics-evaluation`,
  `#sec-ecmascript-function-objects-construct-argumentslist-newtarget`): `class C extends H`
  in declarations and expressions, with `H` a constructor or `null`. The heritage sets both
  prototype chains (constructor and prototype); `extends null` makes a prototype without a
  parent, and a non-constructor heritage or a `prototype` that is neither an object nor `null`
  throws a `TypeError`. A derived constructor's `this` is a hidden binding of its function
  scope, uninitialized until `super(...)` returns: a read before throws a `ReferenceError`, a
  second `super(...)` throws a `ReferenceError` after the parent ran. `super(...)` works in the
  constructor, in its parameters, in arrow functions within it and in direct eval code in it.
  The derived return rule (an object, `undefined` with `this` bound, else a `TypeError`, or a
  `ReferenceError` when `this` is unbound) throws its errors in the caller's realm, for a frame
  of the running loop and for a [[Construct]] from Rust (a bound function,
  `Reflect.construct`, the host). The default derived constructor passes its arguments to the
  parent without an iterator, a step per argument. A chain of 1,000 derived classes runs one
  frame per level and no re-entry. The fields of a derived class are defined when `super(...)`
  returns. `super` in an arrow within a method and `super.x` in direct eval code in a method
  now run. An arrow inside a derived constructor keeps the constructor's `this` binding in the
  function environment whether or not it reads `this` (184 bytes more per kept construction,
  measured over 100 instances). The compiler emits `ClassHeritage`, `GetSuperConstructor`,
  `SuperCall`, `SuperCallSpread`, `SuperCallKept`, `BindThis`, `BindThisEnv`, `BindThisName`,
  `KeepThis`, `KeepThisEnv` and `UninitializeEnv`. The refusal `class heritage is not
  supported before slice 8` is gone (`story:derived-classes-and-super-call`).

- `eval` in a class field initializer (`#sec-performeval`,
  `#sec-static-semantics-containsarguments`): a direct eval whose GetThisEnvironment is a
  field initializer's (an instance or a static field, or an arrow function in one) runs with
  inFunction and inMethod set, inDerivedConstructor clear and inClassFieldInitializer set,
  read from the template kind `FieldInitializer`: `new.target` in the eval code is
  `undefined`, `super.x` reads through the initializer's home object, `super()` is a
  `SyntaxError` (in a derived class too), `this` is the instance (the class in a static
  field), a `var` stays in the eval's own record, and ContainsArguments of the eval code
  (`arguments` outside every function that is not an arrow function) is the `SyntaxError`
  `arguments in eval code in a class field initializer`, answered before any other early
  error and before a held refusal of the eval code. An indirect eval there has every flag
  clear. The refusal `eval in a class field initializer is not supported before slice 8` is
  gone (`story:eval-in-class-field-initializers`).

- Private methods and accessors run (`#sec-private-names`,
  `#sec-privateelement-specification-type`): each evaluation of a class makes one Private Name
  per private identifier (a heap record of its own, its description the identifier with its
  `#`), held by the class's private record, a lexical scope pushed after the heritage. An
  object holds its private elements in a list of its own, charged to the memory budget before
  it grows: a box of 24 bytes and 48 bytes per element, reserved once per class level for
  exactly the elements that level adds (a getter and a setter of one name are one element), so
  an instance of a class with one private method costs 72 bytes over a plain instance, with 4
  methods 216, with 17 methods 840
  (`private_methods::an_instance_pays_for_the_room_of_its_list`). The instance's private
  methods and accessors are added by the class's instance initializer before any other
  element, the static ones to the constructor before the first static element runs
  (PrivateMethodOrAccessorAdd); an object a base constructor returns gets them too, and a
  second add of the same name is a `TypeError`. `o.#m`, `o.#m()` with `o` as `this`,
  `o?.#m()`, and every assignment form on a private reference (plain, compound, logical,
  update, destructuring and the `for`-`in`/`of` head) run PrivateGet and PrivateSet, which
  throw a `TypeError` for a missing element, a primitive, a write to a method and a read or
  write of an accessor that lacks that half. A find spends a step per comparison past the
  eighth entry, so a construction that adds n private elements of one class level spends
  (n - 9)(n - 8)/2 steps on its adds for n over 9 and none below. Private names are not
  visible to any listing of the language or of the host interface; the collector frees a
  Private Name that nothing holds. One class holds at most 32,768 private methods with names
  of their own (the 65,536 slots of its private record); past it the class is the
  `SyntaxError` `more private record slots in one class than the bytecode can number`. Direct
  eval code reads the private names of the classes around the call
  (`story:private-names-in-eval-code`); a name no enclosing class declares, an indirect `eval`
  and `Function` keep the early error `private name #x is not declared in an enclosing
  class`. The hold `private method is not supported before slice 8` is gone
  (`story:private-names-and-private-methods`).

- Host object overrides, a story of the ninth slice: a host object may carry an override
  table, `Overrides<H>`, with one optional function per essential internal method. An
  override's answer, and an answer of the object's record where the table leaves an override
  out, is checked against the invariants of ECMA-262 6.1.7.3, read as facts of the object's
  own earlier answers; a broken invariant ends the run in `Terminated(EngineFault)`. "Host
  interface" below names the surface and the one breaking change, `HostObjectSpec`
  (`story:host-object-overrides`).

- Class static blocks (`#sec-class-definitions`, ClassStaticBlock;
  `#sec-runtime-semantics-classstaticblockdefinitionevaluation`): each block is a function of its
  own, made as a method with home object F and called with `this` F at its place among the static
  elements, in source order with the runs of static fields, after every method and computed key.
  The block has a `var` scope of its own (its `var`, `let`, `const` and function declarations are
  not visible outside it or in the next block), `new.target` is `undefined`, `super.x` reads
  through F, `await` is reserved in it and is a binding name in a function inside it; a throw
  from a block ends the class's definition with the class's own outer binding uninitialized. A
  direct `eval` in a block runs with inFunction and inMethod set and inClassFieldInitializer and
  inDerivedConstructor clear: `eval("arguments")` is the block's own arguments object (made only
  when the block's code has a direct `eval`), `super()` in the eval code is a `SyntaxError`. The
  block runs as a frame of the run loop (`Call(0)`), so the step budget, the interrupt and the
  frame depth reach it. No instruction is added. The refusal `class static block is not supported
  before slice 8` is gone (`story:class-static-blocks`).

- `Map.prototype.getOrInsert`, `Map.prototype.getOrInsertComputed` and `Map.groupBy`, a story
  of the ninth slice (`story:map-upsert-and-group-by`), the group `builtins/map/upsert.rs`.
  `getOrInsert` answers the value of a key the Map holds and appends the entry otherwise;
  `getOrInsertComputed` checks that its callback is callable before the lookup, calls it only
  for a missing key, with the key after CanonicalizeKeyedCollectionKey (`+0` for `-0`), and
  stores its answer with one insertion of the entry table, so a key the callback set keeps its
  place and takes the answer, with no second entry. A present key whose value is `undefined`
  is found by both. `Map.groupBy` runs the loop of GroupBy that `Object.groupBy` runs, now with
  the keyCoercion collection beside property: keys compared by SameValueZero (`-0` and `+0` one
  group, every NaN one group, objects by identity), the result Map made and kept before the
  first element is read, each group's Array stored in its table when its key first appears.
  One step per element before the callback; the table and each group's Array charged to the
  memory budget (a run with one growing group and a run with a new group per element both end
  at the budget; that the table is charged before it grows is held by reading
  `object/keyed_entries.rs`, not by a test); the callbacks and `next` counted against the
  depth bounds; an abrupt callback closes the iterator. The messages of the shared steps name
  the method (`Map.groupBy called on undefined or null`, `Map.groupBy: the callback is not a
  function`); those of `Object.groupBy` read as before. 15 tests in
  `tests/builtins_map_upsert.rs` (14 with `collect-every-safe-point`).

- Private fields and `#x in` run (`#sec-privatefieldadd`,
  `#sec-relational-operators-runtime-semantics-evaluation`). A private field is added by the
  class's instance initializer after the private methods and accessors, in source order with
  the public fields, and a static one to the constructor in its run of static elements; an
  object a base constructor returns gets the fields too, a second add of the same name is a
  `TypeError`, and the add does not read [[Extensible]], so a frozen or non-extensible object
  gets them. `o.#x`, `o?.#x` and every assignment form on a private field (plain, compound,
  logical with its short circuit, update, destructuring and the `for`-`in`/`of` head) run
  PrivateGet and PrivateSet. `#x in o` throws a `TypeError` when `o` is not an object and
  answers whether `o` has the element, for fields, methods and accessors alike, with no trap of
  a Proxy called. A class level reserves room for its private methods and private fields
  together, once. The holds `private field is not supported before slice 8` and
  `private name in is not supported before slice 8` are gone: no construct is held any more
  (`story:private-fields-and-private-in`).

- HostEnsureCanAddPrivateElement, a story of the eighth slice: before a private field, a
  private method or a private accessor is added to a host object with an override table, the
  engine asks the host's hook `host_ensure_can_add_private_element`, once per element (a
  getter and a setter of one name are one element). A `Throw` from the hook is the add's
  throw, and the element is not added. Every other object calls no hook. "Host interface"
  below has HOST-119 and HOST-223 (`story:host-ensure-can-add-private-element`).

- Private names in direct eval code, a story of the eighth slice: direct `eval` code reads,
  writes, calls and tests (`#x in o`) the private names of every class around the call
  (`#sec-evaldeclarationinstantiation`, privateIdentifiers and AllPrivateIdentifiersValid,
  with the caller's PrivateEnvironment that PerformEval passes). `swell_syntax::EvalContext`
  gains a lifetime and the field `EvalContext::private_names` (the texts the parse takes as
  declared), `parse_eval` and `parse_eval_with` take `impl Into<EvalContext<'a>>`, and
  `swell_compiler::compile_eval_with` gains `private_names: &[(&str, u32, u32)]` (text, hops
  from the caller's environment, slot). A direct `eval` whose String holds no `#` code unit
  costs what it cost before: it does not walk the caller's records for private names. One
  whose String holds a `#` anywhere (also only in a string literal or a comment) spends a
  step per record of the caller's chain and, in a record whose slots are named, a step per
  slot and per text compared past the first 8; `eval("'#'")` in a non-strict function of
  1,000 `var`s spends 995 steps more than `eval("1")` there
  (`story:private-names-in-eval-code`).
- The Module goal in `swell-syntax`, the first story of the eleventh slice
  (`story:module-syntax-and-early-errors`). `parse_module` and `parse_module_with` parse a
  `Module`: strict code with import and export declarations of every form (default,
  namespace, named and side-effect imports, `with` attributes, string export names, `export
  default`, `export { a as b }`, `export * from`, `export * as ns from`), the lists of
  ParseModule (module requests, each once and with its attributes sorted by key; import
  entries; local, indirect and star export entries), the flag for a top-level `await`, and
  the module early errors. In a module `<!--` and `-->` are no comment. An import or export
  declaration in a Script is a `SyntaxError` of the grammar, where it was a refusal (two
  cases of `test/language/global-code/` pass by it). A namespace import,
  `export * as` and a top-level `await` are held until their stories (`HOLDS`); `import()`
  and `import.meta` stay refused. Nothing compiles or runs a module yet.
- `import(...)` and `import.meta` are parsed whole (`story:import-call-and-import-meta-syntax`):
  `swell_syntax::ast::Expr::ImportCall` with its specifier and its optional second argument,
  and `Expr::ImportMeta`. Their errors are answered: no argument, a spread argument or a
  third argument in an ImportCall, `new import(...)`, `import` or `meta` written with an
  escape, `import.meta` outside the Module goal (a Script, eval code, the parameters and
  the body of a `Function`), and either as a target of an assignment, an update, a
  for-in/of head or a destructuring pattern. Both are held until the stories that run them
  (`HOLDS` gains `dynamic import` and `import.meta`), so a source with an error beside one
  of them answers that error, where it answered the refusal. By it the 152 cases of the
  story's list pass in their 291 runs, 130 of the cases anew (the story's part run). One
  level of a nest of `import(` counts as 7 levels of `parser_nesting`, a level of a call
  as 6.
- `swell-compiler` compiles a module (`story:module-code-compiles`): `compile_module` and
  `compile_module_with` (charged to a ledger as `compile_script_with` is) turn a
  `swell_syntax::Module` into a `Code` whose new field `module` (`ModuleCode`) holds the
  layout of the module environment (one slot per top-level name: the import bindings first,
  then the `var` names in the order of their first declaration, then the lexically declared
  names in source order, a function declaration and `*default*` among them at their place;
  each slot with its kind `ModuleSlot`), the module requests, the slot each import entry
  fills and each local export names, the indirect and star exports, the functions
  InitializeEnvironment instantiates, and `async_slot` ([[HasTLA]], `None` for every module
  until top-level `await` is compiled). Every top-level name of a module resolves to its slot
  of the module environment, never to the global object; a read of an import is checked, and
  an assignment to an import binding compiles to the `TypeError` of a `const` binding, thrown
  after the right-hand side is evaluated; `this` at the top level compiles to `undefined`;
  `export default` of an expression stores into `*default*`, and a nameless default function,
  generator, async function or class, and an anonymous function definition exported by
  default, are named `default`. Import and `export ... from` declarations compile to nothing.
  The disassembly of a module starts with `module locals <n> strict tla -` and one line per
  slot (`slot <i> <kind> "<name>"` and the mark `plain`, `lexical` or `const`), request and
  entry. No case of test262 moves: a module runs from
  `story:module-records-loading-and-module-runs` and `story:module-linking-and-evaluation` on.
- `swell-test262` runs a case with the flag `module`
  (`story:module-records-loading-and-module-runs`): the case is parsed by `parse_module` and
  judged on its parse when its `negative` is a parse error (a refusal of a held construct
  does not pass one); otherwise its graph is loaded through the runner's loader, which
  resolves `./` and `../` against the referring module's file inside the case's directory,
  keeps one module for each path and finishes every load inside the hook. The 193 cases of
  the story's list, module cases with a parse negative, pass.
- `swell-test262` runs a module case to its end (`story:module-linking-and-evaluation`):
  after the load the graph is linked and evaluated, the microtask checkpoint runs, and the
  case is judged on the promise of the evaluation. A `resolution` negative is judged at the
  load's rejection or at the throw of the link, by the error's name; a `runtime` negative on
  a rejected promise, and a fulfilled promise fails it; a case with the flag `async` is
  judged as a script's asynchronous case is. The 121 cases of the story's list pass: module
  code without a top-level `await`, a namespace, `import.meta`, `import()` or a JSON module.
- Module namespace objects (`#sec-module-namespace-exotic-objects`,
  `story:module-namespace-objects`): `import * as ns from`, `import a, * as ns from` and
  `export * as ns from` parse and run, and the parser no longer holds `namespace import`.
  GetModuleNamespace makes one object per module, kept in the module record's
  [[Namespace]]; the record keeps the object alive and the object its module. [[Exports]]
  is sorted by code units, and each export's resolution is kept with its name, so a read
  looks the name up by binary search and reads the binding from the module's environment
  at each access; a binding that is not initialised throws a `ReferenceError`. The object
  has a null prototype, is not extensible, and has one own Symbol property,
  `%Symbol.toStringTag%` with the value `"Module"`; its own keys are the exports in that
  order, an index-like name not moved to the front, then the symbol. [[Set]],
  [[DefineOwnProperty]] that would change an export, and [[Delete]] of an export answer
  false. The list and the object's box are charged to the memory budget, the sort spends n
  steps a pass, [[OwnPropertyKeys]] one step for each export and a lookup one for each
  probe. A module record grows from 192 to 208 bytes. The 71 cases of the story's list
  pass.
- `import.meta` in module code (`#sec-meta-properties-runtime-semantics-evaluation`,
  `story:import-meta`): the parser no longer holds `import.meta`. In a Script, eval code
  and a `Function` body it stays the early error "import.meta outside a module". The compiler
  emits the instruction `ImportMeta` (no operand; `Instruction` stays 12 bytes). The first
  evaluation in a module makes an object with a null prototype, asks the host for its
  properties and lets the host finish it; the object is kept in the module record, and
  every later evaluation in that module answers it and calls no hook. Nothing is kept
  unless the whole sequence ended: a `Throw` of the properties hook, a budget or an
  interrupt at any step, also an interrupt set inside either hook, leaves the module
  without an object, and the next evaluation calls both hooks again. A module record grows
  to 224 bytes. The 6 cases of the story's list pass, 5 of them anew.
- Top-level `await` and the asynchronous part of module evaluation
  (`#sec-execute-async-module`, `#sec-async-module-execution-fulfilled`,
  `#sec-async-module-execution-rejected`, `#sec-gather-available-ancestors`,
  `story:top-level-await`): the parser no longer holds `top-level await`, and
  `swell_syntax::HOLDS` keeps one line, `dynamic import`. A module whose body has an
  `await` or a `for await` at its top level ([[HasTLA]], `ModuleCode::async_slot`) is
  compiled as an `async` body and runs with a capability whose two reactions, built-in
  closures that hold the module, are attached before the body runs; a replaced
  `Promise.prototype.then` reaches none of them. A module that has top-level `await` or
  waits for one reads `EvaluatingAsync` after `evaluate_module` and `Evaluated` after the
  checkpoint that settles it; the graph's promise settles from that job. Ancestors run in
  [[AsyncEvaluationOrder]]; a rejection reaches every ancestor with the same error, and a
  later `evaluate_module` answers it. The walk spends one step for each parent visited, for
  each comparison of its sort and for each module rejected. A termination that cuts a
  resumed body or a settling job leaves the modules not yet run at `EvaluatingAsync` and
  their promises pending, and no later checkpoint runs them; a resumption refused at the
  re-entry bound ends its job with a `RangeError` that `host_clean_up_after_job` gets. A
  module record grows to 280 bytes. The story's list has 240 cases.
- JSON modules (`#sec-parse-json-module`, `story:json-modules`): `parse_json_module` makes
  a JSON module of a text, a module record of the synthetic kind, `New`, with no request
  and no [[HostDefined]], whose one export `default` is the value ParseJSON makes of the
  text, as `JSON.parse` without a reviver makes it, with its charges (a step per code unit
  and per value, every value and open entry to the memory budget; for a UTF-8 text the
  copy is charged before the steps). No script code runs. A text that is not JSON throws a
  `SyntaxError` of the realm given, at the code unit where `JSON.parse` throws, with the
  message `JSON module: the text is not JSON at code unit N`. A request asks for a JSON
  module by the import attribute `type: "json"`, which reaches the load hook of a host
  whose `SUPPORTED_IMPORT_ATTRIBUTES` names `type`; one specifier with and without the
  attribute is two requests and two modules. Linking makes the module's environment once
  and the module `Linked`; evaluation sets `default` and makes it `Evaluated`; a named
  import of a JSON module is a `SyntaxError` of `link`. A `link` that ends in `Terminated`
  sets a JSON module it made `Linked` back to `Unlinked` with the rest of the graph, and
  the module keeps its environment; after a `link` that throws it stays `Linked`. The
  test262 runner finishes a request with `type: "json"` with `parse_json_module` of the
  file, one with another `type` with a thrown `TypeError`, and one without it with the file
  parsed as source text, one module per path and kind. A module record grows to 296 bytes.
  The story's list has 10 cases.
- The ESS conformance target runs the module commands of the model over the Rust interface
  (`story:ess-target-module-commands`, `conformance/ess/src/target.rs`): `ParseModule`,
  `LoadRequestedModules`, `FinishLoadingImportedModule`, `LinkModule` and `EvaluateModule`,
  and the awaited `HostLoadImportedModule` and `AsyncModuleExecutionSettled`. `task
  conform-engine` reads `60 scenarios: 24 passed, 0 failed, 0 error, 36 unsupported` (18
  and 42 before); its floor is 24 passed and `ESS_UNSUPPORTED_MAX` is 36, and the step
  checks a third planted defect, a target whose link does nothing
  (`a_target_whose_link_does_nothing_fails_a_scenario`). Of the 36, 27 are synthesized
  module scenarios that parse in a realm of another agent, which the interface refuses
  (HOST-31) and the model does not state. A handle the scenario holds, named with another
  agent, is unsupported for a module and a load as for a script (HOST-153); a faulted
  agent answers `faulted` first; the conformance host names the import attribute `type`.
  No scenario of the suite runs the load hook or the finish of a load: unit tests of the
  target hold them, and the await of the settle makes a checkpoint of its own, since the
  authored scenario states none.
- The emulated host of the tests loads modules from memory
  (`story:module-determinism-and-emulated-loading`, `crates/swell/tests/emulated_host.rs`):
  a map from specifier to source, parsed on the hook's context and finished inside the
  hook, one module per specifier for the life of the host. A cycle, a module that imports
  itself and two importers of one module load, link and evaluate with each body run once;
  a second root gets the module an earlier load parsed. A specifier the map lacks is
  finished with a `TypeError` the host makes, a source that does not parse with its
  `SyntaxError`, and the graph's promise rejects. The host keeps the modules its hook
  parsed as handles and reads one before it answers with it (HOST-196).
- `import()` (`#sec-import-call-runtime-semantics-evaluation`,
  `#sec-ContinueDynamicImport`), a story of the eleventh slice (`story:dynamic-import`):
  the parser no longer holds the ImportCall (`swell_syntax::HOLDS` is empty), the compiler
  emits one instruction, `ImportCall`, and the interpreter runs EvaluateImportCall: a
  pending promise of the intrinsic %Promise% made with no call, and the specifier's
  `ToString` and every error of reading the options a rejection. An options value that is
  not an object, a `with` value that is not an object and an attribute value that is not a
  String reject with a `TypeError`, and so does an attribute key the host does not list in
  `SUPPORTED_IMPORT_ATTRIBUTES`, with no hook call (the draft; a static request with such
  a key is a `SyntaxError`, HOST-58). The load hook gets a request whose `is_dynamic()` is
  true and whose `host_defined()` is `None`. Its referrer is the active script or module:
  GetActiveScriptOrModule over the frames, where eval code and a `Function` body take the
  script or module that was active when they were made, then the ScriptOrModule of the
  running promise job, which is the one active when the job was queued; with none, the
  current realm. The requests of an `import()` are kept in the [[LoadedModules]] of their
  referrer: the realm's, the script's or the module's past its static requests, a list
  that goes with its script or module and gives its bytes back. A second `import()` of one
  request from one referrer gets the same module with no hook call, and a finish with
  another module answers `ModuleMismatch` (HOST-63). A finish loads the module's graph,
  links and evaluates it and settles the promise with the namespace through the steps of
  a promise resolve function, so a namespace that exports `then` settles through it; a
  load, link or evaluation error rejects it, and a request the host keeps leaves the
  promise pending. A request with `type: "json"` takes only a JSON module, as a static
  one (HOST-64). A script record is 80 bytes, 8 more than before, for the pointer of its
  list. The test262 runner resolves a request of a script or of a realm against the
  case's path, and its clock answers 0 at the first read of a run and 1 ms more at every
  read after, so a case that waits for the clock ends and the lines the runner prints do
  not depend on when it runs. Not held by a test: the sorting of several attributes of
  one `import()`. The story's list has 485 cases.
- `swell --module <file>`, a story of the eleventh slice (`story:cli-module-loader`): the
  shell runs a module file and its static imports from disk. Its load hook resolves a `./`
  or `../` specifier against the directory of the importing module's file, whose canonical
  path is the module's [[HostDefined]], loads each file once a run (a cycle, two spellings
  of one path and a symbolic link give one module) and finishes every static load inside
  the hook; top-level `await` runs through the checkpoint after the evaluation, and an
  evaluation still pending after it exits 1 with "swell: the module's evaluation did not
  settle". An `import()` without an attribute stays pending; one with an attribute rejects
  with a `TypeError`; a static import with an attribute is refused with a `SyntaxError`
  (the shell lists no supported attribute). The loader opens only a regular file: a FIFO,
  a device or a directory an import names is refused with the `TypeError` "cannot load
  "<specifier>": not a regular file", and nothing of it is read. The length of an imported
  file is charged to the memory budget before it is read: a file longer than the budget
  has left ends the run with `Terminated(MemoryBudget)`, exit 4, unread. The read stops
  one byte past that length, and a file that holds more than its length says (a file under
  `/proc`, one that grew after its length was read) is refused with the `TypeError` "the
  file is longer than its length says", nothing of it parsed. Exit statuses: a file an
  import names that cannot be loaded (another specifier, a specifier that is not
  well-formed Unicode, a missing or unreadable file, one that is not a regular file,
  longer than its length says or not UTF-8) rejects with a `TypeError` and the run exits
  1; one that does not parse rejects with its first `SyntaxError` and exits 1; a budget
  that ends its load gives that budget's status. Status 5 is that of an uncaught
  `RangeError` or `SyntaxError` that ends the run and whose message is a limit's:
  `frame_depth` or `reentry_depth` exceeded, or the parse error of `parser_nesting`, now
  also from an imported file or `eval` code (an uncaught nesting error of `eval` exited 1
  before); the shell has no other mark of a limit's error, so a script that throws those
  words gets 5 too. A promise job that throws ends no run and changes no status. Statuses
  2 and 64 are of the file the command line names. `--module` with `-e` or a second file
  is a usage error, exit 64. The page `website/docs/embedding.md` carries the statuses.
- `swell_num::bigint`, the signed integer of any length on which the BigInt stories of the
  twelfth slice compute (`story:swell-num-bigint-core`): a sign on the magnitude of slice 4
  (64-bit limbs, `u128` intermediates), addition, subtraction, schoolbook and Karatsuba
  multiplication (from `KARATSUBA_THRESHOLD`, 24 limbs, the length at which Karatsuba's count
  of limb operations first falls below schoolbook's), division by Knuth's algorithm D, the text
  in every radix from 2 to 36 both ways (divide and conquer from 24 chunks of digits),
  `StringToBigInt` and the value of a BigInt literal, each read in two calls (a scan that
  allocates nothing, and the value of its significant digits), the Number of a BigInt rounded
  to nearest, `NumberToBigInt` and the exact comparison with a Number. Every buffer is
  reserved first and a refusal is a value (`Alloc`); every operation takes a counter of its
  limb operations and of the limbs it holds at once, and has a cost of its operands' lengths
  alone and bit bounds of its result, for the engine to charge and check before it computes.
  The engine does not use it yet, and no case of test262 moves.
- In `swell_num::bigint`, the powers, shifts and bit operations of a BigInt
  (`story:swell-num-bigint-powers-shifts-and-bits`): `pow` (a negative exponent is
  `Power::NegativeExponent`, `0n ** 0n` is `1n`, a base of 0, 1 or −1 costs one limb operation
  whatever the exponent, any other base is raised by left-to-right binary exponentiation);
  `shl` and `shr` (a negative count shifts the other way, a negative value shifted right
  rounds toward −∞); `and`, `or`, `xor` and `not` on the infinite two's complement in one pass,
  with no complemented copy of an operand; and `as_int_n` and `as_uint_n`, the arithmetic of
  `BigInt.asIntN` and `BigInt.asUintN`. Each has its cost (`pow_cost`, `shift_cost`,
  `bitwise_cost`, `as_n_cost`) and its bit bounds (`pow_bits`, `shift_bits`, `bitwise_bits`,
  `as_n_bits`). A power, a left shift and `as_uint_n` of a negative value have results far
  longer than their operands and no limit of their own: the engine compares the lower bit
  bound with its limit before it calls. A power multiplies untrimmed operands so that its
  count of limb operations equals its cost; for a base of 2 that is about twice the limbs of
  the value. The engine does not use these operations yet, and no case of test262 moves.
- BigInt values and literals, a story of the twelfth slice
  (`story:bigint-values-and-literals`). The lexer reads `1n`, `0x1Fn`, `0o17n`, `0b101n` and
  `1_000n`. The compiler keeps each literal's value once in a new constant pool
  (`Code::bigints`, `Instruction::BigInt`). When `eval` or a `Function` constructor compiles
  a literal at run time, the steps of its conversion are charged before it runs. The heap
  has a BigInt arena, which the collector traces and sweeps. These work on BigInts:
  `typeof`, `!`, `String()` and template literals; property keys (`{ 0x10n: 1 }` names
  `"16"`); `===`, `Object.is`, `switch` and unary `-`; `Map` and `Set` keys. A negation over
  `bigint_bits` throws a `RangeError`, and so does a decimal text over `string_length`. A
  literal is not limited by `bigint_bits`: its source text bounds it, and its conversion is
  paid in steps. HOST-219 has its test.
- BigInts in the relational operators and in loose equality
  (`story:bigint-comparison-and-loose-equality`): IsLessThan (`#sec-islessthan`) compares a
  BigInt with a BigInt, with a Number exactly (NaN answers undefined, so every relational
  operator answers false; -∞ and +∞ lie below and above every BigInt) and with a String
  through StringToBigInt (a String that is no `StringIntegerLiteral` answers undefined);
  IsLooselyEqual (`#sec-islooselyequal`) compares a BigInt with a String through
  StringToBigInt, with a Number by its mathematical value (NaN and ±∞ are not equal) and with
  a Boolean through ToNumber, and an Object through ToPrimitive as before. An order of two
  BigInts, or of a BigInt and a finite Number, charges a step per limb read past the first
  (against a Number the upper bound of `cmp_f64_cost`, at most 15, also when the signs or
  the bit lengths decide) before it reads them. StringToBigInt charges a step per code unit
  before it reads them, reads the form first, then checks the lower bound of the value's bit
  length against `bigint_bits` (a RangeError whose message names `bigint_bits`; the clause
  words none, decision 3 of the host interface governs), then charges the steps and the
  bytes of `from_radix_digits_cost` before it computes the value, and after it checks the
  value's exact bit length against `bigint_bits` with the same RangeError, crediting the
  temporary's charge (with `bigint_bits` 1,000 the String of 10^302, 1,004 bits, throws;
  10^301, 1,000 bits, compares). The value is a temporary of `swell-num`, not a record of
  the heap, held charged until the comparison returns. `1n == 1`, `1n == '1'` and
  `1n == true` answer true, and `1n < 2n` and `1n <= 2` no longer throw a TypeError.
- The BigInt operators (`story:bigint-arithmetic-and-bitwise-operators`): the twelve binary
  operators (`+`, `-`, `*`, `/`, `%`, `**`, `<<`, `>>`, `>>>`, `&`, `|`, `^`) through
  ApplyStringOrNumericBinaryOperator (`#sec-applystringornumericbinaryoperator`), `~`, `++`
  and `--` and the compound assignments on BigInts. A BigInt beside a Number is a TypeError
  ("Cannot mix BigInt and other types, use explicit conversions"); `+` with a String
  concatenates through ToString; `>>>` of two BigInts is a TypeError; a zero divisor and a
  negative exponent are RangeErrors. Each operation is the one of `swell_num::bigint`, and
  before it computes the engine compares the lower bound of its result's bit length with the
  host's `bigint_bits` (a RangeError above it), then charges its limb operations as steps,
  then its result and its scratch as one temporary of the memory budget, which is given back
  when the record is made; the record's exact length is compared with `bigint_bits` again, so
  with `bigint_bits` 64 `2n ** 63n + 2n ** 63n` throws and `2n ** 63n + 1n` does not. A
  reservation the allocator refuses ends the run in `Terminated(MemoryBudget)`. HOST-23 and
  HOST-24 have their tests
  (`limits_scripts::host_23_a_power_too_large_is_refused_before_computing`,
  `limits_scripts::host_24_bigint_bits_zero_allows_only_zero`); no public name of the host
  interface changes.
- `BigInt`, `BigInt.asIntN`, `BigInt.asUintN` and `BigInt.prototype` with `toLocaleString`,
  `toString`, `valueOf`, `constructor` and `@@toStringTag` (`#sec-bigint-objects`), and the
  BigInt object (`story:bigint-constructor-and-prototype`): ToObject of a BigInt makes an
  ordinary object whose [[BigIntData]] is the BigInt and whose prototype is
  `%BigInt.prototype%`, so a method called on a BigInt primitive in sloppy code,
  `Object(1n)` and a property read of a BigInt work. The constructor converts by
  ToPrimitive with hint number, then NumberToBigInt (a RangeError for a Number that is not
  integral) or ToBigInt (a TypeError for undefined, null, a Number and a Symbol, 0n or 1n
  for a Boolean, StringToBigInt for a String, a SyntaxError for a String that is no
  `StringIntegerLiteral`); called with a NewTarget it throws a TypeError, and IsConstructor
  of it is true. NumberToBigInt, StringToBigInt, `asIntN` and `asUintN` are limited by
  `bigint_bits` before they compute where the lower bound of the result's bit length is
  above it (a RangeError that names `bigint_bits`), and charge their steps and temporaries
  by the cost functions of `swell-num` before the work; StringToBigInt charges a step per
  code unit before it reads the String and reads its form first, so a String that is no
  `StringIntegerLiteral` is a SyntaxError whatever its length. `toString` takes its radix by
  SnapToInteger(radix, truncate, 2, 36) and converts in every radix in the order of
  ToString of a BigInt; `toLocaleString` is `toString` with radix 10. Six places of the
  realm (`global.BigInt`, `global.BigInt.asIntN`, `global.BigInt.asUintN`,
  `global.BigInt.prototype.toLocaleString`, `global.BigInt.prototype.toString`,
  `global.BigInt.prototype.valueOf`) are in `crates/swell/tests/fixtures/realm_places.txt`.
- `JSON.stringify` and `Number` of a BigInt (`#sec-serializejsonproperty`,
  `#sec-number-constructor-number-value`; `story:bigint-json-number-and-joined-cases`).
  SerializeJSONProperty reads the `toJSON` of a BigInt through GetV, which looks it up from
  a wrapper of the running realm and passes the BigInt as the receiver, and calls it with
  the BigInt itself as `this` (step 2); a BigInt object of any realm gives its
  [[BigIntData]] after the replacer, without calling `valueOf` or `toString` (step 4); a
  BigInt that reaches step 10 is the TypeError "Do not know how to serialize a BigInt" of
  the realm of the `JSON.stringify` that runs, thrown before a later member is read.
  `Number ( value )` gives the Number nearest to a BigInt, ties to even, and ±Infinity from
  ±(2^1024 − 2^970) on (`swell_num::bigint::BigInt::to_f64`), a step per limb read charged
  before the limbs are read; `new Number(1n)` keeps that Number. The joined cases of slice
  12, a BigInt object or an object whose `valueOf` answers a BigInt given to an operator,
  are held by tests. With this story no script with a BigInt ends in
  `Terminated(EngineFault)` for a part of the slice that is not built.

- `swell-syntax` parses the `using` and `await using` declarations
  (`#sec-let-and-const-declarations`, `#sec-for-in-and-for-of-statements`,
  `story:using-declarations-syntax-and-early-errors`): the statement-list item, the head of a
  `for` and of a for-of or for-await-of, each early error with a message of its own. The
  construct is held (`using declaration is not supported before slice 15`, `await using
  declaration is not supported before slice 15`) until the run stories lift it (both are
  lifted, see `story:using-declarations-run` and `story:await-using-declarations-run`
  below). `DeclKind` gains
  `Using` and `AwaitUsing`. No public name of the host interface changes.
- `swell-num` gains `float16` (`f64_to_f16_bits`, `f16_bits_to_f64`, `f16round`: binary16 with
  one rounding, ties to even, the canonical quiet NaN `0x7e00`) and `element` (`ElementType` and
  the pure codecs of the twelve typed array element types in either byte order).
  `Math.f16round` is added to the realm (`story:float16-and-element-codecs`).
- Script source accepts HTML-like comments (`<!--` anywhere, `-->` at a line start); Module
  source does not (`#sec-html-like-comments`, `story:annexb-html-like-comments`).
- The initializer of a for-in head (`for (var a = init in obj)`) and a call as an assignment
  target (`f() = 1`, a `ReferenceError` when it runs) in non-strict code
  (`#sec-initializers-in-forin-statement-heads`,
  `#sec-runtime-errors-for-function-call-assignment-targets`,
  `story:annexb-for-in-initializer-and-call-targets`). `swell-compiler` gains
  `Instruction::ThrowReferenceError(u32)`, the syntax tree `ForInTarget::VarInit`.
- A function declaration as the clause of an `if` and after a label, in non-strict code:
  `if (c) function f() {}` and `L: function f() {}` are no syntax errors
  (`#sec-functiondeclarations-in-ifstatement-statement-clauses`,
  `#sec-labelled-function-declarations`, `story:annexb-if-and-labelled-functions`).
- `Object.prototype.__proto__` (accessor), `__defineGetter__`, `__defineSetter__`,
  `__lookupGetter__` and `__lookupSetter__` (`story:annexb-object-proto-and-accessors`).
- `Date.prototype.getYear`, `setYear` and `toGMTString`; `toGMTString` is the function object
  of `toUTCString` (`story:annexb-date-methods`).
- `String.prototype.anchor`, `big`, `blink`, `bold`, `fixed`, `fontcolor`, `fontsize`,
  `italics`, `link`, `small`, `strike`, `sub`, `sup`, `substr`, `trimLeft` (the function of
  `trimStart`) and `trimRight` (the function of `trimEnd`), and the global functions `escape`
  and `unescape` (ECMA-262 Annex B.2.1 and B.2.2,
  `story:annexb-string-and-escape-functions`).
- `RegExp.prototype.compile` (ECMA-262 Annex B.2.4.1): a `TypeError` for a RegExp of another
  realm or of a subclass; a pattern that is refused leaves the object as it was
  (`story:annexb-regexp-compile`).
- An ordinary non-strict function has an own data property `caller` whose value is `undefined`
  (not writable, not enumerable, configurable); the real caller is not built
  (`story:annexb-function-caller`).
- `WeakRef` with `deref()` (`story:weak-ref-and-kept-objects`): a target that `deref()` returns
  or the constructor receives is kept until the next microtask checkpoint that returns normally
  with no synchronous execution under way. The test262 runner gains `$262.gc`.
- `FinalizationRegistry` (`story:finalization-registry-and-cleanup-jobs`): the constructor,
  `register`, `unregister` and `@@toStringTag`. A collection empties the cells whose target
  died and hands the host one cleanup job for each such registry; the host runs it when it
  chooses. A cleanup job is one entry with one step budget, and the cells that a dropped job,
  a throw or a budget left are offered again by a later collection.
- The [[IsHTMLDDA]] internal slot (B.3.6, `story:annexb-html-dda`): a host function made by
  `Cx::new_html_dda_function` is `"undefined"` to `typeof`, `false` to ToBoolean and equal to
  `null` and `undefined` by `==`; every other operation sees an ordinary function. The test262
  runner gains `$262.IsHTMLDDA`.
- `ArrayBuffer` (`story:array-buffer`): the constructor with `maxByteLength`, `isView`,
  `@@species`, the accessors `byteLength`, `maxByteLength`, `resizable` and `detached`,
  `slice`, `resize`, `transfer` and `transferToFixedLength`, and detaching. A data block that
  the memory budget or the allocator refuses is a `RangeError` the script can catch, with the
  agent `Alive`; a zero-fill and a copy of bytes charge one step per 64 bytes. A resizable
  buffer charges its length, not its `maxByteLength`. The test262 runner gains
  `$262.detachArrayBuffer`.
- `DataView` (`story:data-view-ground`): the constructor with the out-of-bounds and
  length-tracking rules of `GetViewByteLength` and `IsViewOutOfBounds`, the accessors `buffer`,
  `byteLength` and `byteOffset`, `@@toStringTag`, and `ArrayBuffer.isView` for a DataView.
- The `get` and `set` methods of `DataView` (`story:data-view-get-and-set`): `getInt8` to
  `getBigUint64` and `setInt8` to `setBigUint64`, eleven of each, with `getFloat16` and
  `setFloat16`. Each call charges one step.
- The typed arrays (`story:typed-array-ground`): `%TypedArray%`, the twelve constructors
  (`Int8Array` to `Float64Array`, with `Float16Array`, `BigInt64Array` and `BigUint64Array`)
  and their prototypes, the internal methods of an integer-indexed object (ECMA-262 10.4.5)
  over a fixed, a length-tracking and a resizable buffer, the accessors `buffer`,
  `byteLength`, `byteOffset`, `length` and `@@toStringTag`, `@@species`, and `entries`,
  `keys` and `values`. A typed array whose buffer the memory budget or the allocator refuses
  throws a `RangeError` the script can catch, with the agent `Alive` (HOST-232).
- `%TypedArray%.from` and `of` (`story:typed-array-from-and-of`).
- The methods of `%TypedArray%.prototype`, each walk charging a step per element:
  `at`, `includes`, `indexOf`, `lastIndexOf`, `join`, `toLocaleString` and `toString`
  (`story:typed-array-search-and-join`; on `BigInt64Array` and `BigUint64Array` the four
  searching and joining methods make no BigInt per element);
  `every`, `some`, `forEach`, `reduce` and `reduceRight`
  (`story:typed-array-callback-methods`);
  `find`, `findIndex`, `findLast` and `findLastIndex` (`story:typed-array-find-methods`);
  `filter` and `map` (`story:typed-array-map-and-filter`);
  `slice` and `subarray` (`story:typed-array-slice-and-subarray`);
  `set` (`story:typed-array-set`);
  `copyWithin`, `fill` and `reverse` (`story:typed-array-fill-copywithin-reverse`; a copy of
  bytes charges a step per 64 bytes);
  `sort`, `toReversed`, `toSorted` and `with` (`story:typed-array-sort-and-copies`; the sort
  is stable).
  A method reads the length again after the conversions of its arguments and throws a
  `TypeError` for an array that went out of bounds or was detached, where the clause says so.
- `Uint8Array.fromBase64` and `fromHex`, and `setFromBase64`, `setFromHex`, `toBase64` and
  `toHex` of `Uint8Array.prototype` (`story:uint8-array-base64-and-hex`), built to the pinned
  draft. A result longer than `Limits.string_length` is a `RangeError`.
- The generic built-ins take a typed array with no change (`story:typed-arrays-in-other-builtins`):
  the methods of `Array.prototype`, `for`-`of`, a class that extends a typed array,
  `Object.seal`, `defineProperty` and `freeze`, the Array Iterator, `with` and `for`-`in`.
- `Iterator` (`story:iterator-constructor-helper-objects-and-from`): the constructor (a call
  and `new Iterator()` throw a `TypeError`; a subclass constructs), the accessors `constructor`
  and `@@toStringTag` of `%Iterator.prototype%`, and `Iterator.from` with its wrapper objects.
  The helper methods follow in later stories of the slice.
- `Symbol.dispose`, `Symbol.asyncDispose` and `SuppressedError`
  (`story:resources-symbols-suppressed-error-and-disposal-core`), with
  `%Iterator.prototype%[@@dispose]` and `%AsyncIteratorPrototype%[@@asyncDispose]`.
  `await using` follows in a later story of the slice.
- `DisposableStack` (`story:disposable-stack`): the constructor and the methods `use`,
  `adopt`, `defer`, `move` and `dispose`, the accessor `disposed`, `@@dispose` (the function
  object of `dispose`) and `@@toStringTag`. A `use` whose `[Symbol.dispose]` getter moves the
  stack appends to the list the new stack holds, as the draft's record does.
- `using` declarations run (`story:using-declarations-run`): in a block, a function body, a
  `for` head, a for-of body, the blocks of a `try` statement and a module body. The resources
  are disposed in reverse order at every exit of the scope, and a throw of a dispose method
  over a pending throw makes a `SuppressedError`. The hold `using declaration is not supported
  before slice 15` is lifted; the one of `await using` is lifted by the story below. A scope
  with a `using` declaration
  has no tail call inside it.
- `await using` declarations run (`story:await-using-declarations-run`): in the places of a
  `using` declaration, in the head of a for-of and a for-await-of, in an async function, an
  async arrow, an async generator and the top level of a module. The resources are disposed in
  reverse order at every exit of the scope with the awaits the draft asks for: the result of
  each method is awaited in turn, a resource of null or undefined costs one await, a sync
  `[Symbol.dispose]` stands in for a missing `[Symbol.asyncDispose]`, and a rejection (or a
  throw of the await itself) is chained into the pending error as a `SuppressedError`. A
  disposal of n resources costs steps and CPU in n. The hold `await using declaration is not
  supported before slice 15` is lifted; `swell_syntax::HOLDS` is empty. A scope with an `await
  using` declaration has no tail call inside it.
- `AsyncDisposableStack` (`story:async-disposable-stack`): the constructor and the methods `use`,
  `adopt`, `defer`, `move` and `disposeAsync`, the accessor `disposed`, `@@asyncDispose` (the
  function object of `disposeAsync`) and `@@toStringTag`. `disposeAsync` is a built-in async
  function: the methods run in reverse order and each result is awaited.
- `Iterator.prototype.map`, `filter`, `take`, `drop` and `flatMap` (`story:iterator-lazy-helpers`):
  lazy helpers on `%IteratorHelperPrototype%`, built to the pinned draft. The limit of `take` and
  `drop` is a RangeError for NaN, a negative integer and a finite value above 2^53 - 1.
- `Iterator.concat`, `Iterator.zip`, `Iterator.zipKeyed`, `Iterator.prototype.chunks` and
  `Iterator.prototype.windows` (`story:iterator-concat-zip-chunks-and-windows`), built to the
  pinned draft: `windows(windowSize [, undersized])` takes `"only-full"` or `"allow-partial"`.
- The seven consuming methods of `%Iterator.prototype%` (`#sec-iteratorprototype.every`,
  `.find`, `.foreach`, `.includes`, `.reduce`, `.some`, `.toarray`; `includes` is the feature
  `iterator-includes`), in `builtins/iterator/consumers.rs`: each reads the iterator to its end
  or to the first decisive value and makes no helper. A this that is no Object, and a callback
  that is not callable, throw a `TypeError`, the second after IteratorClose of the this value;
  `some`, `every` and `find` close the iterator on the first decisive value and on a throw of
  the callback, `forEach`, `reduce` and `toArray` on a throw of the callback only (`toArray`
  takes none); `reduce` of an empty iterator with no initial value throws a `TypeError`;
  `includes` validates `skippedElements` (undefined is 0; a value that is not `+Infinity`,
  `-Infinity` or an integral Number is a `TypeError`; a negative one and a finite one above
  2^53 - 1 a `RangeError`, each after the close) and skips that many values before it compares
  by SameValueZero. Every round charges one step beside the steps of the calls of `next` and of
  the callback; `toArray` defines each element with CreateDataPropertyOrThrow, so an endless
  iterator ends in `Terminated(MemoryBudget)`; a termination out of a callback or of `next`
  calls no `return`. Seven places are added to the walk of the realm
  (`story:iterator-consumers`).
- Block functions of non-strict function code get the `var` binding of Annex B, B.3.2.1
  (`story:annexb-function-code-hoisting`), assigned when the declaration is evaluated, and a
  block of non-strict code may declare a function twice (B.3.2.4). Script code
  (`story:annexb-global-code-hoisting`, B.3.2.2) and eval code
  (`story:annexb-eval-code-hoisting`, B.3.2.3) get the binding in their declaration
  instantiation, after the checks of the global environment or of the walk to the
  VariableEnvironment; the walk of an eval passes over the record of a Catch clause whatever the
  form of its parameter. A block function named `arguments` in an arrow function
  is not stored. The compiler gains `Instruction::AnnexBStore`, `Code::annex_b` and
  `AnnexBEntry`, and `SlotName::catch_parameter` with `is_catch_parameter`; the syntax crate
  gains `Scope::annex_b` and `AnnexBFunction`.


- `bench/`: the measurement harness of K2 to K5 and its first result
  (`story:bench-image-and-first-measurements`).
  - `bench/run.sh` (POSIX sh, jq and awk) runs one pool job per (configuration, suite) on the
    build node, one at a time: 11 configurations of 8 engines (`bench/image/configs.tsv`) times
    bench-v8 version 7, are-we-fast-yet and the start workloads. `bench/tool` times one process
    and reads its peak RSS (`ru_maxrss` of `getrusage(RUSAGE_CHILDREN)`); it is the one crate
    of the repository that takes a crate from outside (`nix`), and no engine crate depends on
    it. The engines and suite files are pinned by sha256 and downloaded into one directory on
    the node; no container is used. Each measured process runs without network
    (`unshare -rn`), on two named CPUs (`taskset -c`) and under a data limit of 4 GiB
    (`prlimit --data`). No measurement runs on the machine that starts the run.
  - A job and `prepare` refuse an inner iteration count the suite does not verify, and a
    failed benchmark's row is `not-measured` with the engine's own message as its reason.
  - The run waits before each job until the build node runs no pool job (at most 600 s),
    needs `BENCH_NODE_STATE` (a command that prints the node's job list) or
    `BENCH_ALLOW_UNWATCHED=1`, and records the pool jobs that ran beside each job. Every row
    measured beside another job, under a load over 1.0 per CPU, or without a record of the
    node is `loaded: true` with `loaded_reason` (`neighbour`, `load`, `unwatched`, or a list).
  - The result format `swell-bench/1` (`bench/schema/swell-bench-1.json`).
    `task bench-schema-check`, a step of `task check`, refuses a result file with a row
    without `version` or `runs`, a loaded row without its reason and a reason on a row that
    is not loaded. `task bench-run` (manual) makes a run through the pool.
  - The first result: `bench/results/2026-11-27-1d9989f.json`, 33 jobs, 314 rows. 214 rows
    are `loaded: true` (`neighbour`: 23 of the 33 jobs had another pool job on the node), 94
    are measured alone. 12 rows are `not-measured` with a reason: swell's 6 (swell gets its
    configuration with `story:swell-in-the-benchmarks`), `are-we-fast-yet/DeltaBlue` of boa
    0.20 and of hermes, `bench-v8/Crypto` of quickjs-ng, and the geomean of each of those
    three suites.
  - The compare page marks a figure measured while another job ran on the build node:
    `site-data` copies a result row's `loaded` (and `loaded_reason`) into the figure's cell of
    `website/data/engines.json`, and a geomean's cell is loaded when it or any row it is made
    of is. A loaded figure does not rank: every figure of a result file carries `ranks`, and
    the page marks no figure of a comparison "best of the picked" when one of its figures has
    `ranks: false`. A geomean reads as "geometric mean of the benchmark medians, n
    benchmarks, each the median of r runs", without runs, min and max of its own.
  - The KPI page says where the result files are, what `loaded` means, that no container is
    used, and that K4 reads `ru_maxrss`.

### Changed

- The gate's test steps end far under their budget on a loaded build node
  (story the-gate-test-steps-end-within-their-budget-on-a-loaded-node): 145.4 s of 120
  before at a load of 39 on 32 cores; 27.6, 40.4 and 31.0 s at loads of 22 to 35; 17.5,
  16.2 and 16.0 s on a node that was not loaded. What changed:
  - `test-collect` runs the tests the rule `COLLECT_GATE_FILTER` keeps
    (`taskfiles/collect-mode.yml`; 651 of the tests of `swell`) and fails when fewer than
    `COLLECT_GATE_COUNT` pass; `task collect-gate-count` writes the count. Nine of ten
    planted collector faults fail a test the rule keeps.
  - The lane `slow` has a new part, `slow-test-collect`: every test of `swell::main` in the
    collect mode that `slow-tests` does not run, each bounded at 20 s, and the doc tests of
    `swell` in that mode. The lane's parts together run every test of the mode.
  - `build-tests` takes the three lists of the step `test` before the clock starts;
    `test-split-check` refuses a list whose binary differs in size or time of change.
  - Inside the clock a step calls cargo in three named forms only
    (`tests/gate/fixtures/clock.awk`).
  - `builtins_object::a_lookup_through_fresh_proxies_survives_collections` walks 10 Proxy
    levels in the gate and 50 under `SWELL_FULL_COUNTS=1` in the lane.
- The test262 count spends about a third fewer CPU seconds
  (story slow-test262-keeps-room-under-its-bound-on-the-slower-runner): the whole count with
  4 workers, base and head at the same time on the build node, 1,479.2 CPU seconds against
  963.8; slice 05, the property-escape cases, 1,077.3 s of summed run time against 522.8. No
  step count, heap reading or answer changes, and the run lines of test262 are the same byte
  for byte. The cuts:
  - The interpreter runs the instructions of the running frame that touch only its operand
    stack, its local slots and its index (Number constants, local reads and writes, Pop, Dup,
    ToNumeric, Increment, Decrement, comparisons and strict equality of two Numbers, jumps
    on a Boolean, Jump, LoopJump) in one borrow of the frame (`interp/plain.rs`). It enters
    this plain loop only at such an instruction that another follows; every other
    instruction goes to the dispatch as before.
  - The plain loop stores an element at an array index of an Array in place, into a hole or
    at the end within the room of its dense storage (`codePoints[length++] = codePoint`),
    with the steps of the prototype walk charged as before. Growth of the storage, a full
    kept stack, a step budget the walk would pass and a set interrupt go to the dispatch.
  - A string concatenation copies both strings once into the new record
    (`Heap::new_string_concat`) and charges the same bytes.
  - `swell-regexp` runs a greedy loop with no upper bound over one class (`\p{L}+`) in one
    call and stores the two backtrack entries of a character in the room of one, counted
    and charged as two: its backtrack list holds half the bytes.
- The lane `slow` reads its test262 run against a fixed computation of the runner that calls
  nothing of the engine (`swell-test262 yardstick`), run beside it, and fails, on the CPU
  model the bound was read on, when the run takes more than 1839.5 runs of its CPU seconds
  (`slow-yardstick-check`); on other models it prints the ratio and leaves the decision to
  the part's seconds; a failed run of the yardstick fails on every model. The code the forge
  read at 624.0 s of its 600 reads 1913.1 to 2310.4 on the build node, the head with the
  cuts 1217.4 to 1454.3. On that head the lane read 381.3 s of 900 on the build node,
  `slow-test262` 209.4 of 600.
- The gate's step `test` runs each test once in two runs
  (story gate-test-steps-hold-the-budget-on-the-slower-runner): the tests of swell's
  integration-test binary (`swell::main`) that `taskfiles/realm-room-tests.awk -v rule=stack`
  prints "other" run at opt-level 1 (`TEST_OPT1_ARGS`: the profile `collect` without the
  feature `collect-every-safe-point`, with `SWELL_NO_STACK_TESTS=1`), 1,647 of the binary's
  1,770; the stack tests, the tests a macro writes and every other test of the workspace run
  at opt-level 0 with `TEST_NEXTEST_ARGS` unchanged. The internal task `test-split` fails,
  naming the test, when `cargo nextest list` puts a test in not exactly one run or when the
  run at opt-level 1 does not hold the profile's test, and prints `test: swell::main <a> at
  opt-level 1, <b> at opt-level 0`; `test-sum` prints one line of counts for both runs
  (`ignored`: the tests neither run ran) and the ten slowest over both. `build-tests` builds
  the binary at opt-level 1 before the clock, before `build-collect`, whose `.debug_` check
  covers it. Debug assertions and overflow checks stay on in that run: the test
  `realm_padding::the_profile_keeps_debug_assertions_and_overflow_checks_on` fails when the
  profile it is built in turns either off, and `build-tests` refuses, naming file and line, a
  profile of one package or of build scripts in the profile `dev` or `test`, a definition of
  the profile `collect` outside `.cargo/collect-profile.toml`, and a key `include` at the top
  of `.cargo/config.toml` (internal task `test-opt1-profile-check`). The steps `test` and
  `build-tests` refuse a caller's value of `TEST_OPT1_ARGS`, `NO_STACK_TESTS` and
  `TEST_OPT1_PROFILE_TEST` (internal task `test-opt1-vars-check`). The guard's line
  (`NO_STACK_TESTS_LINE`) names both runs at opt-level 1, the gate's (task `test`) and the
  lane's (task `slow-tests`). On a build node of 32 cores the CPU seconds of the test steps
  went from 416.9 to 315.9, from 314.1 to 245.6 and from 476.5 to 348.7 in three pairs of
  whole gates (ratios 0.76, 0.78 and 0.73; the readings of one code differ by up to half on
  that node), the step `test` from 231.9 to 141.7, from 191.6 to 118.7 and from 294.3 to
  160.2; the build of the binary at opt-level 1 took 5 min 14 s to 8 min 44 s there. Planted
  scripts under
  `tests/gate/`: `test-runs-each-test-once-at-one-opt-level.sh`,
  `test-refuses-a-caller-value-of-its-run-at-opt-level-1.sh`,
  `test-sums-its-runs-when-task-is-called-by-a-relative-path.sh`,
  `test-keeps-the-profile-test-in-its-run-at-opt-level-1.sh`,
  `test-says-why-it-fails-when-the-stack-rule-has-no-support-file.sh` and
  `build-tests-refuses-a-profile-its-profile-test-does-not-see.sh`.
- The gate's step `test` runs more of its tests at opt-level 1
  (story gate-test-steps-hold-the-budget-on-the-slower-runner, item 5): besides the tests of
  `swell::main` the stack rule prints "other", the run in the profile `collect` holds every
  test of swell's library (the binary `swell`), of `swell-num` (`swell-num`,
  `swell-num::main`) and of `swell-test262` (`swell-test262`, `swell-test262::main`) but
  two. `TEST_OPT1_ARGS` is `--locked -p swell -p swell-num -p swell-test262 --config
  .cargo/collect-profile.toml --cargo-profile collect --profile default`, and the new
  variable `TEST_OPT0_TESTS` at the top of `Taskfile.yml` names, as pairs `<binary> <test>`,
  the tests of a moved binary that stay at opt-level 0: two tests of `swell-test262::main`,
  one for each fixture tree with a case at the parser's nesting limit. The 17 tests of
  `round_trip_planes!` (`crates/swell/tests/builtins_uri.rs`) are written in the form of
  `language_parts!`, so the stack rule prints them "other" and they run at opt-level 1 too;
  the lane's `slow-tests` runs them in its part at opt-level 1, and `test-realm-sizes` no
  longer runs them at each size of the realm. The step prints `test: swell::main <a> at
  opt-level 1, <b> at opt-level 0` (1664 and 106; 1647 and 123 before) and a new line
  `test: <n> tests at opt-level 1, <m> at opt-level 0` (2187 and 345). The summed line reads
  its count of binaries and of tests from the list of the workspace without a filter, taken
  as JSON (`.out/test-list-all.count`), since nextest neither counts nor names a binary
  that a filter leaves out whole; it reads `19 test binaries: 2532 passed, 0 failed, 1
  ignored` before and after. The 540 moved tests cost 6.01 CPU seconds at opt-level 1
  against 37.16 at opt-level 0 on a build node of 32 cores (one job, each test through a
  runner that reads its process's CPU time). `test-split` refuses, naming the pair and
  before any list, a pair of `TEST_OPT0_TESTS` whose binary is not a moved binary (its
  package is not one `TEST_OPT1_ARGS` names, or it is `swell::main`) and a pair named a
  second time, and its check of the written filter line requires the exclusion `& not
  binary_id(=swell::main)`. `build-tests` builds the binaries of that run before the clock:
  with a target directory of its own the whole task took 824 s before and 814 s after on
  that node. Planted scripts under `tests/gate/`:
  `test-runs-each-test-of-a-moved-binary-once.sh` and
  `test-lists-and-summed-line-count-the-same-tests.sh` are new (n plus m of the new line is
  p plus f of the summed line, p plus f plus i the count of tests of the list without a
  filter); `test-runs-each-test-once-at-one-opt-level.sh`,
  `test-refuses-a-caller-value-of-its-run-at-opt-level-1.sh`,
  `test-keeps-the-profile-test-in-its-run-at-opt-level-1.sh` and
  `test-sums-its-runs-when-task-is-called-by-a-relative-path.sh` follow the new forms.
- The gate names the machine its test steps run on: `task check` prints, after
  `gate-time-start` and before its first test step, one line `gate-runner: <n> cores,
  <model name>, <MemTotal> kB, sh is <sh>`, from the task `slow-runner` with the label
  `gate-runner` (the lane `slow` keeps its line `slow-runner: ...`; the line is written in
  one place). The planted script
  `tests/gate/check-prints-the-runner-line-before-its-first-test-step.sh` holds it
  (story gate-test-steps-hold-the-budget-on-the-slower-runner).
- The interpreter spends fewer CPU seconds per instruction in a loop of the kind of the test262
  harness's `buildString` (story property-escape-cases-spend-less-in-the-interpreter-loop): a
  push of a value and a replace of the operand stack write in place, the next instruction is
  read in the loop's own code, and the operands of an instruction and a checked local are read
  in one borrow of the frame. The measurement `tests/perf/build-string-loop.js` takes 0.72 of
  the CPU seconds of the base (`taskfiles/perf-loop.sh`, median of three runs each); the
  property-escape cases of part 1/14 of the test262 run take 0.86 of the base's wall time with
  one worker. No step count, heap reading, stack bound or test262 result changed.
- A character class outside `v` keeps its last answer together with the range of code
  points around it that answer the same (`ClassSet::contains_around`, with
  `swell_unicode::Property::contains_around` for the property tables). A run of characters
  from one range costs one search instead of one per character. Steps, memory charges and
  results are unchanged. On a sample of 37 of the 442 generated property-escape files of
  test262, one worker: 52.7 s before, 49.2 to 49.6 s after.
- The lane `slow` runs its collect mode in the profile `collect` (opt-level 1), except for
  the tests that run on a bounded stack, the tests a macro writes and the library's unit
  tests, which stay at opt-level 0. This covers `test-realm-sizes` and the full counts of
  `slow-tests`. A stack test that the rule misses fails the run at opt-level 1 by itself:
  that run sets `SWELL_NO_STACK_TESTS`, and `stack_with_room` and the new `stack_thread` of the
  tests' support panic when it is set; the six direct `Builder::stack_size` calls of the
  tests go through `stack_thread`. The lane builds the profile `collect` in the background
  beside `slow-test262`, and ends that build when it ends. `taskfiles/realm-room-tests.awk`
  gains `-v rule=stack` and reads more forms (a function nested in another, a function passed
  by value, in an array or as a field's value, a path to another module or to the helpers,
  every definition of a twice-defined name); the forms it does not read are listed at its
  head. After the merge it prints 73 stack tests and 304 room tests of 1,644. The count line of
  `slow-tests` counts what runs (a test compiled out of the collect build apart). The
  workflow `slow` also starts on a change of `.cargo/collect-profile.toml`
  (`story:realm-size-lane-within-its-share`).
- The tests of `swell` hold three types that implement `Host`, where they held 19
  (`story:slow-lane-holds-its-bound-on-the-slower-runner`). The engine is generic over its
  host, so each type compiled the engine once more inside the test binary `swell::main`. A
  test whose host answers hooks of its own now gives the one type `Scripted`
  (`crates/swell/tests/support/scripted.rs`) its state and a table of function pointers. The
  module `host_types` of the tests refuses a further type, naming file and line. On a build
  machine of 32 cores the unit `main` of that binary builds at opt-level 1 in 54.9 s and
  72.2 s, against 311 to 358 s. No file under `crates/*/src/` changed; `swell::main` has
  1,805 tests, the 1,770 before and 35 of the guard and the scripted type.
- The lane `slow` runs at opt-level 1 every run that can move: the default mode of
  `slow-tests` and of `test-realm-sizes` and the library's unit tests in the collect mode,
  but for the tests that run on a bounded stack and the tests of `swell-syntax`, which stay
  at opt-level 0. `test-split` splits a run of the lane as it splits the gate's step `test`
  and fails, naming the test, when one is in neither part or in both. Each moved run prints
  its counts (`slow-tests: 977 tests at opt-level 1, 116 at opt-level 0`; `realm-sizes <k>
  default: 314 tests at opt-level 1, 50 at opt-level 0`) and fails on a cargo `Compiling`
  line. The lane makes three builds in the background beside `slow-test262` (`slow-build
  opt1`, `lib`, `collect`), and `slow-tests` waits for them at most 400 s in sum. A caller's
  value of a `SPLIT_*` variable, on the command line or in the environment, is refused
  before anything is built. On a build machine of 32 cores the lane read 383.8 s before and
  312.5 s after (`slow-tests` 63.4 and 20.8, `test-realm-sizes` 49.1 and 32.1). The bounds of
  900 s and 600 s are unchanged.
- The realm holds the three functions more: `heap_bytes()` after `create_realm` reads 394,751
  bytes, before 393,818; `live_bytes()` 282,792, before 281,115 (the test
  `realm_padding::a_padded_realm_holds_k_functions_more`, k = 0; at k = 200 645,964 and 428,053,
  before 645,031 and 426,376). The reading of HOST-187 is 398,621 bytes, unchanged, its bound
  `BINDINGS_REALM_HEAP_BYTES` (506,112; removed later in this version, see "Host interface")
  unchanged; `heap_bytes()` in `host_187` after the build
  793,372 and 795,036 (792,439 and 794,103), after the scripts 799,499 in the default mode and
  790,919 in the collect mode (798,566 and 789,986). `host_186` unchanged: a host function
  512, a host object 208, with 4,096 bytes of data 4,624 and 4,304, 300 definitions 107,816.
- The walk of `builtins_symbol_values` reads 347 places
  (`crates/swell/tests/fixtures/realm_places.txt`), before 344, in 2 parts of 183 + 164
  (181 + 163); no row of `WALK_EXPECTED` added (each of the three throws the `TypeError` of
  RequireInternalSlot, RequireObjectCoercible or IsCallable before a Symbol is read).
- The walk that calls every function of the realm with a Symbol in each place runs in 2
  parts and reads the places of the functions from a committed file,
  `crates/swell/tests/fixtures/realm_places.txt` (344 places), which the task
  `realm-places-expected` writes. A place is in the part its line hashes to (FNV-1a, 64 bit),
  so a function the realm gains moves no other place. Each part takes from the file the
  places, calls and rows it owes and fails when it walked, called or met fewer. The test
  `the_realm_places_file_equals_the_walk` makes the list again in the default mode at every
  gate run and fails when the file differs, its two comment lines included; before the writer
  writes, it reads every place back to its function and fails naming one that does not read
  back. The cover test `the_parts_of_the_walk_cover_every_function_of_the_realm` holds the
  file's form, the partition, no empty part, no part under half the mean, at most 8 parts and
  the rows of `WALK_EXPECTED`, two of which (`Array.prototype.with` with the Symbol as
  argument 2 or 3) carry the condition their clause tests, an index at least the length that
  earlier calls left. The slowest part takes 0.022 CPU seconds alone in the default mode,
  0.317 with a collection at every safe point and 0.672 there at the full count, against
  0.069, 4.10 and 6.59 for the one walk before. The gate's steps `build`, `build-tests`, `test`
  and `test-doc` read their flags and nextest arguments from `TEST_RUSTFLAGS` and
  `TEST_NEXTEST_ARGS` of `taskfiles/realm-places.yml`, which the writer reads too, list both
  in `gate-vars`, and fail with one line when either is empty or is not that file's value
  (`story:realm-walk-in-parts-under-the-cpu-bound`).

- The record of every object is 208 bytes, before 200: it holds the box of the object's
  private elements (`private_elements`, empty for an object without one). Every reading that
  counts objects rises by 8 bytes per object, over the readings of the next entry:
  `heap_bytes()` after `create_realm` reads 393,818 bytes (389,722 without the field),
  `live_bytes()` 281,115 (277,947); the reading of HOST-187 is 398,621 bytes (394,525), its
  bound `BINDINGS_REALM_HEAP_BYTES` (506,112; removed later in this version, see "Host
  interface") unchanged; a host function reads 512 live bytes
  (504) and a host object 208 (200), with 4,096 bytes of host data 4,624 (4,616) and 4,304
  (4,296) (`host_186`, `host_187`). `JSON.parse` of 100,000 nested brackets, which returned
  its result under a memory budget of 64 MiB, needs 66,304 KiB now
  (`story:private-names-and-private-methods`).

- A realm reads larger. The collector's workspace holds a head word per slot of every arena
  besides the mark word and the room on the worklist, charged with the arenas' capacity
  (`arena::slot_bytes`, one `u32` per slot more), and the realm holds the intrinsics added
  since 0.12.0, among them `Reflect`, `Map`, `Set`, `WeakMap`, `WeakSet` and `Proxy`.
  `heap_bytes()` after `create_realm` reads 389,722 bytes, 357,960 in 0.12.0; `live_bytes()`
  277,947, before 237,374 (the test `realm_padding::a_padded_realm_holds_k_functions_more`
  prints both, in the default mode). The reading of HOST-187, a realm with 300 host functions
  and 40 host objects, is 394,525 bytes, before 386,781; its bound `BINDINGS_REALM_HEAP_BYTES`
  (506,112; removed later in this version, see "Host interface") is unchanged
  (`story:weak-map-and-weak-set`).

- A Proxy method called directly by a builtin no longer counts one re-entry more than code
  that the builtin calls: the builtin's activation is that re-entry, as in
  `Agent::enter_code`. `Object.keys` of a Proxy whose `ownKeys` trap recurses reaches
  `reentry_depth`, where it stopped one level short
  (`story:proxy-descriptor-prototype-and-extensibility-traps`).

- The lane `slow` states its bound: `task slow` fails when it ran over 900 s or one of its
  parts over 600 s, naming the part and its seconds (`slow-time-sum`); it also fails a lane
  whose clock ran over 900 s, so a step without its own time line is bounded. `test-realm-sizes`
  runs the tests that read the realm's room (by the rule of `taskfiles/realm-room-tests.awk`)
  in the default mode and with a collection at every safe point at every size of
  `REALM_SIZES`, on the builds `slow-tests` makes; it no longer builds the profile `collect`,
  and it hands nextest its list of tests in a generated configuration file, so it runs at any
  count of tests. `builtins_json_parse::parse_gives_back_its_charges_on_every_way_out` nests
  200 levels in the collect mode without `SWELL_FULL_COUNTS` (2,000 with it and in the
  default mode). The workflow `slow` starts on a change of `taskfiles/gate-time.yml`,
  `taskfiles/realm-room-tests.awk` and `.config/nextest.toml` too
  (`story:realm-size-lane-within-its-share`).
- The lane `slow` prints the machine it runs on, `slow-runner: <n> cores, <cpu>, <memory>,
  sh is <sh>`, right after its clock starts, so that two runs on the same code can be read
  against their machines. The forge ran the lane on one code in 882.6 s and in 1,142.0 s.
- The lane `slow` builds the stack tests' binary with their modules only:
  `build-stack-profiles` passes `--cfg test_modules` and the modules of `STACK_MODULE_LIST`
  (`taskfiles/stack-profiles.yml`) to the test target of `swell` through `cargo rustc`, so
  the release and `stack-debug` builds compile `limits_scripts`, `eval_stack` and `support`
  (9 tests) and not every test, and the library's release build stays the test262 runner's.
  `test-stack-profiles` builds them first and runs them through cargo-nextest.
  `stack-modules-check` refuses a stack test outside the listed modules and a test named
  twice. The generator `taskfiles/test-main.sh` writes the module cfgs into `swell`'s
  `tests/main.rs`, and `crates/swell/Cargo.toml` declares the cfg `test_modules`, so the lint
  `unexpected_cfgs` still refuses a misspelled feature in a test module; every build of the
  gate compiles every module, as before, and `gate-vars` fails when a caller's `RUSTFLAGS`
  (or `CARGO_ENCODED_RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS`, `CARGO_TARGET_<triple>_RUSTFLAGS`)
  names `test_modules`.
- The tests over 2 CPU seconds alone in the lane's collect build (a collection at every safe
  point, opt-level 0) run under that bound: smaller counts in collect mode for `host_133`, the
  memory-budget fill of `termination`, five tests of Map and Set, two of async generators,
  `for_await`, `property_index`, `tagged_templates` and two of `new_target`; with
  `SWELL_FULL_COUNTS=1` four of them run their earlier count again, under 2.5 s. The surface
  test of Map and Set is three tests, its random operations two tests over two seeds, the
  re-entry through `super` four, the parse cases of `new.target` two; the `language` scripts
  run in 47 parts, the 13 try-completion scripts each split by `break` and `continue`, and
  `test-realm-sizes` no longer runs the parts, which read no room of the realm. Every smaller
  count was shown red with the defect it tests planted. The collect runs of
  `test-realm-sizes` went from 2,588 to 1,626 test-seconds on the build node (the sums of
  cargo-nextest's JUnit files, measured at different loads)
  (`story:realm-size-lane-within-its-share`).
- `swell_syntax::parse_eval` and `parse_eval_with` take `context: impl Into<EvalContext>` in
  place of `strict_caller: bool`: the new public `EvalContext` holds the caller's strictness
  and PerformEval's four flags (`in_function`, `in_method`, `in_derived_constructor`,
  `in_class_field_initializer`), and `EvalContext: From<bool>` keeps every call with a `bool`
  compiling (`story:new-target-meta-property`).
- Releases ship seven archives of the `swell` binary and `SHA256SUMS`: besides the five
  targets of 0.12.0, `.github/workflows/release-build.yml` builds `x86_64-unknown-linux-musl`
  and `aarch64-unknown-linux-musl`, static binaries that load no shared library; the glibc
  archives stay (glibc 2.34 or newer). The Windows binary links its C runtime in
  (`-C target-feature=+crt-static`) and needs no Visual C++ runtime. After the smoke test each
  musl job fails on a dynamic section entry `NEEDED` or a program interpreter and runs the
  binary in a Docker image that holds nothing but it; the Windows job fails when the import
  table names a `VCRUNTIME` or `api-ms-win-crt` library. The workflow also runs on a pull
  request that changes it (labelled with the pull request's head commit, nothing uploaded)
  and when started by hand. The new gate step `release-targets-check` (part of
  `forge-check`) reads the workflow and the two documents as text and fails when the matrix
  is not the release's seven targets, when the Build step's `case "$TARGET"` gives a musl or
  Windows target no `+crt-static` (or a glibc or macOS target one), when no step that runs
  for a musl or Windows target checks its linking, or when `docs/releasing.md` or
  `website/docs/embedding.md` names or counts other archives than the workflow builds
  (`story:releases-ship-static-binaries`).

- The engine crate `swell` is `#![no_std]` with `alloc`, step 3 of story
  `core-builds-without-std`: its library code names no `std` path, and the program that links
  it provides the allocator. The float functions it called as `std` methods (`trunc`,
  `floor`, `ceil`, `sqrt`, `rem_euclid`) and the `%` of two Numbers (`fmod`, which a no_std
  build would take from the C library) come from `swell_num::fmath`, whose six functions are
  `#[inline]`. The test-build counters of collections, stored Strings and drains of the
  release queue are fields of the heap and the root table instead of thread-locals. The
  public interface and the test262 counts do not change.
- The keyed hash map of the engine (`heap/map.rs`) is written in the crate instead of
  `std`'s `HashMap`: a SwissTable with groups of 16 control bytes, read as two 64-bit words,
  and the SipHash keyed by `hash_key` (HOST-145). It has the growth, deletion and rehashing
  of the map it replaces, so a table grows and is charged at the same operations as before; a
  unit test compares it with `std`'s map over 20,000 operations. Four paths of the engine use
  it: the index of a property list longer than 8 entries (`object/property.rs`, every
  property of a large object and every global variable), the atom table of interned Strings
  (`heap/string.rs`), the registry of `Symbol.for` (`heap/mod.rs`) and the set of visited
  keys of `for`-`in` (`ops/objects.rs`). The `swell` shell against main (`f27d50d7`), user
  CPU, best of 7 on the build node, main's binary run twice as the noise floor (load 48 to 56
  on 32 cores):

  | script | what it does | main | this change | main again |
  |---|---|---|---|---|
  | `num_2k` | an object of 2,000 Number keys: add, read 5 times, delete half; 30 rounds | 0.994 s | +7.8 % | +1.5 % |
  | `num_200k` | the same with 200,000 keys, 1 round | 3.717 s | +4.1 % | -0.8 % |
  | `str_2k` | 2,000 String keys made once | 1.286 s | +2.6 % | +1.5 % |
  | `str_200k` | 200,000 String keys made and interned at run time | 6.656 s | +4.1 % | -0.2 % |
  | `forin_2k` | `for`-`in` over 2,000 keys, 300 rounds | 0.110 s | -11.8 % | -4.5 % |
  | `control` | arithmetic on local variables and a dense array, no keyed map | 0.229 s | -3.9 % | -0.9 % |

  The map alone against `std`'s with the same hasher, `u32` keys, 2,000 entries, three runs
  (first version of this change, then this one):

  | operation | first version | this change |
  |---|---|---|
  | insert | +12 to +19 % | +3 to +8 % |
  | lookup, key present | +22 to +24 % | +12 to +18 % |
  | lookup, key absent | +14 to +17 % | +10 to +14 % |
  | remove | +31 to +45 % | +1 to +8 % |

  The rest of the lookup gap is `std`'s match of a group with SSE2 instructions, which need
  `unsafe`; the engine crates have none, also not for speed.
- `swell-num` builds without `std` (`#![no_std]` with `alloc`), step 2 of story
  `core-builds-without-std`: it names no `std::` path outside its unit tests and calls no
  `f64` method of `std`. The new module `swell_num::fmath` computes `sqrt`, `floor`, `ceil`,
  `trunc`, `fmod` (the `%` of two `f64`, which the compiler otherwise lowers to a call of the
  C math library's `fmod`) and `rem_euclid` in integer arithmetic, ported from fdlibm (FreeBSD
  msun; notice in `NOTICE`); each result is the one IEEE 754 fixes. `sqrt` corrects an `f64`
  estimate in `u128` integers (the fdlibm root bit by bit stays as the oracle of the lib tests),
  and `fmod` of two integers below 2^53 takes the `i64` remainder. A million calls on the build
  node take, `std` against `fmath`: `sqrt` 1.2 ms and 21.0 ms, `floor` 5.6 ms and 5.0 ms,
  `trunc` 1.6 ms and 1.3 ms, `%` of integers 29.4 ms and 12.8 ms, of fractions 23.9 ms and
  33.4 ms. A corpus of 2,124 calls
  (`crates/num/tests/fixtures/fmath/corpus.txt`) holds the results, and exact arithmetic
  holds them again. Against `std` on x86-64 Linux the corpus differs in no result but the bits
  of a NaN: `sqrt` 0 of 313 (149 NaN results with other bits: `std` answers the negative
  default NaN for the root of a negative Number and quiets a signalling NaN, `fmath` answers
  the positive default NaN and a NaN operand as it is), `floor`, `ceil` and `trunc` 0 of 313
  each, `fmod` 0 of 436 (10 NaN results with other bits), `rem_euclid` 0 of 436 (12). The lib
  tests read the longest operand of `Nat` from a value passed in, not from a `thread_local!`.
  The test262 counts do not change (`test262 total 53801 8982 7 44812 25943 18867 2`).
- `swell-unicode`, `swell-syntax`, `swell-compiler` and `swell-regexp` are `#![no_std]` with
  `extern crate alloc`: their library code names `core::` and `alloc::` paths and no `std::`
  path (step 1 of `story:core-builds-without-std`). `SyntaxError` and `CompileError` implement
  `core::error::Error`, the same trait as `std::error::Error`. Public names and behaviour do not
  change; unit tests inside the crates still link `std`.
- The gate builds `swell` and every crate it depends on, the six engine crates, for
  `x86_64-unknown-none`, a target without `std` (`task nostd-build`, `taskfiles/nostd.yml`), and
  reads the undefined symbols of their libraries, weak ones included, with `llvm-nm` of the pinned
  toolchain (`task nostd-symbols`): a symbol that is neither a mangled Rust name (legacy names are
  checked down to their hash, v0 names by their form) nor a routine of the compiler runtime (a C
  library's `fmod` or `sqrt`, a C++ library's `_ZNSt9exceptionD2Ev`, an I/O call) fails it, named
  with its object. `rust-toolchain.toml` adds the target and the component `llvm-tools`; the
  toolchain step of `.github/workflows/check.yml` installs both, and `toolchain-check` fails when
  that step lacks a component or target the file names (arrays on one line or several, strings
  in "" or ''), or reads no value from a key that names them. `HOST-2`'s source scan also refuses a
  `std` path in library code and a crate root without `#![no_std]`; its reading of source now
  takes raw byte and C strings (`br"..."`, `cr#"..."#`) as literals and removes the blanks before
  every `::`, and its blanking of `#[cfg(test)]` items ends at the `,` of a variant or arm with a
  comparison or shift in it and at the `)` after a parameter. A test host of the emulated kind in
  the `std` test binary of `swell` (`crates/swell/tests/emulated_host.rs`: a clock that stands
  still, fixed seeds, no system API and no output macro of the `std` prelude) reads `Date.now()`
  twice and gets the fixed time, and two agents of it draw the same `Math.random` values; its
  module loading from memory is the entry of `story:module-determinism-and-emulated-loading`
  under the additions. Step 4 of `story:core-builds-without-std`.
- The engine crate lists the methods that reserve room in a `Vec`, `VecDeque` or `String`
  (`with_capacity`, `reserve`, `reserve_exact`, `try_reserve`, `try_reserve_exact`) as
  disallowed in `crates/swell/clippy.toml`. Each of the 58 calls clippy found (54 in the
  engine, 4 in its integration tests) carries an `expect` whose reason names the charge or
  the limit of its buffer, so a new call without one turns the gate red. The crate denies
  `clippy::allow_attributes` and `clippy::allow_attributes_without_reason`, and a source scan
  refuses what those let through: an inner `allow` of the lint, an `allow` or `expect` of a
  group that holds it, an `expect` with a blank reason, and an attribute naming the lint in
  another crate of the workspace (`story:buffer-growth-outside-the-charged-list-is-listed`).

- `Agent::run_builtin` picks one of four functions by the group of the builtin and makes one
  call, where one match held the arms of every group. In the `stack-debug` profile a re-entry
  through a builtin passes at most 736 bytes of dispatch (1,424 with the arms of `WeakMap`
  and `WeakSet` in the one match), and the stack test through builtins needs 12,195,840 of
  its 12,838,560 bytes at depth 1,000. In the release profile 27 of the 31 measured routes
  are larger, by up to 1,184 bytes per re-entry; the largest takes 5,872 of the 14,336 bytes
  promised per re-entry (measured on x86_64 with rustc 1.99.1).
  `limits_scripts::min_stack_bytes_is_enough_through_builtins` runs a fifth route, `Math.max`
  through a `valueOf`.

- A [[Set]] of the key `__proto__` on an ordinary object (`Object.assign` among the callers)
  calls the setter of `Object.prototype.__proto__`: the prototype changes and no own property is
  made, where an own data property was made before. `JSON.parse`, the spread and a literal's
  computed key are unchanged.
- The own keys of an ordinary non-strict function are `length`, `name`, `prototype`, `caller`;
  a for-in over such a function visits one more key and spends one more step.
- `a ?? b`, `a ??= b` and each `?.` test their value with the new instruction
  `JumpIfNullish` (strict, for `undefined` and `null`) where they compiled `== null` before.
  The answer is the same for every value without the [[IsHTMLDDA]] slot; a loop spends fewer
  steps (`o ?? 0` 22 per turn where it spent 24, `o?.a?.b` 25 where it spent 31,
  `o?.a?.b ?? 0` 27 where it spent 35).
- The gate no longer runs the planted-defect scripts of `tests/gate/` as a timed test step: its
  step `gate-selftest-check` compares a committed digest of their sources
  (`tests/gate/sources.txt`, `tests/gate/selftest.digest`, written only by
  `task gate-selftest-digest` after all of them pass), and the lane `slow` runs them in its new
  part `gate-selftest` when a change touches one of those sources, and on every push to `main`.
  The collector's pass after marking reads one list of the kinds it serves (`AfterMark`), so a
  collection skips the pass in a heap with no Map, Set, WeakMap, WeakSet or WeakRef.
- A flat script of millions of statements fits the memory budget: the frontend holds 80 bytes
  per empty block of a flat list where it held 232 (the statement node is 56 bytes where it was
  144; the early errors, the resolver and the compile step walk a flat list one statement at a
  time). `test/staging/sm/regress/regress-610026.js` (4,194,303 blocks) passes under the 512 MiB
  of the test262 runner (`story:a-script-of-millions-of-statements-fits-the-memory-budget`).


- The run loop runs the instructions it ran 43 engine merges earlier in the unreleased work
  (`story:the-run-loop-runs-no-more-instructions-than-before-the-waves-merges`,
  `story:a-requested-collection-costs-the-safe-point-no-second-flag-read`). With the
  entries of the operand stack that hold a box (`using`), the drop of an entry became a
  function of its own, called for every value that left the stack; the branch ran 1.82 to
  4.56 % more instructions on five benchmark scripts than 43 engine merges before (one
  process each under valgrind's cachegrind, "I refs", release build of the shell). A
  value now leaves the stack, or is written over, with no such call
  (`Agent::truncate_stack`, `Agent::replace_entries`, the plain loop), and
  `Agent::safe_point` reads one flag: a request of the host for a collection
  (`Cx::request_collection`) sets `collect_pending`. Against the commit before those
  merges: are-we-fast-yet Towers +0.29 %, Richards -0.82 %, Bounce -1.42 %; bench-v8
  Richards -1.13 %, DeltaBlue -1.67 %. No answer and no charge of steps or bytes moves.
  The timed rows of the benchmark files are not measured again for this change.

- Ten tests of slice 13 take at most 2.5 CPU seconds alone at their full count in the build with
  a collection at every safe point
  (`story:nine-tests-of-binary-data-fit-the-time-bound-at-full-count-in-the-collect-build`).
  Nine tests of `typed_array_slice_subarray.rs` and `uint8_array_base64.rs` and one of
  `typed_array_from_of.rs` ran the default mode's full count there, 7.65 to 40.58 CPU seconds
  each, and the lane `slow` killed two of them at 60 s on the forge. Each has a fourth count
  that holds only with `collect-every-safe-point` and `SWELL_FULL_COUNTS=1` (1.25 to 2.11 CPU
  seconds), shown red there with a defect planted; the default mode and the gate keep their
  counts.
- The workflow of the shared source gates (`.github/workflows/shared-gates.yml`) is pinned at
  the revision of the gates that scans a candidate in batches; the earlier one refused the
  pull request of the wave for its size.
- The lane `slow` installs `ess` on the forge, as the gate does
  (`story:the-lane-slow-installs-every-tool-the-gate-installs`): the planted script
  `suite-refuses-a-refusal-count-above-the-ceiling` calls it, and since the planted scripts
  run in the lane its workflow lacked the step, so the lane ended `gate-selftest: 161 passed,
  1 failed` on the forge and passed on the build node. A new static check of the gate,
  `workflow-tools-check` (a part of `forge-check`), fails when a step `Install ...` of
  `.github/workflows/check.yml` is not a step of `.github/workflows/slow.yml` with the same
  name, `env` and `run`.
- Two parts of the lane `slow` take less wall time on 4 cores
  (`story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices`, which
  stays open): `slow-tests` does the work of the test profile before it waits for the
  background builds of the profile collect, so its lists no longer wait for that build's lock
  (172.6 to 134.7 s on 4 CPUs of the build node), and `build-stack-profiles` builds its two
  profiles at once. No run and no count of the lane changes. Measured there, the lane needs
  about 2,630 CPU seconds; on the forge's slower runner model it is still over its 900 s.
- The lane `slow` runs as two jobs of `.github/workflows/slow.yml`
  (`story:the-lane-slow-fits-its-bound-on-the-slower-runner-with-seventeen-slices`, the
  operator's choice): `slow-job-test262`, test262 with the build of its runner, and
  `slow-job-tests`, every other part; each has its own clock and line `slow-time lane <s> of
  900`, and `task slow` runs both one after the other. `forge-check` refuses a `slow.yml`
  whose jobs do not run each part of `task slow` once (`slow-jobs-check`), and
  `workflow-tools-check` holds every install step in each job. The lane builds `lib` and
  `collect` of the profile collect in one cargo call. On 4 CPUs of the build node the jobs
  read 209.1 and 529.5 s.
- Each job of the lane `slow` calls the toolchain's proxy alone (`rustc --version` in
  `slow-open`) before its first cargo call, and both jobs' toolchain steps install the
  component `llvm-tools` and the target `x86_64-unknown-none` of `rust-toolchain.toml`: on
  the forge two cargo calls that started together installed them at once and the job of the
  tests failed before any test. `forge-check` refuses a job of the lane whose first cargo
  call has no such call before it (`slow-proxy-check`).
- The lane's planted scripts and `slow-test262` fetch the pinned test262 checkout first
  (`test262-fetch`), so a job of the lane that does not run test262 has it; on the forge two
  planted scripts failed for want of it. `forge-check` refuses a job of the lane that runs a
  task reading the checkout before it is fetched (`slow-fetch-check`).
- The lane `slow` runs as three jobs, on the operator's second choice after the forge's job
  of the tests read about 971 s: `slow-job-test262` with the stack profiles and the planted
  scripts, `slow-job-tests` with the collect mode, and `slow-job-realm-sizes` with its own
  builds as a part of their own; each job makes only the builds it reads, and
  `build-realm-sizes` builds the test profile beside the profile `collect` and runs once in a
  task process. `forge-check` holds the three jobs.

### Fixed

- The lane's background build of the profile collect ends with the lane on the forge too:
  the kills of its process group had two dashes after the signal, which the forge's `sh`
  (dash) refuses, so `slow-collect-stop` and the build's watcher ended nothing there, and
  the forge's `task check` went red on the planted script that holds it. A new static check
  of the gate, `kill-check`, refuses that form in `Taskfile.yml`, `taskfiles/`, `tests/gate/`
  and `.github/workflows/`.
- `JSON.parse` frees the room of its stack of open values when the parse ends, before the
  reviver is called; before, that room stayed allocated, uncharged, while the reviver ran
  (found by the review of `story:buffer-growth-outside-the-charged-list-is-listed`).
- The gate no longer overwrites `website/data/engines.json`: the selftest
  `site-data-check-refuses-a-percentage-rounded-up-to-100` wrote its planted counts there on
  every run. Each selftest of `site-data` now writes all its outputs under its own directory,
  and `gate-selftest` fails, naming the files, when its scripts change a tracked file
  (`story:gate-selftests-write-no-tracked-file`).

- A call of a call inside an open optional chain (`a?.()()`, `a?.b()()`) with a nullish `a` is
  `undefined`; it threw "the value is not a function" (`story:optional-chain-evaluation-defect`).
- A function declaration named like a destructured parameter of its function no longer ends the
  parse in `Terminated(EngineFault)`
  (`story:function-declaration-named-like-a-destructured-parameter`).

### Host interface

- `HOST-2` (changed, slice 1) also states that each engine crate declares `#![no_std]` in its
  crate root and names no `std` path in its library code (an item under `#[cfg(test)]` is test
  code); its source scan, `swell::source_scan::host_2_no_ambient_authority_in_engine_crates`,
  refuses both. No public item of `value.rs` or of `host/*.rs` is added or changed.
- `HOST-26`, `HOST-27`, `HOST-144`, `HOST-147`, `HOST-212` and `HOST-213` (slice 4) have tests
  (`swell::math_random::*`): two agents with the same `random_seed` give the same 1,000
  values; two realms of one agent differ; `random_seed` changes the stream and `hash_key` does
  not; two child processes print the same 1,000 values and the key order of an object of
  10,000 keys; 100,000 values are in [0, 1) with positive sign and 53 bits; a realm's stream
  is its creation index, not the order of calls.
- `HOST-25` and `HOST-214` (slice 9) have tests:
  `swell::determinism::host_25_key_order_does_not_depend_on_hash_key` and
  `swell::determinism::host_214_two_processes_print_the_same_map_order`. A `Map` and a `Set`
  give their keys in insertion order under every `hash_key`, and two child processes print
  the same order (`story:map-and-set`).
- `HOST-222` (slice 9): an override of a host object whose `Ok` or `Abrupt::Throw` value
  holds a stale handle or a handle of another agent ends the run with
  `Terminated(EngineFault)`. It was the start gate of `story:host-object-overrides`, which
  holds it with a test.
- `HOST-224` (new, slice 11): a `host_get_import_meta_properties` whose `Ok` vector holds a
  key or a value with a stale handle or a handle of another agent ends the evaluation of
  `import.meta` with `Terminated(EngineFault)`, and `state()` reads `Faulted`. No public
  item of `value.rs` or of `host/*.rs` is added or changed. `story:import-meta` holds it
  with a test
  (`swell::import_meta::host_224_a_stale_or_foreign_handle_from_import_meta_properties_faults_the_agent`).
- `HOST-68` and `HOST-158` (slice 11) have tests. The first evaluation of `import.meta` in
  a module charges a step and calls `host_get_import_meta_properties` with the module,
  defines each returned property as CreateDataPropertyOrThrow does (a step each, its room
  charged to the memory budget), charges a step and calls `host_finalize_import_meta`;
  every later evaluation in that module (a function, an arrow, a class field initializer, a
  job of the module, a function called after the evaluation ended) calls no hook
  (`swell::import_meta::host_68_the_first_import_meta_calls_both_hooks_once`). A budget
  that ends at the step before `host_finalize_import_meta` ends the evaluation before the
  hook is called. An interrupt set inside either hook ends the run before any script code
  runs, on a `Throw` of the properties hook too. The two hooks left as provided answer
  `Ok(vec![])` and nothing: `import.meta` is then an empty object, one per module
  (`swell::hooks::host_158_import_meta_hooks_left_as_provided_give_the_defaults`).
- `HOST-225` (new, slice 11): a host function called by module code during
  `evaluate_module` that calls `cx.perform_microtask_checkpoint` gets `Normal` with both
  counts 0 at once; no job runs, no step is counted for it, and the checkpoint the host
  makes after `evaluate_module` returned runs the queued jobs in their order. A resumed
  module body and a body that a settling job runs are inside a checkpoint, where `HOST-81`
  answers the same. No public item of `value.rs` or of `host/*.rs` is added or changed
  (`swell::top_level_await::host_225_a_checkpoint_inside_evaluate_module_takes_no_job`).
- `HOST-99` (slice 11) has a test: a module with a top-level `await` reads
  `EvaluatingAsync` after `evaluate_module` and `Evaluated` after the checkpoint that
  settles it
  (`swell::top_level_await::host_99_a_module_with_top_level_await_reads_evaluating_async_then_evaluated`).
- `Agent::parse_json_module` (new, `docs/design/host-interface.md` section 9), `pub fn
  parse_json_module(&mut self, realm: &Realm, source: Source<'_>) ->
  Result<Outcome<Module>, HostError>`: an outermost entry whose current realm is `realm`; a
  safe point.
- `Cx::parse_json_module` (new), `pub fn parse_json_module(&mut self, realm: RealmRef,
  source: Source<'_>) -> Result<Completion<ModuleRef>, HostError>`: inside the running
  entry, on its steps (an outermost `Cx` call starts its step count, as other `Cx` calls
  that spend steps do); `realm` is the current realm while the text is parsed, also from a
  host function of another realm.
- `HookCx::parse_json_module` (new), with the signature of `Cx::parse_json_module`: the
  same inside the entry that runs the hook, on its steps, without starting a count; the
  load hook makes with it the module it finishes a `type: "json"` request with.
- `HOST-64` (slice 11) has a test: a request with `type: "json"` finished with a module of
  `parse_module` answers `FinishError { error: NotJsonModule, request }` through `Agent`,
  `Cx` and inside the hook, nothing changed; with a module of `parse_json_module` it
  answers `Normal(())`. The check comes after the handles and the sticky termination,
  before the check of `HOST-63`
  (`swell::json_modules::host_64_a_json_request_takes_only_a_json_module`).
- `HOST-75` (slice 11) holds for a JSON module: a `link` that ends in `Terminated` sets a
  JSON module the call made `Linked` back to `Unlinked`, and one that another graph
  linked before the call stays `Linked`
  (`swell::json_modules::host_75_a_terminated_link_leaves_a_json_module_unlinked`).
- `HOST-159` (slice 11) has a test: a fixed corpus of eight module graphs, each run as
  `parse_module`, `load_requested_modules`, `link`, `evaluate_module` and a checkpoint by
  two agents of one process with their calls interleaved and by two child processes, gives
  the same transcript byte for byte. The graphs: a cycle of five modules with named and
  namespace imports and `export * as`; a module with a top-level `await` that four modules
  wait for; four modules waiting for one, gathered in an order other than their evaluation
  order; `import.meta` read twice, with two properties; a JSON module imported by name and
  as a namespace; a request with `type: "json"` on a host that supports no attribute; a
  graph whose `link` throws; a graph whose load the host refuses once and makes again. The
  transcript holds the hook calls with what of their arguments is printable (the load hook
  with each request's specifier, attributes and referrer), the outcomes, the statuses of
  the modules the host keeps, `last_entry_steps()`, `heap_bytes()` and the collection
  reports. The corpus asks for its JSON modules without the attribute `type`, so it does
  not reach the check of `HOST-64` or a load hook call with attributes. No public item is
  added or changed
  (`swell::determinism::host_159_a_corpus_of_modules_makes_the_same_calls_in_one_process_and_across_two`).
- `HOST-55`, `HOST-65` and `HOST-66` (slice 11) have their tests: the value given to
  `parse_script` and `parse_module` is the one `script_host_defined` and
  `module_host_defined` return, the same `Rc`, and the referrer of an `import()` in that
  script is that script and of one in that module the module, whose value the hook reads
  as the same `Rc`
  (`swell::dynamic_import::host_55_host_defined_is_the_same_rc_and_the_referrer_is_that_script_or_module`);
  an `import()` in a script calls the load hook with that script as the referrer,
  `is_dynamic()` true and `host_defined()` `None`
  (`swell::dynamic_import::host_65_import_in_a_script_has_a_script_referrer_and_no_host_defined`);
  an `import()` evaluated by a host function called with no script or module on the stack
  calls it with the current realm
  (`swell::dynamic_import::host_66_import_from_a_host_function_without_a_script_has_a_realm_referrer`).
  No public item is added or changed.
- `Overrides`: the override table of a host object, generic over the host type
  (`Overrides<H>`), with one optional function per internal method:
  `Overrides::get_prototype_of`, `Overrides::set_prototype_of`,
  `Overrides::is_extensible`, `Overrides::prevent_extensions`, `Overrides::get_own_property`,
  `Overrides::define_own_property`, `Overrides::has_property`, `Overrides::get`,
  `Overrides::set`, `Overrides::delete` and `Overrides::own_property_keys`, as
  `docs/design/host-interface.md` section 15 states them.
  - Each override given runs in place of the ordinary method; each one left `None` runs the
    ordinary one (HOST-114).
  - An override call is one re-entry and spends a step.
  - The handles of its answer are checked first (HOST-222). Then the answer is checked
    against the invariants of the essential internal methods, read as facts of the object's
    own earlier answers.
  - An answer of the object's record, where the table leaves an override out, is checked
    and recorded the same way: an answer is the object's, whoever gives it.
  - A `has_property` false records nothing and faults only for a non-configurable property
    (reported by `get_own_property`, or held by the record), extensible or not.
  - A stale or foreign handle, a descriptor that is not complete (HOST-113), or a broken
    invariant (HOST-112) ends the run in `Terminated(EngineFault)` and faults the agent.
    Nothing is thrown to the script.
  - A global object whose `define_own_property` refuses a property of clause 19 makes
    `create_realm` answer `Throw` of a `TypeError` (HOST-41).
- `HostObjectSpec` changed: it takes the host type, `HostObjectSpec<H>`, and has the field
  `HostObjectSpec::overrides`, of type `Option<&'static Overrides<H>>`.
- `new_host_object` takes `HostObjectSpec<H>`.
- **Breaking**: `HostObjectSpec`. A host that names the type or writes a literal stops
  compiling once. A literal names `overrides` (`overrides: None` for no table), and a type
  position names the host type (`HostObjectSpec<MyHost>`).
- `HOST-119` and `HOST-223` (slice 8): the engine calls `host_ensure_can_add_private_element`
  only for a host object with an override table, before a private field, a private method or a
  private accessor is added to it. It calls the hook once per element: a getter and a setter
  of one name are one element. A `Throw` from the hook is the add's throw, and the element is
  not added. A `Throw` value that holds a stale handle or a handle of another agent ends the
  run with `Terminated(EngineFault)` and faults the agent. A hook that sets the interrupt flag
  ends the run before the element is added. `HOST-223` is new. Tests:
  `swell::private_element_hook::host_119_a_throw_from_the_hook_is_the_field_adds_throw` and
  `swell::private_element_hook::host_223_a_stale_handle_in_the_throw_faults_the_agent`.
  - The host's duty: the hook answers the same kind of completion for every call with one
    object (`#sec-hostensurecanaddprivateelement`). The engine does not check it. A host that
    breaks it keeps the elements added before the refusal, in source order; an accessor whose
    second half stands after the refused element keeps only its first half.
- Requirements delivered: HOST-41, HOST-112, HOST-113, HOST-114, HOST-119, HOST-222, HOST-223.
- Module records and their loading (slice 11, `docs/design/host-interface.md` section 9,
  `story:module-records-loading-and-module-runs`): `Agent::parse_module`,
  `Agent::load_requested_modules`, `Agent::finish_loading_imported_module`,
  `Agent::module_host_defined`, `Agent::requested_modules` and `Agent::module_status`; on
  `Cx` and `HookCx` the forms `parse_module`, `finish_loading_imported_module`,
  `module_host_defined`, `requested_modules`, `module_status` and `module_ref`
  (`load_requested_modules` is the agent's alone); `Module`, the handle of a module record; `FinishError`
  with `FinishError::error` and `FinishError::request`, which hands the unfinished
  `LoadRequest` back, and `FinishErrorKind` with `FinishErrorKind::Faulted`,
  `FinishErrorKind::StaleHandle`, `FinishErrorKind::ForeignHandle`,
  `FinishErrorKind::ModuleMismatch` and `FinishErrorKind::NotJsonModule`;
  `FaultPoint::ParseModule`.
  - A graph loads on a work stack of the agent: one step for each module visited, one for
    each request read and one for each module that becomes `Unlinked`, each charged before
    it is spent, and the stack, the graph's record and each list charged to the memory
    budget.
  - The promise of a graph is made and settled without a call: `load_requested_modules`
    answers no `Throw` at any `reentry_depth` (HOST-39), and a call that a budget ends
    leaves the graph whole (every module `Unlinked`, the promise fulfilled) or untouched
    (every module `New`, the promise pending, HOST-76).
  - A load finished by host code that the loader's walk called (the hook, and what it runs)
    continues the graph when that code returns to the walk, the finishes of one call in
    their order and before the next request of the same module; a load finished with no
    walk below continues before the finish returns. Nothing nests on the Rust stack, and
    `reentry_depth` changes nothing a host sees of a load.
  - `HOST-59` changed: its words were "continues the graph's loading before the hook
    returns", for every finish inside the hook. It now says the two cases above. A host
    that finishes several requests in one hook call, or reads the graph after its finish in
    the same call, sees the hook calls and the effects of those finishes after its call
    returns.
  - `HOST-39`, `HOST-56` to `HOST-63`, `HOST-67`, `HOST-76`, `HOST-138` and `HOST-153` have
    tests (`swell::modules::*`, `swell::misuse::*`, a `compile_fail` doc test for `HOST-62`).
- Module linking and evaluation (slice 11, `docs/design/host-interface.md` section 9,
  `story:module-linking-and-evaluation`): `Agent::link` and `Agent::evaluate_module`,
  `Cx::link` and `Cx::evaluate_module` from a host function (`HookCx` has neither,
  HOST-150), `FaultPoint::Link`, and the two reads `Agent::module_terminated` and
  `Agent::module_evaluation_error`, with the forms `module_terminated` and
  `module_evaluation_error` on `Cx` and `HookCx`, which take a `ModuleRef` as
  `module_status` does there.
  - `link` links a module whose graph is loaded (Link() of the draft). It answers
    `ModuleStatus` for a module that is `New`, `Linking` or `Evaluating`. A link error (an
    import of a missing or ambiguous export) is a `SyntaxError` of the current realm and
    leaves every module of the stack `Unlinked`; a `link` that a budget ends leaves every
    module the call changed `Unlinked`, and a later call with a larger budget links
    (HOST-75).
  - `evaluate_module` evaluates a linked module (Evaluate() of the draft) and answers its
    promise, never a `Throw` (HOST-38); a second call answers the same promise. It checks
    the handle, then `EvaluationInProgress` inside an evaluation (HOST-44, of any module),
    then the status: `ModuleStatus` for a `New`, `Unlinked` or `Linking` module, whatever
    it imports (HOST-43). The promise is made and settled without a call, so no budget, no
    `reentry_depth` and no `Promise` a script patched changes it.
  - An evaluation that ends in `Terminated` leaves each module of the graph `Linked` with
    no promise kept, `Evaluating` with `module_terminated` true, or `Evaluated`; no promise
    is left pending. `evaluate_module` of a module left `Evaluating`, or of a `Linked`
    module whose graph reaches one, answers `ModuleTerminated` and runs no code. The walk
    that finds it runs only after a termination in the agent, enters `Linked` modules only
    and spends one step for each module and each request. `link` never answers
    `ModuleTerminated`: `link` of a module left `Evaluating` answers `ModuleStatus`, and a
    module that imports one links.
  - `HOST-74` changed: its words were "`evaluate_module` of it or of a module importing it
    answers `Err(HostError::ModuleTerminated)`". It now says "of it, or of a `Linked`
    module whose graph reaches it", and that an importer that is `New` or `Unlinked`
    answers as HOST-43 says and `link` of it links it.
  - `module_terminated` reads whether a terminated evaluation left the module `Evaluating`;
    `module_evaluation_error` reads [[EvaluationError]] of the module's evaluation as a new
    root, `None` while there is none.
  - An import binding is read through its target's binding at every read, every write to
    one is a `TypeError`, and a read before the target is initialised a `ReferenceError`.
    A module body entered past `reentry_depth` does not run: its module is evaluated with
    a `RangeError` as its error.
  - `HOST-38`, `HOST-40`, `HOST-42`, `HOST-43`, `HOST-44`, `HOST-74`, `HOST-75`, `HOST-97`
    and `HOST-98` have tests (`swell::modules::host_<n>_*`); `HOST-150` has a
    `compile_fail` doc test and `HOST-157` a test of the fault points `ParseModule` and
    `Link` (`swell::faults::*`).
- Tail calls (`#sec-tail-position-calls`, `story:tail-calls-replace-the-frame`): a `return` of a
  call in tail position of strict function code replaces the running frame. Four instructions
  (`TailCall`, `TailCallEval`, `TailCallSpread`, `TailCallEvalSpread`), the compiler's rule in
  `crates/compiler/src/tail.rs` and `replace_frame` in the interpreter. `frame_depth`, the step
  budget, the interrupt, `reentry_depth` and `memory_bytes` hold for them; three requirements,
  `HOST-226`, `HOST-227` and `HOST-228` (new, slice 17), no public name changes.

- `request_collection` (new, slice 16, a method of `Cx`) asks for a collection at the next safe
  point of the running entry, or at the end of the outermost entry; it never collects inside
  the call.
  `HOST-89` and `HOST-131` have tests (`swell::builtins_weak_ref::host_<n>_*`). A microtask
  checkpoint that a host function makes inside a running script, call or job does not perform
  ClearKeptObjects.

- `new_html_dda_function` (new, slice 18, a method of `Cx`) makes a host function with the
  [[IsHTMLDDA]] internal slot. `HostObjectSpec` loses its field `is_html_dda`: a host object
  never has the slot. `HOST-115` (changed, slice 18) is worded for a host function and has a
  test; `HOST-320` (new, slice 18) has a test (`swell::host_objects::host_<n>_*`).

- `detach_array_buffer` (new, slice 13, a method of `Cx`) detaches an `ArrayBuffer` whose
  detach key is `undefined`; a value that is not an `ArrayBuffer` is a `Throw` of a
  `TypeError`. `HOST-230` and `HOST-231` (new, slice 13) have tests
  (`swell::array_buffer_limits::host_<n>_*`), and so have `HOST-11` and `HOST-122`. `HOST-122`
  (changed, slice 13) says that after `Handled` from `host_resize_array_buffer` the buffer
  keeps the length it had.
- `HOST-232` (new, slice 13) has a test (`swell::typed_array_limits::host_232_*`): a typed
  array constructor whose byte length is over what is left of the memory budget throws a
  `RangeError` and the agent stays `Alive`; a byte length that fits while a record of the
  engine does not ends the run in `Terminated(MemoryBudget)`. No public name changes.
- `BINDINGS_REALM_HEAP_BYTES` (removed), `BINDINGS_REALM_LIVE_BYTES` (new, 330,240) and `HOST-187`
  (changed). The fourth ceiling of decision 14 bounded the rise of `heap_bytes()` when a realm of
  300 host functions and 40 host objects with 600 definitions is added to the realm
  `create_realm` made, and the free room of the arenas moved it with the size of that realm: an
  arena doubles when it is full, so the room the last doublings leave is set by what the arena
  held before. Read on 2026-11-30 at a realm of 440 places, the same bindings raised
  `heap_bytes()` by 398,621 on the realm alone and by 534,941 with the realm padded by 200 host
  functions (records of that day, not claims about a later engine). The new ceiling bounds the
  rise of `live_bytes()` from the reading after `create_realm` and two collections to the reading
  after the bindings and two collections, with every binding rooted: 287,232 at k = 0 and 293,504
  at every other padding read (to 1,024), plus an eighth, rounded up to a multiple of 64. It is
  the ceiling of one spread of the definitions (287 members over 13 interface prototype objects,
  at most 24 definitions on one; 273 properties over 27 other host objects; 14 definitions on
  the global) and of a window of the global: a property list and its index map grow by doubling,
  so a list that passes 64, 128, 256 or 512 own properties adds 6,272, 12,544, 25,088 or 50,176
  bytes, each step twice the one before. The ceiling covers the steps up to 256 and the global's
  list up to 512 entries: it holds while the global has fewer than 499 own properties at the
  first reading (at 499 to 512 the rise reads 337,408, over it by 7,168), and an object that
  takes more than 24 definitions follows `PROPERTY_LIVE_BYTES` and the doubling (the 287 members
  on one object, or the 273 properties on one other, read 337,540 to 343,812). The constant
  bounds `live_bytes()`; the rise of `heap_bytes()` has no constant, and no bound of it can be
  computed from two readings. A host that sets `memory_bytes` for its bindings reads
  `heap_bytes()` once after it built them, in an agent without that budget, and claims no ratio
  to `live_bytes()`. The test is
  `host_objects::host_187_a_realm_of_300_host_functions_and_40_host_objects`, with
  `host_187_the_ceiling_covers_the_global_up_to_512_own_properties` and
  `host_187_the_ceiling_is_of_the_spread_of_the_definitions_over_the_objects` for the window and
  the spread. The entries of this version that call `BINDINGS_REALM_HEAP_BYTES` unchanged were
  written before this change
  (`story:the-bindings-realm-ceiling-counts-records-and-holds-at-every-size-of-the-realm`).
- `ErrorKind::SuppressedError` (new, slice 15): `error_summary` of a `SuppressedError` answers
  this kind, and `new_error` with it makes the object `new SuppressedError(undefined, undefined,
  message)` makes, without running code. `ErrorKind::ALL` does not hold it. `ErrorKind` is
  `#[non_exhaustive]`, so the variant is no break.
- `run_job` (new, slice 16, a method of `Agent`) runs a `Job` the host was handed and answers
  `Outcome<()>`: `Throw` when the callback of a cleanup job threw.
  It also runs a `Job` that the engine handed to `host_enqueue_generic_job` or
  `host_enqueue_timeout_job` (slice 14), in the job's realm with the whole step budget, from one
  step. A generic job fulfils its promise with "ok" or "timed-out"; a job whose realm was
  released answers `Err(HostError::StaleHandle)` and runs nothing. `Cx` and `HookCx` have no
  such method: no job runs while code runs.
- `Job` (changed, slice 16): a job carries its work, so `Debug` is written by hand and
  prints no value; `kind` of a cleanup job answers `FinalizationRegistryCleanup`.
- `HOST-87`, `HOST-130` and `HOST-134` (slice 16) have tests
  (`swell::finalization_registry::host_<n>_*`). `HOST-130` (changed, slice 16) says "at most
  once, and exactly once when the host holds no job of that registry", and that the cells a
  dropped or cut job left are offered again by the next collection.
- `HOST-280` (new, slice 15): a termination that ends a call to an Iterator helper's `next` or
  `return` runs no `return` method of an underlying iterator. It has a test
  (`swell::builtins_iterator_lazy::host_280_*`). No public name changes.
- `HOST-281` (new, slice 15): a termination inside `DisposableStack.prototype.dispose`, or
  inside a dispose method it calls, runs no further dispose method. It has a test
  (`swell::builtins_disposable_stack::host_281_*`). No public name changes.
- `HOST-283` (new, slice 15): a termination while a `using` scope is exited runs no further
  dispose method and enters no handler. It has a test (`swell::using_declarations::host_283_*`).
  No public name changes.
- `HOST-282` (new, slice 15): a termination while `AsyncDisposableStack.prototype.disposeAsync`
  runs runs no further dispose method and leaves the promise of the call pending. It has a test
  (`swell::builtins_async_disposable_stack::host_282_*`). No public name changes.
- `HOST-88`, `HOST-151` and `HOST-154` (slice 14) have tests (two `compile_fail` blocks and
  `swell::finalization_registry::run_job_of_a_job_of_another_agent_answers_foreign_handle`).
  The design says what a generic job cut by a budget leaves. No public name changes.


## [0.12.0] - 2026-11-25

swell has a shell binary, `swell`, and a release ships it for Linux, macOS and Windows. The
site compares swell with other engines, and an interrupt set by a host function is read after
every call from Rust. The test262 counts do not change: 25,943 of the 44,812 selected test262
cases pass, as in 0.11.0 (`test262 total 53801 8982 7 44812 25943 18867 2`).

### Added

- The shell binary `swell`, package `swell-cli` in `crates/cli`: `swell [flags] <file.js>` or
  `swell [flags] -e <source>` runs one script and then its promise jobs. The realm has `print`,
  and `console.log` as the same function. `Date.now()` reads the system clock. There is one flag
  per field of `Limits` (`--steps`, `--memory`, `--depth`, `--reentry`, `--nesting`,
  `--string-length`, `--bigint-bits`) and `--timeout <ms>`, which interrupts the run. The exit
  status gives the outcome: 0 normal, 1 uncaught throw, 2 syntax error, 3 step budget, 4 memory
  budget, 5 depth limit, 6 interrupted, 64 usage error, 70 engine fault. `swell --version`
  prints the version. The binary is std only and has `#![forbid(unsafe_code)]`
  (`story:cli-runs-a-script-file`).
- Releases ship the binary: a pushed tag runs `.github/workflows/release-build.yml`, which
  builds, smoke-tests and packages `swell` for `x86_64-unknown-linux-gnu`,
  `aarch64-unknown-linux-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin` (`.tar.gz`) and
  `x86_64-pc-windows-msvc` (`.zip`). The release has the five archives and `SHA256SUMS` as
  assets (`docs/releasing.md`; `story:releases-ship-the-shell-for-three-systems`). The macOS
  and Windows binaries are not signed; the release's notes say how to check and run them.
- The test262 sources digest (`task test262-digest`) now covers only the packages of the
  runner: `swell-test262` and what it depends on in `Cargo.lock`. A change to `crates/cli` or
  `crates/unicode-gen` no longer requires a full test262 run.
- The site's compare page, `/compare`: 2 to 4 engine configurations side by side, rows grouped
  by the KPIs K1 to K8 and the facts, the selection in the URL (`?e=swell,v8-jitless,quickjs,boa`),
  the best of the picked cells marked among values of one source, "not measured" with its
  reason, and a source link in every cell. JIT configurations are offered behind a toggle and
  shown as "JIT reference". The page `/docs/kpis` describes each KPI: definition, unit,
  direction, gate or compare, how it is measured and where each engine's value comes from.
- `bench/engines.jsonl`: a catalog of 35 ECMAScript engines, a source URL per field and
  "unknown" where no source says, the default set of eight marked, and the configurations the
  page compares.
- `task bench-import-zoo` (manual, network): javascript-zoo-data's test262 results at test262
  `4a1e962` for the 35 configurations it has, counted per top directory into
  `bench/published/zoo-test262-4a1e962.tsv` with the data commit, the sha256 of each fetched
  file and the fetch date, its MIT notice, and `bench/published/SHA256SUMS`.
- `task site-data` writes `website/data/engines.json` beside `status.json`, from the catalog,
  the published tables, result files of format `swell-bench/1` (none yet) and swell's own
  committed files; every value carries its source, date, revision and method.
  `site-data-check` holds it, and refuses a published table that differs from its sha256.
- Two designs, of which nothing is built: `docs/design/quality-and-comparison.md`, what makes
  swell good and how it is compared with other engines, and `docs/design/native-code.md`, a
  path that compiles JavaScript ahead of time through codespec's `cir/1` to WebAssembly or
  x86_64, with a JIT later.

### Fixed

- The interrupt flag is read after every call from Rust into a host function, not only after
  a call or a construction: a host function reached by a property read or write (a getter, a
  setter), a conversion (`valueOf`, `toString`), an iterator's `next` or a promise job (a
  thenable's `then`, a reaction handler) that sets the flag ends the run or the microtask
  checkpoint in `Terminated(Interrupted)` when it returns or throws, also when it is the
  script's last operation or the checkpoint's last job, and the thrown value reaches no
  `catch`.
- An embedder that calls a host function with `cx.call` and that function sets the flag now
  gets `Err(Abrupt::Terminated(Termination::Interrupted))` from that call, where it got the
  function's `Ok` value before and the termination only at the next call.

### Host interface

- `HOST-221` (new, slice 1) has a test: an interrupt set by a host getter, setter, `valueOf`,
  iterator `next`, thenable `then` or reaction handler that then throws or returns ends the
  run or the checkpoint, with the flag clear after.

## [0.11.0] - 2026-11-25

`Date`, `Math` and `Number` work: nine more stories of the fourth slice give `Date` its time
zone, setters and text, `Math` all its functions and `Number` its formatting and parsing.
25,943 of the 44,812 selected test262 cases pass (24,838 in 0.10.0); the fourth slice passes
1,533 of its 1,612 cases (`test262-slice 04 1612 3184 0 0 1612 1533 79 0`, 564 in 0.10.0), and
the line reads `test262 total 53801 8982 7 44812 25943 18867 2`. One case of the eighteenth
slice, not delivered, no longer passes: `annexB/built-ins/Date/prototype/toGMTString/value.js`
held while `toGMTString` and `toUTCString` were both undefined; `toUTCString` exists now.

### Added

- `Date` reads the host's time zone, a story of the fourth slice: the constructor with two or
  more components, `Date.UTC`, and the 17 getters of `Date.prototype` in local time and in UTC.
  Local time comes from the host's time zone hooks; every hook call is charged one step before
  it is made, an offset out of range is clamped, and a host that has no instant for a local
  time makes the date invalid after a bounded search.
- `Date` setters, a story of the fourth slice: the 14 setters of `Date.prototype`, local and
  UTC, with the conversions in the order the clauses give. They no longer throw a `TypeError`.
- `Date` text, a story of the fourth slice: `Date.parse`, a String argument to the
  constructor, `Date()` called without `new`, and `toString`, `toDateString`, `toTimeString`,
  `toUTCString`, `toISOString`, `toJSON`, `toLocaleString`, `toLocaleDateString`,
  `toLocaleTimeString` and `[Symbol.toPrimitive]`. A String is read in place: `Date.parse`
  charges one step per code unit past 32 before it reads a unit, so a long String ends at the
  step budget without a copy.
- `Math` constants and exact functions, a story of the fourth slice: the eight constants and
  `abs`, `ceil`, `clz32`, `floor`, `fround`, `imul`, `min`, `round`, `sign`, `sqrt` and `trunc`
  beside `max`. Each is fixed by IEEE 754 or gives the same result on every platform.
- `Math` approximated functions, a story of the fourth slice: the 22 functions IEEE 754 does
  not fix (`acos` to `tanh`, `atan2`, `hypot`, `pow` and the others). A script prints the same
  bytes for them on every platform. `Math.hypot` charges one step per argument and its list to
  the memory budget before it reads it.
- `Math.sumPrecise`, a story of the fourth slice: the exact sum of an iterable of Numbers,
  computed in a fixed accumulator that does not grow with the count of items. It charges one
  step per item, closes the iterator once when an item is not a Number, and checks the count
  against 2^53 - 1 before it checks the type of an item.
- `Number.prototype` formatting, a story of the fourth slice: `toFixed`, `toExponential`,
  `toPrecision` and `toLocaleString`, with exact digits. A call charges its temporary to the
  memory budget before it computes and credits it after. `toLocaleString` gives the text of
  `toString()`.
- `Number.isFinite`, `Number.isInteger`, `Number.isNaN` and `Number.isSafeInteger`, a story of
  the fourth slice.
- `parseInt` and `parseFloat`, a story of the fourth slice: both are globals, and
  `Number.parseInt` and `Number.parseFloat` are the same objects. A String is read in place
  after one step per code unit past 32 is charged, and the one buffer of script-controlled
  size is charged to the memory budget before the call and credited when it returns.

### Changed

- The placeholders of 0.9.0 for `Date` are gone: a String argument or two or more arguments
  to the constructor no longer give an invalid date, `Date()` without `new` no longer answers
  `"Invalid Date"`, and `Date.UTC`, `Date.parse` and the other setters no longer throw a
  `TypeError`. Each does what its clause says.
- The tests of `swell` hold at any size of the realm: the test host pads the realm by
  `SWELL_TEST_REALM_FUNCTIONS` host functions, and tests that compared against a room fitted
  to one size now read their room from agents of their own. `task test-realm-sizes` runs them
  in both modes at each size of `REALM_SIZES` and is a step of the lane `slow`. No file under
  `crates/swell/src` changes with this story.

### Host interface

- `HOST-211` (changed, slice 4): its last clause states the budget by the step charged before
  the call of `system_time_zone_identifier`. With that budget the call ends after that hook
  and before `get_named_time_zone_offset_nanoseconds`, and one step lower it ends before
  either hook. No public item of `value.rs` or of `host/*.rs` is added or changed.
- `HOST-127`, `HOST-128`, `HOST-135`, `HOST-209`, `HOST-210` and `HOST-211` have a test: the
  provided zone hooks, an offset of one hour, the bytes of `Math` on every platform, an offset
  out of range, a host with no instant for any local time, and the step charged to every zone
  hook call.

## [0.10.0] - 2026-11-25

The host reads the length of a String without a copy, and a String or a Symbol that host data
lists in its trace is held to survive a collection. Nothing else changes: 24,838 of the 44,812
selected test262 cases pass, as in 0.9.1 (`test262 total 53801 8982 7 44812 24838 19972 2`).

### Host interface

- `HOST-218` (new, slice 1) has a test and `HOST-219` (new, slice 12) is pending: a String
  or a Symbol that host data lists in its `trace` with `Tracer::value` survives `collect`, as
  an object does, and a BigInt will once slice 12 makes one. The design says a listed handle
  keeps a value alive, not only an object.
- `to_utf16_len` (new, on `Cx` and `HookCx`) answers the length of a String in code units
  without copying it, held by `HOST-220` (new, slice 1, with a test). Additive, not breaking.

## [0.9.1] - 2026-11-25

An interrupt set while a host function runs now ends the run when that function throws, as it
did when the function returned. Nothing else changes: 24,838 of the 44,812 selected test262
cases pass, as in 0.9.0 (`test262 total 53801 8982 7 44812 24838 19972 2`).

### Fixed

- The interrupt flag is read after a builtin or host function called by a call or a
  construction, with or without spread arguments, answers by a throw, as after a return: a
  set flag ends the run in `Terminated(Interrupted)` and the thrown value reaches no `catch`.

### Host interface

- `HOST-216` and `HOST-217` (new, slice 1) have a test: an interrupt set by a host function
  that then throws ends the run, and a host function that answers
  `Terminated(Interrupted)` ends it with the agent alive.

## [0.9.0] - 2026-11-24

Promises and `async` functions run: the tenth delivery slice is delivered whole, with async
generators, `for await` and `Array.fromAsync`, and the fifth and the seventh are closed, with
the flag `v` of regular expressions and generator methods. `Date` exists over the host's
clock, and a buffer the engine holds while it calls into script is charged to the memory
budget. 24,838 of the 44,812 selected test262 cases pass (20,229 in 0.8.0).

### Added

- `Date`, a story of the fourth slice: the constructor, `Date.now()`, and `getTime`, `setTime`
  and `valueOf` of `Date.prototype`. `new Date()` and `Date.now()` ask the host's clock hook
  once, after one step, floor the answer to milliseconds and clamp an answer out of range; the
  engine reads no clock of its own. `Date.UTC`, `Date.parse` and the other 14 setters exist
  with their name and length and throw a `TypeError` until their stories are built. Until
  then a String argument, or two or more arguments, to the constructor give an invalid date,
  and `Date()` without `new` answers `"Invalid Date"`. 330 more test262 cases pass with it.
- Slice 10, promises and `async` functions, is delivered: all 3,759 of its test262 cases pass
  in all 7,258 runs. At its close 141 cases that need a later slice move there, each with its
  evidence (116 to slice 8 for `class`, `super` or `new.target`, 20 to slice 12 for a BigInt
  literal, 4 to slice 9 for `Proxy` or `Map`, 1 to slice 13 for `ArrayBuffer`), and 21 cases
  of slices 18 and 19 that pass with what slice 10 built and use no later part count in
  slice 10.
- Slice 7, generators, is delivered: all 1,472 of its test262 cases pass in all 2,801 runs.
  At its close 40 cases that need `class` or `super` move to slice 8, each with its
  evidence, and 21 cases that failed only on generators count in slice 7 instead of slices
  18 and 19.
- `Array.fromAsync`, a story of the tenth slice: it reads an async iterable, a sync iterable
  or an array-like, awaits each value and the result of a mapper, and returns a promise of
  the array. It is the first built-in async function: its `await` goes through the hooks
  an `await` of a script function uses, a continuation spends one step before it runs, and
  a termination leaves its promise pending. An array-like without end stops at the step
  budget or at the memory budget.
- `yield*` in an async generator, a story of the tenth slice: it delegates to an async
  iterator, or to a sync iterable through the Async-from-Sync Iterator, and awaits the
  result of each call of the inner iterator's `next`, `throw` or `return`. A received
  `return` is awaited before it goes to the inner iterator. Where the inner iterator has
  no `throw` method, it is closed and the delegation throws a `TypeError`. A `next` through
  n levels of delegation costs 15 steps per level.
- `%AsyncGeneratorFunction%`, the constructor that makes an async generator function from
  source text, a story of the tenth slice. It is not a global: a script reaches it as the
  `constructor` of the prototype of an async generator function. The hook of compile
  strings is asked first, and the parse and the compile are charged as those of `Function`
  are.
- `async *m() {}` in an object literal, a story of the tenth slice: the method is an async
  generator with its object as home object, also under a computed name, with the early
  errors of its form.
- Async generators, a story of the tenth slice: `async function*` as a declaration and as
  an expression, `%AsyncGeneratorPrototype%` with `next`, `return` and `throw`, and the
  queue of requests behind them. Each call returns a promise of an iterator result; calls
  made while the generator runs or waits are queued and answered in their order. `return`
  with a value awaits it. A request is charged to the memory budget when it is queued, and
  the queue is credited when the generator is freed; a script that queues requests without
  end stops at the memory budget, and a generator that never ends stops at the step
  budget.
- `for await (x of y)` in an `async` function, a story of the tenth slice, with
  `%AsyncIteratorPrototype%`, `Symbol.asyncIterator` and the Async-from-Sync Iterator that
  wraps a sync iterable. Each result of `next` is awaited, and the iterator is closed on
  every exit of the loop. A loop over an iterator that never ends stops at the step budget;
  a wrapped iterator is charged to the memory budget until it is freed.
- The statics of `Promise`, a story of the tenth slice: `Promise.all`, `Promise.allSettled`,
  `Promise.any`, `Promise.race`, `Promise.try` and `Promise.withResolvers`, with
  `Promise.prototype.finally` and `AggregateError`. `Promise.all` over an iterator that
  never ends stops at the step budget or the memory budget and keeps nothing; the values
  of promises that never settle are charged to the memory budget and credited when the
  promises are collected.
- The grammar of async generators, a story of the tenth slice. `async function*`, as a
  declaration and as an expression, is parsed whole, and its grammar errors and early
  errors are reported.
- `%AsyncFunction%`, the constructor of `async` functions from source text, a story of the
  tenth slice. It is reached through the `constructor` of the prototype of an `async`
  function and is no property of the global object. Called or constructed, it takes the
  path of `Function`: the host's hook for the compilation of strings decides, the limits
  of nesting and of re-entry hold, and the parse is charged to the memory budget and reads
  the interrupt.
- `async` methods of object literals run, a story of the tenth slice: `{ async m() {} }`,
  with a computed name too. A call returns a promise and the body awaits as the body of an
  `async` function does; the method has no `prototype` and cannot be constructed. `super`
  in an `async` method is refused as in a plain method.
- Slice 5, regular expressions, is delivered: all 2,724 of its test262 cases pass in all
  5,441 runs. At its close 18 cases that need `Date`, `Math`, `parseInt`, the operator
  `**`, `class` or `Map` move to slices 4, 8 and 9, each with its evidence, and 18 cases of
  the pattern grammar of Annex B.1.2 count in slice 5 instead of slice 18.
- The engine calls the host's rejection tracker, a story of the tenth slice:
  `host_promise_rejection_tracker` with `Reject` when a promise is rejected and has no
  handler, and with `Handle` when a handler is added to such a promise later. A host reads
  the state of a promise with its result, and whether it is handled, without running code,
  calling a hook or spending a step, and marks a promise as handled; a promise it marked
  causes no call of the tracker.
- `async` functions run, the third story of the tenth slice: declarations, expressions and
  arrow functions. A call makes the function's promise and runs the body to its first
  `await`; an `await` suspends the activation and a promise job resumes it at a checkpoint.
  A return resolves the promise and an uncaught throw rejects it. A suspended activation
  is charged to the memory budget while it waits and credited when its promise settles or
  it is collected. An `await` in a loop that never ends ends the checkpoint at the step
  budget; a termination in a resumed activation leaves its promise pending and the jobs
  behind it queued. `%AsyncFunction.prototype%` exists.
- `Promise`, the second story of the tenth slice: the constructor with its resolving
  functions, `Promise.prototype.then` and `catch`, `Promise.resolve`, `Promise.reject` and
  the getter of `Promise[Symbol.species]`. A reaction and the job of a thenable are entries
  of the agent's queue and run at a checkpoint in the order they were queued. The engine
  announces a promise job to the host before it can run, and calls
  `host_prepare_to_run_job` with the job's realm, `host_call_job_callback` and
  `host_clean_up_after_job` with what the job threw. A job that queues itself ends the
  checkpoint at the step budget; a termination in a job leaves its promise pending and the
  jobs behind it queued. A reaction of a pending promise and a queued job are charged to
  the memory budget until the promise settles or the job is taken off.
- Regular expressions with the flag `v`: classes with union, intersection (`&&`),
  subtraction (`--`) and nested classes, `\q{...}` with its strings, and the seven
  properties of strings (`\p{RGI_Emoji}` and the six it is made of) from a sixteenth
  generated table of the pinned Unicode data. With `i` the set is folded before a
  complement is taken. A class costs one step per operand, and the lengths of its strings
  besides. No construct of the fifth slice is refused any more; five patterns that the
  grammar of `v` forbids are early errors.
- Generator methods of object literals, `{ *g() {} }`, with their early errors, the fifth
  story of the seventh slice. A `yield` in the computed name of one belongs to the generator
  around the literal.
- The parser reads `async` function declarations, expressions and arrow functions with
  their early errors, and `await` where the grammar's [Await] is set. A refusal that names
  a later slice comes after the grammar errors and early errors of the source, which now
  come first.
- The microtask queue of the agent and its checkpoint, the first story of the tenth slice. A
  host queues a microtask with the realm it runs in; a checkpoint runs every entry in the
  order it was queued, under the step budget of one entry, and spends one step for each
  entry it takes off. A checkpoint asked for inside a checkpoint returns at once. A
  termination leaves the entries behind it queued.
- The test262 runner runs a case with the flag `async`: it performs a checkpoint after the
  script and decides the case by the first line `Test262:AsyncTestComplete` or
  `Test262:AsyncTestFailure:` the script prints.

### Changed

- A buffer whose size a script controls and that the engine holds while it calls into script
  (the arguments of `apply`, `call` and `new`, the lists of `JSON.parse`, `JSON.stringify` and
  `flat`, the text a replacer builds, a copy of a String's code units) is charged to
  `memory_bytes` before it is made and credited when it is dropped, or is not made and the
  String is read in place. A script that passes the budget this way ends in
  `Terminated(MemoryBudget)`.
- The microtask queue grows through the memory budget: a job queued by script past the room
  ends that entry in `Terminated(MemoryBudget)`.

### Host interface

- New: `Agent::queue_microtask`, `Agent::perform_microtask_checkpoint`,
  `Cx::queue_microtask`, `Cx::perform_microtask_checkpoint`, of the agent
  `pending_microtasks` and `clear_microtasks`, the type `Microtask` and the struct
  `CheckpointReport` with its fields `CheckpointReport::promise_jobs` and
  `CheckpointReport::host_microtasks`.
- `HOST-77`, `HOST-79`, `HOST-81`, `HOST-149`, `HOST-192`, `HOST-193`, `HOST-196` and
  `HOST-197` have a test.
- New: the struct `PromiseCapability` with its fields `PromiseCapability::promise`,
  `PromiseCapability::resolve` and `PromiseCapability::reject`, and of the context
  `new_promise_capability`, which hands a host a pending promise with the two functions
  that settle it.
- `HOST-78`, `HOST-80`, `HOST-82`, `HOST-83`, `HOST-84`, `HOST-148`, `HOST-198`, `HOST-199`
  and `HOST-200` have a test.
- `HOST-194` and `HOST-195` have a test. No name of the host interface changes with
  `async` functions.
- New: the enum `PromiseState` with its variants `PromiseState::Pending`,
  `PromiseState::Fulfilled` and `PromiseState::Rejected`, the two settled ones with the
  result as a new root; `Agent::promise_state`, `Agent::promise_is_handled` and
  `Agent::mark_promise_as_handled`; and of the contexts `promise_state`,
  `promise_is_handled` and `mark_promise_as_handled`. A root that holds no promise
  answers `WrongKind`.
- `HOST-46`, `HOST-100`, `HOST-101` and `HOST-121` have a test.
- Breaking: `ErrorKind` is `#[non_exhaustive]`. A `match` over it in a host needs a wildcard
  arm; a host that has one compiles as before. The list of error kinds follows the
  standard, which grows.
- New: `ErrorKind::AggregateError`. `new_error` with it makes an `AggregateError` with no
  `errors`, and `error_summary` of an `AggregateError` answers the kind and the message
  without reading `errors`. `ErrorKind::ALL` keeps its seven entries.
- `HOST-201` and `HOST-202` have a test.
- New requirements of the clock and the time zones, pending for slice 4 (no code reads them
  yet): `HOST-209`, an offset a host answers outside ±86,399,999,999,999 ns is clamped to
  that range; `HOST-210`, a host that answers no instant for every local time gets NaN
  after 31 hook calls and no exception; `HOST-211`, every call of a clock or time zone hook
  is charged one step before it is made.
- New requirements of `Math.random`, pending for slice 4 (no code reads them yet):
  `HOST-212`, each value is a Number in [0, 1) with positive sign on the grid of 2^-53;
  `HOST-213`, the sequence of a realm follows from the agent's `random_seed` and the index
  of the realm's creation, not from the order in which the realms' functions are called.
- New: `WellKnownSymbol::AsyncIterator`, the thirteenth well-known symbol a host names. A
  host object with a method under it is the iterable of a `for await`.
- `HOST-203` has a test.
- `HOST-204`, `HOST-205` and `HOST-206` have a test.
- `HOST-207` and `HOST-208` have a test. No requirement is pending for the tenth slice.
- `HOST-147` no longer names a `Map`: two processes with the same seeds print the same
  `Math.random()` values and the same key order of an object. The key order of a `Map` is the
  new requirement `HOST-214`, pending for the ninth slice.
- The model of the interface (`spec/`) states the microtask checkpoint with its answers at the
  step budget and at an interrupt, and a job that will not run to its end (`Abandoned`). Two
  scenarios are new: a promise job runs at the next checkpoint and not before, and a rejection
  without a handler is reported to the tracker and reported again when a handler is added.
  18 of the model's 60 scenarios pass on the engine (14 of 58 before); the other 42 name the
  later slice or the reason they wait for. The model has 53 places marked as not expressible
  (51 before).
- Breaking: `HostError::MemoryBudget` is a new variant, and `HostError` is not
  `#[non_exhaustive]`: a `match` over it in a host needs an arm for the variant or a wildcard
  arm. `queue_microtask` answers it when the memory budget refuses the growth of the microtask
  queue, with nothing queued.
- `HOST-215` has a test: a buffer the engine holds while it calls into script is charged to
  `memory_bytes` before it is made, or not made.

### Limits of this release

- Not in the language yet: classes with `super` and private names, modules with dynamic
  `import` and `import.meta`, the operator `**`, and the web-compatibility semantics of
  function declarations in blocks (Annex B.3.2). A script that uses a construct of a later
  slice is refused with a `SyntaxError` that names the delivery slice that brings it.
  [`docs/design/engine.md`](docs/design/engine.md), section 12, lists the nineteen delivery
  slices, what each brings and the order they are delivered in.
- The builtins end at the core library, what the sixth slice adds to it, `RegExp` of the
  fifth slice, the generator objects of the seventh and, of the tenth, `Promise`, async
  functions and async generators. Of the fourth slice, which is in work, `Date` exists with
  its constructor over a time value, `Date.now()`, `getTime`, `setTime` and `valueOf`;
  `Date.UTC`, `Date.parse` and the other 14 setters throw a `TypeError`, and the getters of
  the fields and the methods that write a date as text do not exist. `parseInt`,
  `parseFloat` and all of `Math` but `max` do not exist, nor do `Map`, `Set`, `Reflect`,
  `Proxy`, `BigInt` and typed arrays.
- test262: 24,838 of the 44,812 cases the gate's digest stands for pass, 55.4 %. The
  line reads `test262 total 53801 8982 7 44812 24838 19972 2`: 53,801 cases exist, 8,982
  are excluded by recorded decision, 7 do not apply, 44,812 run, 24,838 pass, 19,972
  fail, two end at the memory budget. The first, second, fifth, sixth, seventh and tenth
  delivery slices pass all their cases in all their runs, and the third all but one
  (`test262-slice 01 31 62 0 0 31 31 0 0`,
  `test262-slice 02 4259 7543 0 0 4259 4259 0 0`,
  `test262-slice 03 7011 13829 0 0 7011 7010 1 0`,
  `test262-slice 05 2724 5441 0 0 2724 2724 0 0`,
  `test262-slice 06 3898 7351 0 0 3898 3898 0 0`,
  `test262-slice 07 1472 2801 0 0 1472 1472 0 0`,
  `test262-slice 10 3759 7258 0 0 3759 3759 0 0`). Of the fourth, which is in work, 564 of
  1,612 cases pass
  (`test262-slice 04 1612 3184 0 0 1612 564 1048 0`). A refusal never counts as a pass, also
  when the script catches it.
- The host interface: 148 of its 215 numbered requirements
  ([`docs/design/host-interface.md`](docs/design/host-interface.md)) are held by a test in
  this commit; none is pending for the seven delivered slices, and 12 are pending for
  the fourth. 18 of the 60 scenarios of the interface's model pass on the
  engine, and the other 42 name what they wait for. The interface will change
  before 1.0.
- The engine's own tests: `17 test binaries: 1536 passed, 0 failed, 1 ignored`, the tests of
  the engine crate in the mode that collects garbage at every safe point
  (`test-collect: 2 test binaries: 1167 passed, 0 failed, 1 ignored`), and the test of an
  injected engine fault (`test-faults: 1 test binaries: 1 passed, 0 failed, 964 ignored`; the
  964 are the tests that step's filter leaves out).
- No binary, no command line, and the crates are not on a package registry. To use the
  library, depend on the repository at the tag:
  `swell = { git = "https://github.com/beyond10x/swell", tag = "0.9.0" }`.
- Measured on x86_64 Linux with rustc 1.99.1 only.

## [0.8.0] - 2026-11-24

Generator functions run, and a regular expression takes the flag `i`, Unicode property escapes
and group names outside ASCII: four of the six stories of the seventh delivery slice and
thirteen of the fifteen of the fifth are delivered. 20,229 of the 44,812 selected test262
cases pass (18,155 in 0.7.0).

### Added

- `String.prototype.matchAll`, `RegExp.prototype[Symbol.matchAll]` with its iterator, and
  `RegExp.escape`. Each match the iterator gives spends 9 steps beside the steps of the
  matcher; `RegExp.escape` spends 2 steps per code unit it copies and 3 per code unit it
  escapes.
- Unicode property escapes in a regular expression with the flag `u`: `\p{...}` and
  `\P{...}` with a General_Category value, `Script=` and `Script_Extensions=` with a script,
  and the binary properties, each by its name or an alias as written. A name or value the
  standard does not list is the `SyntaxError` "invalid property name". A class spends one
  step per property escape it holds, and a test of one property is at most seven binary
  searches of a table, so a step of the matcher still stands for a bounded amount of work.
- Case-insensitive matching in a regular expression: the flag `i` and the modifiers
  `(?i:...)` and `(?-i:...)`. Under `u` or `v` a character matches by its simple case
  folding, under neither by the uppercase mapping of its code unit. A character, each code
  unit a backreference compares and a class cost at most four lookups more than without
  `i`; no pattern costs more to compile for it.
- Identifiers with code points outside ASCII (`café`, `π`, `\u{e9}`), by `ID_Start` and
  `ID_Continue` of Unicode 17, and names of regular expression groups written the same way
  (`(?<é>a)`). A code point outside ASCII costs one binary search of a table; ASCII source
  costs what it did.
- Generator functions run: `function*` declarations and expressions, `yield`, and generator
  objects with `next`, `return` and `throw`, usable in `for`-`of`, spread and array
  patterns. A suspended generator holds its frame in its object: the frame's bytes stay
  charged to the memory budget until the generator completes or is collected, a suspended
  generator takes none of the depth bound of calls, and the steps it runs are charged to
  the entry that resumes it. Generator methods of object literals are still refused.
- `yield*` delegates to an iterator. When the iterator is a generator object with the
  `next`, `throw` and `return` of `%GeneratorPrototype%`, the delegating frame resumes the
  inner frame itself: a chain of n delegating generators holds n frames, counted against
  the depth bound of frames, and takes no re-entry per level; a `next` through 101 levels
  spends 500 steps more than through one, 5 per level. Any other iterator is called as a
  step of `for`-`of` calls it.
- `%GeneratorFunction%`, the constructor a script reaches as
  `Object.getPrototypeOf(function* () {}).constructor`: called or constructed, it makes a
  generator function from source text by the steps of the `Function` constructor, with the
  same host hook (`host_ensure_can_compile_strings`, compilation type `Function`) and the
  same charges for the source text and its parses.

### Changed

- A store to an Array at a Number index (`a[i] = v`) no longer makes the text of the index
  and a property key from it. A loop of 1,114,112 such stores took 2.313 CPU seconds in a
  release build and takes 0.830, 35.9 %; the steps a script is charged are the same. The
  full test262 run, which the gate's digest stands for, took 598 s in one job with this
  change (1,599 s before).
- The full test262 run can be made in parts, each a pool job, and counted from their files to
  the lines the whole run prints: `task test262-part TEST262_PART=<k>/<n>` and
  `TEST262_FROM_PARTS` of `task test262`, `test262-expected` and `slow-test262`.
- The gate's test steps cost less on few cores: the tests with a collection at every safe
  point are built in a profile of their own at opt-level 1, and the release build of the
  test262 runner is made before the clock. The gate refuses a run in which a test step
  builds, and `check-runner` bounds the CPU seconds of the test steps on a machine whose
  core count has an entry in its table. The budget of 120 seconds and the steps it is
  counted over are unchanged. 66 planted defects, from 65.

### Host interface

- `HOST-191` (changed): of the parts of a regular expression it names as refused and
  counted, the flag `v` is left; the flag `i`, a property escape and a group name outside
  ASCII run.
- `HOST-192`, `HOST-193`, `HOST-194`, `HOST-195`, `HOST-196`, `HOST-197`, `HOST-198`,
  `HOST-199` and `HOST-200` (new, pending for the tenth slice, held by no test yet): the
  microtask checkpoint as one outermost entry under one step budget, the realm of a host
  microtask, what `last_entry_steps()` reads after a checkpoint, where the interrupt ends
  one, what stays queued after a termination, a call that empties the queue, and the hooks
  an `await` calls. No function they name exists in this release.
- `HOST-201`, `HOST-202`, `HOST-203`, `HOST-204`, `HOST-205`, `HOST-206`, `HOST-207` and
  `HOST-208` (new, pending for the tenth slice, held by no test yet): the kind of an
  AggregateError and how a host reads its `errors`, `Symbol.asyncIterator` as a well-known
  symbol, the request queue of an async generator under the memory budget and what a
  termination leaves of it, and what a built-in async function spends and leaves. `HOST-201`
  says that `ErrorKind` gets the variant `AggregateError` and `#[non_exhaustive]` in the
  release that brings `Promise.any`: a `match` on `ErrorKind` without a wildcard arm will
  not compile from that release on.

### Limits of this release

- Not in the language yet: in a regular expression the flag `v` with its class sets and
  properties of strings, refused with a `SyntaxError` the agent counts (`HOST-191`);
  generator methods of object literals; the operator `**`; and of what came
  after ES5 everything but the sixth slice and generator functions: template literals with
  and without a tag, `let` and `const`, arrow functions, default and rest parameters,
  object and array destructuring, spread, computed property names, `for`-`of` and function
  declarations in blocks (without the web-compatibility semantics of Annex B.3.2). Classes,
  promises, async functions and modules are refused with a `SyntaxError` that names the
  delivery slice that brings them. [`docs/design/engine.md`](docs/design/engine.md),
  section 12, lists the nineteen delivery slices, what each brings and the order they are
  delivered in.
- The builtins end at the core library, what the sixth slice adds to it, of the fifth slice
  `RegExp` with `exec`, `test`, its methods keyed by a well-known symbol and
  `RegExp.escape`, and of the seventh the generator objects with `%GeneratorFunction%`.
  `Map`, `Set`, `Promise`, `Reflect`, `Proxy`, `Date`, `parseInt`, `parseFloat` and all of
  `Math` but `max` do not exist.
- test262: 20,229 of the 44,812 cases the gate's digest stands for pass, 45.1 %. The
  line reads `test262 total 53801 8982 7 44812 20229 24581 2`: 53,801 cases exist, 8,982 are excluded by recorded decision, 7
  do not apply, 44,812 run, 20,229 pass, 24,581 fail, two end at the memory budget. The
  first, second and sixth delivery slices pass all their cases in all their runs, and the
  third all but one (`test262-slice 01 31 62 0 0 31 31 0 0`,
  `test262-slice 02 4259 7543 0 0 4259 4259 0 0`,
  `test262-slice 03 7011 13829 0 0 7011 7010 1 0`,
  `test262-slice 06 3898 7351 0 0 3898 3898 0 0`). Of the fifth, which is in work, 2,523 of
  2,724 cases pass (`test262-slice 05 2724 5441 0 0 2724 2523 201 0`), and of the seventh, in work too, 1,168 of 1,491
  (`test262-slice 07 1491 2841 0 0 1491 1168 323 0`). A refusal never counts as a pass, also when the script catches it.
- The host interface: 114 of its 208 numbered requirements
  ([`docs/design/host-interface.md`](docs/design/host-interface.md)) are held by a test in
  this commit; none is pending for the four delivered slices, for the fifth or for the
  seventh, and 31 are pending for the tenth. 14 of the 58 scenarios of the interface's
  model pass on the engine, and the other 44 name what they wait for. The interface will
  change before 1.0.
- The engine's own tests: `17 test binaries: 1215 passed, 0 failed, 1 ignored`, the tests of
  the engine crate in the mode that collects garbage at every safe point
  (`test-collect: 2 test binaries: 934 passed, 0 failed, 1 ignored`), and the test of an
  injected engine fault (`test-faults: 1 test binaries: 1 passed, 0 failed, 758 ignored`; the
  758 are the tests that step's filter leaves out).
- No binary, no command line, and the crates are not on a package registry. To use the
  library, depend on the repository at the tag:
  `swell = { git = "https://github.com/beyond10x/swell", tag = "0.8.0" }`.
- Measured on x86_64 Linux with rustc 1.99.1 only.

## [0.7.0] - 2026-11-23

`String.prototype.match` and `search` exist, and `replace`, `replaceAll` and `split` take a
regular expression: the methods of `RegExp.prototype` keyed by `Symbol.match`,
`Symbol.replace`, `Symbol.search` and `Symbol.split` are delivered, the ninth of the fifteen
stories of the fifth delivery slice.

### Added

- `String.prototype.match` and `search`, and the methods of `RegExp.prototype` keyed by
  `Symbol.match`, `Symbol.replace`, `Symbol.search` and `Symbol.split`: `replace`,
  `replaceAll` and `split` of `String` take a regular expression, with the replacement
  patterns of named and numbered groups, a function as the replacement, the flags `g` and
  `y`, and a species constructor for the splitter. A regular expression method spends, beside
  the steps of its matches, 11 steps per match of a global `replace` and 7 per match of a
  global `match` or per piece of `split`. 18,155 of the 44,812 selected test262 cases pass
  (17,775 in 0.6.0), 1,667 of the 2,724 of the fifth slice (1,327).

### Host interface

- None.

### Limits of this release

- Not in the language yet: in a regular expression the flags `i` and `v`, a property escape
  and a group name outside ASCII, each refused with a `SyntaxError` the agent counts
  (`HOST-191`); identifiers outside ASCII; the operator `**`; and of what came after ES5
  everything but the sixth slice: template literals with and without a tag, `let` and
  `const`, arrow functions, default and rest parameters, object and array destructuring,
  spread, computed property names, `for`-`of` and function declarations in blocks (without
  the web-compatibility semantics of Annex B.3.2). Classes, generators, promises, async
  functions and modules are refused with a `SyntaxError` that names the delivery slice that
  brings them. [`docs/design/engine.md`](docs/design/engine.md), section 12, lists the
  nineteen delivery slices, what each brings and the order they are delivered in.
- The builtins end at the core library, what the sixth slice adds to it, and of the fifth
  slice `RegExp` with `exec`, `test` and its methods keyed by `Symbol.match`,
  `Symbol.replace`, `Symbol.search` and `Symbol.split`. `String.prototype.matchAll`,
  `RegExp.prototype[Symbol.matchAll]` and `RegExp.escape` do not exist. `Map`, `Set`,
  `Promise`, `Reflect`, `Proxy`, `Date`, `parseInt`, `parseFloat` and all of `Math` but `max`
  do not exist.
- test262: 18,155 of the 44,812 cases the gate's digest stands for pass, 40.5 %. The line
  reads `test262 total 53801 8982 7 44812 18155 26655 2`: 53,801 cases exist, 8,982 are
  excluded by recorded decision, 7 do not apply, 44,812 run, 18,155 pass, 26,655 fail, two
  end at the memory budget. The first, second and sixth delivery slices pass all their
  cases in all their runs, and the third all but one
  (`test262-slice 01 31 62 0 0 31 31 0 0`, `test262-slice 02 4259 7543 0 0 4259 4259 0 0`,
  `test262-slice 03 7011 13829 0 0 7011 7010 1 0`,
  `test262-slice 06 3898 7351 0 0 3898 3898 0 0`). Of the fifth, which is in work, 1,667 of
  2,724 cases pass (`test262-slice 05 2724 5441 0 0 2724 1667 1057 0`). A refusal never
  counts as a pass, also when the script catches it.
- The host interface: 113 of its 191 numbered requirements
  ([`docs/design/host-interface.md`](docs/design/host-interface.md)) are held by a test in
  this commit; none is pending for the four delivered slices or for the fifth. 14 of the 58
  scenarios of the interface's model pass on the engine, and the other 44 name what they
  wait for. The interface will change before 1.0.
- The engine's own tests: `17 test binaries: 1104 passed, 0 failed, 1 ignored`, the tests of
  the engine crate in the mode that collects garbage at every safe point
  (`test-collect: 2 test binaries: 864 passed, 0 failed, 1 ignored`), and the test of an
  injected engine fault (`test-faults: 1 test binaries: 1 passed, 0 failed, 695 ignored`; the
  695 are the tests that step's filter leaves out).
- No binary, no command line, and the crates are not on a package registry. To use the
  library, depend on the repository at the tag:
  `swell = { git = "https://github.com/beyond10x/swell", tag = "0.7.0" }`.
- Measured on x86_64 Linux with rustc 1.99.1 only.

## [0.6.0] - 2026-11-23

Regular expressions run: the literal, `RegExp`, `exec` and `test`, on the new crate
`swell-regexp`, whose matcher spends the step and memory budgets of its entry. The case
methods, `normalize` and `localeCompare` of `String` take every String. The fifth delivery
slice is in work, with eight of its fifteen stories delivered.

### Added

- Regular expressions: the literal, evaluated to a new object each time, and `RegExp` with
  `exec`, `test`, `toString`, `lastIndex` and the accessors `flags`, `source`, `global`,
  `hasIndices`, `ignoreCase`, `multiline`, `dotAll`, `sticky`, `unicode` and `unicodeSets`;
  named groups, lookbehind, match indices, the flags `d`, `g`, `m`, `s`, `u` and `y` and the
  modifiers `m` and `s`. The new crate `swell-regexp` parses a pattern, compiles it and
  matches it by backtracking with an explicit stack; a match spends the steps and the memory
  of its entry, so `/(a+)+$/` against a long run of `a` ends at the step budget. Not yet
  built, each a counted `SyntaxError` (`HOST-191`): the flags `i` and `v`, a property escape
  and a group name outside ASCII; `replace`, `replaceAll` and `split` given a regular
  expression; `match`, `matchAll` and `search` are missing. 17,775 of the 44,812 selected
  test262 cases pass (16,412 in 0.5.0), 1,327 of the 2,724 of the fifth slice (52).
- `String.prototype.replace`, `replaceAll` and `split` with a String to search for or to split
  at: the replacement patterns of GetSubstitution, a function as the replacement, and a method
  an object keys by `@@replace` or `@@split`.
- The pattern of a regular expression literal is checked when its script is parsed, by the
  grammar of the modes `u` and `v` and of Annex B.1.2 with neither: a pattern with an error
  is a `SyntaxError` of the script at the line and column of the literal, and a pattern
  nested past `parser_nesting` is a `SyntaxError` that names the limit (`HOST-142`).
- `toLowerCase`, `toUpperCase`, `toLocaleLowerCase` and `toLocaleUpperCase` map every String:
  the unconditional mappings of `SpecialCasing.txt`, the simple mappings of `UnicodeData.txt`
  and Final_Sigma, from five tables generated from the vendored Unicode 17.0.0 data. A case
  method charges a step per code unit read and per code unit written.
- `String.prototype.normalize` with the forms NFC, NFD, NFKC and NFKD of Unicode 17.0.0, and
  `localeCompare` for every String: it orders two Strings by the code units of their NFC
  forms and answers `+0` for canonically equivalent Strings. `localeCompare` costs three
  steps per code unit, not one. No method of `String.prototype` refuses a String outside
  ASCII any more.

### Changed

- The test steps of the gate cost about 270 CPU seconds, from about 300: tests of twelve files take a
  gate count, with the full count in the lane `slow`, five tests of the test262 runner that
  counted one fixture tree are one test, and `gate-selftest` starts the next planted script
  when one ends.

### Host interface

- `BINDINGS_REALM_HEAP_BYTES` (changed): 506,112, from 381,696. A realm of 300 host functions and
  40 host objects raises `heap_bytes()` by 449,848 since `String.prototype` has `replace`,
  `replaceAll` and `split`: an arena grows once more inside the window `HOST-187` measures. A
  host that sizes its memory budget by this ceiling raises it.
- `HOST-191` (new): a refusal that `RegExp` raises at run time for a part of the fifth slice
  that is not built yet is counted by the agent, like a refusal of the parser.

### Limits of this release

- Not in the language yet: in a regular expression the flags `i` and `v`, a property escape
  and a group name outside ASCII, each refused with a `SyntaxError` the agent counts
  (`HOST-191`); identifiers outside ASCII; the operator `**`; and of what came after ES5
  everything but the sixth slice: template literals with and without a tag, `let` and
  `const`, arrow functions, default and rest parameters, object and array destructuring,
  spread, computed property names, `for`-`of` and function declarations in blocks (without
  the web-compatibility semantics of Annex B.3.2). Classes, generators, promises, async
  functions and modules are refused with a `SyntaxError` that names the delivery slice that
  brings them. [`docs/design/engine.md`](docs/design/engine.md), section 12, lists the
  nineteen delivery slices, what each brings and the order they are delivered in.
- The builtins end at the core library, what the sixth slice adds to it, and of the fifth
  slice `RegExp` with `exec` and `test`. `String.prototype.match`, `matchAll` and `search` do
  not exist, and `replace`, `replaceAll` and `split` given a regular expression end in a
  counted refusal. `Map`, `Set`, `Promise`, `Reflect`, `Proxy`, `Date`, `parseInt`,
  `parseFloat` and all of `Math` but `max` do not exist.
- test262: 17,775 of the 44,812 cases the gate's digest stands for pass, 39.7 %. The line
  reads `test262 total 53801 8982 7 44812 17775 27036 1`: 53,801 cases exist, 8,982 are
  excluded by recorded decision, 7 do not apply, 44,812 run, 17,775 pass, 27,036 fail, one
  ends at the memory budget. The first, second and sixth delivery slices pass all their
  cases in all their runs, and the third all but one
  (`test262-slice 01 31 62 0 0 31 31 0 0`, `test262-slice 02 4259 7543 0 0 4259 4259 0 0`,
  `test262-slice 03 7011 13829 0 0 7011 7010 1 0`,
  `test262-slice 06 3898 7351 0 0 3898 3898 0 0`). Of the fifth, which is in work, 1,327 of
  2,724 cases pass (`test262-slice 05 2724 5441 0 0 2724 1327 1397 0`). A refusal never
  counts as a pass, also when the script catches it.
- The host interface: 113 of its 191 numbered requirements
  ([`docs/design/host-interface.md`](docs/design/host-interface.md)) are held by a test in
  this commit; none is pending for the four delivered slices or for the fifth. 14 of the 58
  scenarios of the interface's model pass on the engine, and the other 44 name what they
  wait for. The interface will change before 1.0.
- The engine's own tests: `17 test binaries: 1087 passed, 0 failed, 1 ignored`, the tests of
  the engine crate in the mode that collects garbage at every safe point
  (`test-collect: 2 test binaries: 847 passed, 0 failed, 1 ignored`), and the test of an
  injected engine fault (`test-faults: 1 test binaries: 1 passed, 0 failed, 679 ignored`; the
  679 are the tests that step's filter leaves out).
- No binary, no command line, and the crates are not on a package registry. To use the
  library, depend on the repository at the tag:
  `swell = { git = "https://github.com/beyond10x/swell", tag = "0.6.0" }`.
- Measured on x86_64 Linux with rustc 1.99.1 only.

## [0.5.0] - 2026-11-23

The sixth delivery slice is delivered: `Symbol`, the iterator protocol, `for`-`of`, array
patterns, spread, computed property names and tagged templates run, and every test262 case
the slice counts passes.

### Added

- The rest of the sixth delivery slice. The `Symbol` builtin: the constructor, `Symbol.for` and
  `Symbol.keyFor`, `Symbol.prototype`, twelve well-known symbols and
  `Object.getOwnPropertySymbols`. Computed property names, object spread and object rest. The
  iterator protocol with the Array and String iterators: `Array.prototype.entries`, `keys`
  and `values`, `@@iterator` of an Array, a String and an arguments object. Function
  declarations in blocks and in `switch` cases, without the web-compatibility semantics of
  Annex B.3.2. The `for`-`of` statement, which calls the iterator's `return` once on `break`,
  on a `continue` to an outer loop, on `return` and on a throw from the body. `Array.from`,
  `Object.fromEntries` and `Object.groupBy`. Array patterns as bindings and as assignment
  targets, with elisions, defaults, nesting and a rest element, in declarations, parameters,
  `catch`, assignments and the heads of `for`, `for`-`in` and `for`-`of`; a pattern closes its
  iterator when it ends before the iterator does. Spread in array literals and in the
  arguments of a call, an optional call and `new`. Tagged templates: a site answers the same
  frozen template object at every evaluation, with its `raw` strings, and the object is
  freed with the code that holds the site.
- The sixth delivery slice, `bindings-and-iteration`, is delivered: every case it counts
  passes in every run (`test262-slice 06 3898 7351 0 0 3898 3898 0 0`; 1,364 of 4,436 in
  0.4.0). 143 cases that need a later slice moved there, each with its evidence in
  `conformance/test262/moves.tsv`.
- test262 after these: `test262 total 53801 8982 7 44812 16412 28399 1`, 16,412 of the 44,812
  cases that run pass (36.6 %; 13,575 in 0.4.0). `test262-refused 36178` of the 85,556 runs
  meet a refusal (41,572 in 0.4.0).
- The host interface: 190 numbered requirements, 110 of them with a test
  (`host-requirements: 190 requirement(s), 190 line(s): 110 test, 80 pending`; 108 in 0.4.0).
  None is pending for a delivered slice.

### Changed

- A test262 case is counted in the slice delivered last among the slices it needs, by the
  order of delivery the design's block names (1, 2, 3, 6, 5, 7, 10, 4, 9, 8, 11 to 21), and
  no longer in the slice with the highest number. The slices are not delivered in the order
  of their numbers, so a `RegExp` case that uses `Symbol` can first pass after slice 5, not
  after slice 6. Slice 4 counts 1,598 cases, slice 5 2,724, slice 6 3,898, slice 8 9,144 and
  slice 10 3,879 (1,516, 2,394, 4,436, 6,292 and 6,651 in 0.4.0, where the moves of the
  close also count). No run changed its outcome through the rule.
- The heaviest tests are lighter, so that none is near the 60 s limit of a test when the
  machine is loaded: no test of the gate takes over 1.5 CPU seconds alone in the default mode,
  and none of the lane `slow` over 2.5 at its full count, but for one test of determinism
  that runs its corpus three times. The fuzz test of the host interface runs 400 sequences
  at its full count (2,000 in 0.4.0); the gate's count is unchanged. The full count of the
  parser's stack-bound check is 7,500 levels on three quarters of the stack of 10,000
  levels. Only test code changed.
- One case of slice 18 that passed in 0.4.0 no longer passes:
  `test/annexB/built-ins/Array/from/iterator-method-emulates-undefined.js`. It passed only on
  the error of the missing `Array.from`; the method exists now, and the case needs
  `$262.IsHTMLDDA`, which slice 18 brings.

### Host interface

- `HostIntrinsic::ArrayPrototypeValues`, `HostIntrinsic::ArrayPrototypeEntries`,
  `HostIntrinsic::ArrayPrototypeKeys`, `HostIntrinsic::ArrayPrototypeForEach` and
  `WellKnownSymbol::Iterator` (new): what Web IDL gives an iterable interface (`HOST-185`).

### Limits of this release

- Not in the language yet: regular expression literals, identifiers outside ASCII, the
  operator `**`, and of what came after ES5 everything but the sixth slice: template
  literals with and without a tag, `let` and `const`, arrow functions, default and rest
  parameters, object and array destructuring, spread, computed property names, `for`-`of`
  and function declarations in blocks (without the web-compatibility semantics of Annex
  B.3.2). Classes, generators, promises, async functions and modules are refused with a
  `SyntaxError` that names the delivery slice that brings them.
  [`docs/design/engine.md`](docs/design/engine.md), section 12, lists the nineteen delivery
  slices, what each brings and the order they are delivered in.
- The builtins end at the core library and what the sixth slice adds to it: `Symbol`, the
  Array and String iterators, `Array.from`, `Object.fromEntries` and `Object.groupBy`. `Map`,
  `Set`, `Promise`, `Reflect`, `Proxy`, `Date`, `RegExp`, `parseInt`, `parseFloat` and all of
  `Math` but `max` do not exist. A String method that needs the Unicode tables of a later
  slice refuses a code unit outside ASCII (`HOST-165`).
- test262: 16,412 of the 44,812 cases the gate's digest stands for pass, 36.6 %. The line
  reads `test262 total 53801 8982 7 44812 16412 28399 1`: 53,801 cases exist, 8,982 are
  excluded by recorded decision, 7 do not apply, 44,812 run, 16,412 pass, 28,399 fail, one
  ends at the memory budget. The first, second and sixth delivery slices pass all their
  cases in all their runs, and the third all but one
  (`test262-slice 01 31 62 0 0 31 31 0 0`, `test262-slice 02 4259 7543 0 0 4259 4259 0 0`,
  `test262-slice 03 7011 13829 0 0 7011 7010 1 0`,
  `test262-slice 06 3898 7351 0 0 3898 3898 0 0`). A refusal never counts as a pass, also
  when the script catches it.
- The host interface: 110 of its 190 numbered requirements
  ([`docs/design/host-interface.md`](docs/design/host-interface.md)) are held by a test in
  this commit; none is pending for the four delivered slices. 14 of the 58 scenarios of the
  interface's model pass on the engine, and the other 44 name what they wait for. The
  interface will change before 1.0.
- The engine's own tests: `15 test binaries: 977 passed, 0 failed, 1 ignored`, the tests of
  the engine crate in the mode that collects garbage at every safe point
  (`test-collect: 2 test binaries: 796 passed, 0 failed, 1 ignored`), and the test of an
  injected engine fault (`test-faults: 1 test binaries: 1 passed, 0 failed, 629 ignored`; the
  629 are the tests that step's filter leaves out).
- No binary, no command line, and the crates are not on a package registry. To use the
  library, depend on the repository at the tag:
  `swell = { git = "https://github.com/beyond10x/swell", tag = "0.5.0" }`.
- Measured on x86_64 Linux with rustc 1.99.1 only.

## [0.4.0] - 2026-11-22

Storage is charged before it is allocated and work before it is done, the host interface gains
what an embedder that generates bindings needs, and the first five parts of the sixth
delivery slice run.

### Added

- The first parts of the sixth delivery slice: template literals without a tag, and `let`,
  `const` and block scopes with the temporal dead zone and a fresh record per iteration of a
  `for (let ...)` loop. A tagged template is refused by name until its story. Arrow functions
  with an expression body or a block body: `this` and `arguments` are those of the code that
  made the arrow, and an arrow has no [[Construct]] and no `prototype`. Default parameters and
  rest parameters, in functions, arrows and the `Function` constructor: a default is evaluated
  only for `undefined`, and a parameter read or written before its initializer has run throws
  a `ReferenceError` that names it. Object destructuring in declarations, parameters,
  assignments, `for` heads and `catch`, with shorthand names, renamed targets, nested object
  patterns and defaults; a rest property, a computed name and array patterns are refused by
  name until their stories.
- test262 after these: `test262 total 53801 8982 7 44812 13575 31236 1`, 13,575 of the 44,812
  cases that run pass (30.2 %; 12,120 in 0.3.0). The sixth slice passes 1,364 of its 4,436
  cases (`test262-slice 06 4436 8413 0 0 4436 1364 3072 0`; 100 in 0.3.0).
  `test262-refused 41572` of the 85,556 runs meet a refusal. One case ends at the memory
  budget, `test/staging/sm/regress/regress-610026.js`: its source of about 4.19 million empty
  blocks has a tree that the 512 MiB of the runner do not hold, now that the tree is charged.
- The host interface: 190 numbered requirements, 108 of them with a test
  (`host-requirements: 190 requirement(s), 190 line(s): 108 test, 82 pending`).

### Changed

- The ESS pins moved from 0.96.0 to 0.97.4 (`spec/ess-inputs.yaml`, the conformance workspace,
  the forge's workflow). The suite is byte-identical: 58 scenarios, 41 refusals, 58 passing on
  the interpreter and 14 against the engine, as before.
- The gate now fails when a public item of the host interface or a `HOST-<n>` requirement
  changed since the last release and the changelog does not name it under Host interface, in
  the name form of `docs/releasing.md`.
- Storage is charged before it is allocated and work before it is done
  (`docs/design/engine.md`, "Memory budget" and "The step budget"). What that changed:
  - The parser's tree, the scope analysis, the compile step's scratch and the code are charged
    to `memory_bytes` before they grow and credited when they drop, and the code's charge
    passes to its script record. Every parse reads the interrupt at least once per 4,096 code
    units or nodes; `eval` and `Function` read it before their copy of the source, and `eval`
    charges a step per code unit of its source.
  - The key list of an object is charged, steps and bytes, before the list is built, and
    credited when its holder drops it. Index keys added out of order are sorted in charged
    passes; a list whose index keys are in order costs the steps it did.
  - The key list a `for`-`in` loop holds is charged to `memory_bytes` before it grows and
    while the loop runs, and credited when the loop ends, by `break`, `return`, a throw or a
    termination included.
  - Setting an array's length, compacting a property or binding list, and calling a bound
    function charge their steps before the work; the totals are as before. The list of keys
    that a shorter length deletes is charged before it is made, and the arguments of a bound
    function are not copied before the gathered list fits the budget.
  - Comparing two Strings, and using a String of more than 32 code units as a property key,
    charge a step per code unit past 32 before the work; shorter ones cost what they did.
  - Builtins no longer copy a whole String they do not use and charge a String's steps before
    they copy it. `JSON.stringify` compares the Strings of a replacer list in place, a step
    per code unit past 32. `JSON.parse` and `JSON.rawJSON` charge the step per code unit of
    their text before they copy it: a text parsed to its end costs what it did, and one that
    fails early has paid for its whole text.
  - The parameter map of a mapped arguments object and the arguments a call records are
    charged to the memory budget before they are made; a call no longer copies its
    function's parameter list.
  - A bound function's arguments, the argument list of a bound call and the arguments a
    builtin call records are charged to the memory budget before they are copied and stay
    charged while they are held.
  - The atom table grows charged first, also when deleted buckets would make it grow.
  - The compile step charges what a node's expansion holds as it is made: the script `1`
    needs 2,228 bytes of room for its parse and compile.
- A termination that ends the deletions of an Array length write leaves the Array's old
  length, so its length is never below an index it still has.
- A pending interrupt ends `parse_script` before the source is copied: it answers
  `Parsed::Terminated(Interrupted)` and consumes the flag (`HOST-166`, `HOST-167`).
- Each crate's integration tests build into one test binary, `tests/main.rs`, generated from
  the test files and checked by the gate: 72 test executables became 15.
- The dev and test builds carry no debug information, and the gate step
  `test-binaries-check` fails when a test executable has a `.debug_` section. The stack
  requirements are also tested in the release profile and in a profile without debug
  information, in the lane `slow`.

### Fixed

- Nested arrow functions keep the parser within `ParseOptions::stack_bytes` (229.3 bytes a
  level, now 181.3; at `parser_nesting` 10,000 the stated stack overflowed), and the gate's
  check of the stack bound runs on a quarter of the stack of 10,000 levels, so it fails wherever
  the full count does.

### Host interface

- Four entries below break a host written for 0.3.0, each marked "Breaking": `get`,
  `HostObjectSpec::error_kind`, the reading of `heap_bytes`, and `HOST-70`.
- Breaking: `get` takes `&mut self`. The value read is handed to the running scope and stays
  valid until the scope ends, also when the host drops the root and calls back into the
  engine. A caller that read through a shared `&Cx` or `&HookCx` takes `&mut` instead
  (`HOST-170`).
- `live_bytes` (new, on `Agent`): what the live records hold, slots included. It falls by
  everything a sweep frees and sets the collection threshold (`HOST-171`).
- Breaking: `heap_bytes` keeps its signature and changes its reading, with `memory_bytes`: an arena's
  slots are counted by capacity, charged when the arena grows and kept while the agent lives,
  together with the collector's workspace and the atom table's buckets. A collection lowers
  `heap_bytes` only by what the freed records owned. Before, a slot was charged with each
  record and credited by the sweep that freed it, and the collector's workspace was not
  charged. A String with no code units that lands in a spare slot is no longer refused by a
  budget with no room left.
- `get_prototype_of`, `set_prototype_of`: new methods of `Cx`, the [[GetPrototypeOf]] and
  [[SetPrototypeOf]] of an object, so an interface object takes its parent's interface object
  as [[Prototype]] (`HOST-180`).
- `charge_host_bytes` (new, on `Cx` and `HookCx`): charges bytes the host holds for the agent
  to `memory_bytes` and answers a `HostBytes` (`HOST-175`, `HOST-176`).
- `HostBytes` (new): bytes the host charged for the agent; neither `Clone` nor `Copy`; dropping
  it gives them back, in a collection or at the next charge.
- `resize_host_bytes` (new, on `Cx` and `HookCx`): changes that charge in place; growing
  charges the difference first, shrinking gives it back at once.
- `credit_host_bytes` (new, on `Agent`): gives one charge back at once and answers its bytes
  (`HOST-176`).
- `charge_steps` (new, on `Cx`): charges the steps of a host function's own work to the
  running entry (`HOST-177`).
- `intrinsic` and `well_known_symbol` (new, on `Cx` and `HookCx`), `HostIntrinsic` (new, with
  `HostIntrinsic::ObjectPrototype`, `HostIntrinsic::FunctionPrototype`,
  `HostIntrinsic::ErrorPrototype`) and `WellKnownSymbol` (new, with
  `WellKnownSymbol::ToStringTag`, `WellKnownSymbol::Unscopables`): the host names these
  intrinsics and symbols from a closed list (`HOST-183`, `HOST-184`).
- A host function charges the box of its data and of its steps, and four constants state
  what a host that generates bindings can count on (`HOST-186`, `HOST-187`), each the
  measured rise plus an eighth: `HOST_FUNCTION_LIVE_BYTES` (576, a host function with a name
  of at most 32 code units, its data apart), `HOST_OBJECT_LIVE_BYTES` (256, a host object,
  its data apart), `PROPERTY_LIVE_BYTES` (448, one definition of a new property, averaged
  over 300 on one object) and `BINDINGS_REALM_HEAP_BYTES` (381,696, a realm of 300 host
  functions and 40 host objects with 600 definitions, arena growth included). A release
  that raises one names it here.
- Breaking: `HostObjectSpec::error_kind` (new field; a literal adds `error_kind: None`) gives
  a host object an [[ErrorData]] slot, as Web IDL gives a `DOMException`: `Error.isError`
  answers true for it (`HOST-179`).
- `error_summary` (new, on `Cx` and `HookCx`), `Agent::error_summary` (new) and `ErrorSummary`
  (new), with `ErrorSummary::kind` and `ErrorSummary::message`: the host reads whether a value
  is an error object, the kind of the constructor that made it and its own `message`, without
  running code (`HOST-179`).
- `last_entry_error_site` (new, on `Agent`): after an entry that answered `Parsed::Errors` or
  `Throw`, where the error arose; after any other entry `None` (`HOST-172`, `HOST-173`,
  `HOST-174`).
- `ErrorSite` (new): what that read answers. `ErrorSite::line` and `ErrorSite::column` are the
  position of the first parse error or of the throwing instruction, counted from 1, a column
  in UTF-16 code units; `ErrorSite::dynamic` is true when the position is in eval code or in
  the source text of a `Function` constructor; `ErrorSite::host_defined` is the
  [[HostDefined]] of the script whose code raised it, `None` for `Function` code and indirect
  eval.
- Breaking: after `Terminated(MemoryBudget)` the agent stays `Alive`, and the next entry runs when the
  free room, `memory_bytes` less `heap_bytes()`, covers it; it ends in
  `Terminated(MemoryBudget)` again when it does not, so a host makes room first: it drops
  roots and calls `collect`, or gives bytes back with `credit_host_bytes`. `HOST-70` said
  before that the script `1` runs whatever room is left. `HOST-188`: the calls that take no
  memory answer with a room of 0. `HOST-189`: an entry the room does not cover ends the same
  way each time. `HOST-190`: with at least 3,072 bytes of room the script `1` answers
  `Normal(1)` as in a fresh agent.
- A handle the host keeps without a root is a stated weak reference (`HOST-178`): it reads
  its object while the object lives and answers `StaleHandle` after a collection freed it,
  also after its slot holds a new object. No code changed for it; it is tested now.
- `HOST-166`, `HOST-167`, `HOST-168`, `HOST-169`, `HOST-170`, `HOST-171`, `HOST-172`, `HOST-173`, `HOST-174`, `HOST-175`, `HOST-176`, `HOST-177`, `HOST-178`, `HOST-179`, `HOST-180`, `HOST-181`, `HOST-182`, `HOST-183`, `HOST-184`, `HOST-185`, `HOST-186`, `HOST-187`, `HOST-188`, `HOST-189`, `HOST-190`: new requirements.
- `HOST-29`, `HOST-52`, `HOST-70`, `HOST-102`: changed requirements.

### Limits of this release

- Not in the language yet: regular expression literals, identifiers outside ASCII, and of
  what came after ES5 everything but template literals without a tag, `let` and `const`,
  arrow functions, default and rest parameters and object destructuring. Array patterns,
  spread, `for`-`of`, computed property names, classes, generators, promises and modules are
  refused with a `SyntaxError` that names the delivery slice that brings them.
  [`docs/design/engine.md`](docs/design/engine.md), section 12, lists the nineteen delivery
  slices and what each brings.
- The builtins end at the core library. `Symbol`, `Map`, `Set`, `Promise`, `Reflect`, `Proxy`,
  `Date`, `RegExp`, `parseInt`, `parseFloat` and all of `Math` but `max` do not exist. A
  String method that needs the Unicode tables of a later slice refuses a code unit outside
  ASCII (`HOST-165`).
- test262: 13,575 of the 44,812 cases the gate's digest stands for pass, 30.2 %. The line
  reads `test262 total 53801 8982 7 44812 13575 31236 1`: 53,801 cases exist, 8,982 are
  excluded by recorded decision, 7 do not apply, 44,812 run, 13,575 pass, 31,236 fail, one
  ends at the memory budget. The first two delivery slices pass all their cases in all their
  runs, the third all but one, and the sixth 1,364 of 4,436
  (`test262-slice 01 31 62 0 0 31 31 0 0`, `test262-slice 02 4259 7543 0 0 4259 4259 0 0`,
  `test262-slice 03 7011 13829 0 0 7011 7010 1 0`,
  `test262-slice 06 4436 8413 0 0 4436 1364 3072 0`). A refusal never counts as a pass, also
  when the script catches it.
- The host interface: 108 of its 190 numbered requirements
  ([`docs/design/host-interface.md`](docs/design/host-interface.md)) are held by a test in
  this commit; none is pending for the first three slices. 14 of the 58 scenarios of the
  interface's model pass on the engine, and the other 44 name what they wait for. The
  interface will change before 1.0.
- The engine's own tests: `15 test binaries: 858 passed, 0 failed, 1 ignored`, the tests of
  the engine crate in the mode that collects garbage at every safe point
  (`test-collect: 2 test binaries: 684 passed, 0 failed, 1 ignored`), and the test of an
  injected engine fault (`test-faults: 1 test binaries: 1 passed, 0 failed, 524 ignored`; the
  524 are the tests that step's filter leaves out).
- No binary, no command line, and the crates are not on a package registry. To use the
  library, depend on the repository at the tag:
  `swell = { git = "https://github.com/beyond10x/swell", tag = "0.4.0" }`.
- Measured on x86_64 Linux with rustc 1.99.1 only.

## [0.3.0] - 2026-11-22

The third delivery slice, the core library, is delivered: 7,010 of its 7,011 test262 cases
pass.

### Added

- The core library of the third delivery slice: the integrity, prototype, enumeration and copy
  methods of `Object`; `Function.prototype.apply` and the source text of a function;
  `globalThis`, the URI functions and `Error.isError`; `JSON.parse` with a reviver and raw
  JSON; the iteration, search, copy, mutation and sort methods of `Array`; the access, search,
  transform and compare methods of `String`. The records of the waves name each builtin
  (`docs/plan/slice-03-wave-1.md` to `-3.md`).
- An object with more than 8 properties finds a property through an index map, and an array
  keeps its elements dense. The scan of a property list that 0.2.0 named among its limits is
  gone.
- The third delivery slice is delivered with 7,010 of its 7,011 cases
  (`test262-slice 03 7011 13829 0 0 7011 7010 1 0`). The one case that does not pass,
  `test/built-ins/String/prop-desc.js`, fails in the pinned test262 harness before the
  engine's answer is judged; `docs/design/engine.md`, section 12, states it. 624 more cases
  that need a later slice moved there with their evidence
  (`test262-moves: 1656 case(s) moved`).
- test262 after these: `test262 total 53801 8982 7 44812 12120 32692 0`, 12,120 of the 44,812
  cases that run pass (27.0 %; 7,742 in 0.2.0). `test262-refused 46581` of the 85,556 runs
  meet a refusal of a construct the parser does not have.
- A documentation site under `website/`. It types no number: `task site-data` writes its data
  from the gate's committed files, and the gate step `site-data-check` fails when the data
  differs from them.
- The host interface: 165 numbered requirements, 84 of them with a test
  (`host-requirements: 165 requirement(s), 165 line(s): 84 test, 81 pending`; 164 and 80 in
  0.2.0). `HOST-165`: a String method that needs the tables of a later slice refuses a code
  unit outside ASCII with a counted refusal.

### Changed

- The gate runs its tests under cargo-nextest, ends a test at 60 seconds, builds every test
  binary before its clock and holds its test steps to 120 seconds
  (`gate-time test-steps 100.7 of 120`). It no longer makes the full test262 run: it compares a
  digest of the run's sources with a committed one, and the full run is the lane `slow`
  (`task slow`), which a release waits for.
- The compiler is pinned in `rust-toolchain.toml` (1.99.1) for the gate and the forge alike,
  and `task check-runner` runs the gate with the forge runner's variables.
- On the forge a change of planning or prose files alone skips the build and the tests, and a
  change of the documentation site alone runs the site's data check.
- `Object.getOwnPropertySymbols` is counted with the sixth slice, where `Symbol` is.
- Eight cases of later slices that passed in 0.2.0 no longer pass. Each passed only on the
  error of a method that was missing; the method exists now, and the case fails on the part
  of a later slice it needs: one of slice 5 (`Function/prototype/apply/this-not-callable.js`,
  a regular expression literal), five of slice 6 (String cases that call a method with a
  Symbol) and two of slice 18 (`trimLeft/reference-trimStart.js`,
  `trimRight/reference-trimEnd.js`). `docs/plan/slice-03-wave-2.md` names them.

### Limits of this release

- Not in the language yet: regular expression literals, identifiers outside ASCII, and
  everything after ES5 (`let` and `const`, arrow functions, classes, generators, promises,
  modules, and the rest). A script that uses one is refused with a `SyntaxError` that names
  the delivery slice that brings it.
  [`docs/design/engine.md`](docs/design/engine.md), section 12, lists the nineteen delivery
  slices and what each brings.
- The builtins end at the core library. `Symbol`, `Map`, `Set`, `Promise`, `Reflect`, `Proxy`,
  `Date`, `RegExp`, `parseInt`, `parseFloat` and all of `Math` but `max` do not exist. A
  String method that needs the Unicode tables of a later slice refuses a code unit outside
  ASCII (`HOST-165`).
- test262: 12,120 of the 44,812 cases the gate's digest stands for pass, 27.0 %. The line
  reads `test262 total 53801 8982 7 44812 12120 32692 0`: 53,801 cases exist, 8,982 are
  excluded by recorded decision, 7 do not apply, 44,812 run, 12,120 pass, 32,692 fail, none
  ends at a budget. The first two delivery slices pass all their cases in all their runs and
  the third all but one (`test262-slice 01 31 62 0 0 31 31 0 0`,
  `test262-slice 02 4259 7543 0 0 4259 4259 0 0`,
  `test262-slice 03 7011 13829 0 0 7011 7010 1 0`). A refusal never counts as a pass, also
  when the script catches it.
- The host interface: 84 of its 165 numbered requirements
  ([`docs/design/host-interface.md`](docs/design/host-interface.md)) are held by a test in
  this commit; none is pending for the first three slices. 14 of the 58 scenarios of the
  interface's model pass on the engine, and the other 44 name what they wait for. The
  interface will change before 1.0.
- The engine's own tests: `68 test binaries: 667 passed, 0 failed, 1 ignored`, the tests of
  the engine crate in the mode that collects garbage at every safe point
  (`test-collect: 49 test binaries: 506 passed, 0 failed, 1 ignored`), and the test of an
  injected engine fault (`test-faults: 1 test binaries: 1 passed, 0 failed, 0 ignored`).
- No binary, no command line, and the crates are not on a package registry. To use the
  library, depend on the repository at the tag:
  `swell = { git = "https://github.com/beyond10x/swell", tag = "0.3.0" }`.
- Measured on x86_64 Linux with rustc 1.99.1 only.

## [0.2.0] - 2026-11-21

The second release. swell now runs the whole ES5 level of the language: a script may leave out
its semicolons, label its loops, and use `with`, `arguments`, `eval` and the global
`Function`. The first two of nineteen delivery slices are delivered, and every test262 case
of both passes. Most of the standard library and everything after ES5 is still missing; the
limits below say how much.

### Added

- The language of the second delivery slice, first part: automatic semicolon insertion,
  labelled statements, `??`, `?.`, logical assignment, optional catch binding, trailing commas
  in argument lists, numeric separators, a hashbang line, plain method definitions and
  shorthand properties in object literals.
- `Number` (with `toString` for every radix), `Boolean`, `isNaN` and `isFinite`, and the
  `toString` and `valueOf` of the String wrapper.
- The conformance runner writes one line per run with what ended it, and its host has
  `$262.evalScript`.
- The `with` statement and the `arguments` object, mapped and unmapped. A name inside the body
  of a `with` is looked up at run time, each record visited charged as one step; every other
  name keeps the slot the compiler gave it.
- `eval`, direct and indirect, and the global `Function`. A non-strict direct `eval` can add
  bindings to the scope of its caller.
- The host is asked before a string is compiled (`host_ensure_can_compile_strings`) and may
  give the code for an object passed to `eval` (`host_get_code_for_eval`).
- `Agent::refusals()`: a count of the refusals the engine raised, at parse or run time, caught
  by the script or not. The conformance runner fails a run in which it moved.
- `Array.prototype.toString`, before the rest of `Array`: `[] + ""` is `""`.
- The second delivery slice is delivered: all of its 4,259 test262 cases pass in all 7,543
  runs. 1,008 cases that need a later slice moved there, each with its evidence in
  `conformance/test262/moves.tsv`, which the gate checks (`test262-moves-check`).
- test262 after these: `test262 total 53801 8982 7 44812 7742 37070 0`, 7,742 of the 44,812
  cases that run pass (17.3 %; 3,969 in 0.1.0).
  46,493 of the 85,556 runs meet a refusal of a construct the parser does not have
  yet (53,564 ended at one in 0.1.0, where a refusal a script caught was not counted).
- The gate runs the scenarios of the host interface model against the engine itself
  (`conformance/ess`, the task `conform-engine`): `58 scenarios: 14 passed, 0 failed, 0 error,
  44 unsupported`. An unsupported scenario names the later slice or the reason it waits for,
  and a planted defect (an interrupt that does nothing) must fail a scenario.
- The model states whose realm it is: a script is parsed in a realm of the agent that is
  called, and a realm of another agent is refused as `ForeignHandle`.
- The first delivery slice is delivered: no requirement of the host interface is pending for
  it, and the gate fails if one ever is again.

### Changed

- `Limits::min_stack_bytes()` asks for 14 KiB per re-entry instead of 30 KiB. In 0.1.0 a debug
  build with full debug information could overflow the promised stack: one re-entry took up
  to 31,314 bytes. The run loop no longer holds the locals of every instruction in its frame:
  one re-entry takes up to 11,100 bytes in a debug build (through `toJSON`), and an agent
  with `reentry_depth` 1,000 and `parser_nesting` 1,000 needs a thread of 14,672,640 bytes
  (31,073,024 in 0.1.0).
- The completion value of a `try` statement whose `finally` block is left by `break` or
  `continue` is `undefined`, as the standard says; it was the value of the `try` or `catch`
  block. A script sees it through `eval` and as the result of a script.
- The design gives the global `Function`, plain method definitions and shorthand properties,
  `Number`, `Boolean`, `isNaN` and `isFinite` to the second delivery slice. The host interface
  gains three requirements (`HOST-162` to `HOST-164`), among them `Agent::refusals()`, a count
  of the refusals the engine raised. 80 of the 164 requirements have a test
  (`host-requirements: 164 requirement(s), 164 line(s): 80 test, 84 pending`; 70 in 0.1.0).

### Limits of this release

- Not in the language yet: regular expression literals, identifiers outside ASCII, and
  everything after ES5 (`let` and `const`, arrow functions, classes, generators, promises,
  modules, and the rest). A script that uses one is refused with a `SyntaxError` that names
  the delivery slice that brings it.
  [`docs/design/engine.md`](docs/design/engine.md), section 12, lists the nineteen delivery
  slices and what each brings.
- Most methods of the builtins are missing. Of `Array`, for example, `isArray`, `join`, `map`,
  `push` and `toString` exist; `Function.prototype.apply`, `JSON.parse`, `parseInt`, `Date`,
  `RegExp` and all of `Math` but `max` do not. The third delivery slice brings the core
  library.
- test262: 7,742 of the 44,812 cases the gate runs pass, 17.3 %. Its line reads
  `test262 total 53801 8982 7 44812 7742 37070 0`: 53,801 cases exist, 8,982 are excluded by
  recorded decision (`Temporal`, `Intl` and proposals at stage 3), 7 do not apply, 44,812
  run, 7,742 pass, 37,070 fail, none ends at a budget. The first two delivery slices pass all
  their cases in all their runs (`test262-slice 01 31 62 0 0 31 31 0 0`,
  `test262-slice 02 4259 7543 0 0 4259 4259 0 0`).
- What that number says: the second slice counted 5,267 cases before its close; 1,008 of them
  need a construct or a builtin of a later slice and are counted there now
  (`test262-moves: 1032 case(s) moved`, 24 of them cases of the third slice that need `**`).
  A refusal never counts as a pass, also when the script catches it: `test262-refused 46493`
  of the 85,556 runs meet one.
- A property is found by a scan of its object's property list, and the comparisons of that
  scan are not charged to the step budget: a script with very large objects runs longer than
  its step count says.
- The host interface: 80 of its 164 numbered requirements
  ([`docs/design/host-interface.md`](docs/design/host-interface.md)) are held by a test in
  this commit (`host-requirements: 164 requirement(s), 164 line(s): 80 test, 84 pending`);
  none is pending for the first two slices. 14 of the 58 scenarios of the interface's model
  pass on the engine, and the other 44 name what they wait for. The interface will change
  before 1.0.
- The engine's own tests: `62 test suites: 341 passed, 0 failed, 1 ignored`, the same tests of
  the engine crate in the mode that collects garbage at every safe point (`test-collect: 38
  test suites: 238 passed, 0 failed, 1 ignored`), and the test of an injected engine fault
  (`test-faults: 1 test suites: 1 passed, 0 failed, 0 ignored`).
- No binary, no command line, and the crates are not on a package registry. To use the
  library, depend on the repository at the tag:
  `swell = { git = "https://github.com/beyond10x/swell", tag = "0.2.0" }`.
- Measured on x86_64 Linux with rustc 1.99.1 only.

## [0.1.0] - 2026-11-21

The first release. swell is an ECMAScript engine written from scratch in Rust, with no
third-party crate and no unsafe code. This release runs scripts of the ES5 level of the
language; it is a small part of the standard, and the limits below say how small.

### Added

- The library crate `swell` (`crates/swell`): a host creates an agent with limits and seeds
  (`Agent::new`), creates a realm (`create_realm`), parses a source (`parse_script`) and
  evaluates it (`evaluate_script`), calls and constructs functions (`Agent::call`,
  `Agent::construct`), and works with values inside a scope (`with_cx`).
- The language of this release: the ES5 grammar in strict and non-strict mode, with the early
  errors of strict code. A construct of a later part of the language is refused by the parser
  with a `SyntaxError` whose message names the delivery slice that brings it, for example
  `class is not supported before slice 8`.
- Bounded execution. A run has a step budget and a memory budget, and an interrupt handle ends
  it from another thread: the run ends with an outcome the host reads
  (`Terminated(StepBudget)`, `Terminated(MemoryBudget)`, `Terminated(Interrupted)`), and no
  `catch` or `finally` block of the script runs after it. Frame depth, re-entry depth and
  string length are limited by a `RangeError`, parser nesting by a `SyntaxError`.
  `Limits::min_stack_bytes()` states the thread stack an agent needs for its limits.
- No ambient authority: the engine reads no file, clock, random source or environment
  variable. What a script may observe of the outside comes through the host's hooks, and two
  runs with the same seeds and the same hook answers are the same.
- Misuse of the interface has an answer: a stale, released or foreign handle gets
  `Err(StaleHandle)` or `Err(ForeignHandle)`, and a broken invariant of the engine ends the
  run with `Terminated(EngineFault)` and leaves the agent faulted. A seeded generator of call
  sequences holds this in the gate.
- The builtins that the test262 harness files call: members of `Object`, `Function.prototype`,
  `Array`, `String`, `Math` and `JSON` (`JSON.stringify` among them), the Error constructors,
  and bound functions.
- The supporting crates: `swell-syntax` (lexer and parser), `swell-compiler` (bytecode),
  `swell-num` (number parsing and printing, the keyed hash) and `swell-unicode`.
- The conformance runner `swell-test262`: it runs every test262 case that is not excluded, as
  written and in strict mode, each run in a fresh agent and realm under a step and a memory
  budget, with `print` and `$262` from its host.
- The gate, `task check`, which pins test262 by commit and checksum and holds the counts below.

### Limits of this release

- Not in the language yet: `eval`, `with`, the `arguments` object, labels, automatic semicolon
  insertion (a statement needs its semicolon), regular expression literals, and everything
  after ES5 (`let` and `const`, arrow functions, classes, generators, promises, modules, and
  the rest). The global `Function` and most methods of the builtins are missing.
  [`docs/design/engine.md`](docs/design/engine.md), section 12, lists the nineteen delivery
  slices and what each brings.
- test262: 3,969 of the 44,812 cases the gate runs pass, 8.9 %. Its line reads
  `test262 total 53801 8982 7 44812 3969 40843 0`: 53,801 cases exist, 8,982 are excluded by
  recorded decision (`Temporal`, `Intl` and proposals at stage 3), 7 do not apply, 44,812
  run, 3,969 pass, 40,843 fail, none ends at a budget. The first delivery slice, the test262
  harness itself, passes its 31 cases in all 62 runs (`test262-slice 01 31 62 0 0 31 31 0 0`).
- What that number says: a construct the parser does not have yet is refused, and a refusal
  never counts as the `SyntaxError` a negative case asks for. 53,564 of the 85,556 runs end at
  such a refusal (`test262-refused 53564`). A case outside the first slice passes when it
  needs only the ES5 grammar and the builtins above; 269 negative cases pass on a generic
  syntax error, and 129 passing cases hold no assertion and pass by not throwing.
- The host interface: 70 of its 161 numbered requirements
  ([`docs/design/host-interface.md`](docs/design/host-interface.md)) are held by a test in
  this commit (`host-requirements: 161 requirement(s), 161 line(s): 70 test, 91 pending`);
  none is pending for the first slice. The interface will change before 1.0.
- The engine's own tests: `55 test suites: 268 passed, 0 failed, 1 ignored`, the same tests of
  the engine crate in the mode that collects garbage at every safe point (`test-collect: 31
  test suites: 194 passed, 0 failed, 1 ignored`), and the test of an injected engine fault
  (`test-faults: 1 test suites: 1 passed, 0 failed, 0 ignored`).
- No binary, no command line, and the crates are not on a package registry. To use the
  library, depend on the repository at the tag:
  `swell = { git = "https://github.com/beyond10x/swell", tag = "0.1.0" }`.
- Measured on x86_64 Linux with rustc 1.99.1 only.

[Unreleased]: https://github.com/beyond10x/swell/compare/0.13.0...HEAD
[0.13.0]: https://github.com/beyond10x/swell/releases/tag/0.13.0
[0.12.0]: https://github.com/beyond10x/swell/releases/tag/0.12.0
[0.11.0]: https://github.com/beyond10x/swell/releases/tag/0.11.0
[0.10.0]: https://github.com/beyond10x/swell/releases/tag/0.10.0
[0.9.1]: https://github.com/beyond10x/swell/releases/tag/0.9.1
[0.9.0]: https://github.com/beyond10x/swell/releases/tag/0.9.0
[0.8.0]: https://github.com/beyond10x/swell/releases/tag/0.8.0
[0.7.0]: https://github.com/beyond10x/swell/releases/tag/0.7.0
[0.6.0]: https://github.com/beyond10x/swell/releases/tag/0.6.0
[0.5.0]: https://github.com/beyond10x/swell/releases/tag/0.5.0
[0.4.0]: https://github.com/beyond10x/swell/releases/tag/0.4.0
[0.3.0]: https://github.com/beyond10x/swell/releases/tag/0.3.0
[0.2.0]: https://github.com/beyond10x/swell/releases/tag/0.2.0
[0.1.0]: https://github.com/beyond10x/swell/releases/tag/0.1.0
