//! RegExp objects (ECMA-262 22.2, `#sec-regexp-regular-expression-objects`): the constructor
//! (`#sec-regexp-pattern-flags`) with RegExpAlloc and RegExpInitialize, `%RegExp.prototype%`
//! with `exec`, `test`, `toString` and the accessors of the flags and the source, RegExpExec and
//! RegExpBuiltinExec with the match array, the literal evaluated to a new object at each
//! evaluation (`#sec-regular-expression-literals-runtime-semantics-evaluation`), and the bounds
//! of `docs/design/engine.md`, decision 7: the steps of the matcher and of the pattern, the
//! memory of the backtrack stack and of the program, the interrupt and the re-entries. Run
//! also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use support::host::{TestHost, agent_with, global, key, limits, object, realm, stack_with_room};
use support::script::{Outcome, define_function, eval, eval_text, parse, run_both};
use support::stack::{BUILTINS_REENTRY, on_bounded_stack, reach_through, stack_limits, test_path};
use swell::{
    Agent, Completion, Cx, HostCall, Limits, Outcome as HostOutcome, Realm, Termination, Value,
};

/// `true`, as an outcome.
fn yes() -> Outcome {
    Outcome::Normal("true".to_string())
}

/// Each script answers `true`, as written and with a `"use strict";` prologue, each run in an
/// agent of its own.
fn all_true(scripts: &[&str]) {
    for script in scripts {
        let (sloppy, strict) = run_both(script);
        assert_eq!(sloppy, yes(), "sloppy: {script}");
        assert_eq!(strict, yes(), "strict: {script}");
    }
}

/// An agent with `limits` and a realm.
fn agent_and_realm(limits: Limits) -> (Agent<TestHost>, Realm) {
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    (agent, realm)
}

/// A count of a test whose claim shows at any count: `default` in the default mode and
/// `collect` with the feature `collect-every-safe-point`, where every instruction collects.
fn mode_count(default: u32, collect: u32) -> u32 {
    if cfg!(feature = "collect-every-safe-point") {
        collect
    } else {
        default
    }
}

/// `#sec-regexp-pattern-flags`: `RegExp` called and constructed with a String, with a RegExp
/// (read by its slots, the flags replaced when given) and with a RegExp-like object (an object
/// whose `@@match` is true, read by Get of `source` and `flags`); called with a RegExp or a
/// RegExp-like object whose `constructor` is `RegExp` and no flags it answers its argument.
/// RegExpAlloc gives the object `%RegExp.prototype%` and an own `lastIndex` { [[Writable]]:
/// true, [[Enumerable]]: false, [[Configurable]]: false } that RegExpInitialize sets to 0; the
/// constructor's `length` is 2 and `RegExp[@@species]` answers its this value.
#[test]
fn the_constructor_called_and_constructed_with_a_string_a_regexp_and_a_regexp_like_object() {
    all_true(&[
        r#"var r = new RegExp("a+", "g");
           var d = Object.getOwnPropertyDescriptor(r, "lastIndex");
           r instanceof RegExp && Object.getPrototypeOf(r) === RegExp.prototype &&
             r.source === "a+" && r.flags === "g" && r.lastIndex === 0 &&
             d.writable === true && d.enumerable === false && d.configurable === false &&
             Object.getOwnPropertyNames(r).join() === "lastIndex" &&
             RegExp("b") instanceof RegExp && RegExp("b").source === "b" &&
             new RegExp().source === "(?:)" && new RegExp(undefined, undefined).flags === "" &&
             new RegExp(1).source === "1" && RegExp.length === 2 && RegExp.name === "RegExp""#,
        r#"var s = /x/g;
           var t = new RegExp(s);
           var u = new RegExp(s, "y");
           RegExp(s) === s && t !== s && t.source === "x" && t.flags === "g" &&
             u.source === "x" && u.flags === "y" && RegExp(s, "m") !== s &&
             RegExp(s, "m").flags === "m""#,
        r#"var like = { source: "q", flags: "m", constructor: RegExp };
           like[Symbol.match] = true;
           var c = new RegExp(like);
           var d = new RegExp(like, "g");
           RegExp(like) === like && c !== like && c.source === "q" && c.flags === "m" &&
             d.source === "q" && d.flags === "g" &&
             new RegExp({ source: "q", toString: function () { return "z"; } }).source === "z""#,
        r#"var d = Object.getOwnPropertyDescriptor(RegExp, Symbol.species);
           var p = Object.getOwnPropertyDescriptor(RegExp, "prototype");
           RegExp[Symbol.species] === RegExp && d.set === undefined &&
             d.get.name === "get [Symbol.species]" && d.get.call(1) === 1 &&
             d.enumerable === false && d.configurable === true &&
             p.writable === false && p.enumerable === false && p.configurable === false &&
             RegExp.prototype.constructor === RegExp &&
             Object.getPrototypeOf(RegExp.prototype) === Object.prototype"#,
    ]);
}

/// RegExpInitialize (`#sec-regexpinitialize`): a flag that is not one of `d g i m s u v y`, a
/// flag written twice and a pattern that is not valid each throw a `SyntaxError` of the
/// current realm, the `RegExp` of another realm one of that realm, with the message of
/// `swell-regexp` and no position after it; none is a refusal, so `refusals()` stays 0.
#[test]
fn an_invalid_pattern_or_flags_throw_a_syntax_error_of_the_realm() {
    let (mut agent, realm) = agent_and_realm(limits());
    for (source, message) in [
        (r#"new RegExp("(")"#, "unterminated group"),
        (
            r#"new RegExp("a", "gg")"#,
            "repeated regular expression flag",
        ),
        (r#"new RegExp("a", "x")"#, "invalid regular expression flag"),
        (
            r#"RegExp("a{2,1}")"#,
            "numbers out of order in {} quantifier",
        ),
        (r#"new RegExp("a", "uv")"#, "the flags u and v together"),
        (
            r#"new RegExp("a", "gimsuydx")"#,
            "invalid regular expression flag",
        ),
        (
            r#"new RegExp("\\k<a>(?<b>c)")"#,
            "a reference to a group name no group has",
        ),
    ] {
        let script = format!(
            "try {{ {source}; \"no error\"; }} catch (e) {{ (e instanceof SyntaxError) + \": \" + e.message; }}"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Normal(format!("\"true: {message}\"")),
            "{source}"
        );
    }
    assert_eq!(agent.refusals(), 0);

    let other = support::host::realm(&mut agent);
    let other_global = global(&mut agent, &other);
    let this_global = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let this = object(cx, &this_global);
            let that = object(cx, &other_global);
            let name = key(cx, "other");
            cx.set(this, name, Value::Object(that), true)
                .unwrap()
                .unwrap();
        })
        .unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "try { new other.RegExp(\"(\"); false; } catch (e) { e instanceof other.SyntaxError && !(e instanceof SyntaxError); }"
        ),
        yes()
    );
    assert_eq!(agent.refusals(), 0);
}

/// The accessors of `%RegExp.prototype%`: `flags` (`#sec-get-regexp.prototype.flags`) reads
/// the eight flags by Get in the order `d g i m s u v y`, of any object; each flag's getter
/// reads [[OriginalFlags]] (RegExpHasFlag, `#sec-regexphasflag`); `source` answers
/// EscapeRegExpPattern (`#sec-escaperegexppattern`) of [[OriginalSource]]: `/` and the line
/// terminators escaped, `(?:)` for the empty pattern, and a pattern that evaluates to the same
/// matcher.
#[test]
fn flags_and_source_read_the_original_flags_and_pattern() {
    all_true(&[
        r#"var r = new RegExp("a", "yusmgd");
           r.flags === "dgmsuy" && r.hasIndices && r.global && r.multiline && r.dotAll &&
             r.unicode && r.sticky && r.ignoreCase === false && r.unicodeSets === false &&
             /a/.flags === "" && /a/.global === false && /a/g.global === true &&
             /a/m.multiline && /a/s.dotAll && /a/u.unicode && /a/y.sticky && /a/d.hasIndices"#,
        r#"var get = Object.getOwnPropertyDescriptor(RegExp.prototype, "flags").get;
           var read = [];
           var o = {};
           ["hasIndices", "global", "ignoreCase", "multiline", "dotAll", "unicode",
            "unicodeSets", "sticky"].forEach(function (name) {
             Object.defineProperty(o, name, { get: function () { read.push(name); return name !== "global"; } });
           });
           get.call(o) === "dimsuvy" && read.join() ===
             "hasIndices,global,ignoreCase,multiline,dotAll,unicode,unicodeSets,sticky" &&
             get.call({ global: 1, sticky: "x", unicode: 0 }) === "gy""#,
        r#"new RegExp("/").source === "\\/" && new RegExp("\n").source === "\\n" &&
             new RegExp("\r  ").source === "\\r\\u2028\\u2029" &&
             new RegExp("").source === "(?:)" && /[/]/.source === "[/]" &&
             new RegExp("\\/").source === "\\/" && /a\/b/.source === "a\\/b" &&
             eval("/" + new RegExp("a/b\n").source + "/").test("a/b\n") &&
             eval("/" + new RegExp("[/]").source + "/").test("/")"#,
    ]);
}

/// RegExpBuiltinExec (`#sec-regexpbuiltinexec`): the match array has the captures, `index`,
/// `input` and `groups` (an object with a null prototype holding the named captures, or
/// undefined for a pattern with no group name), and under `d` `indices`, an Array of the pairs
/// of each capture with its own `groups` (MakeMatchIndicesIndexPairArray,
/// `#sec-makematchindicesindexpairarray`); a capture that did not participate is undefined,
/// and no match is `null`. Of two groups of one name the one that participated answers.
#[test]
fn exec_answers_the_match_array_with_index_input_groups_and_indices() {
    all_true(&[
        r#"var m = /(?<y>\d{4})-(\d\d)(x)?/d.exec("on 2024-11 now");
           Array.isArray(m) && m.length === 4 && m.index === 3 && m.input === "on 2024-11 now" &&
             m[0] === "2024-11" && m[1] === "2024" && m[2] === "11" && m[3] === undefined &&
             Object.keys(m).join() === "0,1,2,3,index,input,groups,indices" &&
             Object.getPrototypeOf(m.groups) === null && m.groups.y === "2024" &&
             Object.keys(m.groups).join() === "y" &&
             m.indices.length === 4 && m.indices[0].join() === "3,10" &&
             m.indices[1].join() === "3,7" && m.indices[2].join() === "8,10" &&
             m.indices[3] === undefined && Object.getPrototypeOf(m.indices.groups) === null &&
             m.indices.groups.y.join() === "3,7""#,
        r#"var m = /a(b)?/.exec("xa");
           var n = /(?<k>a)|(?<k>b)/.exec("b");
           var e = /(?:)/.exec("");
           /a/.exec("b") === null && m.groups === undefined && !("indices" in m) &&
             m.length === 2 && m[1] === undefined && m.index === 1 &&
             n.groups.k === "b" && n[1] === undefined && n[2] === "b" &&
             e.length === 1 && e[0] === "" && e.index === 0 &&
             /(?<k>a)|(?<k>b)/d.exec("b").indices.groups.k.join() === "0,1" &&
             RegExp.prototype.exec.call(/b/, { toString: function () { return "ab"; } }).index === 1"#,
        r#"var thrown = 0;
           [1, {}, RegExp.prototype].forEach(function (v) {
             try { RegExp.prototype.exec.call(v, "a"); } catch (e) { if (e instanceof TypeError) thrown++; }
           });
           thrown === 3"#,
    ]);
}

/// Positions are code unit indices in every mode (`docs/design/engine.md`, decision 7, "How
/// `swell-regexp` charges its work", item 3): under `u` `index`, `lastIndex` and `indices`
/// count the code units of a surrogate pair as two; a match does not start on the second unit
/// of a pair, and a `lastIndex` there starts the try at the pair's first unit while `index` is
/// the `lastIndex` the search was given (RegExpBuiltinExec, step 13.b).
#[test]
fn positions_are_code_unit_indices_under_u() {
    all_true(&[r#"var s = "😀ab";
           var g = /b/gu;
           var first = g.exec(s);
           var d = /a/du.exec(s);
           var one = /./gu;
           one.lastIndex = 1;
           var m = one.exec(s);
           var plain = /./g;
           plain.lastIndex = 1;
           var p = plain.exec(s);
           var dot = /./ug;
           dot.exec("𝌆");
           first.index === 3 && g.lastIndex === 4 && d.index === 2 &&
             d.indices[0].join() === "2,3" && m.index === 1 && m[0] === "\ude00" &&
             one.lastIndex === 2 && p.index === 1 && p[0] === "\ude00" && plain.lastIndex === 2 &&
             /\udf06/u.exec("𝌆") === null && /\udf06/.exec("𝌆").index === 1 &&
             dot.lastIndex === 2"#]);
}

/// RegExpBuiltinExec, steps 2 to 13: with `g` or `y` a match sets `lastIndex` to its end and a
/// failure to 0, also past the end of the String; `y` tries only at `lastIndex`; without
/// either `lastIndex` is read (ToLength) and left as it is. A `lastIndex` that cannot be set
/// throws a `TypeError`.
#[test]
fn exec_moves_last_index_with_g_and_y_and_resets_it_on_a_failure() {
    all_true(&[
        r#"var g = /a/g;
           var s = "aba";
           g.exec(s).index === 0 && g.lastIndex === 1 && g.exec(s).index === 2 &&
             g.lastIndex === 3 && g.exec(s) === null && g.lastIndex === 0 &&
             g.exec(s).index === 0"#,
        r#"var y = /a/y;
           var first = y.exec("ba");
           var after = y.lastIndex;
           y.lastIndex = 1;
           var second = y.exec("ba");
           first === null && after === 0 && second.index === 1 && y.lastIndex === 2"#,
        r#"var n = /a/;
           n.lastIndex = 5;
           var big = /a/g;
           big.lastIndex = 10;
           var read = 0;
           var counted = /a/;
           counted.lastIndex = { valueOf: function () { read++; return 7; } };
           counted.exec("a");
           n.exec("a").index === 0 && n.lastIndex === 5 && big.exec("a") === null &&
             big.lastIndex === 0 && read === 1 && typeof counted.lastIndex === "object""#,
        r#"var f = /a/g;
           Object.defineProperty(f, "lastIndex", { writable: false, value: 0 });
           var thrown = false;
           try { f.exec("b"); } catch (e) { thrown = e instanceof TypeError; }
           thrown"#,
    ]);
}

/// `RegExp.prototype.test` (`#sec-regexp.prototype.test`) through RegExpExec
/// (`#sec-regexpexec`): a callable `exec` is called with the String and its answer, an object
/// or null, decides; another answer is a `TypeError`; without a callable `exec` an object with
/// [[RegExpMatcher]] is matched by RegExpBuiltinExec and any other object is a `TypeError`.
#[test]
fn test_answers_through_a_user_exec() {
    all_true(&[
        r#"var calls = [];
           var o = { exec: function (s) { calls.push(this === o && s); return s === "x" ? {} : null; } };
           var r = /a/;
           r.exec = 1;
           var q = /a/;
           q.exec = function () { return null; };
           RegExp.prototype.test.call(o, "x") === true && RegExp.prototype.test.call(o, "y") === false &&
             calls.join() === "x,y" && r.test("a") === true && q.test("a") === false &&
             /a/.test("ba") === true && /a/.test("b") === false"#,
        r#"var thrown = 0;
           [{ exec: function () { return 1; } }, { exec: 1 }, { exec: function () { return "x"; } }]
             .forEach(function (o) {
               try { RegExp.prototype.test.call(o, "a"); } catch (e) { if (e instanceof TypeError) thrown++; }
             });
           try { RegExp.prototype.test.call(1, "a"); } catch (e) { if (e instanceof TypeError) thrown++; }
           thrown === 4"#,
    ]);
}

/// `RegExp.prototype.toString` (`#sec-regexp.prototype.tostring`): `/`, ToString of Get of
/// `source`, `/` and ToString of Get of `flags`, of any object; a primitive this is a
/// `TypeError`.
#[test]
fn to_string_reads_source_and_flags_by_get() {
    all_true(&[r#"var thrown = false;
           try { RegExp.prototype.toString.call(1); } catch (e) { thrown = e instanceof TypeError; }
           RegExp.prototype.toString.call({ source: "x", flags: "yz" }) === "/x/yz" &&
             /a\/b/g.toString() === "/a\\/b/g" && String(new RegExp("/")) === "/\\//" &&
             RegExp.prototype.toString() === "/(?:)/" && String(new RegExp("", "dg")) === "/(?:)/dg" &&
             thrown"#]);
}

/// RegExpHasFlag (`#sec-regexphasflag`) and `get RegExp.prototype.source`
/// (`#sec-get-regexp.prototype.source`): for `%RegExp.prototype%` itself the getters of the
/// flags answer undefined and `source` answers `(?:)`; any other object without the slots and
/// any primitive is a `TypeError`. Each is an accessor with no setter, named `get <name>`, not
/// enumerable and configurable.
#[test]
fn the_flag_getters_answer_undefined_for_the_prototype_and_throw_for_other_objects() {
    all_true(&[
        r#"var names = ["dotAll", "global", "hasIndices", "ignoreCase", "multiline",
                        "sticky", "unicode", "unicodeSets"];
           var ok = true;
           names.forEach(function (name) {
             var d = Object.getOwnPropertyDescriptor(RegExp.prototype, name);
             ok = ok && RegExp.prototype[name] === undefined && d.set === undefined &&
               d.get.name === "get " + name && d.get.length === 0 && d.enumerable === false &&
               d.configurable === true;
             [{}, 1, "g"].forEach(function (v) {
               try { d.get.call(v); ok = false; } catch (e) { ok = ok && e instanceof TypeError; }
             });
           });
           var source = Object.getOwnPropertyDescriptor(RegExp.prototype, "source").get;
           try { source.call({}); ok = false; } catch (e) { ok = ok && e instanceof TypeError; }
           ok && RegExp.prototype.source === "(?:)" && RegExp.prototype.flags === """#,
    ]);
}

/// `#sec-regular-expression-literals-runtime-semantics-evaluation`: each evaluation of a
/// literal makes a new RegExp object by RegExpCreate, with its own `lastIndex` at 0, in a
/// loop and from a function called twice alike.
#[test]
fn each_evaluation_of_a_literal_makes_a_new_object() {
    all_true(&[r#"var a = [];
           for (var i = 0; i < 3; i++) {
             var r = /a/g;
             a.push(r.lastIndex);
             r.lastIndex = i + 1;
             a.push(r);
           }
           function f() { return /b/y; }
           var x = f();
           x.exec("b");
           a[1] !== a[3] && a[3] !== a[5] && a[0] === 0 && a[2] === 0 && a[4] === 0 &&
             a[1].lastIndex === 1 && a[5].lastIndex === 3 && f() !== f() &&
             x.lastIndex === 1 && f().lastIndex === 0"#]);
}

/// The steps of `source` in a fresh agent: the reading of `last_entry_steps()` after it, which
/// must complete normally.
fn entry_steps(source: &str) -> u64 {
    let (mut agent, realm) = agent_and_realm(limits());
    let outcome = eval(&mut agent, &realm, source);
    assert!(matches!(outcome, HostOutcome::Normal(_)), "{source}");
    agent.last_entry_steps().unwrap()
}

/// The steps one evaluation of a literal of `length` code units costs in a loop of `count`,
/// beside the loop without it: the difference of the two entries, divided by `count`, checked
/// to divide evenly.
fn literal_steps(length: usize, count: u32) -> u64 {
    let body = "a".repeat(length);
    let with = entry_steps(&format!(
        "for (var i = 0; i < {count}; i++) {{ /{body}/; }}"
    ));
    let without = entry_steps(&format!("for (var i = 0; i < {count}; i++) {{ ; }}"));
    let difference = with - without;
    assert_eq!(
        difference % u64::from(count),
        0,
        "{difference} steps over {count}"
    );
    difference / u64::from(count)
}

/// `docs/design/engine.md`, decision 7, "A regular expression literal: checked at parse time,
/// compiled at each evaluation", rule 2: a loop of n evaluations of a literal of L code units
/// spends at least n × (L + 1) steps more than the loop without it, the same at every n, and a
/// literal 10 code units longer exactly 10 steps more at each evaluation. The counts: 100
/// evaluations in the default mode, 10 with a collection at every safe point; a difference of
/// steps divided by n is exact at any n, and the assertions fail at either count when the
/// pattern is not charged per evaluation.
#[test]
fn a_literal_pays_a_step_per_code_unit_at_each_evaluation() {
    let count = mode_count(100, 10);
    let short = literal_steps(10, count);
    let long = literal_steps(20, count);
    assert!(short >= 11, "{short} steps per evaluation of 10 code units");
    assert_eq!(long - short, 10, "{short} and {long} steps per evaluation");
    assert_eq!(
        literal_steps(10, count * 2),
        short,
        "the same at twice the count"
    );
}

/// The consumer's table (`docs/plan/slice-05/consumer-regexps.tsv`): one literal per row,
/// written for this test with the constructs and the flags of that row, each with the body as
/// `String.raw` reads it: the object is a RegExp for `Object.prototype.toString`, and `source`
/// and `flags` answer the body and the flags written. The call of row 2 (`test` of a class of
/// `\u` escapes) answers, and so do a construction from a String and its `test`, as
/// `testharness.js` makes them.
#[test]
fn the_constructs_of_the_consumer_table_evaluate() {
    let rows: [(&str, &str); 12] = [
        (r"^\s*{(a|b)}\.(?:c)$", ""),
        (r"[\u0000-\u001f\u007f-\u009f]", ""),
        (r"^([^:]+)(:\d+)*$", ""),
        (r"\n", "g"),
        (
            r"([\ud800-\udbff](?![\udc00-\udfff]))|(^|[^\ud800-\udbff])([\udc00-\udfff])",
            "g",
        ),
        (r"\s", "g"),
        (r"\w\d\.[^\-](?:x)?", "g"),
        (r"\$\{([^}]+)\}", "g"),
        (r"[\\^$.*+?()[\]{}|]", "g"),
        (r"^(\-|)x\.$", ""),
        (r"{([^}]*)}", "g"),
        (r"[\x00-\x1f]", "g"),
    ];
    let mut script = String::from("var ok = true;\n");
    for (body, flags) in rows {
        script.push_str(&format!(
            "var r = /{body}/{flags};\n\
             ok = ok && Object.prototype.toString.call(r) === \"[object RegExp]\" &&\n\
               r.source === String.raw`{body}` && r.flags === \"{flags}\";\n"
        ));
    }
    script.push_str(
        "ok && /[\\u0000-\\u001f\\u007f-\\u009f]/.test(\"a\\u0001\") &&\n\
           !/[\\u0000-\\u001f\\u007f-\\u009f]/.test(\"abc\") &&\n\
           new RegExp(\"^\\\\s*\" + \"x\").test(\"  x\") && new RegExp(\"[.]\", \"g\").test(\"a.b\")",
    );
    all_true(&[&script]);
}

/// IsRegExp (`#sec-isregexp`), step 4, and `Object.prototype.toString`
/// (`#sec-object.prototype.tostring`), step 13, read [[RegExpMatcher]]: a RegExp is a regular
/// expression to `startsWith`, `endsWith`, `includes` and `replaceAll`, unless its own
/// `@@match` says otherwise, and its builtinTag is `RegExp`; `%RegExp.prototype%` has no
/// [[RegExpMatcher]] and its builtinTag is `Object`, but it is a regular expression to IsRegExp,
/// whose step 3 finds its `@@match` callable, so `startsWith` given it throws a `TypeError`.
#[test]
fn is_reg_exp_and_object_to_string_see_a_regexp() {
    all_true(&[r#"var thrown = 0;
           ["startsWith", "endsWith", "includes"].forEach(function (name) {
             try { "/a/"[name](/a/); } catch (e) { if (e instanceof TypeError) thrown++; }
           });
           try { "a".replaceAll(/a/, "b"); } catch (e) { if (e instanceof TypeError) thrown++; }
           var r = /a/;
           r[Symbol.match] = false;
           try { "/a/".startsWith(RegExp.prototype); } catch (e) { if (e instanceof TypeError) thrown++; }
           thrown === 5 && "/a/".startsWith(r) && "x/a/".endsWith(r) && "x/a/x".includes(r) &&
             Object.prototype.toString.call(/a/) === "[object RegExp]" &&
             Object.prototype.toString.call(RegExp.prototype) === "[object Object]" &&
             String(Object.prototype.toString.call(new RegExp("b", "g"))) === "[object RegExp]""#]);
}

/// A pattern of `n` nested capturing groups around `a`.
fn groups(n: usize) -> String {
    format!("{}a{}", "(".repeat(n), ")".repeat(n))
}

/// HOST-143 (`docs/design/host-interface.md`; decision 3, "Depth bounds"): with
/// `parser_nesting` 1,000, `new RegExp(p)` of a pattern of 1,001 and of 2,000 nested groups
/// throws a `SyntaxError` of the realm whose message is `nesting deeper than parser_nesting
/// (1000)`, which the script catches, and `refusals()` does not move; a pattern of 1,000 nested
/// groups constructs and matches.
#[test]
fn host_143_a_pattern_past_parser_nesting_throws_a_catchable_syntax_error() {
    let (mut agent, realm) = agent_and_realm(limits());
    for depth in [1_001, 2_000] {
        let script = format!(
            "try {{ new RegExp(\"{}\"); \"no error\"; }} catch (e) {{ (e instanceof SyntaxError) + \": \" + e.message; }}",
            groups(depth)
        );
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Normal("\"true: nesting deeper than parser_nesting (1000)\"".to_string()),
            "{depth}"
        );
    }
    let script = format!(
        "var m = new RegExp(\"{}\").exec(\"ba\"); m.index === 1 && m.length === 1001 && m[1000] === \"a\"",
        groups(1_000)
    );
    assert_eq!(eval_text(&mut agent, &realm, &script), yes());
    assert_eq!(agent.refusals(), 0);
}

/// The acceptance 5 of `epic:slice-05-regexp` (`docs/design/engine.md`, decision 7, "What one
/// step of the matcher is"): `/(a+)+$/` against 10,000 `a` and `!`, with `steps_per_entry`
/// 2,000,000, ends in `Terminated(StepBudget)`, with `last_entry_steps()` equal to the budget.
#[test]
fn a_catastrophic_pattern_ends_at_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 2_000_000;
    let (mut agent, realm) = agent_and_realm(limits);
    let outcome = eval_text(
        &mut agent,
        &realm,
        "var s = \"a\".repeat(10000) + \"!\"; /(a+)+$/.test(s);",
    );
    assert_eq!(outcome, Outcome::Terminated(Termination::StepBudget));
    assert_eq!(agent.last_entry_steps().unwrap(), 2_000_000);
}

/// `docs/design/engine.md`, decision 7, "How `swell-regexp` charges its work": a match whose
/// backtrack stack passes the memory budget ends the entry in `Terminated(MemoryBudget)`, where
/// no `catch` runs; after a collection `heap_bytes()` reads what it read before the match, so
/// nothing the match charged stays charged. `/a*b/` against 2^20 `a` pushes an entry for each
/// `a` before it fails, with a memory budget of 8 MiB. The script is parsed and run once before
/// the reading, so the arenas have grown to what the run holds: an arena that grows during the
/// run keeps its room after the collection, and where it grows depends on the size of the realm
/// (red at 200 host functions of `task test-realm-sizes`, read once).
#[test]
fn a_backtrack_stack_past_the_memory_budget_terminates_the_entry() {
    let mut limits = limits();
    limits.memory_bytes = 8 << 20;
    limits.steps_per_entry = 1 << 30;
    let (mut agent, realm) = agent_and_realm(limits);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var s = \"a\".repeat(1 << 20); var caught = false; s.length"
        ),
        Outcome::Normal("1048576".to_string())
    );
    let script = parse(
        &mut agent,
        &realm,
        "try { /a*b/.test(s); } catch (e) { caught = true; }",
    );
    let terminated = |agent: &mut Agent<TestHost>| {
        let outcome = agent.evaluate_script(&script).unwrap();
        assert!(
            matches!(outcome, HostOutcome::Terminated(Termination::MemoryBudget)),
            "{outcome:?}"
        );
        agent.collect().unwrap();
    };
    terminated(&mut agent);
    let before = agent.heap_bytes().unwrap();
    terminated(&mut agent);
    assert_eq!(agent.heap_bytes().unwrap(), before);
    assert_eq!(
        eval_text(&mut agent, &realm, "caught"),
        Outcome::Normal("false".to_string())
    );
}

/// Set by `started` when the script reaches its match.
static STARTED: AtomicBool = AtomicBool::new(false);

/// A host function that records that the script has started.
fn started(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    STARTED.store(true, Ordering::SeqCst);
    Ok(Value::Undefined)
}

/// `docs/design/engine.md`, decision 7, "What one step of the matcher is": the matcher reads
/// the interrupt at each grant of at most 4,096 steps, so a match that would run for hours
/// ends in `Terminated(Interrupted)` when another thread sets the flag, more than 10,000 steps
/// into the entry, with the flag cleared. The script calls `started` from the `valueOf` of
/// `lastIndex`, which ToLength reads just before the search, and the other thread sets the flag
/// 100 ms after that call.
#[test]
fn an_interrupt_ends_a_long_match() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 40;
    let (mut agent, realm) = agent_and_realm(limits);
    define_function(&mut agent, &realm, "started", 0, started, false);
    let script = parse(
        &mut agent,
        &realm,
        "var s = \"a\".repeat(40) + \"!\"; var r = /(a+)+$/;\n\
         r.lastIndex = { valueOf: function () { started(); return 0; } }; r.test(s);",
    );
    let handle = agent.interrupt_handle();
    let interrupter = thread::spawn(move || {
        while !STARTED.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(1));
        }
        thread::sleep(Duration::from_millis(100));
        handle.interrupt();
    });
    let outcome = agent.evaluate_script(&script).unwrap();
    interrupter.join().unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::Interrupted)),
        "{outcome:?}"
    );
    assert!(agent.last_entry_steps().unwrap() > 10_000);
    assert!(!agent.interrupt_handle().is_set());
}

/// `docs/design/engine.md`, decision 7, "Where a RegExp object keeps its program": the program
/// of `new RegExp(p)` is charged while the object lives, and the `collect()` that frees the
/// object lowers `heap_bytes()` by at least the program's bytes, as `swell-regexp` reports them
/// for the same pattern compiled on its own. `p` is 2,000 code units of classes and groups.
#[test]
fn the_program_is_charged_while_the_object_lives() {
    let pattern = "([a-z]|\\d)".repeat(200);
    let units: Vec<u16> = pattern.encode_utf16().collect();
    let mut unlimited = swell_regexp::Unlimited;
    let tree = swell_regexp::parse_pattern(
        &units,
        swell_regexp::Flags::default(),
        1_000,
        &mut unlimited,
    )
    .unwrap();
    let program = swell_regexp::compile_pattern(&tree, &mut unlimited).unwrap();
    let program_bytes = u64::try_from(program.heap_bytes()).unwrap();
    assert!(program_bytes > 0);

    let (mut agent, realm) = agent_and_realm(limits());
    let source = format!(
        "var r = new RegExp(\"{}\"); r.test(\"a\".repeat(200))",
        pattern.replace('\\', "\\\\")
    );
    assert_eq!(eval_text(&mut agent, &realm, &source), yes());
    agent.collect().unwrap();
    let alive = agent.heap_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "r = null; 0"),
        Outcome::Normal("0".to_string())
    );
    agent.collect().unwrap();
    let freed = agent.heap_bytes().unwrap();
    assert!(
        alive - freed >= program_bytes,
        "heap_bytes() fell by {} when the RegExp was freed, its program holds {program_bytes}",
        alive - freed
    );
}

/// The re-entries of this story: ToLength of `lastIndex` (`#sec-regexpbuiltinexec`, step 2),
/// ToString of the String of `exec`, and the call of a user `exec` by RegExpExec
/// (`#sec-regexpexec`) through `test`.
const THROUGH_REGEXP: [&str; 3] = [
    "Object.assign(/a/, { lastIndex: { valueOf: f } }).exec(\"a\")",
    "/a/.exec({ toString: f })",
    "Object.assign(/a/, { exec: f }).test(\"a\")",
];

/// The body of the stack test: one agent per expression.
fn reach_through_regexp() {
    for through in THROUGH_REGEXP {
        reach_through(through, BUILTINS_REENTRY);
    }
}

/// On a thread with seven eighths of `min_stack_bytes()` for the stack limits, a `valueOf` of
/// `lastIndex` that calls `exec` again reaches the re-entry limit (a `RangeError`), as do the
/// other expressions of [`THROUGH_REGEXP`], and parses 1,000 nested brackets at the deepest,
/// without a stack overflow (`tests/support/stack.rs`, [`reach_through`]); each also reaches a
/// small `reentry_depth` exactly.
#[test]
fn last_index_conversion_re_enters_on_the_promised_stack() {
    let stack = stack_with_room(stack_limits(BUILTINS_REENTRY));
    on_bounded_stack(
        test_path!("last_index_conversion_re_enters_on_the_promised_stack"),
        stack,
        reach_through_regexp,
    )
    .unwrap();
    for depth in [0_u32, 1, 7] {
        for through in THROUGH_REGEXP {
            reach_through(through, depth);
        }
    }
}

/// What `swell-regexp` reports for the program of `pattern` with `flags`: the bytes a RegExp
/// object owns for it beside its box.
fn program_bytes(pattern: &str, flags: &str) -> u64 {
    let units: Vec<u16> = pattern.encode_utf16().collect();
    let flag_units: Vec<u16> = flags.encode_utf16().collect();
    let flags = swell_regexp::Flags::parse(&flag_units).unwrap();
    let mut unlimited = swell_regexp::Unlimited;
    let tree = swell_regexp::parse_pattern(&units, flags, 1_000, &mut unlimited).unwrap();
    let program = swell_regexp::compile_pattern(&tree, &mut unlimited).unwrap();
    u64::try_from(program.heap_bytes()).unwrap()
}

/// `RegExp.prototype.compile ( pattern, flags )` (`#sec-regexp.prototype.compile`) replaces the
/// program of the object in place (`docs/design/engine.md`, "What `RegExp.prototype.compile`
/// needs"): the bytes the record owns follow the program, so `heap_bytes()` after a collection
/// grows by the difference of the two programs when a short pattern is compiled to a long one,
/// is back at its reading when the short one is compiled again, and falls to the reading
/// before the object was made when the object is freed. The scripts are parsed first and the
/// strings are made once, so no reading sees a record of the script's own; every step runs once
/// before the first reading, so the arenas have the room the steps need (an arena that grows
/// during a step keeps its room after the collection, and where it grows depends on the size of
/// the realm: red at 64 and 128 host functions of `task test-realm-sizes` before).
#[test]
fn compile_replaces_the_program_and_moves_the_bytes_by_the_difference() {
    let long = "([a-z]|\\d)".repeat(200);
    let (mut agent, realm) = agent_and_realm(limits());
    let setup = parse(
        &mut agent,
        &realm,
        &format!(
            "var sp = \"a\"; var lp = \"{}\"; var f = \"g\"; var r = null; 0",
            long.replace('\\', "\\\\")
        ),
    );
    let make = parse(&mut agent, &realm, "r = new RegExp(sp, f); 0");
    let to_long = parse(&mut agent, &realm, "r.compile(lp, f) === r ? 0 : 1");
    let to_short = parse(&mut agent, &realm, "r.compile(sp, f) === r ? 0 : 1");
    let drop_it = parse(&mut agent, &realm, "r = null; 0");
    let check = parse(
        &mut agent,
        &realm,
        "r.source === lp && r.flags === f && r.lastIndex === 0 && r.test(\"a1\".repeat(100))",
    );
    let run = |agent: &mut Agent<TestHost>, script: &swell::Script| {
        let outcome = agent.evaluate_script(script).unwrap();
        let text = support::script::describe(agent, &realm, outcome);
        agent.collect().unwrap();
        text
    };
    let zero = Outcome::Normal("0".to_string());
    assert_eq!(run(&mut agent, &setup), zero);
    assert_eq!(run(&mut agent, &make), zero);
    assert_eq!(run(&mut agent, &to_long), zero);
    assert_eq!(run(&mut agent, &check), yes());
    assert_eq!(run(&mut agent, &to_short), zero);
    assert_eq!(run(&mut agent, &drop_it), zero);
    let empty = agent.heap_bytes().unwrap();
    assert_eq!(run(&mut agent, &make), zero);
    let short = agent.heap_bytes().unwrap();
    assert_eq!(run(&mut agent, &to_long), zero);
    let long_bytes = agent.heap_bytes().unwrap();
    assert_eq!(run(&mut agent, &check), yes());
    let difference = program_bytes(&long, "g") - program_bytes("a", "g");
    assert!(difference > 1_000, "{difference}");
    assert_eq!(long_bytes - short, difference);
    assert_eq!(run(&mut agent, &to_short), zero);
    assert_eq!(agent.heap_bytes().unwrap(), short);
    assert_eq!(run(&mut agent, &drop_it), zero);
    assert_eq!(agent.heap_bytes().unwrap(), empty);
}

/// A `compile` whose program the memory budget refuses ends the entry as every refusal of the
/// budget does, before anything of the object is replaced: `source`, `flags` and `exec` answer
/// as before, `lastIndex` is as it was, and a collection leaves `live_bytes()` at the reading
/// before the call. The pattern is a String of 160,000 code units that fits the budget; its
/// program does not (8 MiB). The reading is `live_bytes()`, not `heap_bytes()`: the refused
/// entry may take the last free slot of an arena the realm leaves full and grow it (by 57,344
/// bytes at 64 host functions of `task test-realm-sizes`), and the arenas keep their capacity
/// (`docs/design/engine.md`, decision 4); a charge the refusal leaves held is in both readings.
#[test]
fn a_compile_the_budget_refuses_leaves_the_object_as_it_was() {
    let mut limits = limits();
    limits.memory_bytes = 8 << 20;
    limits.steps_per_entry = 1 << 30;
    let (mut agent, realm) = agent_and_realm(limits);
    let setup = parse(
        &mut agent,
        &realm,
        "var big = \"(a|b|c|d)\".repeat(16000); var r = new RegExp(\"a(b)\", \"g\");\n\
         r.lastIndex = 1; var caught = false; 0",
    );
    let refused = parse(
        &mut agent,
        &realm,
        "try { r.compile(big); } catch (e) { caught = true; }",
    );
    let outcome = agent.evaluate_script(&setup).unwrap();
    drop(outcome);
    agent.collect().unwrap();
    let before = agent.live_bytes().unwrap();
    let outcome = agent.evaluate_script(&refused).unwrap();
    assert!(
        matches!(outcome, HostOutcome::Terminated(Termination::MemoryBudget)),
        "{outcome:?}"
    );
    drop(outcome);
    agent.collect().unwrap();
    assert_eq!(agent.live_bytes().unwrap(), before);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var m = r.exec(\"xxab\"); !caught && r.source === \"a(b)\" && r.flags === \"g\" && \
             r.lastIndex === 4 && m[0] === \"ab\" && m[1] === \"b\" && m.index === 2"
        ),
        yes()
    );
}

/// Steps 3 and 4 of `RegExp.prototype.compile` with [[Realm]] and [[LegacyFeaturesEnabled]] of
/// RegExpAlloc (the legacy RegExp features, which `conformance/test262/features.txt`
/// excludes, so no test262 case runs them): an instance of a subclass (`class R extends
/// RegExp {}`) and an object made with a `newTarget` that is not `%RegExp%` have the slot
/// false, and `compile` throws a `TypeError` on them; a RegExp object made in another realm
/// throws when this realm's `compile` is called on it and this realm's object throws when the
/// other realm's `compile` is; a plain instance, a literal and `RegExp(...)` called as a
/// function do not throw and `compile` answers the object.
#[test]
fn compile_throws_a_type_error_on_a_subclass_instance_and_on_an_instance_of_another_realm() {
    let (mut agent, realm) = agent_and_realm(limits());
    let other = support::host::realm(&mut agent);
    let other_global = global(&mut agent, &other);
    let this_global = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let this = object(cx, &this_global);
            let that = object(cx, &other_global);
            let name = key(cx, "other");
            cx.set(this, name, Value::Object(that), true)
                .unwrap()
                .unwrap();
        })
        .unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            r#"var compile = RegExp.prototype.compile;
               function throws(f) {
                 try { f(); return false; } catch (e) { return e instanceof TypeError; }
               }
               class R extends RegExp {}
               true"#
        ),
        yes()
    );
    for expression in [
        r#"throws(function () { compile.call(new R("a")); })"#,
        r#"throws(function () { compile.call(Reflect.construct(RegExp, ["a"], Object)); })"#,
        r#"throws(function () { compile.call(new other.RegExp("a")); })"#,
        r#"(function () {
             try { other.RegExp.prototype.compile.call(new RegExp("a")); return false; }
             catch (e) { return e instanceof other.TypeError && !(e instanceof TypeError); }
           })()"#,
        r#"throws(function () { compile.call({}); })"#,
        r#"throws(function () { compile.call(1); })"#,
        r#"throws(function () { new RegExp("a").compile(/b/, "g"); })"#,
        r#"!throws(function () { new RegExp("a").compile(/b/g); })"#,
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, expression),
            yes(),
            "{expression}"
        );
    }
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            r#"var plain = new RegExp("a", "g");
               var literal = /b/;
               var called = RegExp("c");
               var made = Reflect.construct(RegExp, ["d"], RegExp);
               var own = new other.RegExp("e");
               var theirs = other.RegExp.prototype.compile;
               plain.lastIndex = 5;
               plain.compile("x+", "i") === plain && plain.source === "x+" &&
                 plain.flags === "i" && plain.lastIndex === 0 &&
                 literal.compile(plain) === literal && literal.source === "x+" &&
                 literal.flags === "i" && called.compile() === called &&
                 called.source === "(?:)" && made.compile("y") === made &&
                 theirs.call(own, "z", "m") === own && own.source === "z" &&
                 own.flags === "m" && own instanceof other.RegExp"#
        ),
        yes()
    );
}

/// The long pattern the cases below compile, as the text of a JavaScript String literal.
fn long_pattern() -> (String, String) {
    long_pattern_of(60)
}

/// The same with `count` groups.
fn long_pattern_of(count: usize) -> (String, String) {
    let long = "([a-z]|\\d)".repeat(count);
    let literal = format!("\"{}\"", long.replace('\\', "\\\\"));
    (long, literal)
}

/// The limits of the loops: a step budget no loop of these cases reaches.
fn loop_limits() -> Limits {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 36;
    limits
}

/// `script`, evaluated, described and followed by a collection.
fn run_collected(agent: &mut Agent<TestHost>, realm: &Realm, script: &swell::Script) -> Outcome {
    let outcome = agent.evaluate_script(script).unwrap();
    let text = support::script::describe(agent, realm, outcome);
    agent.collect().unwrap();
    text
}

/// One RegExp, `compile` with the same source over and over: `heap_bytes()` and `live_bytes()`
/// after a collection stay at their reading before the loop, to the byte, and when the object is
/// dropped they fall to the reading from before it was made.
#[test]
fn a_loop_of_compiles_of_one_source_keeps_the_bytes_to_the_byte() {
    let n = mode_count(300, 40);
    let (_, literal) = long_pattern();
    let (mut agent, realm) = agent_and_realm(loop_limits());
    let setup = parse(
        &mut agent,
        &realm,
        &format!("var lp = {literal}; var r = null; 0"),
    );
    let make = parse(
        &mut agent,
        &realm,
        "r = new RegExp(lp, \"g\"); r.lastIndex = 3; 0",
    );
    let again = parse(
        &mut agent,
        &realm,
        &format!("for (var i = 0; i < {n}; i++) {{ r.compile(lp, \"g\"); }} r.lastIndex === 0"),
    );
    let drop_it = parse(&mut agent, &realm, "r = null; 0");
    let zero = Outcome::Normal("0".to_string());
    assert_eq!(run_collected(&mut agent, &realm, &setup), zero);
    assert_eq!(run_collected(&mut agent, &realm, &make), zero);
    assert_eq!(run_collected(&mut agent, &realm, &again), yes());
    assert_eq!(run_collected(&mut agent, &realm, &drop_it), zero);
    let base = agent.heap_bytes().unwrap();
    let base_live = agent.live_bytes().unwrap();
    assert_eq!(run_collected(&mut agent, &realm, &make), zero);
    let made = agent.heap_bytes().unwrap();
    let made_live = agent.live_bytes().unwrap();
    assert!(made_live > base_live);
    assert_eq!(run_collected(&mut agent, &realm, &again), yes());
    assert_eq!(agent.heap_bytes().unwrap(), made, "heap_bytes");
    assert_eq!(agent.live_bytes().unwrap(), made_live, "live_bytes");
    assert_eq!(run_collected(&mut agent, &realm, &drop_it), zero);
    assert_eq!(agent.heap_bytes().unwrap(), base);
    assert_eq!(agent.live_bytes().unwrap(), base_live);
}

/// A short and a long source in turn: after every collection the reading with the long one is
/// the same, the reading with the short one is the same, none is under the reading from before
/// the object was made, and the object dropped gives that reading back. The in-script loop of
/// the same, ending on the short one, gives the short reading.
#[test]
fn alternating_a_short_and_a_long_source_has_constant_readings() {
    let n = mode_count(40, 12);
    let in_script = mode_count(300, 40);
    let (_, literal) = long_pattern();
    let (mut agent, realm) = agent_and_realm(loop_limits());
    let setup = parse(
        &mut agent,
        &realm,
        &format!("var lp = {literal}; var sp = \"a(b)+\"; var r = null; 0"),
    );
    let make = parse(&mut agent, &realm, "r = new RegExp(sp, \"gi\"); 0");
    let to_long = parse(&mut agent, &realm, "r.compile(lp, \"gi\") === r ? 0 : 1");
    let to_short = parse(&mut agent, &realm, "r.compile(sp, \"gi\") === r ? 0 : 1");
    let looped = parse(
        &mut agent,
        &realm,
        &format!(
            "for (var i = 0; i < {in_script}; i++) {{ r.compile(i % 2 ? sp : lp, \"gi\"); }} \
             r.source === sp"
        ),
    );
    let drop_it = parse(&mut agent, &realm, "r = null; 0");
    let zero = Outcome::Normal("0".to_string());
    assert_eq!(run_collected(&mut agent, &realm, &setup), zero);
    assert_eq!(run_collected(&mut agent, &realm, &make), zero);
    assert_eq!(run_collected(&mut agent, &realm, &to_long), zero);
    assert_eq!(run_collected(&mut agent, &realm, &looped), yes());
    assert_eq!(run_collected(&mut agent, &realm, &drop_it), zero);
    let base = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
    assert_eq!(run_collected(&mut agent, &realm, &make), zero);
    let short = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
    assert!(short.1 > base.1);
    assert_eq!(run_collected(&mut agent, &realm, &to_long), zero);
    let long = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
    assert!(long.1 > short.1 + 1_000);
    for i in 0..n {
        assert_eq!(run_collected(&mut agent, &realm, &to_short), zero);
        let now = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
        assert_eq!(now, short, "short, step {i}");
        assert_eq!(run_collected(&mut agent, &realm, &to_long), zero);
        let now = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
        assert_eq!(now, long, "long, step {i}");
        assert!(now.0 >= base.0 && now.1 >= base.1);
    }
    assert_eq!(run_collected(&mut agent, &realm, &looped), yes());
    let now = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
    assert_eq!(now, short);
    assert_eq!(run_collected(&mut agent, &realm, &drop_it), zero);
    let now = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
    assert_eq!(now, base);
}

/// A memory budget of what one RegExp with the long program holds plus room for three programs,
/// and a loop of `compile` that only ends as the same loop of `new RegExp` and a drop ends if no
/// byte is credited twice: both loops end `Normal`, and after each an allocation that does not
/// fit the budget is refused (`Terminated(MemoryBudget)`): a counter that fell under the true
/// reading would let it through.
#[test]
fn a_budget_near_the_base_ends_a_compile_loop_as_a_new_regexp_loop_does() {
    let (long, literal) = long_pattern();
    let program = program_bytes(&long, "g");
    let n = mode_count(400, 40);
    let setup = format!("var lp = {literal}; var r = new RegExp(\"a\", \"g\"); var i = 0; 0");
    let loops = [
        format!("for (var i = 0; i < {n}; i++) {{ r.compile(i % 2 ? \"a\" : lp, \"g\"); }} 0"),
        format!("for (var i = 0; i < {n}; i++) {{ r = new RegExp(i % 2 ? \"a\" : lp, \"g\"); }} 0"),
        format!(
            "for (var i = 0; i < {n}; i++) {{ r.compile(lp, \"g\"); r = new RegExp(lp, \"g\"); }} 0"
        ),
    ];
    let mut bounded = limits();
    bounded.steps_per_entry = 1 << 30;
    // The readings `heap_bytes()` and `live_bytes()` of a probe that ran `scripts` and collected.
    let reading = |scripts: &[&String]| -> (u64, u64) {
        let (mut agent, realm) = agent_and_realm(bounded);
        for script in scripts {
            assert_eq!(
                eval_text(&mut agent, &realm, script),
                Outcome::Normal("0".to_string())
            );
        }
        agent.collect().unwrap();
        (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap())
    };
    // The base is the reading with the short program after the setup, plus the free room the
    // compile loop (which ends on the short program) left in the arenas: its records may grow an
    // arena the realm leaves full (by 57,344 bytes at 64 host functions of `task
    // test-realm-sizes`, more than the room of three programs), and the arenas keep their
    // capacity. Only the free room is taken (`heap_bytes()` less `live_bytes()`): a byte the loop
    // failed to credit is in both readings and raises no base.
    let (with_short, live_short) = reading(&[&setup]);
    let (after_loop, live_after_loop) = reading(&[&setup, &loops[0]]);
    let grown = (after_loop - live_after_loop).saturating_sub(with_short - live_short);
    let room = with_short + grown + 3 * program;
    bounded.memory_bytes = room;
    let overflow = format!("var big = \"x\".repeat({}); big.length", 4 * room);
    let mut ends = Vec::new();
    for body in &loops {
        let (mut agent, realm) = agent_and_realm(bounded);
        assert_eq!(
            eval_text(&mut agent, &realm, &setup),
            Outcome::Normal("0".to_string())
        );
        let first = eval_text(&mut agent, &realm, body);
        agent.collect().unwrap();
        let second = eval_text(&mut agent, &realm, &overflow);
        ends.push((first, second));
    }
    let (first, second) = &ends[0];
    assert_eq!(*first, Outcome::Normal("0".to_string()), "{ends:?}");
    assert_eq!(
        *second,
        Outcome::Terminated(Termination::MemoryBudget),
        "{ends:?}"
    );
}

/// A `compile` the memory budget refuses, tried at every limit in steps of 64 bytes from 4 KiB
/// under the least limit that lets it through: each refusal leaves `source`, `flags`,
/// `lastIndex` and `exec` as they were and `heap_bytes()` and `live_bytes()` after a collection
/// at the reading before the call.
#[test]
fn a_memory_refusal_at_every_limit_near_the_need_leaves_the_object() {
    let (_, literal) = long_pattern();
    let step = u64::from(mode_count(128, 512));
    let attempt = |memory: u64| {
        attempt_compile(
            |limits: &mut Limits| limits.memory_bytes = memory,
            &literal,
            "r.compile(lp)",
        )
    };
    // The least limit is the reading of a probe brought to the reading before the compile as
    // every attempt is: its four parses and its setup may grow an arena the realm leaves full (by
    // 114,688 bytes at 128 host functions of `task test-realm-sizes`, more than the 64 KiB of the
    // search), which a probe that only ran the setup did not.
    let (probe, _realm, _scripts) =
        attempt_ready(attempt_limits(|_| {}), &literal, "r.compile(lp)").unwrap();
    let mut low = probe.heap_bytes().unwrap();
    let mut high = low + (1 << 16);
    assert_eq!(attempt(high), Ok(None));
    assert!(attempt(low) != Ok(None));
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if attempt(middle) == Ok(None) {
            high = middle;
        } else {
            low = middle;
        }
    }
    let need = high;
    let mut refused = 0;
    let mut limit = need - 4096;
    while limit < need {
        assert_eq!(
            attempt(limit),
            Ok(Some(Termination::MemoryBudget)),
            "limit {limit}, need {need}"
        );
        refused += 1;
        limit += step;
    }
    assert!(refused > 3);
}

/// The same with the step budget: a long pattern whose compile spends many steps, tried at the
/// least `steps_per_entry` that lets it through and at every count under it down to 300 less.
#[test]
fn a_step_refusal_at_every_count_near_the_need_leaves_the_object() {
    step_sweep("r.compile(lp)");
}

/// The body of the step sweep.
fn step_sweep(call: &str) {
    let (_, literal) = long_pattern_of(600);
    let attempt = |steps: u64| {
        attempt_compile(
            |limits: &mut Limits| limits.steps_per_entry = steps,
            &literal,
            call,
        )
    };
    let mut low = 100_u64;
    let mut high = 1_u64 << 20;
    assert_eq!(attempt(high), Ok(None));
    assert!(attempt(low) != Ok(None));
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if attempt(middle) == Ok(None) {
            high = middle;
        } else {
            low = middle;
        }
    }
    let need = high;
    assert!(need > 5_000, "{need}");
    let stride = u64::from(mode_count(15, 61));
    let mut steps = need - 1;
    while steps + 300 >= need {
        assert_eq!(
            attempt(steps),
            Ok(Some(Termination::StepBudget)),
            "steps {steps}, need {need}"
        );
        steps -= stride;
    }
}

/// The setup of [`attempt_compile`]: `lp`, the literal, and `r`, a RegExp with `lastIndex` 1;
/// then the check's `exec` on a RegExp of its own, whose match, Strings and object are garbage at
/// the reading before the call. That run grows an arena once where the realm leaves it full, so
/// the check after a refusal at a limit just under the need takes free slots (at 17 host
/// functions of `task test-realm-sizes` the check needed a growth of the arena of objects that
/// the limit did not hold).
fn attempt_setup(literal: &str) -> String {
    format!(
        "var lp = {literal}; var r = new RegExp(\"a(b)\", \"g\"); r.lastIndex = 1; \
         (function () {{ var w = new RegExp(\"a(b)\", \"g\"), m = w.exec(\"xxab\"); \
         return w.source === \"a(b)\" && w.flags === \"g\" && w.lastIndex === 4 && m[0] === \"ab\" \
         && m[1] === \"b\" && m.index === 2; }})(); 0"
    )
}

/// The limits of an attempt: the test limits with a step budget of 2^30, then `adjust`.
fn attempt_limits(adjust: impl Fn(&mut Limits)) -> Limits {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 30;
    adjust(&mut limits);
    limits
}

/// An agent with `limits` brought to the reading before the compile `call` of an attempt: the
/// setup, the compile, the check and the read parsed, the setup run, and a collection; with its
/// realm and the four scripts, in that order. `Err` when a parse or the setup ended in a
/// termination.
fn attempt_ready(
    limits: Limits,
    literal: &str,
    call: &str,
) -> Result<(Agent<TestHost>, Realm, Vec<swell::Script>), Termination> {
    let (mut agent, realm) = agent_and_realm(limits);
    let mut scripts = Vec::new();
    for source in [
        attempt_setup(literal),
        format!("{call}; 0"),
        "var m = r.exec(\"xxab\"); r.source === \"a(b)\" && r.flags === \"g\" && r.lastIndex === 4 && m[0] === \"ab\" && m[1] === \"b\" && m.index === 2".to_string(),
        "r.flags + \":\" + r.lastIndex".to_string(),
    ] {
        match agent
            .parse_script(&realm, swell::Source::Utf8(&source), None)
            .unwrap()
        {
            swell::Parsed::Parsed(script) => scripts.push(script),
            swell::Parsed::Terminated(termination) => return Err(termination),
            swell::Parsed::Errors(_) => panic!("{source} did not parse"),
        }
    }
    let outcome = agent.evaluate_script(&scripts[0]).unwrap();
    if let HostOutcome::Terminated(termination) = outcome {
        return Err(termination);
    }
    assert!(
        matches!(outcome, HostOutcome::Normal(_)),
        "setup: {outcome:?}"
    );
    drop(outcome);
    agent.collect().unwrap();
    Ok((agent, realm, scripts))
}

/// One attempt of the compile `call` with the limits `adjust` makes: `None` when it ended
/// `Normal`, else the termination, after the object was read back as it was.
fn attempt_compile(
    adjust: impl Fn(&mut Limits),
    literal: &str,
    call: &str,
) -> Result<Option<Termination>, Termination> {
    let limits = attempt_limits(adjust);
    let (mut agent, realm, mut scripts) = attempt_ready(limits, literal, call)?;
    let read = scripts.pop().unwrap();
    let check = scripts.pop().unwrap();
    let compile = scripts.pop().unwrap();
    let before = agent.heap_bytes().unwrap();
    let live = agent.live_bytes().unwrap();
    let outcome = agent.evaluate_script(&compile).unwrap();
    match outcome {
        HostOutcome::Normal(_) => Ok(None),
        HostOutcome::Terminated(termination) => {
            agent.collect().unwrap();
            let after = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
            let state = run_collected(&mut agent, &realm, &read);
            let at = format!(
                "{termination:?} at steps {} memory {}",
                limits.steps_per_entry, limits.memory_bytes
            );
            if state == Outcome::Normal("\"g:1\"".to_string()) {
                assert_eq!(
                    after,
                    (before, live),
                    "{at}: (heap, live) after against before"
                );
                assert_eq!(run_collected(&mut agent, &realm, &check), yes(), "{at}");
            } else {
                assert_eq!(
                    state,
                    Outcome::Normal("\":0\"".to_string()),
                    "{at}: flags and lastIndex read after the entry ended"
                );
            }
            Ok(Some(termination))
        }
        other => panic!("{other:?}"),
    }
}

/// Prelude of the scripts below: `te` and `se` answer whether `f` throws a TypeError or a
/// SyntaxError.
const COMPILE_PRELUDE: &str = r#"
var compile = RegExp.prototype.compile;
function te(f) { try { f(); return false; } catch (e) { return e.name === "TypeError"; } }
function se(f) { try { f(); return false; } catch (e) { return e.name === "SyntaxError"; } }
"#;

/// Each script answers `true` as written and in strict mode, after the prelude.
fn all_true_with_prelude(scripts: &[&str]) {
    for script in scripts {
        all_true(&[&format!("{COMPILE_PRELUDE}{script}")]);
    }
}

/// Steps 1 and 2 of the clause, and the RegExp pattern with flags (step 5), and `compile` with
/// no or an `undefined` argument.
#[test]
fn compile_clause_this_pattern_and_flags() {
    all_true_with_prelude(&[
        r#"te(function () { compile.call(undefined); }) && te(function () { compile.call(null); }) &&
           te(function () { compile.call("a"); }) && te(function () { compile.call(1); }) &&
           te(function () { compile.call({}); }) &&
           te(function () { compile.call(RegExp.prototype); }) &&
           te(function () { compile.call(new Proxy(/a/, {})); }) &&
           te(function () { compile.call(Object.create(/a/)); }) &&
           te(function () { compile.call(function () {}); })"#,
        r#"var log = [];
           var r = /a/g; r.lastIndex = 2;
           var f = { toString() { log.push("f"); return "g"; } };
           te(function () { r.compile(/b/, f); }) && te(function () { r.compile(/b/, null); }) &&
             te(function () { r.compile(/b/, ""); }) && te(function () { r.compile(/b/, 0); }) &&
             te(function () { r.compile(/b/, false); }) &&
             log.length === 0 && r.source === "a" && r.flags === "g" && r.lastIndex === 2 &&
             r.compile(/b/, undefined) === r && r.source === "b" && r.flags === "" &&
             r.lastIndex === 0"#,
        r#"var p = /x/gi;
           p.toString = function () { throw new Error("toString"); };
           Object.defineProperty(p, "source", { get() { throw new Error("source"); } });
           Object.defineProperty(p, "flags", { get() { throw new Error("flags"); } });
           Object.defineProperty(p, Symbol.toPrimitive, { value() { throw new Error("prim"); } });
           var r = /a/;
           r.compile(p) === r && r.source === "x" && r.flags === "gi""#,
        r#"var r = /a/g; var o = /x/iy;
           r.compile(r) === r && r.source === "a" && r.flags === "g" &&
             r.compile(o) === r && r.source === "x" && r.flags === "iy" &&
             o.source === "x" && o.flags === "iy" &&
             r.compile() === r && r.source === "(?:)" && r.flags === "" &&
             r.compile(undefined, "g") === r && r.source === "(?:)" && r.flags === "g" &&
             r.compile("b", undefined) === r && r.source === "b" && r.flags === "" &&
             r.compile(null).source === "null" && r.compile(12, "m").source === "12" &&
             r.flags === "m" && se(function () { r.compile("a", 2); }) &&
             r.source === "12" && o.compile("q") === o && r.source === "12" && o.source === "q""#,
    ]);
}

/// Step 8: `lastIndex` set to 0 with throw = true, after the program was replaced.
#[test]
fn compile_clause_last_index() {
    all_true_with_prelude(&[
        r#"var r = /a/g; r.lastIndex = 4;
           Object.defineProperty(r, "lastIndex", { writable: false });
           te(function () { r.compile("b", "i"); }) && r.source === "b" && r.flags === "i" &&
             r.lastIndex === 4"#,
        r#"var f = Object.freeze(/c/g);
           te(function () { f.compile("d"); }) && f.source === "d" && f.flags === "" &&
             te(function () { f.compile(/e/y); }) && f.source === "e" && f.flags === "y""#,
        r#"var r = new RegExp("a", "g"); r.lastIndex = 9;
           var x = r.compile("b"); x === r && r.lastIndex === 0 && r.test("b") && r.lastIndex === 0"#,
        r#"var r = /a/g; r.lastIndex = { valueOf() { throw new Error("valueOf"); } };
           r.compile("b") === r && r.lastIndex === 0"#,
    ]);
}

/// Properties of the function.
#[test]
fn compile_function_properties() {
    all_true_with_prelude(&[
        r#"var d = Object.getOwnPropertyDescriptor(RegExp.prototype, "compile");
           var l = Object.getOwnPropertyDescriptor(compile, "length");
           var n = Object.getOwnPropertyDescriptor(compile, "name");
           d.writable === true && d.enumerable === false && d.configurable === true &&
             typeof d.value === "function" && d.value === compile && compile.length === 2 &&
             l.writable === false && l.enumerable === false && l.configurable === true &&
             n.value === "compile" && n.writable === false && n.configurable === true &&
             compile.name === "compile" && !compile.hasOwnProperty("prototype") &&
             Object.getPrototypeOf(compile) === Function.prototype &&
             te(function () { new compile(); }) &&
             te(function () { Reflect.construct(compile, []); }) &&
             Object.getOwnPropertyNames(RegExp.prototype).indexOf("compile") >= 0 &&
             !/a/.propertyIsEnumerable("compile") && !/a/.hasOwnProperty("compile")"#,
    ]);
}

/// The legacy steps: a subclass instance, `Reflect.construct` with another `newTarget`, a
/// Proxy of `RegExp` as `newTarget`, against `RegExp(...)`, a literal, a bound `RegExp`.
#[test]
fn compile_clause_legacy_features() {
    all_true_with_prelude(&[
        r#"class R extends RegExp {}
           class Q extends RegExp { constructor(p, f) { super(p, f); } }
           var x = new R("a");
           te(function () { compile.call(x); }) && te(function () { compile.call(new Q("a")); }) &&
             te(function () { x.compile("b"); }) && x.source === "a" &&
             te(function () { compile.call(Reflect.construct(RegExp, ["a"], function () {})); }) &&
             te(function () { compile.call(Reflect.construct(RegExp, ["a"], Object)); }) &&
             te(function () { compile.call(new (new Proxy(RegExp, {}))("a")); }) &&
             !te(function () { compile.call(RegExp("a")); }) &&
             !te(function () { compile.call(/a/); }) &&
             !te(function () { compile.call(new (RegExp.bind(null))("a")); }) &&
             !te(function () { compile.call(new RegExp(x)); }) &&
             !te(function () { compile.call(RegExp(x, "g")); }) &&
             !te(function () { compile.call(RegExp(x)); }) &&
             !te(function () { compile.call(Reflect.construct(RegExp, ["a"], RegExp)); })"#,
        r#"var seen = [];
           RegExp.prototype[Symbol.match] = function () { seen.push(this); return null; };
           RegExp.prototype[Symbol.search] = function () { seen.push(this); return -1; };
           RegExp.prototype[Symbol.matchAll] = function () { seen.push(this); return null; };
           "abc".match("b"); "abc".search("b"); "abc".matchAll("b");
           seen.length === 3 && seen.every(function (x) {
             return !te(function () { compile.call(x); });
           })"#,
        r#"class R extends RegExp {}
           var made = [];
           var re = /a/g;
           re.constructor = { [Symbol.species]: function (p, f) { var o = new RegExp(p, f); made.push(o); return o; } };
           "aXa".split(re); re[Symbol.matchAll]("aa");
           made.length === 2 && made.every(function (x) { return !te(function () { compile.call(x); }); })"#,
    ]);
}

/// A RegExp of another realm with this realm's `compile` and the other way round, and the
/// objects RegExpCreate makes there.
#[test]
fn compile_across_realms() {
    let (mut agent, realm) = agent_and_realm(limits());
    let other = support::host::realm(&mut agent);
    let other_global = global(&mut agent, &other);
    let this_global = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let this = object(cx, &this_global);
            let that = object(cx, &other_global);
            let name = key(cx, "other");
            cx.set(this, name, Value::Object(that), true)
                .unwrap()
                .unwrap();
        })
        .unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, &format!("{COMPILE_PRELUDE} true")),
        yes()
    );
    for expression in [
        r#"te(function () { compile.call(Reflect.construct(RegExp, ["a"], other.RegExp)); })"#,
        r#"te(function () { other.RegExp.prototype.compile.call(Reflect.construct(RegExp, ["a"], other.RegExp)); })"#,
        r#"te(function () { compile.call(Reflect.construct(other.RegExp, ["a"], RegExp)); })"#,
        r#"te(function () { other.RegExp.prototype.compile.call(Reflect.construct(other.RegExp, ["a"], RegExp)); })"#,
        r#"te(function () { other.RegExp.prototype.compile.call(/a/); })"#,
        r#"te(function () { compile.call(new other.RegExp("a")); })"#,
        r#"!te(function () { other.RegExp.prototype.compile.call(new other.RegExp("a")); })"#,
        r#"!te(function () { other.RegExp.prototype.compile.call(other.RegExp("a")); })"#,
        r#"(function () {
             var seen = [];
             other.RegExp.prototype[Symbol.match] = function () { seen.push(this); return null; };
             other.String.prototype.match.call("abc", "b");
             var x = seen[0];
             return seen.length === 1 && te(function () { compile.call(x); }) &&
               !te(function () { other.RegExp.prototype.compile.call(x, "z"); }) && x.source === "z";
           })()"#,
        r#"(function () {
             var seen = [];
             RegExp.prototype[Symbol.match] = function () { seen.push(this); return null; };
             "abc".match("b");
             var x = seen[0];
             return seen.length === 1 && !te(function () { compile.call(x, "z"); }) &&
               te(function () { other.RegExp.prototype.compile.call(x, "z"); }) && x.source === "z";
           })()"#,
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, expression),
            yes(),
            "{expression}"
        );
    }
}

/// `compile` while the object is in use.
#[test]
fn compile_while_the_object_is_in_use() {
    all_true_with_prelude(&[
        r#"var re = /a/; var calls = 0;
           var out = "aaa".replace(re, function () { calls++; re.compile("b"); return "x"; });
           out === "xaa" && calls === 1 && re.source === "b" && re.flags === "" && re.lastIndex === 0"#,
        r#"var re = /a/g; var calls = 0;
           var out = "aaa".replace(re, function () { calls++; re.compile("b"); return "x"; });
           out === "xxx" && calls === 3 && re.source === "b" && re.flags === "" && re.lastIndex === 0"#,
        r#"var re = /a/g; var calls = 0;
           var out = "aaa".replace(re, function () { calls++; re.compile("a", "g"); return "x"; });
           out === "xxx" && calls === 3 && re.flags === "g" && re.lastIndex === 0"#,
        r#"var re = /a/g;
           re.lastIndex = { valueOf() { re.compile("b", "g"); return 0; } };
           var m = re.exec("ab");
           m !== null && m[0] === "b" && m.index === 1 && re.lastIndex === 2 && re.source === "b""#,
        r#"var re = /a/y;
           re.lastIndex = { valueOf() { re.compile("b", "g"); return 1; } };
           var m = re.exec("ab");
           m !== null && m[0] === "b" && m.index === 1 && re.lastIndex === 2"#,
        r#"var re = /a/g;
           Object.defineProperty(re, "flags", { get() { re.compile("b", "g"); return "g"; } });
           "aab".replace(re, "X") === "aaX""#,
        r#"var re = /a/;
           Object.defineProperty(re, "flags", { get() { re.compile("b"); return ""; } });
           "abab".split(re).join() === "a,a,""#,
        r#"var re = /a/g; var clone;
           re.constructor = { [Symbol.species]: function (p, f) { clone = new RegExp(p, f); return clone; } };
           var it = re[Symbol.matchAll]("aaab"); var got = [];
           for (var m of it) { got.push(m[0]); if (got.length === 1) clone.compile("b", "g"); }
           got.join() === "a,b""#,
        r#"var re = /a/g; var seen = [];
           var it = re[Symbol.matchAll]("aXa");
           re.compile("X", "g");
           for (var m of it) { seen.push(m[0]); }
           seen.join() === "a,a""#,
        r#"var re = /(a)/g; var out = [];
           "aaa".replace(re, function (m, p, i) { out.push(i); re.compile("(b)", "g"); return ""; });
           out.join() === "0,1,2""#,
    ]);
}

/// ToString re-entries, throws and refusals leave the object where the clause's order says.
#[test]
fn compile_conversions_reenter_and_throw() {
    all_true_with_prelude(&[
        r#"var r = new RegExp("a", "g"); r.lastIndex = 5;
           se(function () { r.compile({ toString() { return "("; } }); }) &&
             r.source === "a" && r.flags === "g" && r.lastIndex === 5 &&
             se(function () { r.compile("b", "gg"); }) && r.source === "a" && r.lastIndex === 5 &&
             se(function () { r.compile("b", "x"); }) && r.source === "a" && r.lastIndex === 5 &&
             se(function () { r.compile("(", "g"); }) && r.flags === "g" && r.lastIndex === 5"#,
        r#"var r = new RegExp("a", "g"); r.lastIndex = 5; var order = [];
           var tp = { toString() { order.push("p"); return "b"; } };
           var tf = { toString() { order.push("f"); throw new RangeError("f"); } };
           var caught;
           try { r.compile(tp, tf); } catch (e) { caught = e; }
           caught instanceof RangeError && order.join() === "p,f" &&
             r.source === "a" && r.flags === "g" && r.lastIndex === 5 && (order = []) &&
             (function () {
               try { r.compile({ toString() { order.push("p"); throw new EvalError(); } },
                               { toString() { order.push("f"); return "g"; } }); } catch (e) {}
               return order.join() === "p" && r.source === "a" && r.lastIndex === 5;
             })()"#,
        r#"var r = /a/g; r.lastIndex = 3;
           var x = r.compile({ toString() { r.compile("inner", "i"); return "outer"; } }, "m");
           x === r && r.source === "outer" && r.flags === "m" && r.lastIndex === 0"#,
        r#"var r = /a/;
           r.compile("p", { toString() { r.compile("q", "g"); return "y"; } });
           r.source === "p" && r.flags === "y" && r.lastIndex === 0"#,
        r#"var r = /a/g; r.lastIndex = 1; var e;
           try { r.compile({ toString() { r.compile("(", "g"); return "ok"; } }); } catch (x) { e = x; }
           e instanceof SyntaxError && r.source === "a" && r.flags === "g" && r.lastIndex === 1"#,
        r#"var r = /a/g;
           var s = { toString() { return "x"; } };
           var other = /y/;
           other.compile({ toString() { r.compile(other); return "z"; } });
           other.source === "z" && r.source === "y" && r.flags === """#,
    ]);
}

/// A reference that `compile` is the only holder of: the receiver and the object whose
/// `toString` runs while it is converted.
#[test]
fn compile_keeps_its_receiver_across_the_conversions() {
    let churn = mode_count(30, 1);
    let objects = mode_count(300, 5);
    let script = format!(
        r#"var r = new RegExp("a");
           var held = (function () {{ return r.compile({{ toString() {{ r = null; return "b"; }} }}); }})();
           var churn = function () {{
             var junk = [];
             for (var i = 0; i < {churn}; i++) {{ junk.push("x".repeat(5000) + i); }}
             for (var i = 0; i < {objects}; i++) {{ junk.push({{ a: i }}); }}
             return junk.length;
           }};
           var x = Reflect.apply(RegExp.prototype.compile, new RegExp("a", "g"),
                                 [{{ toString() {{ churn(); return "b+"; }} }}, {{ toString() {{ churn(); return "i"; }} }}]);
           var y = RegExp.prototype.compile.call(new RegExp("c"), {{ toString() {{ churn(); return "d"; }} }});
           held.source === "b" && held.test("b") && held.exec("zb").index === 1 &&
             x.source === "b+" && x.flags === "i" && x.lastIndex === 0 && x.test("BB") &&
             y.source === "d" && y.test("d")"#
    );
    all_true(&[&script]);
}

/// A RegExp of another realm that nothing else of that realm holds: does it keep the realm?
/// The same with a plain object gives the control; the RegExp object must cost the bytes of
/// an object and no more.
#[test]
fn a_regexp_does_not_pin_a_realm_it_was_made_in() {
    let measure = |maker: &str| -> u64 {
        let (mut agent, realm) = agent_and_realm(limits());
        let other = support::host::realm(&mut agent);
        let other_global = global(&mut agent, &other);
        let this_global = global(&mut agent, &realm);
        agent
            .with_cx(&realm, |cx| {
                let this = object(cx, &this_global);
                let that = object(cx, &other_global);
                let name = key(cx, "other");
                cx.set(this, name, Value::Object(that), true)
                    .unwrap()
                    .unwrap();
            })
            .unwrap();
        let script =
            format!("var held = {maker}; Object.setPrototypeOf(held, null); other = null; 0");
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Normal("0".to_string())
        );
        drop(other_global);
        drop(other);
        agent.collect().unwrap();
        agent.collect().unwrap();
        agent.live_bytes().unwrap()
    };
    let control = measure("({})");
    let with_regexp = measure("new other.RegExp(\"a\")");
    assert!(
        with_regexp < control + 4096,
        "a RegExp made in a dropped realm holds {} bytes more than an object",
        with_regexp - control
    );
}

/// A RegExp made in a realm that was dropped and collected (its prototype cut, so nothing of the
/// realm is reachable from it): [[Realm]] is a handle that no live realm equals, even the one
/// made after the collection, which may take the freed slot. `compile` of this realm and of the
/// new one, called on it, each throw the `TypeError` of the realm check and fault nothing.
#[test]
fn compile_on_a_regexp_of_a_collected_realm_throws_a_type_error() {
    let (mut agent, realm) = agent_and_realm(limits());
    let this_global = global(&mut agent, &realm);
    let other = support::host::realm(&mut agent);
    let other_global = global(&mut agent, &other);
    agent
        .with_cx(&realm, |cx| {
            let this = object(cx, &this_global);
            let that = object(cx, &other_global);
            let name = key(cx, "other");
            cx.set(this, name, Value::Object(that), true)
                .unwrap()
                .unwrap();
        })
        .unwrap();
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            &format!(
                "{COMPILE_PRELUDE} var held = new other.RegExp(\"a\", \"g\");
                 Object.setPrototypeOf(held, null); other = null; true"
            )
        ),
        yes()
    );
    drop(other_global);
    drop(other);
    agent.collect().unwrap();
    agent.collect().unwrap();
    let third = support::host::realm(&mut agent);
    let third_global = global(&mut agent, &third);
    agent
        .with_cx(&realm, |cx| {
            let this = object(cx, &this_global);
            let that = object(cx, &third_global);
            let name = key(cx, "third");
            cx.set(this, name, Value::Object(that), true)
                .unwrap()
                .unwrap();
        })
        .unwrap();
    for expression in [
        "te(function () { compile.call(held); })",
        "te(function () { third.RegExp.prototype.compile.call(held, \"b\"); })",
        "held.lastIndex === 0 && Object.getPrototypeOf(held) === null",
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, expression),
            yes(),
            "{expression}"
        );
        agent.collect().unwrap();
    }
}

/// What `r.source` reads after `r.compile(lp)` ended with `steps_per_entry` = `steps`:
/// `None` when the entry ended `Normal`, else the termination and the source.
fn source_after_steps(steps: u64) -> Option<(Termination, String)> {
    let (_, literal) = long_pattern_of(600);
    let mut limits = limits();
    limits.steps_per_entry = steps;
    let (mut agent, realm) = agent_and_realm(limits);
    let setup = parse(
        &mut agent,
        &realm,
        &format!("var lp = {literal}; var r = new RegExp(\"a(b)\", \"g\"); r.lastIndex = 1; 0"),
    );
    let compile = parse(&mut agent, &realm, "r.compile(lp); 0");
    let read = parse(&mut agent, &realm, "r.flags + \":\" + r.lastIndex");
    let outcome = agent.evaluate_script(&setup).unwrap();
    assert!(matches!(outcome, HostOutcome::Normal(_)), "{outcome:?}");
    drop(outcome);
    match agent.evaluate_script(&compile).unwrap() {
        HostOutcome::Normal(_) => None,
        HostOutcome::Terminated(termination) => {
            let source = run_collected(&mut agent, &realm, &read);
            Some((termination, format!("{source:?}")))
        }
        other => panic!("{other:?}"),
    }
}

/// A `compile` cut by the step budget at each of the last steps of its entry leaves the object
/// either as it was (`g:1`) or fully compiled (`:0`: the program, the flags and `lastIndex` 0),
/// never with the program replaced and `lastIndex` as it was.
#[test]
fn a_step_cut_leaves_the_object_old_or_fully_compiled() {
    let mut low = 100_u64;
    let mut high = 1_u64 << 20;
    assert!(source_after_steps(high).is_none());
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if source_after_steps(middle).is_none() {
            high = middle;
        } else {
            low = middle;
        }
    }
    let old = "Normal(\"\\\"g:1\\\"\")".to_string();
    let new = "Normal(\"\\\":0\\\"\")".to_string();
    for steps in (high - 40..high)
        .step_by(3)
        .chain((high - 600..high - 40).step_by(47))
    {
        let (termination, state) = source_after_steps(steps).unwrap();
        assert_eq!(termination, Termination::StepBudget);
        assert!(
            state == old || state == new,
            "at {steps} steps (need {high}): flags and lastIndex read {state}"
        );
    }
}

/// What the sweep that frees a RegExp credits is what the record owns at that time: an object
/// made with the short program and compiled to the long one, and one made with the long program
/// and compiled to the short one, each dropped while it holds the program it was compiled to,
/// give `heap_bytes()` and `live_bytes()` back to the reading from before the object was made,
/// to the byte. (A `compile` that leaves the owned bytes of the record at what the constructor
/// set credits the wrong amount at the sweep: too little for the first, too much for the second.)
#[test]
fn a_dropped_regexp_credits_the_program_it_holds_when_it_is_freed() {
    let (_, literal) = long_pattern();
    let (mut agent, realm) = agent_and_realm(loop_limits());
    let setup = parse(
        &mut agent,
        &realm,
        &format!("var lp = {literal}; var sp = \"a(b)+\"; var r = null; 0"),
    );
    let short_to_long = parse(
        &mut agent,
        &realm,
        "r = new RegExp(sp, \"g\"); r.compile(lp, \"g\"); 0",
    );
    let long_to_short = parse(
        &mut agent,
        &realm,
        "r = new RegExp(lp, \"g\"); r.compile(sp, \"g\"); 0",
    );
    let drop_it = parse(&mut agent, &realm, "r = null; 0");
    let zero = Outcome::Normal("0".to_string());
    assert_eq!(run_collected(&mut agent, &realm, &setup), zero);
    for make in [
        &short_to_long,
        &long_to_short,
        &short_to_long,
        &long_to_short,
    ] {
        assert_eq!(run_collected(&mut agent, &realm, make), zero);
        assert_eq!(run_collected(&mut agent, &realm, &drop_it), zero);
    }
    let base = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
    for (name, make) in [
        ("short to long", &short_to_long),
        ("long to short", &long_to_short),
    ] {
        assert_eq!(run_collected(&mut agent, &realm, make), zero);
        let held = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
        assert!(held.0 > base.0, "{name}: {held:?} against {base:?}");
        assert_eq!(run_collected(&mut agent, &realm, &drop_it), zero);
        let now = (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap());
        assert_eq!(now, base, "{name}: after the drop, against the base");
    }
}
