//! The limits and realm requirements whose test needs the builtins and scripts together
//! (`docs/design/host-interface.md`, decisions 2, 7 and 8): the memory budget reached by
//! `push` (HOST-10), a zero `reentry_depth` and the `map` callback (HOST-16), the deepest
//! re-entry parsing at full nesting (HOST-17), the setup closure and the clause 19 globals
//! (HOST-49), a parse that defines no global binding (HOST-53), and the Rust stack
//! `Limits::min_stack_bytes` promises through the builtins that call back into script.
//!
//! A test of a stack bound runs its subject in a child process on a thread of the stated size
//! (`AGENTS.md`, "Commands and the gate"), with the helpers of `tests/support/stack.rs`. Run
//! also with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent_with, global, limits, object, realm, stack_with_room};
use support::script::{Outcome, define_function, describe, eval, eval_text, parse};
use support::stack::{
    BUILTINS_REENTRY, FULL_REENTRY, THROUGH_BUILTINS, deepest, is_range_error_of, on_bounded_stack,
    parse_deep, reach_through, reenter, remember, stack_limits, test_path,
};
use swell::{
    AgentState, Brand, Completion, Cx, GlobalObjects, HookCx, HostCall, HostObjectSpec,
    Outcome as HostOutcome, Prototype, RealmRef, Termination, Value,
};

/// The bytes an agent with the test limits holds after `create_realm`.
fn realm_bytes() -> u64 {
    let mut agent = support::host::agent().unwrap();
    let _realm = realm(&mut agent);
    agent.collect().unwrap();
    agent.heap_bytes().unwrap()
}

/// HOST-10: `var a = []; while (true) a.push({});` with `memory_bytes` M and a step budget
/// large enough answers `Terminated(MemoryBudget)`, and `heap_bytes()` then reads at most M;
/// the agent stays `Alive` and answers the next script. For three budgets beyond the realm in
/// the default mode; with the feature `collect-every-safe-point` for the two smaller ones: a
/// collection at every safe point traces the whole heap, so filling 1 MiB costs time that
/// grows with the square of the heap (this test took 29.1 s in that mode with it, 0.27 s without
/// it, measured), and
/// a budget is reached the same way at any size.
///
/// The script after the fill: the fill keeps every object it makes, so it leaves whatever its
/// last refused growth left, and the next entry runs as HOST-188 to HOST-190 state. So the host
/// makes the room HOST-190 states for `1`: it holds [`ROOM_FOR_ONE`] charged during the fill
/// and gives it back after the termination (M is the realm's bytes, the room and that charge),
/// and the answer of `1` is read with no allocation (`support::host::number_answer`): a
/// description makes the String "1", whose slot can need a growth of the arena of Strings that
/// the room does not cover. Before, M was the realm's bytes and the room and `1` was described:
/// on 2026-11-24, at a realm of 232 functions (the base of
/// `story:tests-hold-at-any-size-of-the-realm`), that description was refused
/// (`Terminated(MemoryBudget)` from `ToString`) in both modes, and at that realm padded by 2 to
/// 200 functions it was not. The test prints the room after the fill and after the credit.
#[test]
fn host_10_endless_allocation_ends_in_memory_budget() {
    let base = realm_bytes();
    let rooms: &[u64] = if cfg!(feature = "collect-every-safe-point") {
        &[4_096, 65_536]
    } else {
        &[4_096, 65_536, 1 << 20]
    };
    for &room in rooms {
        let mut limits = limits();
        limits.memory_bytes = base + room + ROOM_FOR_ONE;
        limits.steps_per_entry = u64::MAX;
        let budget = limits.memory_bytes;
        let mut agent = agent_with(limits).unwrap();
        let realm = realm(&mut agent);
        let held = agent
            .with_cx(&realm, |cx| cx.charge_host_bytes(ROOM_FOR_ONE))
            .unwrap()
            .unwrap();
        assert_eq!(
            eval_text(&mut agent, &realm, "var a = []; while (true) a.push({});"),
            Outcome::Terminated(Termination::MemoryBudget),
            "room {room}"
        );
        let bytes = agent.heap_bytes().unwrap();
        assert!(bytes <= budget, "{bytes} > {budget}");
        assert_eq!(agent.state(), AgentState::Alive);
        agent.credit_host_bytes(held).unwrap();
        let given = budget - agent.heap_bytes().unwrap();
        println!(
            "room {room}: {} bytes left after the fill, {given} after the host's credit",
            budget - bytes
        );
        assert!(
            given >= ROOM_FOR_ONE,
            "room {room}: {given} after the credit"
        );
        assert_eq!(
            support::host::number_answer(&mut agent, &realm, "1;"),
            Ok(1.0),
            "room {room}"
        );
        assert!(agent.heap_bytes().unwrap() <= budget);
    }
}

/// The room HOST-190 states for the script `1` after a termination by the memory budget, 3 KiB,
/// as `tests/termination.rs` holds it.
const ROOM_FOR_ONE: u64 = 3 * 1024;

/// HOST-16: with `reentry_depth` 0, `[1].map(function (x) { return x; })` answers `Throw` of a
/// `RangeError` of its realm: no callback runs from a builtin. With 1 the same script answers
/// an array.
#[test]
fn host_16_zero_reentry_depth_refuses_the_map_callback() {
    let source = "var ran = 0; [1].map(function (x) { ran++; return x; });";
    let mut limits = limits();
    limits.reentry_depth = 0;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let outcome = eval(&mut agent, &realm, source);
    assert!(is_range_error_of(&mut agent, &realm, outcome));
    assert_eq!(
        eval_text(&mut agent, &realm, "ran;"),
        Outcome::Normal("0".to_string())
    );

    limits.reentry_depth = 1;
    let mut agent = agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, &format!("{source} ran;")),
        Outcome::Normal("1".to_string())
    );
}

/// The `reentry_depth` of HOST-17: the full depth in the default mode; with the feature
/// `collect-every-safe-point`, 100, in the gate and in the lane `slow` (`SWELL_FULL_COUNTS=1`)
/// alike, as for [`BUILTINS_REENTRY`] and for the same reason. At 100 every safe point of the
/// deepest levels still collects while 100 re-entries are live, and the deepest still parses
/// at full nesting; at 1,000 the test took 15.7 s in that mode (13.7 CPU s) against 0.11 s in
/// the default one (measured), and 9.0 CPU seconds alone in the lane on 2026-11-22.
fn host_17_reentry() -> u32 {
    if cfg!(feature = "collect-every-safe-point") {
        100
    } else {
        FULL_REENTRY
    }
}

/// The body of HOST-17: through a host function that calls back with `cx.call`.
fn reach_through_host_function() {
    reach_through("reenter(f)", host_17_reentry());
}

/// HOST-17: on a thread whose stack has `limits.min_stack_bytes()` bytes (`frame_depth`
/// 10,000, `reentry_depth` 1,000, `parser_nesting` 1,000), a script that reaches
/// `reentry_depth` re-entries and at the deepest one calls a host function that parses a source
/// nested `parser_nesting` levels through `cx.parse_script` ends without a stack overflow. The
/// thread has seven eighths of it ([`stack_with_room`]), which proves the room as well. In the
/// collect mode the depth is [`host_17_reentry`], and the thread has seven eighths of
/// `min_stack_bytes()` of that depth.
#[test]
fn host_17_deepest_reentry_parses_at_full_nesting() {
    let stack = stack_with_room(stack_limits(host_17_reentry()));
    on_bounded_stack(
        test_path!("host_17_deepest_reentry_parses_at_full_nesting"),
        stack,
        reach_through_host_function,
    )
    .unwrap();
}

/// The `reentry_depth` of [`min_stack_bytes_is_enough_through_builtins`]: [`BUILTINS_REENTRY`],
/// the full depth, in the default mode and in the lane `slow` (`SWELL_FULL_COUNTS=1`); 25 in the
/// gate with the feature `collect-every-safe-point`, where every safe point collects and traces
/// every live activation (at 100 the four runs took 23.9 s there at a load of 100 to 110 on 17
/// cores, cargo-nextest). At 25 the script still re-enters through each of the five routes
/// at every level, every collection of the deepest levels runs with 25 re-entries live, and the
/// deepest still parses at full nesting; the stack bound is a property of the default mode's
/// frames ([`BUILTINS_REENTRY`]).
fn builtins_reentry() -> u32 {
    if cfg!(feature = "collect-every-safe-point")
        && !std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1")
    {
        25
    } else {
        BUILTINS_REENTRY
    }
}

/// The re-entries of [`min_stack_bytes_is_enough_through_builtins`] beside [`THROUGH_BUILTINS`]:
/// `Math.max` through a `valueOf`, the largest route measured through the groups of builtins
/// that no other stack test re-enters through (Math, Number, Date, Symbol, the Error
/// constructors, the Promise builtins and the function constructors but `Function`; 12,512 bytes
/// per re-entry in the profile `stack-debug` before the merge of `impl/weak`, the route through
/// `toJSON` 12,640). It holds the dispatch of the builtins (`Agent::run_builtin`) for them.
const THROUGH_OTHER_GROUPS: [&str; 1] = ["Math.max({ valueOf() { return f(); } })"];

/// The body of the stack test through builtins: the five runs, one agent each.
fn reach_through_builtins() {
    for through in THROUGH_BUILTINS.iter().chain(&THROUGH_OTHER_GROUPS) {
        reach_through(through, builtins_reentry());
    }
}

/// `Limits::min_stack_bytes` through the builtins that call back into script (decision 2;
/// `crates/swell/src/host/limits.rs` names this test beside its constants): on a thread with
/// seven eighths of `min_stack_bytes()` ([`stack_with_room`]) for `frame_depth` 10,000,
/// `reentry_depth` 1,000 and `parser_nesting` 1,000, a script reaches `reentry_depth`
/// re-entries through each of `Function.prototype.call`, a `map` callback, `toJSON`, a
/// replacer of `JSON.stringify` and the `valueOf` of an argument of `Math.max`
/// ([`THROUGH_OTHER_GROUPS`]; five runs) and parses 1,000 nested brackets at the deepest,
/// without a stack overflow: `min_stack_bytes()` is enough, with an eighth of it to spare. In
/// the collect mode the depth is [`builtins_reentry`], and the thread has seven eighths of
/// `min_stack_bytes()` of that depth.
#[test]
fn min_stack_bytes_is_enough_through_builtins() {
    let stack = stack_with_room(stack_limits(builtins_reentry()));
    on_bounded_stack(
        test_path!("min_stack_bytes_is_enough_through_builtins"),
        stack,
        reach_through_builtins,
    )
    .unwrap();
}

/// The same scripts with a small `reentry_depth`, on the test's own thread: each reaches the
/// bound exactly, so the stack tests measure what they claim.
#[test]
fn each_builtin_reentry_counts_against_reentry_depth() {
    for depth in [0_u32, 1, 7] {
        for through in THROUGH_BUILTINS
            .iter()
            .chain(&THROUGH_OTHER_GROUPS)
            .copied()
            .chain(["reenter(f)"])
        {
            let mut limits = limits();
            limits.reentry_depth = depth;
            let mut agent = agent_with(limits).unwrap();
            let realm = realm(&mut agent);
            remember(&mut agent, &realm);
            define_function(&mut agent, &realm, "reenter", 1, reenter, false);
            define_function(&mut agent, &realm, "parseDeep", 0, parse_deep, false);
            let outcome = eval(&mut agent, &realm, &deepest(through));
            assert!(
                is_range_error_of(&mut agent, &realm, outcome),
                "{through} at {depth}"
            );
            assert_eq!(
                eval_text(&mut agent, &realm, "n;"),
                Outcome::Normal((depth + 1).to_string()),
                "{through} at {depth}"
            );
            assert_eq!(agent.host().count, 1, "{through} at {depth}");
        }
    }
}

/// HOST-49 (`#sec-initializehostdefinedrealm`): the setup closure is called once per
/// `create_realm`, makes the global by `new_host_object` with `Prototype::ObjectPrototypeOf` of
/// the realm it receives, so that its prototype is the new realm's `%Object.prototype%`, and
/// the global it returns has the clause 19 properties the engine defines: with that object
/// returned as the global and no `this`, the script
/// `this.Array === Array && Object.getPrototypeOf(this) === Object.prototype` answers `true` in
/// the realm, and so do the other globals of this slice.
#[test]
fn host_49_setup_closure_and_clause_19_globals() {
    let mut agent = support::host::agent().unwrap();
    for round in 1..=3 {
        let mut calls = 0;
        let mut setup =
            |cx: &mut HookCx<'_, TestHost>, realm: RealmRef| -> Completion<GlobalObjects> {
                calls += 1;
                let global = cx
                    .new_host_object(HostObjectSpec {
                        prototype: Prototype::ObjectPrototypeOf(realm),
                        brand: Brand(round),
                        data: None,
                        error_kind: None,
                        overrides: None,
                    })
                    .unwrap()?;
                Ok(GlobalObjects { global, this: None })
            };
        let HostOutcome::Normal(realm) =
            support::host::create_realm(&mut agent, Some(&mut setup), None).unwrap()
        else {
            panic!("create_realm did not answer Normal");
        };
        assert_eq!(calls, 1, "the setup closure ran once in round {round}");
        let global_root = global(&mut agent, &realm);
        let brand = agent
            .with_cx(&realm, |cx| {
                let global = object(cx, &global_root);
                cx.brand(global)
            })
            .unwrap();
        assert_eq!(brand, Ok(Some(Brand(round))), "the global is the closure's");
        for name in [
            "Array",
            "Object",
            "String",
            "Math",
            "JSON",
            "Error",
            "TypeError",
            "RangeError",
            "SyntaxError",
            "ReferenceError",
            "EvalError",
            "URIError",
            "NaN",
            "Infinity",
            "undefined",
        ] {
            let source = if name == "NaN" {
                "this.NaN !== this.NaN && NaN !== NaN;".to_string()
            } else {
                format!("this.{name} === {name} && \"{name}\" in this;")
            };
            assert_eq!(
                eval_text(&mut agent, &realm, &source),
                Outcome::Normal("true".to_string()),
                "{name}"
            );
        }
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                "this.Array === Array && Object.getPrototypeOf(this) === Object.prototype;"
            ),
            Outcome::Normal("true".to_string())
        );
    }
}

/// A host function that counts its calls in the host's `count`.
fn counting(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.host_mut().count += 1;
    Ok(Value::Undefined)
}

/// HOST-53 (`#sec-parse-script`): `parse_script` calls no hook, runs no code and defines no
/// global binding: after `parse_script` of a script that declares `var x` (and a function, and
/// calls a host function), and before it is evaluated, the script
/// `Object.prototype.hasOwnProperty.call(this, "x")` answers `false` in a realm whose setup
/// returned no `this`; the host function did not run, the parse spent no step, and no hook was
/// called. After the evaluation it answers `true`.
#[test]
fn host_53_parse_defines_no_global_binding() {
    let mut agent = support::host::agent().unwrap();
    let mut setup =
        |cx: &mut HookCx<'_, TestHost>, _realm: RealmRef| -> Completion<GlobalObjects> {
            let global = cx
                .new_host_object(HostObjectSpec {
                    prototype: Prototype::Null,
                    brand: Brand(5),
                    data: None,
                    error_kind: None,
                    overrides: None,
                })
                .unwrap()?;
            Ok(GlobalObjects { global, this: None })
        };
    let HostOutcome::Normal(realm) =
        support::host::create_realm(&mut agent, Some(&mut setup), None).unwrap()
    else {
        panic!("create_realm did not answer Normal");
    };
    define_function(&mut agent, &realm, "counting", 0, counting, false);
    let script = parse(&mut agent, &realm, "var x = counting(); function g() {} x;");
    assert_eq!(agent.last_entry_steps(), Ok(0), "the parse spent no step");
    assert_eq!(agent.host().count, 0, "no code ran");
    assert!(agent.host().calls.is_empty(), "{:?}", agent.host().calls);
    for name in ["x", "g"] {
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!("Object.prototype.hasOwnProperty.call(this, \"{name}\");")
            ),
            Outcome::Normal("false".to_string()),
            "{name}"
        );
    }
    assert!(matches!(
        agent.evaluate_script(&script),
        Ok(HostOutcome::Normal(_))
    ));
    assert_eq!(agent.host().count, 1);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "Object.prototype.hasOwnProperty.call(this, \"x\");"
        ),
        Outcome::Normal("true".to_string())
    );
    assert!(agent.host().calls.is_empty(), "{:?}", agent.host().calls);
}

/// The variable that tells the child of
/// [`a_stack_test_fails_by_itself_where_no_stack_tests_is_set`] which way to a bounded stack it
/// takes.
const GUARD_CHILD: &str = "SWELL_STACK_GUARD_CHILD";

/// The guard of the two runs at opt-level 1 that take the rule's tests printed "other", the
/// gate's (task `test`) and the lane's (task `slow-tests`): with `SWELL_NO_STACK_TESTS` set,
/// both ways of the tests to a bounded stack, `stack_with_room` and `stack_thread`, panic with
/// the line that names both runs and the way out, so a stack test that the rule does not find
/// fails in either run by itself. Without the variable both pass. Each way runs in a child
/// process (the test binary started again, this test alone).
#[test]
fn a_stack_test_fails_by_itself_where_no_stack_tests_is_set() {
    use support::host::{NO_STACK_TESTS, NO_STACK_TESTS_LINE, stack_thread};
    for run in ["(task test)", "(task slow-tests)"] {
        assert!(
            NO_STACK_TESTS_LINE.contains(run),
            "the guard's line names no run {run}: {NO_STACK_TESTS_LINE}"
        );
    }
    match std::env::var(GUARD_CHILD).as_deref() {
        Ok("room") => {
            let _ = stack_with_room(limits());
            return;
        }
        Ok("thread") => {
            stack_thread(1 << 20).spawn(|| ()).unwrap().join().unwrap();
            return;
        }
        _ => {}
    }
    let exe = std::env::current_exe().unwrap();
    let test = test_path!("a_stack_test_fails_by_itself_where_no_stack_tests_is_set");
    for way in ["room", "thread"] {
        for guarded in [true, false] {
            let mut child = std::process::Command::new(&exe);
            child
                .args(["--exact", test.as_str(), "--nocapture", "--test-threads=1"])
                .env(GUARD_CHILD, way)
                .env_remove(NO_STACK_TESTS);
            if guarded {
                child.env(NO_STACK_TESTS, "1");
            }
            let out = child.output().unwrap();
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            assert_eq!(
                out.status.success(),
                !guarded,
                "{way}, guarded {guarded}: {text}"
            );
            assert_eq!(
                text.contains(NO_STACK_TESTS_LINE),
                guarded,
                "{way}, guarded {guarded}: {text}"
            );
            assert!(
                text.contains("1 passed") || guarded,
                "{way}: the child ran no test: {text}"
            );
        }
    }
}

/// HOST-23: with `bigint_bits` 2^20, `2n ** (2n ** 40n)` throws a `RangeError` and
/// `last_entry_steps()` reads less than 10,000: the size is refused before computing.
#[test]
fn host_23_a_power_too_large_is_refused_before_computing() {
    let limits = swell::Limits {
        bigint_bits: 1 << 20,
        ..limits()
    };
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let outcome = eval(
        &mut agent,
        &realm,
        "try { 2n ** (2n ** 40n); } catch (e) { e instanceof RangeError }",
    );
    // Read before the outcome is described: describing it is an entry of its own.
    let steps = agent.last_entry_steps().unwrap();
    assert_eq!(
        describe(&mut agent, &realm, outcome),
        Outcome::Normal("true".to_string())
    );
    println!("2n ** (2n ** 40n): {steps} steps");
    assert!(steps > 0 && steps < 10_000, "{steps} steps");
}

/// HOST-24: with `bigint_bits` 0, the script `1n + 1n` answers `Throw` of a `RangeError` and
/// `0n + 0n` answers `Normal(0n)`: a BigInt, which `String` reads as `"0"`.
#[test]
fn host_24_bigint_bits_zero_allows_only_zero() {
    let limits = swell::Limits {
        bigint_bits: 0,
        ..limits()
    };
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "1n + 1n"),
        Outcome::Throw("RangeError".to_string())
    );
    let HostOutcome::Normal(root) = eval(&mut agent, &realm, "0n + 0n") else {
        panic!("0n + 0n did not answer Normal");
    };
    let value = agent.with_cx(&realm, |cx| cx.get(&root).unwrap()).unwrap();
    assert!(matches!(value, Value::BigInt(_)), "{value:?}");
    assert_eq!(
        eval_text(&mut agent, &realm, "String(0n + 0n)"),
        Outcome::Normal("\"0\"".to_string())
    );
}

/// HOST-24 over every operator: with `bigint_bits` 0 (`docs/design/host-interface.md`: "only
/// `0n` results"), each operation whose result is 0n answers it, and each whose result is not
/// throws a RangeError, whatever the lower bound of its operands says (`1n - 1n`, `5n ^ 5n`,
/// `5n % 5n` have non-zero bounds above and answer 0n; `0n ** 0n` and `~0n` have operands of
/// 0 bits and throw).
#[test]
fn host_24_every_operator_answers_only_zero() {
    let limits = swell::Limits {
        bigint_bits: 0,
        ..limits()
    };
    let zero = [
        "0n + 0n",
        "0n - 0n",
        "1n - 1n",
        "0n * 5n",
        "5n * 0n",
        "0n / 5n",
        "5n / 7n",
        "5n % 5n",
        "0n % 5n",
        "5n >> 3n",
        "0n << 5n",
        "0n >> 64n",
        "0n ** 5n",
        "0n & 5n",
        "5n & 2n",
        "5n ^ 5n",
        "0n | 0n",
        "(function () { var x = 1n; x--; return x; })()",
        "(function () { var x = 0n; x += 0n; return x; })()",
    ];
    let thrown = [
        "1n + 1n",
        "0n + 1n",
        "0n - 1n",
        "~0n",
        "0n ** 0n",
        "5n ** 0n",
        "1n ** 9n",
        "1n * 1n",
        "5n / 5n",
        "7n % 5n",
        "1n << 0n",
        "5n >> 1n",
        "5n & 5n",
        "5n | 0n",
        "5n ^ 4n",
        "(function () { var x = 0n; x++; return x; })()",
        "(function () { var x = 0n; x--; return x; })()",
    ];
    let mut source = String::from(
        "var r = [];\n\
         function t(f) { try { var v = f(); r.push(typeof v === \"bigint\" && String(v) === \"0\" ? \"0\" : \"v\" + String(v)); } \
         catch (e) { r.push(e.name === \"RangeError\" && e.message.indexOf(\"bigint_bits\") >= 0 ? \"R\" : e.name + \":\" + e.message); } }\n",
    );
    for form in zero.iter().chain(thrown.iter()) {
        source.push_str(&format!("t(function () {{ return {form}; }});\n"));
    }
    source.push_str("r.join()");
    let expected: Vec<&str> = zero
        .iter()
        .map(|_| "0")
        .chain(thrown.iter().map(|_| "R"))
        .collect();
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, &source),
        Outcome::Normal(format!("\"{}\"", expected.join(","))),
        "{zero:?} {thrown:?}"
    );
}

/// HOST-23 through the compound assignment and a long exponent made at run time: with
/// `bigint_bits` 2^20, `x **= 2n ** 40n` throws the RangeError before computing, as the
/// operator does, in fewer than 10,000 steps.
#[test]
fn host_23_through_the_compound_assignment() {
    let limits = swell::Limits {
        bigint_bits: 1 << 20,
        ..limits()
    };
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let outcome = eval(
        &mut agent,
        &realm,
        "var x = 2n; try { x **= 2n ** 40n; \"none\" } catch (e) { e instanceof RangeError && String(x) }",
    );
    let steps = agent.last_entry_steps().unwrap();
    assert_eq!(
        describe(&mut agent, &realm, outcome),
        Outcome::Normal("\"2\"".to_string())
    );
    assert!(steps > 0 && steps < 10_000, "{steps} steps");
}
