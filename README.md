<div align="center">
<picture><source media="(prefers-color-scheme: dark)" srcset="docs/img/swell-logo-dark.svg"><img alt="swell" src="docs/img/swell-logo.svg" width="320"></picture>

**An ECMAScript (JavaScript) engine written from scratch in Rust.**

[Docs](https://beyond10x.github.io/swell/) · [Releases](https://github.com/beyond10x/swell/releases) · [Changelog](CHANGELOG.md)
</div>

# swell

swell runs JavaScript. It parses a script or a module, compiles it to bytecode and interprets
it. It is written to be embedded by [surf](https://github.com/beyond10x/surf), a browser built
from scratch. It is a project of its own: any program that runs JavaScript it does not trust
can use it.

## State

swell runs scripts and modules of the ECMA-262 draft it pins, with Annex B, in both modes,
under a step budget and a memory budget.
Its gate holds the test262 counts: 44,310 of the 44,812 cases that run pass (98.9 %), measured
on 2026-12-01.
Seventeen of nineteen delivery slices are delivered:

| slice | what it holds | cases |
|---|---|---|
| 1 | the test262 harness itself | 31, every one passes |
| 2 | the ES5-level language with `with`, `arguments`, `eval` and the global `Function` | 4,259, every one passes |
| 3 | the core library: `Object`, `Function`, `Array`, `String`, `JSON`, `globalThis`, the URI functions | 7,010 of 7,011 pass |
| 4 | numbers and dates: `Date`, `Math`, `Number`, `parseInt`, `parseFloat` and the operator `**` | 1,681, every one passes |
| 5 | regular expressions: `RegExp`, its flags with `v`, named groups, lookbehind, Unicode properties, and the `String` methods that take one | 2,724, every one passes |
| 6 | bindings and iteration: `let`, `const`, templates, arrow functions, destructuring, spread, `Symbol`, iterators, `for`-`of` | 3,898, every one passes |
| 7 | generators: generator functions and methods, `yield`, `yield*` and the `GeneratorFunction` constructor | 1,472, every one passes |
| 8 | classes: class declarations and expressions, `extends` and `super`, `new.target`, public and private fields, methods and accessors, `#x in`, static blocks | 9,478, every one passes |
| 9 | collections, proxies and reflection: `Map`, `Set` with the set methods, `WeakMap`, `WeakSet`, `Proxy`, `Reflect`, and the host's overrides of the internal methods | 1,858, every one passes |
| 10 | promises and `async`: `Promise` with its statics, `async` functions and methods, `await`, `for await`, async generators and `Array.fromAsync` | 3,759, every one passes |
| 11 | modules: `import` and `export` declarations, module records with loading, linking and evaluation through the host's load hook, namespace objects, top-level `await`, `import.meta`, JSON modules and `import()` | 1,294, every one passes |
| 12 | BigInt: values and literals, the operators, comparison with Numbers, `BigInt` and its methods | 391, every one passes |
| 13 | binary data: `ArrayBuffer` with resize, transfer and detach, the twelve typed arrays with their methods, `Float16Array`, `DataView`, base64 and hex of `Uint8Array` | 3,206, every one passes |
| 15 | iterator helpers and resources: `Iterator` with its helper methods, `Iterator.concat`, `zip` and `zipKeyed`, `chunks` and `windows`; `using` and `await using`, `DisposableStack` and `AsyncDisposableStack` | 1,304, every one passes |
| 16 | weak references: `WeakRef` and `FinalizationRegistry`, with cleanup jobs the host runs | 97, every one passes |
| 17 | tail calls: a call in tail position of strict code replaces its frame | 35, every one passes |
| 18 | Annex B: `__proto__`, the legacy accessors of `Object.prototype`, functions in blocks of non-strict code, HTML-like comments, `escape` and `unescape`, the HTML methods of `String`, `RegExp.prototype.compile`, the [[IsHTMLDDA]] slot | 1,201, every one passes |

Two slices are not delivered: slice 14, shared memory and `Atomics` (598 cases, none of the
479 that run passes yet), and slice 19, the staging tests of test262 (612 of 634 cases pass).
`Temporal`, ECMA-402 (`Intl`) and the stage 3 proposals are excluded by recorded decision
and come later.

A delivered slice passes the test262 cases it holds, but for an exception the design states.
The slices are not delivered in the order of their numbers, and a case is counted in the slice
delivered last among the parts it needs: a `RegExp` case that uses `Symbol` counts in slice 5.

What exists, measured on 2026-12-01:

- The design, [`docs/design/engine.md`](docs/design/engine.md): what swell targets, how it is
  built, how it is measured, and the order in which it is delivered.
- The host interface, specified before its code:
  [`docs/design/host-interface.md`](docs/design/host-interface.md) has 236 numbered
  requirements, and 233 of them have a test; the 3 others wait for slice 14. An ESS model
  under [`spec/`](spec/) has 60 scenarios. All 60 pass on ESS's interpreter. The gate runs
  them against the engine too, and 24 pass there; the engine's target does not support the
  36 others yet.
- The gate, `task check`: test262 pinned by commit and checksum, the Unicode 17.0.0 data
  pinned by checksum, both specifications checked, and 162 planted scripts, each a defect
  that the gate must refuse. Its test steps have a budget of 120 seconds and a test is ended
  at 60.
- The test262 runner, `swell-test262`. It reads all 53,801 cases, excludes 8,982 by recorded
  decision and runs the rest in both modes under budgets. It counts them per directory, per
  delivery slice and per section of ECMA-262 (43). Its 288 lines are compared
  with a committed file on every run.
- Refusals. A construct the parser does not have is refused, and a refusal never counts
  as a pass, also when the script catches its `SyntaxError`. The engine counts its refusals:
  none of the 85,556 runs meets one.
- The parts of the engine:

  | part | crate |
  |---|---|
  | the parser for scripts and modules | `crates/syntax` |
  | the compiler to bytecode | `crates/compiler` |
  | the heap with its collector, the values, objects, realms, the interpreter, the builtins and the host interface | `crates/swell` |
  | number parsing and printing, the math functions, date arithmetic, BigInt arithmetic, the element codecs of the typed arrays | `crates/num` |
  | the regular expression compiler and matcher | `crates/regexp` |
  | the Unicode tables and their generator | `crates/unicode`, `crates/unicode-gen` |
  | the `swell` shell binary | `crates/cli` |
  | the test262 runner | `crates/test262` |

Releases are listed in [`CHANGELOG.md`](CHANGELOG.md), each with what works and its limits.
[`docs/releasing.md`](docs/releasing.md) says how one is cut.

The one case of slice 3 that does not pass, `test/built-ins/String/prop-desc.js`, fails in
the pinned test262 harness before the engine's answer is judged;
[the design, section 12](docs/design/engine.md#12-delivery-order) states it.

Slice 6, bindings and iteration, was delivered on 2026-11-23: `let` and `const`, template
literals with and without a tag, arrow functions, default and rest parameters, object and
array destructuring, computed property names, spread in objects, arrays and calls, `Symbol`,
the iterator protocol, `for`-`of`, function declarations in blocks and `Array.from`. All
3,898 of its cases pass in all 7,351 runs; 402 cases that also need slice 4 or 5 are counted
there. Slice 5, regular expressions, and slice 7, generators, were delivered on 2026-11-24:
all 2,724 cases of slice 5 pass in all 5,441 runs and all 1,472 cases of slice 7 in all
2,801 runs. Slice 10, promises and `async` functions, was delivered on 2026-11-24 too: all
3,759 of its cases pass in all 7,258 runs; it is in release `0.9.0`. Slice 4, numbers and
dates, was delivered on 2026-11-26: all 1,681 of its cases pass in all 3,320 runs. Slices 9
and 8 were delivered on 2026-11-27, slices 11 and 12 on 2026-11-29, slices 17, 13, 18 and
15 on 2026-11-30, and slice 16 on 2026-12-01. The slices are taken in the order the first user,
a browser, needs them: 6, 5, 7, 10, 4, 9.

## What swell is

- An interpreter for the language of ECMA-262, the ECMAScript standard, held to test262, the
  standard's own test suite.
- A library with a narrow host interface. The program that embeds it supplies the clock, the time
  zone, random numbers, module loading and the scheduling of jobs. swell has no other way to reach
  files, the network, time or randomness, so a run repeats exactly when the host's answers do.
- Built for hostile input. A script cannot hang, crash or exhaust the program that runs it.
  Every run has a step budget, a memory budget and depth limits, and each one ends the run with
  an outcome the host can read.

## What swell is not

- Not fast first. It has no just-in-time compiler and never writes machine code.
- Not a wrapper around V8, SpiderMonkey, JavaScriptCore or any other engine.
- Not complete. Nothing is marked complete yet.
- Not a browser. The DOM and everything else a web page sees beyond the language belong to the
  program that embeds swell.

## Principles

| # | principle | rule |
|---|---|---|
| 1 | Specification first | ECMA-262 states the language. swell follows it by its section numbers and terms. |
| 2 | Complete means complete | A part of the standard is marked complete only when every test262 case for it passes and nothing of it is left out. Counts are measured per directory: cases that exist, run and pass. |
| 3 | No third-party code in what ships | The Rust standard library and the operating system only. |
| 4 | No unsafe code | Every crate forbids it. No just-in-time compiler, no executable memory. |
| 5 | No ambient authority | Everything from outside comes through the host interface. |
| 6 | Bounded | Steps, memory, stack depth and regular expression matching have limits. |
| 7 | Small | Nothing is added before a planned step needs it. |

## How it is built

Three texts say what swell must do. Each is held by something that runs.

| text | where it is | what holds it |
|---|---|---|
| The language | ECMA-262 at a pinned commit | test262 at a pinned commit. The gate counts the cases that exist, are excluded, run and pass, per directory and per delivery slice. |
| The host interface, the part a model can state | An [ESS](https://github.com/beyond10x/ess) model under [`spec/`](spec/) of agents, realms, scripts, modules and jobs, their commands and outcomes | The model validates. Its 60 scenarios pass on ESS's interpreter. 18 of them run against the engine itself. The other 42 state the later slice or the reason they wait for. ESS states about half of the interface: the model has 53 places marked as not expressible. |
| The host interface, the rest | Numbered requirements in `docs/design/host-interface.md`: values, hooks that answer the engine, host objects, budgets, determinism | Each is tied to a test or to a written omission, and the gate checks that. |

The specification comes first and the code second. The engine is written by hand against it,
by agents, in planned and reviewed steps.

## Licence

Apache-2.0, as surf: [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE). If you use swell, say so and
name beyond10x.
