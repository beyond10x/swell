//! The promise of `support::host::leave_free_object_slots` and `leave_free_string_slots`: after the
//! call and one collection, `COUNT` objects (Strings) made by a script raise `heap_bytes()` by less
//! than one doubling of the arena, at every size of the realm. The script makes no other object
//! (String) than the ones it counts, so the call's count is exactly what it needs.
#![cfg(test)]

use crate::support;

use support::host::{TestHost, agent, realm};
use swell::{Agent, Outcome as HostOutcome, Realm};

const COUNT: usize = 24;

fn collected(agent: &mut Agent<TestHost>) {
    assert!(matches!(agent.collect(), Ok(HostOutcome::Normal(_))));
}

/// The rise of `heap_bytes()` over one run of `source` after `prepare` and one collection; the
/// script is parsed first.
fn rise(source: &str, prepare: impl FnOnce(&mut Agent<TestHost>, &Realm)) -> u64 {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let script = support::script::parse(&mut agent, &realm, source);
    prepare(&mut agent, &realm);
    collected(&mut agent);
    let before = agent.heap_bytes().unwrap();
    let outcome = agent.evaluate_script(&script).unwrap();
    assert!(matches!(outcome, HostOutcome::Normal(_)), "{outcome:?}");
    agent.heap_bytes().unwrap() - before
}

#[test]
fn object_slots_left_free_take_the_objects_of_a_script() {
    let source =
        format!("var keep = null; for (var i = 0; i < {COUNT}; i++) keep = {{ n: keep }}; 0;");
    let control = rise(&source, |_, _| {});
    let with_helper = rise(&source, |agent, realm| {
        support::host::leave_free_object_slots(agent, realm, COUNT);
    });
    println!(
        "free slots, objects: realm_functions {}, rise {control} without the helper, {with_helper} with it",
        support::host::realm_functions()
    );
    assert!(
        with_helper < 12_000,
        "{with_helper} bytes for {COUNT} objects after the helper (control {control})"
    );
}

#[test]
fn string_slots_left_free_take_the_strings_of_a_script() {
    // Two Strings a turn at most: the Number's text and the concatenation.
    let source = format!(
        "var keep; for (var i = 0; i < {}; i++) keep = String(i) + \"z\"; 0;",
        COUNT / 2
    );
    let control = rise(&source, |_, _| {});
    let with_helper = rise(&source, |agent, realm| {
        support::host::leave_free_string_slots(agent, realm, COUNT);
    });
    println!(
        "free slots, strings: realm_functions {}, rise {control} without the helper, {with_helper} with it",
        support::host::realm_functions()
    );
    assert!(
        with_helper < 8_000,
        "{with_helper} bytes for {COUNT} Strings after the helper (control {control})"
    );
}
