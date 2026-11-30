//! The ground explicit resource management builds on, read through the host interface:
//! `SuppressedError` (`#sec-suppressederror-objects`) and the kind `ErrorKind::SuppressedError`
//! that `new_error` makes (`docs/design/host-interface.md`, "The kind of an AggregateError, and
//! kinds to come"). The disposal core itself (`ops/disposal.rs`) is not reachable from a script
//! before the stacks and the declarations that call it, so its own tests are library tests of
//! that file. Written by `story:resources-symbols-suppressed-error-and-disposal-core`. Run also
//! with the feature `collect-every-safe-point`.
#![cfg(test)]

use crate::support;

use support::host::{agent, global, object, realm};
use support::script::{Outcome, eval_text};
use swell::{ErrorKind, PropertyKey, Value};

/// `cx.new_error(realm, ErrorKind::SuppressedError, "m")` makes the object `new
/// SuppressedError(undefined, undefined, "m")` makes in that realm and runs no code: thrown by a
/// script, it has the `name` "SuppressedError", the [[Prototype]] `SuppressedError.prototype`,
/// the own properties `message`, `error` and `suppressed` in that order, the last two data
/// properties holding undefined that are writable, not enumerable and configurable
/// (`#sec-suppressederror`, CreateNonEnumerableDataPropertyOrThrow), and `error_summary` of it
/// answers the kind `SuppressedError` with the message "m".
#[test]
fn new_error_of_the_kind_suppressed_error_names_it() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    let summary = agent
        .with_cx(&realm, |cx| {
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let error = cx
                .new_error(realm_ref, ErrorKind::SuppressedError, "m")
                .unwrap()
                .unwrap();
            let global = object(cx, &global_root);
            let key = PropertyKey::String(cx.new_string("e").unwrap());
            cx.set(global, key, Value::Object(error), true)
                .unwrap()
                .unwrap();
            cx.error_summary(Value::Object(error)).unwrap()
        })
        .unwrap();
    let summary = summary.unwrap();
    assert_eq!(summary.kind, ErrorKind::SuppressedError);
    assert_eq!(summary.message, Some(vec![0x6D]));
    assert_eq!(ErrorKind::SuppressedError.name(), "SuppressedError");
    assert!(!ErrorKind::ALL.contains(&ErrorKind::SuppressedError));
    let source = "var caught;\n\
         try { throw e; } catch (x) { caught = x; }\n\
         var d = Object.getOwnPropertyDescriptor(caught, 'error');\n\
         var s = Object.getOwnPropertyDescriptor(caught, 'suppressed');\n\
         [caught.name, caught.message, caught instanceof SuppressedError,\n\
          Object.getPrototypeOf(caught) === SuppressedError.prototype,\n\
          Object.getOwnPropertyNames(caught).join('+'),\n\
          d.value, d.writable, d.enumerable, d.configurable,\n\
          s.value, s.writable, s.enumerable, s.configurable,\n\
          Error.isError(caught)].join();";
    assert_eq!(
        eval_text(&mut agent, &realm, source),
        Outcome::Normal(
            "\"SuppressedError,m,true,true,message+error+suppressed,,true,false,true,,true,false,\
             true,true\""
                .to_string()
        )
    );
}
