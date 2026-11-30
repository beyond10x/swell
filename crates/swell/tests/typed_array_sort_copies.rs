//! `sort`, `toSorted`, `toReversed` and `with` of `%TypedArray.prototype%`
//! (`story:typed-array-sort-and-copies`; ECMA-262 23.2.3.29, 23.2.3.33, 23.2.3.32 and 23.2.3.36):
//! the order against a model written here, comparators that change the array, the order of the
//! steps of `with`, the byte arithmetic, the memory every way out of a sort gives back, the
//! stack of a re-entry, the count of steps against the code, and the memory budget of arrays of
//! BigInts. Run also with the feature `collect-every-safe-point`.
//!
//! The counts of the cases that run many arrays or many calls are per mode (`pick`): the default
//! mode keeps every element type and the lengths around the powers of two where the merge changes
//! its shape; the mode `collect-every-safe-point` runs the smallest lengths with a collection at
//! each safe point; the full count runs under `SWELL_FULL_COUNTS=1` (the lane `slow`), in
//! the default mode only: with a collection at every safe point the count of that mode runs, since
//! a larger one does not fit the 2.5 CPU seconds of a full count (a first reading of the full
//! counts in that mode killed seven tests at 150 s).
//!
//! Joined with the cases of the first round, which stay: the pinned steps of the four methods
//! (`each_method_charges_...`) are the instance of the formula case for `sort` and `toSorted`
//! (`the_steps_of_sort_follow_the_formula`) with sorted input, and the only pin of `toReversed`
//! and `with`; the two step-budget cases of the first round (`sort_of_a_long_...` and
//! `the_copies_of_...`) are the cases of `a_step_budget_ends_each_method_...` for a long array of
//! bytes, which adds arrays of BigInts and the use of the agent after the end.
//!
//! CPU of each test alone, measured on the pool node: in the gate the file adds some 3.5 CPU s and
//! no test takes 1 s; with a collection at every safe point (about 10 ms each, 35 ms for each call
//! of a comparator) no test takes 2 s, and the tests over 1 s are `every_way_out_of_a_sort_...`
//! (1.6 s), `sorts_and_copies_at_offsets_...`, `with_orders_its_steps_...` and
//! `default_order_of_every_type_...`. Under `SWELL_FULL_COUNTS=1` (default mode) the two tests over
//! 1 s are `every_way_out_of_a_sort_...` and `a_refused_second_list_...` (1.1 and 1.0 s); with a
//! collection at every safe point the count of the mode runs, and no cell is over 2.5 s. The
//! sizes outside the counts, read once, are in the doc comments of
//! `a_large_bigint_array_under_the_memory_budget` (2^20 elements under 64 MiB, 2^18 under 16
//! MiB) and of the comparator sort of 2^16 BigInts (17.8 CPU s).
#![cfg(test)]

use std::cell::Cell;
use std::cmp::Ordering;

use crate::support;

use support::host::{TestHost, agent_with, limits, realm as new_realm, stack_with_room};
use support::script::{Outcome, define_function, eval_text};
use support::stack::{
    BUILTINS_REENTRY, TestPath, on_bounded_stack, reach_through, stack_limits, test_path,
};
use swell::{
    Agent, AgentState, Completion, Cx, HostCall, InterruptHandle, Limits, Termination, Value,
};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// The mode with a collection at every safe point.
fn collecting() -> bool {
    cfg!(feature = "collect-every-safe-point")
}

/// The full counts of the lane `slow`.
fn full_counts() -> bool {
    std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1")
}

/// The count of the mode: with a collection at every safe point the one of that mode (a collection
/// costs some 10 ms, so under `SWELL_FULL_COUNTS=1` too, where the full count does not fit 2.5 CPU
/// seconds), else the full one under `SWELL_FULL_COUNTS=1`, else the one of the gate.
fn pick<T>(default: T, collect: T, full: T) -> T {
    if collecting() {
        collect
    } else if full_counts() {
        full
    } else {
        default
    }
}

/// The calls of the cases that repeat a call; the leak a call can make is checked against this
/// count (`every_way_out_of_a_sort_credits_its_lists`).
fn rounds() -> usize {
    pick(20, 2, 80)
}

/// The refusals of `a_refused_second_list_gives_the_first_back`, each of which reads 32,768
/// elements.
fn refusals() -> usize {
    pick(4, 2, 150)
}

fn roomy() -> Limits {
    Limits {
        steps_per_entry: 1 << 28,
        ..limits()
    }
}

/// The text of the String the script answers; an exception is answered as its name and message.
fn js_text(script: &str) -> String {
    Lab::new().text(script)
}

/// An agent and its realm, which run the scripts of one test one after the other (an agent costs
/// more than a small script).
struct Lab {
    agent: Agent<TestHost>,
    realm: swell::Realm,
}

impl Lab {
    fn new() -> Self {
        let mut agent = agent_with(roomy()).unwrap();
        let realm = new_realm(&mut agent);
        Lab { agent, realm }
    }

    /// The text of the String the script answers; an exception is answered as its name and
    /// message.
    fn text(&mut self, script: &str) -> String {
        let wrapped =
            format!("try {{ {script}\n }} catch (e) {{ 'EXC ' + e.name + ': ' + e.message }}");
        match eval_text(&mut self.agent, &self.realm, &wrapped) {
            Outcome::Normal(text) => text
                .strip_prefix('"')
                .and_then(|text| text.strip_suffix('"'))
                .unwrap_or(&text)
                .to_string(),
            other => panic!("{other:?}\n{script}"),
        }
    }
}

const HELPERS: &str = "function J(t) { return Array.from(t).join(); }
     function setAll(t, list) { for (var i = 0; i < list.length; i++) t[i] = list[i]; return t; }
     function name(fn) { try { fn(); return 'none'; } catch (e) { return e.name; } }
     function note(label, value) { out.push(label + '=' + value); }
     var out = [];";

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Signed,
    Unsigned,
    F16,
    F32,
    F64,
}

#[derive(Clone, Copy)]
struct Ty {
    name: &'static str,
    size: usize,
    kind: Kind,
}

const fn ty(name: &'static str, size: usize, kind: Kind) -> Ty {
    Ty { name, size, kind }
}

const TYPES: [Ty; 12] = [
    ty("Int8Array", 1, Kind::Signed),
    ty("Uint8Array", 1, Kind::Unsigned),
    ty("Uint8ClampedArray", 1, Kind::Unsigned),
    ty("Int16Array", 2, Kind::Signed),
    ty("Uint16Array", 2, Kind::Unsigned),
    ty("Int32Array", 4, Kind::Signed),
    ty("Uint32Array", 4, Kind::Unsigned),
    ty("Float16Array", 2, Kind::F16),
    ty("Float32Array", 4, Kind::F32),
    ty("Float64Array", 8, Kind::F64),
    ty("BigInt64Array", 8, Kind::Signed),
    ty("BigUint64Array", 8, Kind::Unsigned),
];

fn by_name(name: &str) -> Ty {
    TYPES.iter().find(|ty| ty.name == name).copied().unwrap()
}

fn f16_to_f64(bits: u16) -> f64 {
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f64::from(bits & 0x3ff);
    if exponent == 0 {
        sign * mantissa * 2f64.powi(-24)
    } else if exponent == 31 {
        if mantissa == 0.0 {
            sign * f64::INFINITY
        } else {
            f64::NAN
        }
    } else {
        sign * (1.0 + mantissa / 1024.0) * 2f64.powi(exponent - 15)
    }
}

#[derive(Clone, Copy)]
enum Key {
    Int(i128),
    Float(f64),
}

fn raw(bytes: &[u8]) -> u64 {
    let mut value = 0u64;
    for (index, byte) in bytes.iter().enumerate() {
        value |= u64::from(*byte) << (8 * index);
    }
    value
}

fn key_of(ty: Ty, bytes: &[u8]) -> Key {
    let bits = raw(bytes);
    match ty.kind {
        Kind::Unsigned => Key::Int(i128::from(bits)),
        Kind::Signed => {
            let shift = 64 - 8 * ty.size as u32;
            Key::Int(i128::from(((bits << shift) as i64) >> shift))
        }
        Kind::F16 => Key::Float(f16_to_f64(bits as u16)),
        Kind::F32 => Key::Float(f64::from(f32::from_bits(bits as u32))),
        Kind::F64 => Key::Float(f64::from_bits(bits)),
    }
}

/// The order of CompareTypedArrayElements without a comparator, written from the clause.
fn default_cmp(a: Key, b: Key) -> Ordering {
    match (a, b) {
        (Key::Int(a), Key::Int(b)) => a.cmp(&b),
        (Key::Float(a), Key::Float(b)) => match (a.is_nan(), b.is_nan()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ => {
                let order = a.partial_cmp(&b).unwrap();
                if order == Ordering::Equal && a == 0.0 {
                    b.is_sign_negative().cmp(&a.is_sign_negative())
                } else {
                    order
                }
            }
        },
        _ => unreachable!(),
    }
}

/// A stable sort of the elements by the default order.
fn model_sort(ty: Ty, elements: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut sorted = elements.to_vec();
    sorted.sort_by(|a, b| default_cmp(key_of(ty, a), key_of(ty, b)));
    sorted
}

/// An element that is a NaN of a float type reads as one pattern: a write of a NaN stores the
/// pattern of the implementation.
fn canonical(ty: Ty, bytes: &[u8]) -> Vec<u8> {
    let mut canonical = Vec::new();
    for element in bytes.chunks(ty.size) {
        match key_of(ty, element) {
            Key::Float(value) if value.is_nan() => canonical.extend(vec![0xff; ty.size]),
            _ => canonical.extend_from_slice(element),
        }
    }
    canonical
}

fn specials(ty: Ty) -> Vec<u64> {
    let mask = if ty.size == 8 {
        u64::MAX
    } else {
        (1u64 << (8 * ty.size)) - 1
    };
    match ty.kind {
        Kind::F64 => vec![
            0,
            1 << 63,
            0x7ff8_0000_0000_0000,
            0xfff8_0000_0000_0001,
            0x7ff0_0000_0000_0001,
            0xfff0_0000_0000_0123,
            0x7ff0_0000_0000_0000,
            0xfff0_0000_0000_0000,
            0x3ff0_0000_0000_0000,
            0xbff0_0000_0000_0000,
            0x7fef_ffff_ffff_ffff,
            1,
            (1 << 63) | 1,
        ],
        Kind::F32 => vec![
            0,
            1 << 31,
            0x7fc0_0000,
            0xffc0_0001,
            0x7f80_0001,
            0xff80_0abc,
            0x7f80_0000,
            0xff80_0000,
            0x3f80_0000,
            0xbf80_0000,
            1,
            0x8000_0001,
        ],
        Kind::F16 => vec![
            0, 0x8000, 0x7e00, 0xfe01, 0x7c01, 0xfd23, 0x7c00, 0xfc00, 0x3c00, 0xbc00, 0x7bff, 1,
            0x8001,
        ],
        _ => vec![
            0,
            1,
            mask,
            mask - 1,
            mask >> 1,
            (mask >> 1) + 1,
            ((mask >> 1) + 1) | 1,
            2,
            5,
        ],
    }
}

fn gen_element(rng: &mut Rng, ty: Ty, pool: &[u64]) -> Vec<u8> {
    let bits = if rng.below(3) == 0 {
        pool[rng.below(pool.len() as u64) as usize]
    } else if rng.below(2) == 0 {
        rng.below(6)
    } else {
        rng.next()
    };
    bits.to_le_bytes()[..ty.size].to_vec()
}

/// The arrays a case runs: one of each length of `fixed`, then `random` of a length up to
/// `longest`.
#[derive(Clone, Copy)]
struct Plan {
    fixed: &'static [usize],
    random: usize,
    longest: usize,
}

/// The lengths around the powers of two, where the merge changes its shape.
const AROUND_POWERS: &[usize] = &[0, 1, 2, 3, 4, 5, 8, 9, 16, 17, 33];
const LONG_AROUND_POWERS: &[usize] = &[
    0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65,
];

fn gen_arrays(seed: u64, ty: Ty, plan: Plan) -> Vec<Vec<Vec<u8>>> {
    let mut rng = Rng(seed ^ (ty.size as u64 * 7919) ^ ty.name.len() as u64 | 1);
    let pool = specials(ty);
    let mut lengths = plan.fixed.to_vec();
    for _ in 0..plan.random {
        lengths.push(rng.below(plan.longest as u64 + 1) as usize);
    }
    lengths
        .into_iter()
        .map(|length| {
            (0..length)
                .map(|_| gen_element(&mut rng, ty, &pool))
                .collect()
        })
        .collect()
}

fn literal(arrays: &[Vec<Vec<u8>>]) -> String {
    let mut text = String::from("[");
    for array in arrays {
        text.push('[');
        for element in array {
            for byte in element {
                text.push_str(&byte.to_string());
                text.push(',');
            }
        }
        text.push_str("],");
    }
    text.push(']');
    text
}

fn flat(elements: &[Vec<u8>]) -> Vec<u8> {
    elements.iter().flatten().copied().collect()
}

/// Run `body` (the text of a function body of `t`, a typed array of the type made from each of
/// `arrays`; it answers an array of fields, each a String or a typed array) for each array: the
/// fields as bytes.
fn run_cases(lab: &mut Lab, ty: &str, arrays: &[Vec<Vec<u8>>], body: &str) -> Vec<Vec<Vec<u8>>> {
    let script = format!(
        "var C = {}; var T = {ty}; var out = [];
         function bytes(t) {{ return String.fromCharCode.apply(null, new Uint8Array(t.buffer)); }}
         function run(t) {{ {body} }}
         for (var i = 0; i < C.length; i++) {{
             var t = new T(new Uint8Array(C[i]).buffer);
             out.push(run(t).map(function (x) {{ return typeof x === 'string' ? x : bytes(x); }}).join(String.fromCharCode(256)));
         }}
         out.join(String.fromCharCode(257));",
        literal(arrays)
    );
    let text = lab.text(&script);
    assert!(!text.starts_with("EXC "), "{ty}: {text}");
    text.split('\u{101}')
        .map(|case| {
            case.split('\u{100}')
                .map(|field| {
                    field
                        .chars()
                        .map(|c| u8::try_from(u32::from(c)).unwrap())
                        .collect()
                })
                .collect()
        })
        .collect()
}

/// A sort of a typed array of 2^20 elements charges a step for each element it reads before it
/// reads one (`#sec-sortindexedproperties`): under a step budget of 2^18 the script
/// `new Uint8Array(2 ** 20)` alone is `Normal` (the construction charges 2^14 steps for its
/// bytes) and `new Uint8Array(2 ** 20).sort()` ends in `Terminated(StepBudget)`; so do
/// `toSorted()` and a sort with a comparator.
#[test]
fn sort_of_a_long_typed_array_ends_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 18;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 20).length + ''"),
        text("1048576")
    );
    assert_eq!(agent.state(), AgentState::Alive);
    for call in [
        "sort()",
        "toSorted()",
        "sort(function (x, y) { return y - x; })",
    ] {
        let script = format!("new Uint8Array(2 ** 20).{call}");
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Terminated(Termination::StepBudget),
            "{script}"
        );
    }
}

/// The copy loops of `toReversed` and `with` charge a step per element
/// (`#sec-%typedarray%.prototype.toreversed`, step 6; `#sec-%typedarray%.prototype.with`, step
/// 10): under a step budget of 2^13, `new Uint8Array(2 ** 16)` alone is `Normal` and its
/// `toReversed()` and `with(0, 1)` end in `Terminated(StepBudget)`.
#[test]
fn the_copies_of_a_long_typed_array_end_in_the_step_budget() {
    let mut limits = limits();
    limits.steps_per_entry = 1 << 13;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 16).length + ''"),
        text("65536")
    );
    for call in ["toReversed()", "with(0, 1)"] {
        let script = format!("new Uint8Array(2 ** 16).{call}");
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Terminated(Termination::StepBudget),
            "{script}"
        );
    }
}

/// The steps the call `call` charges more over a typed array of 16 bytes than over one of 8
/// (both make the same zero-fill charge for their buffer), both entries of one agent.
fn steps_of_sixteen_over_eight(
    agent: &mut Agent<TestHost>,
    realm: &swell::Realm,
    call: &str,
) -> u64 {
    let mut steps = |elements: u32| {
        steps_in(
            agent,
            realm,
            &format!("new Uint8Array({elements}).{call}; 'x'"),
        )
    };
    steps(16) - steps(8)
}

/// The steps of each method are pinned (a step for each element
/// read, for each comparison, for each element a merge moves and for each element written): the
/// merge sort of 16 elements that are already in order charges 16 (reads) + 32 (comparisons) +
/// 64 (4 passes of 16 moved) + 16 (writes) = 128 steps and the sort of 8 elements 8 + 12 + 24 +
/// 8 (the odd number of passes copies the values back) + 8 = 60, 68 more; `toSorted` charges
/// the same. `toReversed` and `with` charge one step for each element.
#[test]
fn each_method_charges_its_steps_for_the_elements_it_reads_compares_moves_and_writes() {
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let mut over = |call: &str| steps_of_sixteen_over_eight(&mut agent, &realm, call);
    assert_eq!(over("sort()"), 68, "sort");
    assert_eq!(over("toSorted()"), 68, "toSorted");
    assert_eq!(over("toReversed()"), 8, "toReversed");
    assert_eq!(over("with(0, 1)"), 8, "with");
}

/// The values and the buffer of a sort are charged to the memory budget by their capacity before
/// they are made (`story:typed-array-sort-and-copies`, the list a story keeps): over a budget of
/// 8 MiB `new Uint8Array(2 ** 20).sort()` ends in `Terminated(MemoryBudget)` while the array
/// alone and the sort of a shorter array are `Normal`; and what a sort charged is credited when
/// it ends, so the heap reads the same after a collection.
#[test]
fn the_values_of_a_sort_are_charged_to_the_memory_budget_and_credited() {
    let mut limits = limits();
    limits.memory_bytes = 8 * 1024 * 1024;
    limits.steps_per_entry = 1 << 22;
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, "new Uint8Array(2 ** 20).length + ''"),
        text("1048576")
    );
    assert_eq!(
        eval_text(&mut agent, &realm, "var t = new Uint8Array(2 ** 14); 'ok'"),
        text("ok")
    );
    agent.collect().unwrap();
    let before = agent.heap_bytes().unwrap();
    assert_eq!(
        eval_text(&mut agent, &realm, "t.sort(); 'sorted'"),
        text("sorted")
    );
    agent.collect().unwrap();
    let after = agent.heap_bytes().unwrap();
    assert!(
        after < before + (1 << 16),
        "{before} bytes before the sort, {after} after it"
    );
    for call in ["sort()", "toSorted()"] {
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        let script = format!("new Uint8Array(2 ** 20).{call}");
        assert_eq!(
            eval_text(&mut agent, &realm, &script),
            Outcome::Terminated(Termination::MemoryBudget),
            "{script}"
        );
    }
}

/// A sort whose comparator allocates keeps every value it holds alive and reads the array
/// again after the call (`#sec-array.prototype.sort`, `#sec-sortindexedproperties`): a
/// BigInt64Array and a BigUint64Array, whose elements are BigInts the sort makes for each call of
/// the comparator, sorted and copied by a comparator that makes arrays, objects and Strings at
/// every comparison; `with` over an array whose buffer shrinks while the index converts reads
/// `undefined` for the elements past the new end and writes `0`; a comparator that shrinks the
/// buffer leaves the values written only as far as the array still reaches.
#[test]
fn a_sort_with_a_comparator_keeps_every_value_it_holds_across_each_collection() {
    let script = "
        var out = [];
        var calls = 0;
        function compare(x, y) {
            calls++;
            var junk = [x, y, { x: x }, 'c' + calls];
            return x < y ? -1 : x > y ? 1 : 0;
        }
        var big = new BigInt64Array([5n, -3n, 9n, 0n, -1n, 7n, 2n, 8n]);
        big.sort(compare);
        out.push([...big].join());
        var ubig = new BigUint64Array([5n, 3n, 9n, 0n, 1n, 7n]);
        out.push([...ubig.toSorted(compare)].join());
        out.push([...ubig.toReversed()].join());
        var wide = new BigInt64Array([1n, 2n, 3n]);
        out.push([...wide.with(-1, { valueOf() { return 40n; } })].join());
        var rab = new ArrayBuffer(8, { maxByteLength: 16 });
        var tracking = new Uint8Array(rab);
        for (var i = 0; i < 8; i++) tracking[i] = i + 1;
        out.push([...tracking.with(0, { valueOf() { rab.resize(4); return 9; } })].join());
        var rab2 = new ArrayBuffer(8, { maxByteLength: 16 });
        var shrinking = new Uint8Array(rab2);
        for (var i = 0; i < 8; i++) shrinking[i] = 8 - i;
        shrinking.sort(function (x, y) { rab2.resize(4); return x - y; });
        out.push([...shrinking].join());
        out.join(';');
    ";
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text("-3,-1,0,2,5,7,8,9;0,1,3,5,7,9;7,1,0,9,3,5;1,2,40;9,2,3,4,0,0,0,0;1,2,3,4")
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// The default order of every element type against a model written here, `sort`, `toSorted` and
/// `toReversed`, and that `toSorted` and `toReversed` leave the source alone. Default mode: the
/// lengths around the powers of two up to 33 for each of the 12 types; collect mode: one array of
/// 3 elements for each of 6 types (`Uint8ClampedArray`, `Int16Array`, `Float16Array`,
/// `Float32Array` and the two BigInt types; no comparator runs in a default sort, so a
/// collection at each safe point meets only the calls of the script that reads the results, and
/// costs some 10 ms each); full count: 18 lengths up to 65 and 2 arrays up to 100.
#[test]
fn default_order_of_every_type_equals_the_model() {
    let plan = pick(
        Plan {
            fixed: AROUND_POWERS,
            random: 0,
            longest: 40,
        },
        Plan {
            fixed: &[3],
            random: 0,
            longest: 0,
        },
        Plan {
            fixed: LONG_AROUND_POWERS,
            random: 2,
            longest: 100,
        },
    );
    let mut lab = Lab::new();
    let in_mode = |name: &str| {
        !collecting()
            || [
                "Uint8ClampedArray",
                "Int16Array",
                "Float16Array",
                "Float32Array",
                "BigInt64Array",
                "BigUint64Array",
            ]
            .contains(&name)
    };
    for ty in TYPES.into_iter().filter(|ty| in_mode(ty.name)) {
        let arrays = gen_arrays(0x5eed_0001, ty, plan);
        let results = run_cases(
            &mut lab,
            ty.name,
            &arrays,
            "var before = bytes(t); var s = t.toSorted(); var rv = t.toReversed();
             var same = bytes(t) === before && s.length === t.length && rv.length === t.length && s !== t && s.buffer !== t.buffer;
             var r = t.sort();
             return [r === t && same ? 'T' : 'F', s, rv, t];",
        );
        assert_eq!(results.len(), arrays.len(), "{}", ty.name);
        for (index, (array, fields)) in arrays.iter().zip(results).enumerate() {
            let sorted = canonical(ty, &flat(&model_sort(ty, array)));
            let mut reversed = array.clone();
            reversed.reverse();
            let reversed = canonical(ty, &flat(&reversed));
            let at = format!("{} array {index} of {} elements", ty.name, array.len());
            assert_eq!(fields[0], b"T", "{at}: flags");
            assert_eq!(canonical(ty, &fields[1]), sorted, "{at}: toSorted");
            assert_eq!(canonical(ty, &fields[2]), reversed, "{at}: toReversed");
            assert_eq!(canonical(ty, &fields[3]), sorted, "{at}: sort");
        }
    }
}

type KeyFn = fn(&[u8]) -> i128;

/// A comparator that looks at a part of the value only: the sort is stable, so equal items keep
/// their order (a stable sort of the model by the same part). Collect mode: arrays of 2 and 5
/// elements; full count: as `default_order_of_every_type_equals_the_model`.
#[test]
fn a_comparator_of_part_of_the_value_is_stable() {
    let plan = pick(
        Plan {
            fixed: &[0, 1, 2, 3, 5, 8, 9, 17, 33],
            random: 0,
            longest: 0,
        },
        Plan {
            fixed: &[3],
            random: 0,
            longest: 0,
        },
        Plan {
            fixed: LONG_AROUND_POWERS,
            random: 4,
            longest: 200,
        },
    );
    let cases: [(&str, &str, KeyFn); 4] = [
        (
            "Uint8Array",
            "function (a, b) { return (a >> 4) - (b >> 4); }",
            |e| i128::from(e[0] >> 4),
        ),
        (
            "Int16Array",
            "function (a, b) { return (a >> 12) - (b >> 12); }",
            |e| i128::from(i16::from_le_bytes([e[0], e[1]]) >> 12),
        ),
        (
            "BigInt64Array",
            "function (a, b) { var x = a >> 61n, y = b >> 61n; return x < y ? -1 : x > y ? 1 : 0; }",
            |e| i128::from(i64::from_le_bytes(e.try_into().unwrap()) >> 61),
        ),
        (
            "BigUint64Array",
            "function (a, b) { var x = a >> 61n, y = b >> 61n; return x < y ? -1 : x > y ? 1 : 0; }",
            |e| i128::from(u64::from_le_bytes(e.try_into().unwrap()) >> 61),
        ),
    ];
    let mut lab = Lab::new();
    for (name, comparator, key) in cases {
        let arrays = gen_arrays(0x5eed_0002, by_name(name), plan);
        let results = run_cases(
            &mut lab,
            name,
            &arrays,
            &format!(
                "var cmp = {comparator}; var s = t.toSorted(cmp); t.sort(cmp); return [s, t];"
            ),
        );
        for (index, (array, fields)) in arrays.iter().zip(results).enumerate() {
            let mut sorted = array.clone();
            sorted.sort_by_key(|element| key(element));
            let sorted = flat(&sorted);
            assert_eq!(fields[0], sorted, "{name} array {index}: toSorted");
            assert_eq!(fields[1], sorted, "{name} array {index}: sort");
        }
    }
}

/// A comparator whose answers are of every type ToNumber takes, and consistent: the order is
/// the numeric one. A -0, a NaN, an `undefined`, a `null`, a `false` and a String `'0'` for equal
/// items; infinities, Strings, objects with `valueOf` and denormals for the others. All 12 answers
/// run in the gate and under `SWELL_FULL_COUNTS=1`; with a collection at every safe point 4 of them
/// (the sum, the infinities, the object, `false`) run, over an array of 3 elements.
#[test]
fn every_kind_of_comparator_answer_gives_the_numeric_order() {
    let plan = pick(
        Plan {
            fixed: &[0, 1, 2, 5, 9],
            random: 0,
            longest: 0,
        },
        Plan {
            fixed: &[2, 5],
            random: 0,
            longest: 0,
        },
        Plan {
            fixed: &[0, 1, 2, 3, 199, 200],
            random: 2,
            longest: 200,
        },
    );
    let answers = [
        "a - b",
        "a < b ? -Infinity : a > b ? Infinity : -0",
        "a < b ? '-1' : a > b ? '1' : '0'",
        "a < b ? { valueOf: function () { return -5; } } : a > b ? { valueOf: function () { return 5; } } : { valueOf: function () { return NaN; } }",
        "a < b ? -1 : a > b ? 1 : NaN",
        "a < b ? -1 : a > b ? 1 : undefined",
        "a < b ? -1 : a > b ? 1 : null",
        "a < b ? -1 : a > b ? 1 : false",
        "a < b ? -0.5 : a > b ? 0.5 : 0",
        "a < b ? -1e-320 : a > b ? 1e-320 : 0",
        "a < b ? -1 : a > b ? 1 : '+0'",
        "a < b ? -1 : a > b ? 1 : -1e-400",
    ];
    let ty = by_name("Int16Array");
    let arrays = gen_arrays(0x5eed_0003, ty, plan);
    let mut lab = Lab::new();
    let in_mode = |index: usize| !collecting() || [0, 1, 3, 7].contains(&index);
    for (index, answer) in answers.into_iter().enumerate() {
        if !in_mode(index) {
            continue;
        }
        let results = run_cases(
            &mut lab,
            ty.name,
            &arrays,
            &format!(
                "var cmp = function (a, b) {{ return {answer}; }}; var s = t.toSorted(cmp); t.sort(cmp); return [s, t];"
            ),
        );
        for (index, (array, fields)) in arrays.iter().zip(results).enumerate() {
            let sorted = flat(&model_sort(ty, array));
            assert_eq!(fields[0], sorted, "{answer}: array {index}: toSorted");
            assert_eq!(fields[1], sorted, "{answer}: array {index}: sort");
        }
    }
}

/// A comparator answer ToNumber refuses, a comparator that throws, one that is not callable: the
/// error is passed on and the array is as it was.
#[test]
fn a_comparator_answer_that_throws_leaves_the_array_alone() {
    let text = js_text(&format!(
        "{HELPERS}
         function attempt(label, make, cmp) {{
             var t = make(); var before = J(t);
             var a, b;
             try {{ t.sort(cmp); a = 'none'; }} catch (e) {{ a = e instanceof TypeError ? 'TypeError' : String(e); }}
             try {{ make().toSorted(cmp); b = 'none'; }} catch (e) {{ b = e instanceof TypeError ? 'TypeError' : String(e); }}
             note(label, a + ',' + b + ',' + (J(t) === before));
         }}
         var u8 = function () {{ return new Uint8Array([3, 1, 2]); }};
         var big = function () {{ return new BigInt64Array([3n, 1n, 2n]); }};
         attempt('bigint-answer', u8, function () {{ return 1n; }});
         attempt('bigint-answer-big', big, function () {{ return 1n; }});
         attempt('symbol', u8, function () {{ return Symbol(); }});
         attempt('valueOf-throws', u8, function () {{ return {{ valueOf: function () {{ throw 'boom'; }} }}; }});
         attempt('throws', u8, function () {{ throw 'boom2'; }});
         attempt('number', u8, 5);
         attempt('null', u8, null);
         attempt('object', u8, {{}});
         out.join(' ');"
    ));
    assert_eq!(
        text,
        "bigint-answer=TypeError,TypeError,true bigint-answer-big=TypeError,TypeError,true symbol=TypeError,TypeError,true \
         valueOf-throws=boom,boom,true throws=boom2,boom2,true number=TypeError,TypeError,true null=TypeError,TypeError,true \
         object=TypeError,TypeError,true"
    );
}

/// A comparator that is not consistent (random answers, always 1, always -1, alternating): the
/// result is a permutation of the input, no fault, no loop without end. Collect mode: one array
/// of 3 elements, of `Uint8Array` and `BigInt64Array` (a collection at each safe point costs some
/// 10 ms); full count: 6 lengths up to 130 and 2 arrays up to 130.
#[test]
fn an_inconsistent_comparator_gives_a_permutation() {
    let plan = pick(
        Plan {
            fixed: &[0, 1, 2, 3, 9],
            random: 0,
            longest: 33,
        },
        Plan {
            fixed: &[3],
            random: 0,
            longest: 0,
        },
        Plan {
            fixed: &[0, 1, 2, 3, 129, 130],
            random: 2,
            longest: 130,
        },
    );
    let mut lab = Lab::new();
    let names: &[&str] = pick(
        &[
            "Uint8Array",
            "Float32Array",
            "BigInt64Array",
            "BigUint64Array",
        ],
        &["Uint8Array", "BigInt64Array"],
        &[
            "Uint8Array",
            "Float32Array",
            "BigInt64Array",
            "BigUint64Array",
        ],
    );
    for &name in names {
        let ty = by_name(name);
        let arrays = gen_arrays(0x5eed_0004, ty, plan);
        let results = run_cases(
            &mut lab,
            name,
            &arrays,
            "var seed = 12345;
             function rnd() { seed = (seed * 1103515245 + 12345) % 2147483648; return seed; }
             var cmps = [
                 function () { return 1; },
                 function () { return -1; },
                 function () { return rnd() % 3 - 1; },
                 function () { return rnd() % 2 ? 'x' : -Infinity; },
                 function () { return (seed++ % 2) ? 1 : -1; }
             ];
             var fields = [];
             for (var c = 0; c < cmps.length; c++) {
                 var u = new T(t.buffer.slice(0));
                 fields.push(u.toSorted(cmps[c]));
                 var r = u.sort(cmps[c]);
                 fields.push(r === u ? u : 'not the same object');
             }
             return fields;",
        );
        for (index, (array, fields)) in arrays.iter().zip(results).enumerate() {
            let mut want = array.iter().map(|e| canonical(ty, e)).collect::<Vec<_>>();
            want.sort();
            for (position, field) in fields.iter().enumerate() {
                let mut got: Vec<Vec<u8>> =
                    field.chunks(ty.size).map(|e| canonical(ty, e)).collect();
                got.sort();
                assert_eq!(got, want, "{name} array {index} field {position}");
            }
        }
    }
}

/// The comparator changes the array: writes, detaches, shrinks. `sort` sorts the values read
/// before the first call and writes what still has a place; `toSorted` answers a new array of the
/// first length.
#[test]
fn a_comparator_that_shrinks_or_detaches_the_array_is_followed_as_the_clause_says() {
    let text = js_text(&format!(
        "{HELPERS}
         function resizable(bytes, max, list) {{ var rab = new ArrayBuffer(bytes, {{ maxByteLength: max }}); return rab; }}
         var a = setAll(new Uint8Array(4), [5, 3, 9, 1]); var n = 0;
         var r = a.sort(function (x, y) {{ if (n++ === 0) a[0] = 200; return x - y; }});
         note('write', [r === a, J(a)].join('/'));
         a = setAll(new Uint8Array(4), [5, 3, 9, 1]); n = 0;
         var b = a.toSorted(function (x, y) {{ if (n++ === 0) a[0] = 200; return x - y; }});
         note('write-copy', [J(b), J(a)].join('/'));
         var buf = new ArrayBuffer(4); a = setAll(new Uint8Array(buf), [4, 3, 2, 1]);
         r = a.sort(function (x, y) {{ if (!buf.detached) buf.transfer(); return x - y; }});
         note('detach', [r === a, a.length, a.byteLength, buf.detached].join('/'));
         buf = new ArrayBuffer(4); a = setAll(new Uint8Array(buf), [4, 3, 2, 1]);
         b = a.toSorted(function (x, y) {{ if (!buf.detached) buf.transfer(); return x - y; }});
         note('detach-copy', [J(b), a.length].join('/'));
         var rab = resizable(8, 16); a = setAll(new Uint8Array(rab, 0, 8), [8, 7, 6, 5, 4, 3, 2, 1]);
         r = a.sort(function (x, y) {{ rab.resize(4); return x - y; }});
         var mid = [r === a, a.length].join('/'); rab.resize(8);
         note('oob', mid + '/' + J(a));
         rab = resizable(8, 16); a = setAll(new Uint8Array(rab), [8, 7, 6, 5, 4, 3, 2, 1]);
         r = a.sort(function (x, y) {{ rab.resize(4); return x - y; }});
         note('shrink', [r === a, a.length, J(a)].join('/'));
         rab = resizable(8, 16); a = setAll(new Uint8Array(rab), [8, 7, 6, 5, 4, 3, 2, 1]);
         b = a.toSorted(function (x, y) {{ rab.resize(2); return x - y; }});
         note('shrink-copy', [b.length, J(b), a.length].join('/'));
         out.join(' ');"
    ));
    assert_eq!(
        text,
        "write=true/1,3,5,9 write-copy=1,3,5,9/200,3,9,1 detach=true/0/0/true detach-copy=1,2,3,4/0 \
         oob=true/0/8,7,6,5,0,0,0,0 shrink=true/4/1,2,3,4 shrink-copy=8/1,2,3,4,5,6,7,8/2"
    );
}

/// The comparator grows the buffer, sorts the array again, or throws; a comparator of BigInts
/// writes into the array. Same rules as the test before this one, in a test of its own for the CPU
/// bound of a collection at every safe point.
#[test]
fn a_comparator_that_grows_nests_or_throws_is_followed_as_the_clause_says() {
    let text = js_text(&format!(
        "{HELPERS}
         function resizable(bytes, max, list) {{ var rab = new ArrayBuffer(bytes, {{ maxByteLength: max }}); return rab; }}
         var a, b, r, rab, n = 0;
         rab = resizable(8, 16); a = setAll(new Uint8Array(rab), [8, 7, 6, 5, 4, 3, 2, 1]);
         r = a.sort(function (x, y) {{ rab.resize(16); return x - y; }});
         note('grow', [a.length, J(a)].join('/'));
         rab = resizable(8, 16); a = setAll(new Uint8Array(rab), [8, 7, 6, 5, 4, 3, 2, 1]);
         b = a.toSorted(function (x, y) {{ rab.resize(16); return x - y; }});
         note('grow-copy', [b.length, J(b)].join('/'));
         a = setAll(new Uint8Array(4), [3, 9, 5, 1]); n = 0;
         a.sort(function (x, y) {{ if (n++ === 0) a.sort(); return y - x; }});
         note('nested', J(a));
         a = setAll(new Uint8Array(5), [3, 1, 2, 5, 4]); n = 0;
         try {{ a.sort(function (x, y) {{ if (++n === 3) throw 'stop'; return x - y; }}); }} catch (e) {{ note('threw', e); }}
         note('after-throw', J(a));
         a = setAll(new Uint8Array(5), [3, 1, 2, 5, 4]); n = 0;
         try {{ a.toSorted(function (x, y) {{ if (++n === 3) throw 'stop'; return x - y; }}); }} catch (e) {{ note('threw-copy', e); }}
         note('after-throw-copy', J(a));
         var big = setAll(new BigInt64Array(4), [4n, 3n, 2n, 1n]); n = 0;
         big.sort(function (x, y) {{ if (n++ === 0) {{ big[0] = 99n; big[3] = -5n; }} return x < y ? -1 : x > y ? 1 : 0; }});
         note('big-write', J(big));
         out.join(' ');"
    ));
    assert_eq!(
        text,
        "grow=16/1,2,3,4,5,6,7,8,0,0,0,0,0,0,0,0 grow-copy=8/1,2,3,4,5,6,7,8 nested=9,5,3,1 \
         threw=stop after-throw=3,1,2,5,4 threw-copy=stop after-throw-copy=3,1,2,5,4 big-write=1,2,3,4"
    );
}

/// `with`: the order of the conversions, the index forms, the content types, no species.
#[test]
fn with_orders_its_steps_and_reads_its_index() {
    let text = js_text(&format!(
        "{HELPERS}
         function tryWith(make, i, v) {{
             try {{ return J(make().with(i, v)); }} catch (e) {{ return e.name; }}
         }}
         var u8 = function () {{ return new Uint8Array([1, 2, 3]); }};
         var log = [];
         var idx = {{ valueOf: function () {{ log.push('index'); return 1; }} }};
         var val = {{ valueOf: function () {{ log.push('value'); return 7; }} }};
         u8().with(idx, val);
         note('order', log.join());
         log = [];
         note('range-after-value', tryWith(u8, {{ valueOf: function () {{ log.push('i'); return 10; }} }}, val) + '/' + log.join());
         log = [];
         note('this-first', name(function () {{ Object.getPrototypeOf(Uint8Array.prototype).with.call({{}}, idx, val); }}) + '/' + log.join());
         log = [];
         try {{ u8().with({{ valueOf: function () {{ throw 'I'; }} }}, val); }} catch (e) {{ note('index-throws', e + '/' + log.join()); }}
         try {{ u8().with(10, {{ valueOf: function () {{ throw 'V'; }} }}); }} catch (e) {{ note('value-throws', e); }}
         var forms = [-0, -1, -3, -4, 3, Infinity, -Infinity, NaN, 2 ** 53, 1.9, -1.9, '1', null, undefined, 2 ** 32, -(2 ** 32)];
         var rows = [];
         for (var i = 0; i < forms.length; i++) rows.push(String(forms[i]) + ':' + tryWith(u8, forms[i], 9));
         note('forms', rows.join(' '));
         note('bigint-into-number', tryWith(u8, 0, 1n));
         note('number-into-bigint', tryWith(function () {{ return new BigInt64Array(2); }}, 0, 1));
         note('string-into-bigint', tryWith(function () {{ return new BigInt64Array(2); }}, 0, '5'));
         note('bigint-ok', tryWith(function () {{ return new BigUint64Array([1n, 2n]); }}, -1, 2n ** 64n + 3n));
         note('symbol', tryWith(u8, 0, Symbol()));
         note('clamped', tryWith(function () {{ return new Uint8ClampedArray(2); }}, 1, 300));
         note('int8-wrap', tryWith(function () {{ return new Int8Array(2); }}, 0, 200));
         note('float32', tryWith(function () {{ return new Float32Array(2); }}, 0, 0.1));
         class My extends Uint8Array {{}}
         var spied = 0;
         var m = new My([1, 2, 3]);
         Object.defineProperty(m, 'constructor', {{ get: function () {{ spied++; return My; }} }});
         Object.defineProperty(Uint8Array, Symbol.species, {{ get: function () {{ spied++; return My; }} }});
         var w = m.with(0, 9), s = m.toSorted(), rv = m.toReversed();
         note('species', [spied, Object.getPrototypeOf(w) === Uint8Array.prototype, Object.getPrototypeOf(s) === Uint8Array.prototype, Object.getPrototypeOf(rv) === Uint8Array.prototype, w.buffer !== m.buffer, J(w)].join('/'));
         out.join(' ');"
    ));
    assert_eq!(
        text,
        "order=index,value range-after-value=RangeError/i,value this-first=TypeError/ index-throws=I/ value-throws=V \
         forms=0:9,2,3 -1:1,2,9 -3:9,2,3 -4:RangeError 3:RangeError Infinity:RangeError -Infinity:RangeError NaN:9,2,3 \
         9007199254740992:RangeError 1.9:1,9,3 -1.9:1,2,9 1:1,9,3 null:9,2,3 undefined:9,2,3 4294967296:RangeError -4294967296:RangeError \
         bigint-into-number=TypeError number-into-bigint=TypeError string-into-bigint=5,0 bigint-ok=1,3 symbol=TypeError clamped=0,255 \
         int8-wrap=-56,0 float32=0.10000000149011612,0 species=0/true/true/true/true/9,2,3"
    );
}

/// `with`: a `valueOf` of the value or of the index shrinks or grows the buffer.
#[test]
fn with_after_a_conversion_that_resizes() {
    let text = js_text(&format!(
        "{HELPERS}
         function rab(bytes, max) {{ return new ArrayBuffer(bytes, {{ maxByteLength: max }}); }}
         function attempt(fn) {{ try {{ return J(fn()); }} catch (e) {{ return e.name; }} }}
         var r = rab(4, 8), a = setAll(new Uint8Array(r), [1, 2, 3, 4]);
         note('index-gone', attempt(function () {{ return a.with(3, {{ valueOf: function () {{ r.resize(2); return 9; }} }}); }}));
         r = rab(4, 8); a = setAll(new Uint8Array(r), [1, 2, 3, 4]);
         note('tail-gone', attempt(function () {{ return a.with(0, {{ valueOf: function () {{ r.resize(2); return 9; }} }}); }}));
         r = rab(4, 8); a = setAll(new Uint8Array(r), [1, 2, 3, 4]);
         note('index-gone-by-index', attempt(function () {{ return a.with({{ valueOf: function () {{ r.resize(1); return 3; }} }}, 9); }}));
         r = rab(4, 8); a = setAll(new Uint8Array(r), [1, 2, 3, 4]);
         note('grown', attempt(function () {{ return a.with(0, {{ valueOf: function () {{ r.resize(8); return 9; }} }}); }}));
         r = rab(16, 32); var big = setAll(new BigInt64Array(r), [1n, 2n]);
         note('big-tail-gone', attempt(function () {{ return big.with(0, {{ valueOf: function () {{ r.resize(8); return 9n; }} }}); }}));
         r = rab(16, 32); big = setAll(new BigInt64Array(r), [1n, 2n]);
         note('big-index-gone', attempt(function () {{ return big.with(1, {{ valueOf: function () {{ r.resize(8); return 9n; }} }}); }}));
         var buf = new ArrayBuffer(4); a = new Uint8Array(buf);
         note('detached-by-value', attempt(function () {{ return a.with(0, {{ valueOf: function () {{ buf.transfer(); return 9; }} }}); }}));
         buf = new ArrayBuffer(4); a = new Uint8Array(buf);
         note('detached-before', attempt(function () {{ buf.transfer(); return a.with(0, 1); }}));
         out.join(' ');"
    ));
    assert_eq!(
        text,
        "index-gone=RangeError tail-gone=9,2,0,0 index-gone-by-index=RangeError grown=9,2,3,4 \
         big-tail-gone=TypeError big-index-gone=RangeError detached-by-value=RangeError detached-before=TypeError"
    );
}

/// Arrays at a byte offset, length-tracking on a resizable buffer at its least and largest
/// length, and lengths around a power of two, over four element types (a BigInt type among them).
/// The tracking array grows by `grow` elements: 9 in the gate, 70 under `SWELL_FULL_COUNTS=1`,
/// where the lengths run up to 65. Collect mode: lengths 0 and 2,
/// `BigInt64Array`, growth 1: a default sort holds no safe point, the script around it holds some
/// for each element, and a collection at each costs some 10 ms.
#[test]
fn sorts_and_copies_at_offsets_and_lengths_around_powers_of_two() {
    let lengths = pick(
        "[0, 1, 2, 3, 5, 8, 9, 17, 33]",
        "[0, 2]",
        "[0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65]",
    );
    let grow = pick(9, 1, 70);
    let ctors = pick(
        "[Uint8Array, Int16Array, Float64Array, BigInt64Array]",
        "[BigInt64Array]",
        "[Uint8Array, Int16Array, Float64Array, BigInt64Array]",
    );
    let count = lengths.split(',').count();
    let text = js_text(&format!(
        "{HELPERS}
         var bad = [];
         var seed = 7;
         function rnd() {{ seed = (seed * 1103515245 + 12345) % 2147483648; return seed; }}
         var lengths = {lengths};
         var ctors = {ctors};
         function check(label, t, n) {{
             var before = [];
             for (var i = 0; i < n; i++) before.push(t[i]);
             var c = t.toSorted(), rv = t.toReversed();
             t.sort();
             var ok = c.length === n && t.length === n && rv.length === n;
             var sum = 0, sum2 = 0;
             for (var i = 0; i < n; i++) {{
                 if (i > 0 && (t[i - 1] > t[i] || c[i - 1] > c[i])) ok = false;
                 sum += Number(t[i]); sum2 += Number(before[i]);
                 if (c[i] !== t[i]) ok = false;
                 if (rv[i] !== before[n - 1 - i]) ok = false;
             }}
             if (!ok || sum !== sum2) bad.push(label + ':' + n);
         }}
         function fill(t, n) {{ for (var i = 0; i < n; i++) {{ var v = rnd() % 50; t[i] = t instanceof BigInt64Array ? BigInt(v) - 20n : v - 20; }} }}
         function ends(t, size, n) {{ var u = new Uint8Array(t.buffer); return Array.prototype.slice.call(u, 0, size * 2).join() + '|' + Array.prototype.slice.call(u, size * (n + 2)).join(); }}
         for (var c = 0; c < ctors.length; c++) {{
             var C = ctors[c], size = C.BYTES_PER_ELEMENT;
             for (var l = 0; l < lengths.length; l++) {{
                 var n = lengths[l];
                 var buf = new ArrayBuffer(size * (n + 3));
                 var off = new C(buf, size * 2, n); fill(off, n);
                 var g = ends(off, size, n);
                 check('offset ' + C.name, off, n);
                 if (ends(off, size, n) !== g) bad.push('guard ' + C.name + ':' + n);
                 var rab = new ArrayBuffer(size * (n + 2), {{ maxByteLength: size * (n + 2 + {grow}) }});
                 var tr = new C(rab, size * 2); fill(tr, n);
                 check('tracking-min ' + C.name, tr, n);
                 rab.resize(size * (n + 2 + {grow}));
                 var all = tr.length; fill(tr, all);
                 check('tracking-max ' + C.name, tr, all);
                 rab.resize(size * 2);
                 check('tracking-zero ' + C.name, tr, 0);
             }}
         }}
         bad.join(' ') + '#' + lengths.length;"
    ));
    assert_eq!(text, format!("#{count}"));
}

fn host_compare(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    for _ in 0..4 {
        cx.new_string("junk of the host comparator").unwrap();
    }
    let _ = call.args;
    Ok(Value::Number(0.0))
}

/// A comparator that is a bound function, a Proxy with an `apply` trap, or a host function, each
/// allocating, over arrays of BigInts (a BigInt is made for each call): sorted and copied, with
/// a collection at every safe point in the collect mode, where the arrays hold two
/// elements and only the `BigInt64Array` runs.
#[test]
fn an_allocating_comparator_of_each_kind_keeps_what_the_sort_holds() {
    let mut agent = agent_with(roomy()).unwrap();
    let realm = new_realm(&mut agent);
    define_function(&mut agent, &realm, "hostCompare", 2, host_compare, false);
    let (signed, unsigned) = pick(
        (
            "[5n, -9223372036854775808n, 9223372036854775807n, 0n, -1n, 7n, 2n, 8n, 7n]",
            "[5n, 18446744073709551615n, 9223372036854775808n, 0n, 1n, 7n, 2n, 8n, 7n]",
        ),
        (
            "[9223372036854775807n, -9223372036854775808n]",
            "[18446744073709551615n, 9223372036854775808n]",
        ),
        (
            "[5n, -9223372036854775808n, 9223372036854775807n, 0n, -1n, 7n, 2n, 8n, 7n]",
            "[5n, 18446744073709551615n, 9223372036854775808n, 0n, 1n, 7n, 2n, 8n, 7n]",
        ),
    );
    let length = pick(9, 2, 9);
    let makers = pick(2, 1, 2);
    let script = format!(
        "{HELPERS}
         function body(x, y) {{ var junk = [x, y, {{ x: x }}, 'c' + x]; return x < y ? -1 : x > y ? 1 : 0; }}
         var bound = body.bind(null);
         var proxied = new Proxy(body, {{ apply: function (t, th, args) {{ var j = [args, {{}}, 'p']; return Reflect.apply(t, th, args); }} }});
         var viaGetter = new Proxy(body, {{ get apply() {{ var j = [1, {{}}, 'g']; return function (t, th, args) {{ return Reflect.apply(t, th, args); }}; }} }});
         var kinds = {{ bound: bound, proxied: proxied, getter: viaGetter, host: hostCompare, arrow: (x, y) => body(x, y) }};
         var makers = [
             function () {{ return new BigInt64Array({signed}); }},
             function () {{ return new BigUint64Array({unsigned}); }}
         ];
         for (var k in kinds) {{
             for (var m = 0; m < {makers}; m++) {{
                 var t = makers[m](), want = J(makers[m]().sort());
                 var s = t.toSorted(kinds[k]);
                 t.sort(kinds[k]);
                 var rv = t.toReversed(), w = t.with(0, 3n);
                 note(k + m, k === 'host' ? 'ok' : [J(s) === want, J(t) === want, J(rv) === J(Array.from(t).reverse()), w.length].join('/'));
             }}
         }}
         out.join(' ');"
    );
    let outcome = eval_text(&mut agent, &realm, &script);
    let Outcome::Normal(text) = outcome else {
        panic!("{outcome:?}")
    };
    let ok = format!("true/true/true/{length}");
    let mut wanted = Vec::new();
    for kind in ["bound", "proxied", "getter", "host", "arrow"] {
        for maker in 0..makers {
            let answer = if kind == "host" { "ok" } else { ok.as_str() };
            wanted.push(format!("{kind}{maker}={answer}"));
        }
    }
    assert_eq!(text, format!("\"{}\"", wanted.join(" ")));
    assert_eq!(agent.state(), AgentState::Alive);
}

thread_local! {
    static HANDLE: Cell<Option<InterruptHandle>> = const { Cell::new(None) };
}

fn interrupt_now(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    HANDLE.with(|slot| {
        if let Some(handle) = slot.take() {
            handle.interrupt();
        }
    });
    Ok(Value::Number(1.0))
}

fn settle(agent: &mut Agent<TestHost>) -> (u64, u64) {
    agent.collect().unwrap();
    agent.collect().unwrap();
    (agent.heap_bytes().unwrap(), agent.live_bytes().unwrap())
}

/// The ways a sort ends, each with the call that does it; the calls of a `tight` way run in an
/// agent whose step budget is 3,000, the others in one whose budget is 2^22.
fn ending_ways() -> Vec<(&'static str, &'static str, bool)> {
    vec![
        (
            "throw at the 3rd call",
            "var n = 0; try { t.sort(function (x, y) { if (++n % 3 === 0) throw 1; return x - y; }); } catch (e) {} n = 0; try { t.toSorted(function (x, y) { if (++n % 3 === 0) throw 1; return x - y; }); } catch (e) {} 'x'",
            false,
        ),
        (
            "throw at the 3rd call, BigInt",
            "var n = 0; try { b.sort(function (x, y) { if (++n % 3 === 0) throw 1; return x < y ? -1 : 1; }); } catch (e) {} n = 0; try { b.toSorted(function (x, y) { if (++n % 3 === 0) throw 1; return x < y ? -1 : 1; }); } catch (e) {} 'x'",
            false,
        ),
        (
            "throw from a conversion",
            "try { t.sort(function (x, y) { return 1n; }); } catch (e) {} try { b.sort(function (x, y) { return Symbol(); }); } catch (e) {} 'x'",
            false,
        ),
        (
            "interrupt from a host function the comparator calls",
            "t.sort(function (x, y) { interruptNow(); return x - y; })",
            false,
        ),
        (
            "interrupt, BigInt toSorted",
            "b.toSorted(function (x, y) { interruptNow(); return x < y ? -1 : 1; })",
            false,
        ),
        (
            "step budget inside the merge",
            "t.sort(function (x, y) { return x - y; })",
            true,
        ),
        (
            "step budget inside the merge, BigInt toSorted",
            "b.toSorted(function (x, y) { return x < y ? -1 : 1; })",
            true,
        ),
        (
            "step budget inside the merge, default order",
            "t.sort()",
            true,
        ),
    ]
}

/// Every way out of a sort gives the charge of its two lists back: `rounds()` calls of each (20
/// in the gate, 2 with a collection at every safe point, 80 under `SWELL_FULL_COUNTS=1`), and
/// the heap after two collections reads as before them. The arrays hold 1,024 and 512 elements
/// (256 and 128 in collect mode, with a step budget of 1,200 and three of the eight ways: the
/// throw at the 3rd call, the interrupt and the step budget inside the merge of the default order;
/// the ways with a comparator that runs to the step budget make some 100 calls each, and a
/// collection at each safe point costs some 20 ms for each). A leak of the two lists is at least
/// 4 KiB for each call: after the batch and six calls more, `live_bytes()` must read less than
/// 4 KiB over its reading before them, and the six calls reuse their slots. The first batch may
/// grow the heap by 600 KiB over what a control that makes the same arrays and no sort grows:
/// the arenas hold room, once, for the BigInts of a comparator's calls that are garbage until a
/// collection.
/// The ways that share a step budget run one after the other in one agent, with one control.
#[test]
fn every_way_out_of_a_sort_credits_its_lists() {
    let mut report = Vec::new();
    let allowed: u64 = 600 << 10;
    let size: usize = pick(1024, 256, 1024);
    let setup = format!(
        "var t = new Uint8Array({size}); var b = new BigInt64Array({}); 'x'",
        size / 2
    );
    let control_call = format!(
        "var c = new BigInt64Array({}); var d = new Uint8Array({size}); 'x'",
        size / 2
    );
    let kept: &[&str] = pick(
        &[],
        &[
            "throw at the 3rd call",
            "interrupt from a host function the comparator calls",
            "step budget inside the merge",
            "step budget inside the merge, default order",
        ],
        &[],
    );
    for tight in [false, true] {
        let limits = Limits {
            steps_per_entry: if tight {
                pick(3000, 1200, 3000)
            } else {
                1 << 22
            },
            ..limits()
        };
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        define_function(&mut agent, &realm, "interruptNow", 0, interrupt_now, false);
        // The arrays a call makes (the result of `toSorted`) are garbage the arenas hold room
        // for: a control makes the same arrays and no sort.
        let mut control = agent_with(limits).unwrap();
        let control_realm = new_realm(&mut control);
        for (agent, realm) in [(&mut agent, &realm), (&mut control, &control_realm)] {
            assert_eq!(eval_text(agent, realm, &setup), text("x"));
        }
        let control_before = settle(&mut control);
        for _ in 0..rounds() {
            eval_text(&mut control, &control_realm, &control_call);
        }
        let room = settle(&mut control).0.saturating_sub(control_before.0);
        report.push(format!("control growth {room} (tight {tight})"));
        let mut previous = settle(&mut agent);
        for (name, call, _) in ending_ways()
            .into_iter()
            .filter(|way| way.2 == tight && (kept.is_empty() || kept.contains(&way.0)))
        {
            let before = previous;
            let mut ended = Outcome::Normal(String::new());
            for _ in 0..rounds() {
                HANDLE.with(|slot| slot.set(Some(agent.interrupt_handle())));
                ended = eval_text(&mut agent, &realm, call);
            }
            HANDLE.with(|slot| slot.set(None));
            let after = settle(&mut agent);
            assert_eq!(
                eval_text(&mut agent, &realm, "t.length + b.length + ''"),
                text(&(size * 3 / 2).to_string()),
                "{name}: the agent is usable"
            );
            // What the arenas hold room for is a growth that happens once: later calls take the
            // slots the ones before freed (`support::host::assert_the_runs_reuse_their_slots`,
            // six calls with a collection after each). A second batch read against the first by
            // `heap_bytes()` and 4 KiB met a doubling of an arena (57,344 bytes) at 5 host
            // functions of `task test-realm-sizes`, where the first batch left the arena one
            // record short of full; `live_bytes()` read the same after both batches.
            support::host::assert_the_runs_reuse_their_slots(&mut agent, name, |agent| {
                HANDLE.with(|slot| slot.set(Some(agent.interrupt_handle())));
                eval_text(agent, &realm, call);
                HANDLE.with(|slot| slot.set(None));
            });
            let again = settle(&mut agent);
            report.push(format!(
                "{name}: ended {ended:?}, heap {} -> {} -> {}, live {} -> {} -> {}",
                before.0, after.0, again.0, before.1, after.1, again.1
            ));
            assert!(
                after.0 <= before.0 + room + allowed && again.1 <= before.1 + 4096,
                "{name}: heap {} -> {} -> {} (control {room}), live {} -> {} -> {}",
                before.0,
                after.0,
                again.0,
                before.1,
                after.1,
                again.1
            );
            previous = again;
        }
    }
    eprintln!("{}", report.join("\n"));
}

/// A budget that takes the first list and refuses the second: the settled reading of the heap
/// after the array is made, plus one list and half of another, found from a probe agent of the
/// same realm and then read again from an agent at that budget (the loop ends when the budget is
/// the fixed point, in at most four agents; with the probe's realm kept, the first agent is
/// one). `refusals()` refusals (4 in the gate, 2 with a collection at every safe
/// point, 150 under `SWELL_FULL_COUNTS=1`) credit the first list back (a list of an element is 8
/// bytes, so a list kept would add 256 KiB to the heap for each refusal). The array has 32,768
/// elements: a smaller one leaves the budget under the peak of the creation of the realm.
#[test]
fn a_refused_second_list_gives_the_first_back() {
    let n: u64 = 32768;
    let build = |memory_bytes: u64| {
        let limits = Limits {
            memory_bytes,
            steps_per_entry: 1 << 22,
            ..limits()
        };
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        let made = eval_text(
            &mut agent,
            &realm,
            &format!("var t = new Uint8Array({n}); 'x'"),
        );
        assert_eq!(made, Outcome::Normal("\"x\"".into()));
        (agent, realm)
    };
    // The probe's realm is kept while the probe settles: a realm let go here is collected by
    // `settle`, whose reading then held the arenas' room and no realm, and at 400 host functions
    // of `task test-realm-sizes` the first budget built on it (11,692 bytes above the heap of
    // the new realm) refused the array (a RangeError) before the loop could read it again.
    let (mut probe, _probe_realm) = build(64 << 20);
    let mut budget = settle(&mut probe).0 + 8 * n + 4 * n;
    let mut attempts = 0;
    let (mut agent, realm, settled) = loop {
        attempts += 1;
        assert!(attempts <= 4, "no fixed point at {budget}");
        let (mut agent, realm) = build(budget);
        let reading = settle(&mut agent).0;
        if budget == reading + 8 * n + 4 * n {
            break (agent, realm, reading);
        }
        budget = reading + 8 * n + 4 * n;
    };
    let before = settle(&mut agent);
    assert_eq!(before.0, settled);
    let mut last = Outcome::Normal(String::new());
    for _ in 0..refusals() {
        last = eval_text(&mut agent, &realm, "t.sort(); 'x'");
    }
    let after = settle(&mut agent);
    eprintln!(
        "budget {budget} after {attempts} agents: last {last:?}, heap {} -> {}, live {} -> {}",
        before.0, after.0, before.1, after.1
    );
    assert_eq!(last, Outcome::Terminated(Termination::MemoryBudget));
    assert!(after.0 <= before.0 + 4096 && after.1 <= before.1 + 4096);
    assert_eq!(
        eval_text(&mut agent, &realm, "t.length + ''"),
        text(&n.to_string())
    );
    // The same budget with a list of the first size only: the sort passes.
    let (mut agent, realm) = build(settled + 24 * n);
    assert_eq!(
        eval_text(&mut agent, &realm, "t.sort(); 'x'"),
        Outcome::Normal("\"x\"".into())
    );
}

/// The steps one entry charged for `script` in `agent`, which answers a String.
fn steps_in(agent: &mut Agent<TestHost>, realm: &swell::Realm, script: &str) -> u64 {
    assert!(
        matches!(eval_text(agent, realm, script), Outcome::Normal(_)),
        "{script}"
    );
    agent.last_entry_steps().unwrap()
}

/// The steps of a merge sort of `values` as the code charges them: n reads, then for each pass
/// n moves and one step for each comparison, n copies back after an odd number of passes, n
/// writes.
fn model_steps(values: &[i64]) -> u64 {
    let count = values.len();
    let mut steps = 2 * count as u64;
    if count < 2 {
        return steps;
    }
    let mut source = values.to_vec();
    let mut width = 1;
    let mut passes = 0;
    while width < count {
        let mut target = source.clone();
        let mut low = 0;
        while low < count {
            let middle = (low + width).min(count);
            let high = (middle + width).min(count);
            let (mut left, mut right, mut out) = (low, middle, low);
            while left < middle || right < high {
                steps += 1;
                let take_right = if left == middle {
                    true
                } else if right == high {
                    false
                } else {
                    steps += 1;
                    source[left] > source[right]
                };
                if take_right {
                    target[out] = source[right];
                    right += 1;
                } else {
                    target[out] = source[left];
                    left += 1;
                }
                out += 1;
            }
            low = high;
        }
        source = target;
        width *= 2;
        passes += 1;
    }
    if passes % 2 == 1 {
        steps += count as u64;
    }
    steps
}

/// The count of steps of `sort` and `toSorted` against the model of the code, for a sorted, a
/// reversed, a random and an equal input. One agent runs the entries of the case. The counts of
/// elements: 10 up to 65 in the gate, 4 up to 9 with a collection at every safe point, up to
/// 1,000 under `SWELL_FULL_COUNTS=1`.
#[test]
fn the_steps_of_sort_follow_the_formula() {
    let counts: &[usize] = pick(
        &[2, 3, 4, 5, 8, 9, 16, 17, 33, 65],
        &[2, 3, 5, 9],
        &[2, 3, 4, 5, 8, 9, 16, 17, 33, 100, 1000],
    );
    let mut agent = agent_with(limits()).unwrap();
    let realm = new_realm(&mut agent);
    let mut overhead = |call: &str| {
        steps_in(
            &mut agent,
            &realm,
            &format!("var t = new Int16Array([]); t.{call}; 'x'"),
        ) - steps_in(&mut agent, &realm, "var t = new Int16Array([]); 'x'")
    };
    let (sort_overhead, copy_overhead) = (overhead("sort()"), overhead("toSorted()"));
    let mut report = Vec::new();
    for &count in counts {
        // The steps `toSorted` charges for the array it makes: the zero-fill of `2 * count`
        // bytes, a step for each 64 bytes.
        let make = steps_in(
            &mut agent,
            &realm,
            &format!("var t = new Int16Array({count}); 'x'"),
        ) - steps_in(&mut agent, &realm, "var t = new Int16Array(0); 'x'");
        let mut rng = Rng(77 + count as u64);
        let random: Vec<i64> = (0..count).map(|_| rng.below(200) as i64).collect();
        let sorted: Vec<i64> = (0..count as i64).collect();
        let reversed: Vec<i64> = (0..count as i64).rev().collect();
        let equal: Vec<i64> = vec![7; count];
        let mut line = format!("n={count}");
        for (label, values) in [
            ("sorted", &sorted),
            ("reversed", &reversed),
            ("random", &random),
            ("equal", &equal),
        ] {
            let list = values
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let made = format!("var t = new Int16Array([{list}]); ");
            let base = steps_in(&mut agent, &realm, &format!("{made}'x'"));
            let plain = steps_in(&mut agent, &realm, &format!("{made}t.sort(); 'x'")) - base;
            let copy = steps_in(&mut agent, &realm, &format!("{made}t.toSorted(); 'x'")) - base;
            let model = model_steps(values);
            line.push_str(&format!(
                " {label}: model {model} sort {plain} toSorted {copy};"
            ));
            assert_eq!(plain, model + sort_overhead, "sort {label} n={count}");
            assert_eq!(
                copy,
                model + copy_overhead + make,
                "toSorted {label} n={count}"
            );
        }
        report.push(line);
    }
    eprintln!("{}", report.join("\n"));
}

/// The step budget ends each method inside its loop on a long array, and the agent runs the next
/// entry: arrays of 4,096 elements under a budget of 2,000 steps (the arrays are made for 64 and
/// 512 steps).
#[test]
fn a_step_budget_ends_each_method_and_leaves_the_agent_usable() {
    let limits = Limits {
        steps_per_entry: 2_000,
        ..limits()
    };
    let mut agent = agent_with(limits).unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(
            &mut agent,
            &realm,
            "var t = new Uint8Array(4096); var b = new BigInt64Array(4096); 'x'"
        ),
        text("x")
    );
    for call in [
        "t.sort()",
        "t.toSorted()",
        "t.toReversed()",
        "t.with(0, 1)",
        "t.sort(function (a, b) { return a - b; })",
        "t.toSorted(function (a, b) { return a - b; })",
        "b.sort()",
        "b.toReversed()",
        "b.with(0, 1n)",
    ] {
        assert_eq!(
            eval_text(&mut agent, &realm, call),
            Outcome::Terminated(Termination::StepBudget),
            "{call}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
        assert_eq!(
            eval_text(&mut agent, &realm, "t.length + b.length + ''"),
            text("8192"),
            "{call}"
        );
    }
}

/// Shape: `length` and `name` of the four, no `prototype`, not constructors, the attributes, and
/// the place among the own keys of `%TypedArray.prototype%`.
#[test]
fn shape_of_the_four_functions() {
    let text = js_text(&format!(
        "{HELPERS}
         var P = Object.getPrototypeOf(Uint8Array.prototype);
         var want = {{ sort: 1, toReversed: 0, toSorted: 1, with: 2 }};
         for (var key in want) {{
             var f = P[key], d = Object.getOwnPropertyDescriptor(P, key);
             var ld = Object.getOwnPropertyDescriptor(f, 'length'), nd = Object.getOwnPropertyDescriptor(f, 'name');
             var ctor = true; try {{ new f(); }} catch (e) {{ ctor = e.name; }}
             note(key, [f.length, f.name, ld.writable, ld.enumerable, ld.configurable, nd.writable, nd.enumerable, nd.configurable,
                 d.writable, d.enumerable, d.configurable, 'prototype' in f, Object.hasOwn(f, 'prototype'), ctor, typeof f,
                 Object.getPrototypeOf(f) === Function.prototype].join('/'));
         }}
         note('keys', Reflect.ownKeys(P).map(String).join());
         out.join(' ');"
    ));
    let row = |name: &str, length: u32| {
        format!(
            "{name}={length}/{name}/false/false/true/false/false/true/true/false/true/false/false/TypeError/function/true"
        )
    };
    let head = [
        row("sort", 1),
        row("toReversed", 0),
        row("toSorted", 1),
        row("with", 2),
    ];
    let expected_head = head.join(" ");
    assert!(text.starts_with(&expected_head), "{text}");
    let keys = text.split("keys=").nth(1).unwrap();
    assert!(keys.contains("sort,toReversed,toSorted,with"), "{keys}");
}

/// The four methods on things that are not typed arrays, and on a detached or out of bounds one.
#[test]
fn receivers_that_are_not_valid() {
    let text = js_text(&format!(
        "{HELPERS}
         var P = Object.getPrototypeOf(Uint8Array.prototype);
         var receivers = [undefined, null, 1, 'x', {{}}, [], new DataView(new ArrayBuffer(2)), new ArrayBuffer(2)];
         var methods = ['sort', 'toReversed', 'toSorted', 'with'];
         for (var m of methods) {{
             var names = receivers.map(function (r) {{ return name(function () {{ P[m].call(r, 0, 0); }}); }});
             note(m, names.join());
         }}
         var buf = new ArrayBuffer(4), a = new Uint8Array(buf); buf.transfer();
         for (var m of methods) note(m + ' detached', name(function () {{ a[m](0, 0); }}));
         var rab = new ArrayBuffer(8, {{ maxByteLength: 8 }}), fixed = new Uint8Array(rab, 4, 4); rab.resize(2);
         for (var m of methods) note(m + ' oob', name(function () {{ fixed[m](0, 0); }}));
         note('badcmp-before-validate', name(function () {{ P.sort.call({{}}, 5); }}) + name(function () {{ P.toSorted.call({{}}, 5); }}));
         out.join(' ');"
    ));
    let all = "TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,TypeError";
    let wanted = format!(
        "sort={all} toReversed={all} toSorted={all} with={all} sort detached=TypeError toReversed detached=TypeError toSorted detached=TypeError with detached=TypeError sort oob=TypeError toReversed oob=TypeError toSorted oob=TypeError with oob=TypeError badcmp-before-validate=TypeErrorTypeError"
    );
    assert_eq!(text, wanted);
}

/// A `BigInt64Array` of `n` elements, some of them not zero, in `t`.
fn bigint_array_script(n: usize) -> String {
    // A write to the array is a safe point: with a collection at each, about 24 of them.
    let step = if collecting() {
        (8 * n / 24) | 1
    } else if n < 4096 {
        5
    } else {
        997
    };
    format!(
        "var t = new BigInt64Array({n}); var u = new Uint8Array(t.buffer); for (var i = 0; i < u.length; i += {step}) u[i] = 1; 'x'"
    )
}

/// A `BigInt64Array` of 2^16 elements (512 KiB) under a memory budget of 4 MiB: no method makes a
/// BigInt for each element it writes or copies, so none of them holds the garbage of 2^18
/// BigInts until it ends (the first reading of this case, with a BigInt made for each element in
/// the write loop of `sort` and `toSorted`, the loop of `toReversed` and the loop of `with`, was
/// `Terminated(MemoryBudget)` on all four). Each method answers alone in an agent of its own. The
/// readings with other sizes, run once outside the gate's counts, are 2^20 elements under 64 MiB
/// and 2^18 under 16 MiB: both answer for all four methods now (2^20: `toReversed` 0.7 s, `with`
/// 0.9 s, `sort` and `toSorted` 2.2 s each; 2^18: 0.2 s, 0.2 s, 0.5 s, 0.5 s). Collect mode: 2^12
/// elements; the full count is the size of the gate.
#[test]
fn a_large_bigint_array_under_the_memory_budget() {
    let n: usize = pick(1 << 16, 1 << 10, 1 << 16);
    for call in [
        "t.toReversed()",
        "t.with(0, 5n)",
        "t.sort()",
        "t.toSorted()",
    ] {
        let limits = Limits {
            steps_per_entry: 1 << 30,
            memory_bytes: 4 << 20,
            ..limits()
        };
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(
            eval_text(&mut agent, &realm, &bigint_array_script(n)),
            text("x"),
            "{call}"
        );
        assert_eq!(
            eval_text(&mut agent, &realm, &format!("{call}.length + ''")),
            text(&n.to_string()),
            "{call}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
    }
}

/// `sort` and `toSorted` with the comparator `(a, b) => (a < b ? -1 : a > b ? 1 : 0)` over a
/// `BigInt64Array` under a memory budget of 4 MiB: each call makes two BigInts, which are garbage
/// until a collection at the next call, and the lists of the sort count as live heap, so the
/// collection trigger (the larger of the live bytes and 1 MiB) moves with them. The result ends
/// sorted. Reading outside the gate, run once at 2^16 elements (some 500,000 calls of the
/// comparator, 17.8 CPU s for the two methods): the first reading, with lists of
/// 16 bytes for each element (the sort held an `enum` of 16 bytes for each element in each list),
/// was `Terminated(MemoryBudget)` for both methods, where a script loop of as many calls of the
/// comparator over the same elements answered: the cause was the lists, not the collector, so the
/// lists hold 64 bits for each element, and both methods answer at 4 MiB now. A call of the
/// comparator costs some 18 microseconds, so the counts are smaller: 2^9 elements in the gate, 2^12
/// under `SWELL_FULL_COUNTS=1`, 2^3 with a collection at every safe point (some 10 ms each, and a
/// call of the comparator is one). The size of the lists is read by
/// `a_comparator_sort_ends_under_a_budget_that_lists_of_sixteen_bytes_would_break`.
#[test]
fn a_comparator_sort_of_a_large_bigint_array_ends_sorted_under_the_memory_budget() {
    let n: usize = pick(1 << 9, 1 << 3, 1 << 12);
    let comparator = "function (a, b) { return a < b ? -1 : a > b ? 1 : 0; }";
    for call in ["t.sort", "t.toSorted"] {
        let limits = Limits {
            steps_per_entry: 1 << 34,
            memory_bytes: 4 << 20,
            ..limits()
        };
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(
            eval_text(&mut agent, &realm, &bigint_array_script(n)),
            text("x"),
            "{call}"
        );
        assert_eq!(
            eval_text(
                &mut agent,
                &realm,
                &format!(
                    "var r = {call}({comparator}); var bad = 0, small = 0;
                     function three(a, b) {{ return a > b ? 1 : a === b ? 0 : -1; }}
                     for (var i = 1; i < r.length; i++) {{ var c = three(r[i - 1], r[i]); if (c > 0) bad++; if (c < 0) small++; }}
                     r.length + ' ' + bad + ' ' + (small > 0)"
                )
            ),
            text(&format!("{n} 0 true")),
            "{call}"
        );
        assert_eq!(agent.state(), AgentState::Alive);
    }
}

/// The size of the two lists of a sort, read by the memory budget: a `BigInt64Array` of 2^14
/// elements, a budget of 880 KiB over the heap settled after the array is made (the fixed point of
/// that, since the arenas are sized from the budget), and a sort with a
/// comparator that allocates two BigInts for each call, cut by a throw after 30,000 calls (some
/// 0.45 CPU s; three collections' worth of garbage). The collection trigger is the larger of the
/// live bytes and 1 MiB, and the lists count as live bytes, so lists twice the size (the 16 bytes
/// for each element of the first round, planted as two more lists) end in
/// `Terminated(MemoryBudget)` at budgets up to 1,664 KiB, where this code answers from 1,472 KiB
/// (heap settled at 689 KiB: the window is 783 to 975 KiB over it, and the budget is its middle).
/// At 2^13 elements the window is one step of 128 KiB (1,408 KiB), at 2^12 there is none: both
/// answer from the least budget the realm is made under (1,280 KiB). With a collection at
/// every safe point no garbage grows, so the case runs 20 calls and reads nothing of the lists.
#[test]
fn a_comparator_sort_ends_under_a_budget_that_lists_of_sixteen_bytes_would_break() {
    let n: usize = 1 << 14;
    let calls: u64 = pick(30_000, 20, 30_000);
    let build = |memory_bytes: u64| {
        let limits = Limits {
            memory_bytes,
            steps_per_entry: 1 << 34,
            ..limits()
        };
        let mut agent = agent_with(limits).unwrap();
        let realm = new_realm(&mut agent);
        assert_eq!(
            eval_text(&mut agent, &realm, &bigint_array_script(n)),
            text("x")
        );
        (agent, realm)
    };
    // The arenas are sized from the budget, so the settled reading moves with it: the budget is
    // the fixed point of "880 KiB over the reading of an agent at that budget".
    let mut budget: u64 = 1600 << 10;
    let mut attempts = 0;
    let (mut agent, realm) = loop {
        attempts += 1;
        assert!(attempts <= 4, "no fixed point at {budget}");
        let (mut agent, realm) = build(budget);
        let reading = settle(&mut agent).0;
        if budget == reading + (880 << 10) {
            break (agent, realm);
        }
        budget = reading + (880 << 10);
    };
    let script = format!(
        "var k = 0; try {{ t.sort(function (a, b) {{ if (++k > {calls}) throw 1; return a < b ? -1 : a > b ? 1 : 0; }}); }} catch (e) {{ if (e !== 1) throw e; }} k + ''"
    );
    assert_eq!(
        eval_text(&mut agent, &realm, &script),
        text(&(calls + 1).to_string())
    );
    assert_eq!(agent.state(), AgentState::Alive);
}

/// `min_stack_bytes` through the comparator of `sort` and `toSorted`, a re-entry from Rust: `f`
/// re-enters itself until the re-entry limit on seven eighths of `min_stack_bytes()`
/// (`AGENTS.md`, the rule of the stack tests of a builtin that calls back into script).
fn on_the_promised_stack(test: TestPath, body: fn()) {
    let stack = stack_with_room(stack_limits(BUILTINS_REENTRY));
    on_bounded_stack(test, stack, body).unwrap();
}

/// `sort` and `toSorted` of BigInts through the comparator, and `with` through the conversion of
/// its index, each reach the re-entry limit on the promised stack: three cases in one child
/// process, since a child process costs more than a case. Collect mode: `sort`
/// only (a collection at each of the calls of the recursion costs some 10 ms; the other two run
/// in the gate and under `SWELL_FULL_COUNTS=1`).
#[test]
fn sort_to_sorted_and_with_reach_the_reentry_limit_on_the_promised_stack() {
    fn body() {
        reach_through("new Uint8Array([2, 1]).sort(f)", BUILTINS_REENTRY);
        if !collecting() {
            reach_through("new BigUint64Array([2n, 1n]).toSorted(f)", BUILTINS_REENTRY);
            reach_through(
                "new Uint8Array(1).with({ valueOf: f }, 1)",
                BUILTINS_REENTRY,
            );
        }
    }
    on_the_promised_stack(
        test_path!("sort_to_sorted_and_with_reach_the_reentry_limit_on_the_promised_stack"),
        body,
    );
}
