//! The String builtins the harness files call (ECMA-262 22.1, `#sec-string-objects`): the
//! `String` constructor (`#sec-string-constructor-string-value`) and
//! `String.prototype.indexOf` (`#sec-string.prototype.indexof`) with StringIndexOf
//! (`#sec-stringindexof`). No script runs. A Symbol argument needs a well-known symbol, which
//! the host interface does not hand out, so that case is a unit test of
//! `builtins/string/mod.rs`. A guard holds the step totals of the builtins that read a String
//! and copy it (`story:string-builtins-charge-before-they-copy`), each called by the host.
#![cfg(test)]

use crate::support;

use support::host::{
    TestHost, agent, data, get, get_object, global, is_error_of, key, object, realm, string, text,
    thrown,
};
use swell::{Completion, Cx, HostCall, ObjectRef, PropertyKey, Value};

/// A constructor whose "prototype" the test sets; it is only used as a new target.
fn unused(_cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    Ok(Value::Object(call.callee))
}

/// A toString that answers "custom".
fn custom(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    Ok(Value::String(cx.new_string("custom").unwrap()))
}

/// `#sec-string-constructor-string-value`: called with no argument it answers the empty
/// String, else ToString of its argument; constructed it answers a String object
/// (`#sec-stringcreate`) of that String whose "length" is its length and whose [[Prototype]]
/// is `%String.prototype%`, or the new target's "prototype"; `String.prototype.constructor` is
/// `String`, whose length is 1.
#[test]
fn string_called_and_constructed() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let string_constructor = get_object(cx, global, "String");
            let constructor = Value::Object(string_constructor);
            let called = |cx: &mut Cx<'_, TestHost>, args: &[Value]| {
                let value = cx
                    .call(constructor, Value::Undefined, args)
                    .unwrap()
                    .unwrap();
                text(cx, value)
            };
            assert_eq!(called(cx, &[]), "");
            assert_eq!(called(cx, &[Value::Undefined]), "undefined");
            assert_eq!(called(cx, &[Value::Null]), "null");
            assert_eq!(called(cx, &[Value::Number(-0.0)]), "0");
            assert_eq!(called(cx, &[Value::Number(1.5), Value::Null]), "1.5");
            assert_eq!(called(cx, &[Value::Boolean(true)]), "true");
            // An object goes through ToPrimitive with hint String: its own toString answers.
            let object_constructor = get(cx, global, "Object");
            let Value::Object(texted) = cx
                .call(object_constructor, Value::Undefined, &[])
                .unwrap()
                .unwrap()
            else {
                panic!("Object() made no object");
            };
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let method = cx
                .new_host_function(realm_ref, "toString", 0, custom, false, None)
                .unwrap()
                .unwrap();
            let to_string_key = key(cx, "toString");
            cx.set(texted, to_string_key, Value::Object(method), true)
                .unwrap()
                .unwrap();
            assert_eq!(called(cx, &[Value::Object(texted)]), "custom");

            let ab = string(cx, "ab");
            let made = cx.construct(constructor, &[ab], None).unwrap().unwrap();
            let Value::Object(made) = made else {
                panic!("{made:?}");
            };
            assert_eq!(get(cx, made, "length"), Value::Number(2.0));
            let unit = get(cx, made, "1");
            assert_eq!(text(cx, unit), "b");
            let object_constructor = get_object(cx, global, "Object");
            let get_prototype_of = get(cx, object_constructor, "getPrototypeOf");
            let string_prototype = get(cx, string_constructor, "prototype");
            assert_eq!(
                cx.call(get_prototype_of, Value::Undefined, &[Value::Object(made)])
                    .unwrap()
                    .unwrap(),
                string_prototype
            );
            let object_prototype = get_object(cx, object_constructor, "prototype");
            let to_string = get(cx, object_prototype, "toString");
            let tag = cx
                .call(to_string, Value::Object(made), &[])
                .unwrap()
                .unwrap();
            assert_eq!(text(cx, tag), "[object String]");
            let empty = cx.construct(constructor, &[], None).unwrap().unwrap();
            let Value::Object(empty) = empty else {
                panic!("{empty:?}");
            };
            assert_eq!(get(cx, empty, "length"), Value::Number(0.0));

            // Another new target gives the prototype.
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let new_target = cx
                .new_host_function(realm_ref, "N", 0, unused, true, None)
                .unwrap()
                .unwrap();
            let prototype = cx.to_object(Value::Boolean(true)).unwrap().unwrap();
            let prototype_key = key(cx, "prototype");
            cx.set(new_target, prototype_key, Value::Object(prototype), true)
                .unwrap()
                .unwrap();
            let derived = cx
                .construct(constructor, &[ab], Some(Value::Object(new_target)))
                .unwrap()
                .unwrap();
            assert_eq!(
                cx.call(get_prototype_of, Value::Undefined, &[derived])
                    .unwrap()
                    .unwrap(),
                Value::Object(prototype)
            );

            let Value::Object(string_prototype) = string_prototype else {
                panic!("{string_prototype:?}");
            };
            assert_eq!(get(cx, string_prototype, "constructor"), constructor);
            assert_eq!(get(cx, string_constructor, "length"), Value::Number(1.0));
            let name = get(cx, string_constructor, "name");
            assert_eq!(text(cx, name), "String");
        })
        .unwrap();
}

/// `String.prototype.indexOf` of `this` and `args`.
fn index_of(
    cx: &mut Cx<'_, TestHost>,
    string_prototype: ObjectRef,
    this: Value,
    args: &[Value],
) -> Completion<Value> {
    let method = get(cx, string_prototype, "indexOf");
    cx.call(method, this, args).unwrap()
}

/// `#sec-string.prototype.indexof` with `#sec-stringindexof`: the first index at or after the
/// position, which is clamped to 0 and the length (NaN, negative, +∞ and fractional ones); -1
/// when not found; the empty search string is found at the clamped position, the length
/// included; the search string and the this value go through ToString (undefined is
/// "undefined", a Number its digits); a this value of undefined or null throws a TypeError; code
/// units are compared, lone surrogates included.
#[test]
fn index_of_positions() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let string_constructor = get_object(cx, global, "String");
            let prototype = get_object(cx, string_constructor, "prototype");
            let at = |cx: &mut Cx<'_, TestHost>, this: Value, args: &[Value]| {
                index_of(cx, prototype, this, args).unwrap()
            };
            let [abcabc, c, empty, missing] = ["abcabc", "c", "", "x"].map(|text| string(cx, text));
            let n = Value::Number;
            assert_eq!(at(cx, abcabc, &[c]), n(2.0));
            assert_eq!(at(cx, abcabc, &[c, n(3.0)]), n(5.0));
            assert_eq!(at(cx, abcabc, &[c, n(2.9)]), n(2.0));
            assert_eq!(at(cx, abcabc, &[c, n(6.0)]), n(-1.0));
            assert_eq!(at(cx, abcabc, &[c, n(-5.0)]), n(2.0));
            assert_eq!(at(cx, abcabc, &[c, n(f64::NAN)]), n(2.0));
            assert_eq!(at(cx, abcabc, &[c, n(f64::INFINITY)]), n(-1.0));
            assert_eq!(at(cx, abcabc, &[missing]), n(-1.0));
            assert_eq!(at(cx, abcabc, &[empty, n(4.0)]), n(4.0));
            assert_eq!(at(cx, abcabc, &[empty, n(6.0)]), n(6.0));
            assert_eq!(at(cx, abcabc, &[empty, n(7.0)]), n(6.0));
            assert_eq!(at(cx, abcabc, &[empty, n(f64::INFINITY)]), n(6.0));
            assert_eq!(at(cx, empty, &[empty]), n(0.0));
            let long = string(cx, "abcabcd");
            assert_eq!(at(cx, abcabc, &[long]), n(-1.0));
            let undefined_text = string(cx, "xundefined");
            assert_eq!(at(cx, undefined_text, &[]), n(1.0));
            assert_eq!(at(cx, n(12312.0), &[n(3.0)]), n(2.0));
            let digits = string(cx, "32");
            assert_eq!(at(cx, n(12312.0), &[digits]), n(-1.0));
            let units = Value::String(
                cx.new_string_utf16(&[0x61, 0xD800, 0xDC00, 0xD800])
                    .unwrap(),
            );
            let lone = Value::String(cx.new_string_utf16(&[0xD800]).unwrap());
            assert_eq!(at(cx, units, &[lone]), n(1.0));
            assert_eq!(at(cx, units, &[lone, n(2.0)]), n(3.0));
            for this in [Value::Undefined, Value::Null] {
                let error = thrown(index_of(cx, prototype, this, &[c]));
                assert!(is_error_of(cx, global, error, "TypeError"), "{this:?}");
            }
            let method = get_object(cx, prototype, "indexOf");
            assert_eq!(get(cx, method, "length"), Value::Number(1.0));
        })
        .unwrap();
}

/// A valueOf that answers 7, to show that ToPrimitive of a String object never reaches an
/// object's own valueOf through `String.prototype.toString`.
fn seven(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    Ok(Value::Number(7.0))
}

/// `#sec-string.prototype.tostring` and `#sec-string.prototype.valueof` with
/// `#sec-thisstringvalue`: a String this value is answered as it is, a String object answers
/// its [[StringData]]; anything else, a Number or Boolean object and an object that only
/// inherits from `String.prototype` included, throws a TypeError. Both have length 0 and their
/// names, and are { [[Writable]]: true, [[Enumerable]]: false, [[Configurable]]: true }. With
/// them, ToPrimitive of a String object finds its String (`#sec-ordinarytoprimitive`): a String
/// object multiplied by "1" is the Number of its String.
#[test]
fn string_prototype_to_string_and_value_of_need_a_string() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let string_constructor = get_object(cx, global, "String");
            let prototype = get_object(cx, string_constructor, "prototype");
            let object_constructor = get_object(cx, global, "Object");
            let get_own = get(cx, object_constructor, "getOwnPropertyDescriptor");
            let one = string(cx, "1");
            let wrapped = cx
                .construct(Value::Object(string_constructor), &[one], None)
                .unwrap()
                .unwrap();
            let Value::Object(wrapped_object) = wrapped else {
                panic!("{wrapped:?}");
            };
            // An ordinary object whose [[Prototype]] is %String.prototype% (`new Object` with a
            // new target whose "prototype" it is) has no [[StringData]].
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let new_target = cx
                .new_host_function(realm_ref, "N", 0, unused, true, None)
                .unwrap()
                .unwrap();
            let prototype_key = key(cx, "prototype");
            cx.set(new_target, prototype_key, Value::Object(prototype), true)
                .unwrap()
                .unwrap();
            let inheriting = cx
                .construct(
                    Value::Object(object_constructor),
                    &[],
                    Some(Value::Object(new_target)),
                )
                .unwrap()
                .unwrap();
            let Value::Object(inheriting) = inheriting else {
                panic!("{inheriting:?}");
            };
            let get_prototype_of = get(cx, object_constructor, "getPrototypeOf");
            assert_eq!(
                cx.call(
                    get_prototype_of,
                    Value::Undefined,
                    &[Value::Object(inheriting)]
                )
                .unwrap()
                .unwrap(),
                Value::Object(prototype)
            );
            let number_object = cx.to_object(Value::Number(1.0)).unwrap().unwrap();
            let boolean_object = cx.to_object(Value::Boolean(true)).unwrap().unwrap();
            for name in ["toString", "valueOf"] {
                let method = get(cx, prototype, name);
                let Value::Object(method_object) = method else {
                    panic!("String.prototype.{name} is {method:?}");
                };
                let answer = cx.call(method, one, &[]).unwrap().unwrap();
                assert_eq!(answer, one, "{name} of a String");
                let answer = cx.call(method, wrapped, &[]).unwrap().unwrap();
                assert_eq!(text(cx, answer), "1", "{name} of a String object");
                let answer = cx
                    .call(method, Value::Object(prototype), &[])
                    .unwrap()
                    .unwrap();
                assert_eq!(text(cx, answer), "", "{name} of String.prototype");
                for this in [
                    Value::Undefined,
                    Value::Null,
                    Value::Number(1.0),
                    Value::Boolean(false),
                    Value::Object(number_object),
                    Value::Object(boolean_object),
                    Value::Object(inheriting),
                    Value::Object(string_constructor),
                ] {
                    let error = thrown(cx.call(method, this, &[]).unwrap());
                    assert!(
                        is_error_of(cx, global, error, "TypeError"),
                        "{name} of {this:?}"
                    );
                }
                assert_eq!(get(cx, method_object, "length"), Value::Number(0.0));
                let found = get(cx, method_object, "name");
                assert_eq!(text(cx, found), name);
                let name_value = string(cx, name);
                let descriptor = cx
                    .call(
                        get_own,
                        Value::Undefined,
                        &[Value::Object(prototype), name_value],
                    )
                    .unwrap()
                    .unwrap();
                let Value::Object(descriptor) = descriptor else {
                    panic!("{descriptor:?}");
                };
                assert_eq!(get(cx, descriptor, "writable"), Value::Boolean(true));
                assert_eq!(get(cx, descriptor, "enumerable"), Value::Boolean(false));
                assert_eq!(get(cx, descriptor, "configurable"), Value::Boolean(true));
            }

            // ToPrimitive: valueOf of %String.prototype% answers the [[StringData]], so
            // ToNumber of new String("1") is 1, and ToString of it "1".
            assert_eq!(cx.to_number(wrapped).unwrap(), Ok(1.0));
            let as_string = cx.to_string(wrapped).unwrap().unwrap();
            assert_eq!(text(cx, Value::String(as_string)), "1");
            // An own valueOf of the object comes first with the hint Number.
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let own = cx
                .new_host_function(realm_ref, "valueOf", 0, seven, false, None)
                .unwrap()
                .unwrap();
            let value_of_key = key(cx, "valueOf");
            cx.set(wrapped_object, value_of_key, Value::Object(own), true)
                .unwrap()
                .unwrap();
            assert_eq!(cx.to_number(wrapped).unwrap(), Ok(7.0));
            let as_string = cx.to_string(wrapped).unwrap().unwrap();
            assert_eq!(text(cx, Value::String(as_string)), "1");
        })
        .unwrap();
}

/// The steps of one case of [`the_step_totals_are_unchanged`]: what it needs is made first,
/// each an entry of its own, and its last entry, the one measured, is the call of the builtin.
/// It is given the global object and the String the case runs on.
type Step = fn(&mut Cx<'_, TestHost>, ObjectRef, Value) -> Completion<Value>;

/// The method at `path` from the global object, called with `this` and `args`.
fn call_path(
    cx: &mut Cx<'_, TestHost>,
    global: ObjectRef,
    path: &[&str],
    this: Value,
    args: &[Value],
) -> Completion<Value> {
    let Some((last, holders)) = path.split_last() else {
        panic!("an empty path");
    };
    let mut holder = global;
    for name in holders {
        holder = get_object(cx, holder, name);
    }
    let method = get(cx, holder, last);
    cx.call(method, this, args).unwrap()
}

/// `<constructor>.prototype.<method>` called with `this` and `args`.
fn call_proto(
    cx: &mut Cx<'_, TestHost>,
    global: ObjectRef,
    constructor: &str,
    method: &str,
    this: Value,
    args: &[Value],
) -> Completion<Value> {
    call_path(cx, global, &[constructor, "prototype", method], this, args)
}

/// The length of the String `value` plus `more`, as a Number.
fn length_plus(cx: &Cx<'_, TestHost>, value: Value, more: usize) -> Value {
    let Value::String(string) = value else {
        panic!("{value:?} is not a String");
    };
    Value::Number((cx.to_utf16(string).unwrap().len() + more) as f64)
}

/// A new value a case needs, which must be made normally.
fn made(completion: Completion<Value>) -> Value {
    completion.unwrap()
}

/// The object a case needs, which must be made normally.
fn made_object(completion: Completion<Value>) -> ObjectRef {
    match completion.unwrap() {
        Value::Object(object) => object,
        other => panic!("{other:?} is no object"),
    }
}

/// A host function that answers its second argument: a reviver that keeps every value.
fn keep_value(_cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    Ok(call.args.get(1).copied().unwrap_or(Value::Undefined))
}

/// The cases that run on each String: every method of points 3 to 5 of
/// `story:string-builtins-charge-before-they-copy`, and the users of the builder's append of a
/// String (`concat`, `String.raw`, `join`, `toLocaleString`, the name of `bind`).
fn string_cases() -> Vec<(&'static str, Step)> {
    vec![
        ("trim", |cx, g, s| {
            call_proto(cx, g, "String", "trim", s, &[])
        }),
        ("trimStart", |cx, g, s| {
            call_proto(cx, g, "String", "trimStart", s, &[])
        }),
        ("trimEnd", |cx, g, s| {
            call_proto(cx, g, "String", "trimEnd", s, &[])
        }),
        ("toLowerCase", |cx, g, s| {
            call_proto(cx, g, "String", "toLowerCase", s, &[])
        }),
        ("toUpperCase", |cx, g, s| {
            call_proto(cx, g, "String", "toUpperCase", s, &[])
        }),
        ("toLocaleLowerCase", |cx, g, s| {
            call_proto(cx, g, "String", "toLocaleLowerCase", s, &[])
        }),
        ("toLocaleUpperCase", |cx, g, s| {
            call_proto(cx, g, "String", "toLocaleUpperCase", s, &[])
        }),
        ("localeCompare", |cx, g, s| {
            let other = string(cx, "Ab");
            call_proto(cx, g, "String", "localeCompare", s, &[other])
        }),
        ("localeCompare this", |cx, g, s| {
            let other = string(cx, "Ab");
            call_proto(cx, g, "String", "localeCompare", other, &[s])
        }),
        ("Error name", |cx, g, s| {
            let constructor = get(cx, g, "Error");
            let m = string(cx, "m");
            let error = made_object(cx.construct(constructor, &[m], None).unwrap());
            let name = key(cx, "name");
            cx.set(error, name, s, true).unwrap().unwrap();
            call_proto(cx, g, "Error", "toString", Value::Object(error), &[])
        }),
        ("Error message", |cx, g, s| {
            let constructor = get(cx, g, "Error");
            let error = made(cx.construct(constructor, &[s], None).unwrap());
            call_proto(cx, g, "Error", "toString", error, &[])
        }),
        ("concat", |cx, g, s| {
            let a = string(cx, "a");
            call_proto(cx, g, "String", "concat", a, &[s, s])
        }),
        ("String.raw", |cx, g, s| {
            let x = string(cx, "x");
            let constructor = get(cx, g, "Array");
            let raw = made(cx.call(constructor, Value::Undefined, &[s, x, s]).unwrap());
            let constructor = get(cx, g, "Object");
            let template = made_object(cx.call(constructor, Value::Undefined, &[]).unwrap());
            let raw_key = key(cx, "raw");
            cx.set(template, raw_key, raw, true).unwrap().unwrap();
            call_path(
                cx,
                g,
                &["String", "raw"],
                Value::Undefined,
                &[Value::Object(template), s, s],
            )
        }),
        ("join", |cx, g, s| {
            let constructor = get(cx, g, "Array");
            let array = made(cx.call(constructor, Value::Undefined, &[s, s]).unwrap());
            call_proto(cx, g, "Array", "join", array, &[s])
        }),
        ("join of one", |cx, g, s| {
            let one = string(cx, "1");
            let constructor = get(cx, g, "Array");
            let array = made(cx.call(constructor, Value::Undefined, &[one]).unwrap());
            call_proto(cx, g, "Array", "join", array, &[s])
        }),
        ("join default", |cx, g, s| {
            let constructor = get(cx, g, "Array");
            let array = made(cx.call(constructor, Value::Undefined, &[s]).unwrap());
            call_proto(cx, g, "Array", "join", array, &[])
        }),
        ("toLocaleString", |cx, g, s| {
            let constructor = get(cx, g, "Array");
            let array = made(cx.call(constructor, Value::Undefined, &[s, s]).unwrap());
            call_proto(cx, g, "Array", "toLocaleString", array, &[])
        }),
        ("bind name", |cx, g, s| {
            let constructor = get(cx, g, "Function");
            let function = made_object(cx.call(constructor, Value::Undefined, &[]).unwrap());
            let name = key(cx, "name");
            cx.define_property_or_throw(function, name, data(s, false, false, true))
                .unwrap()
                .unwrap();
            call_proto(cx, g, "Function", "bind", Value::Object(function), &[])
        }),
        ("repeat 0", |cx, g, s| {
            call_proto(cx, g, "String", "repeat", s, &[Value::Number(0.0)])
        }),
        ("repeat 1", |cx, g, s| {
            call_proto(cx, g, "String", "repeat", s, &[Value::Number(1.0)])
        }),
        ("repeat 3", |cx, g, s| {
            call_proto(cx, g, "String", "repeat", s, &[Value::Number(3.0)])
        }),
        ("padStart", |cx, g, s| {
            let length = length_plus(cx, s, 5);
            call_proto(cx, g, "String", "padStart", s, &[length])
        }),
        ("padEnd", |cx, g, s| {
            let length = length_plus(cx, s, 5);
            let fill = string(cx, "xy");
            call_proto(cx, g, "String", "padEnd", s, &[length, fill])
        }),
        ("padEnd to its length", |cx, g, s| {
            let length = length_plus(cx, s, 0);
            call_proto(cx, g, "String", "padEnd", s, &[length])
        }),
        ("padStart fill", |cx, g, s| {
            let x = string(cx, "x");
            call_proto(cx, g, "String", "padStart", x, &[Value::Number(40.0), s])
        }),
        ("padEnd fill", |cx, g, s| {
            let x = string(cx, "x");
            call_proto(cx, g, "String", "padEnd", x, &[Value::Number(40.0), s])
        }),
        ("JSON.stringify", |cx, g, s| {
            call_path(cx, g, &["JSON", "stringify"], Value::Undefined, &[s])
        }),
        ("JSON.stringify key", |cx, g, s| {
            let constructor = get(cx, g, "Object");
            let object = made_object(cx.call(constructor, Value::Undefined, &[]).unwrap());
            let Value::String(name) = s else {
                panic!("{s:?}");
            };
            cx.set(object, PropertyKey::String(name), s, true)
                .unwrap()
                .unwrap();
            call_path(
                cx,
                g,
                &["JSON", "stringify"],
                Value::Undefined,
                &[Value::Object(object)],
            )
        }),
        ("JSON.stringify gap", |cx, g, s| {
            let constructor = get(cx, g, "Object");
            let object = made_object(cx.call(constructor, Value::Undefined, &[]).unwrap());
            let a = key(cx, "a");
            cx.set(object, a, Value::Number(1.0), true)
                .unwrap()
                .unwrap();
            let constructor = get(cx, g, "Array");
            let array = made(
                cx.call(
                    constructor,
                    Value::Undefined,
                    &[Value::Number(1.0), Value::Object(object)],
                )
                .unwrap(),
            );
            call_path(
                cx,
                g,
                &["JSON", "stringify"],
                Value::Undefined,
                &[array, Value::Null, s],
            )
        }),
        ("JSON.stringify raw", |cx, g, s| {
            let quoted = made(call_path(
                cx,
                g,
                &["JSON", "stringify"],
                Value::Undefined,
                &[s],
            ));
            let raw = made(call_path(
                cx,
                g,
                &["JSON", "rawJSON"],
                Value::Undefined,
                &[quoted],
            ));
            call_path(cx, g, &["JSON", "stringify"], Value::Undefined, &[raw])
        }),
    ]
}

/// The code units of a String of `length` for the cases: a space at each end (white space
/// for the trims), and between them letters of both cases, digits, a quotation mark, a reverse
/// solidus, a line feed and U+0001 (escapes of QuoteJSONString), all below 0x80.
fn ascii_units(length: usize) -> Vec<u16> {
    const MIDDLE: &[u8] = b"Ab\"\\\nz9\x01 _Q";
    (0..length)
        .map(|index| {
            if index == 0 || index + 1 == length {
                0x20
            } else {
                u16::from(MIDDLE[index % MIDDLE.len()])
            }
        })
        .collect()
}

/// A String of 1,000 code units with a surrogate pair at 255 and 256, where a range of 256
/// units of QuoteJSONString would end between its units, a lone leading surrogate at 511, a
/// lone trailing one at 767 and U+00E9 between, which `localeCompare` decomposes into two code
/// units.
fn other_units() -> Vec<u16> {
    let mut units = ascii_units(1_000);
    units[255] = 0xD83D;
    units[256] = 0xDE00;
    units[511] = 0xD800;
    units[767] = 0xDC00;
    units[600] = 0xE9;
    units
}

/// A JSON text of exactly `length` code units (at least 1): one number, or an array of nested
/// arrays and objects, Strings with escapes, numbers, literals and white space, padded with
/// spaces before its closing bracket.
fn json_text(length: usize) -> Vec<u16> {
    if length == 1 {
        return vec![u16::from(b'7')];
    }
    const PIECES: &[&str] = &[
        r#"{"k\nA": [1.5e3, -2, true, null, "a\"b\\c"], "x": {}}"#,
        r#""0123456789abcdef0123456789abcdef0123456789abcdef0123456789\t😀""#,
        r#"[[[]], -1234567.875E-2, false]"#,
        r#""a long String of text with no escape in it at all, read unit by unit""#,
    ];
    let mut text = String::from("[");
    let mut index = 0;
    loop {
        let piece = PIECES[index % PIECES.len()];
        let separator = if index == 0 { "" } else { ",\n " };
        if text.len() + separator.len() + piece.len() + 1 > length {
            break;
        }
        text.push_str(separator);
        text.push_str(piece);
        index += 1;
    }
    while text.len() + 1 < length {
        text.push(' ');
    }
    text.push(']');
    assert_eq!(text.len(), length);
    text.encode_utf16().collect()
}

/// FNV-1a of `units`, with their count: a String the test compares without writing it out.
fn digest(units: &[u16]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &unit in units {
        hash ^= u64::from(unit);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{}:{hash:016x}", units.len())
}

/// What a case answered, as text: a String by [`digest`], an object by the digest of
/// `JSON.stringify` of it or else its `name`, a thrown value by its `name`, a termination by
/// its debug form. Read after the steps, in an entry of its own.
fn answer_text(
    agent: &mut swell::Agent<TestHost>,
    realm: &swell::Realm,
    global_root: &swell::Root,
    answer: Result<swell::Root, Result<swell::Root, swell::Termination>>,
) -> String {
    let (root, thrown) = match answer {
        Ok(root) => (root, false),
        Err(Ok(root)) => (root, true),
        Err(Err(termination)) => return format!("{termination:?}"),
    };
    agent
        .with_cx(realm, |cx| {
            let global = object(cx, global_root);
            let value = cx.get(&root).unwrap();
            if thrown {
                let Value::Object(error) = value else {
                    return format!("throw {value:?}");
                };
                let name = get(cx, error, "name");
                return format!("throw {}", text(cx, name));
            }
            match value {
                Value::String(string) => digest(&cx.to_utf16(string).unwrap()),
                Value::Object(object) => {
                    let stringify = ["JSON", "stringify"];
                    let json = call_path(cx, global, &stringify, Value::Undefined, &[value]);
                    let (label, string) = match json.unwrap() {
                        Value::String(string) => ("json", string),
                        _ => match get(cx, object, "name") {
                            Value::String(name) => ("name", name),
                            other => panic!("{other:?}"),
                        },
                    };
                    format!("{label} {}", digest(&cx.to_utf16(string).unwrap()))
                }
                other => format!("{other:?}"),
            }
        })
        .unwrap()
}

/// The answer and the steps of each case, recorded on the base of
/// `story:string-builtins-charge-before-they-copy` (`6a89c27`), before the change.
const RECORDED: &[(&str, &str, u64)] = &[
    ("trim s0", "0:cbf29ce484222325", 1),
    ("trimStart s0", "0:cbf29ce484222325", 1),
    ("trimEnd s0", "0:cbf29ce484222325", 1),
    ("toLowerCase s0", "0:cbf29ce484222325", 1),
    ("toUpperCase s0", "0:cbf29ce484222325", 1),
    ("toLocaleLowerCase s0", "0:cbf29ce484222325", 1),
    ("toLocaleUpperCase s0", "0:cbf29ce484222325", 1),
    ("localeCompare s0", "Number(-1.0)", 7),
    ("localeCompare this s0", "Number(1.0)", 7),
    ("Error name s0", "1:af63e04c8601f358", 1),
    ("Error message s0", "5:5f343a43e7ea9f91", 2),
    ("concat s0", "1:af63dc4c8601ec8c", 2),
    ("String.raw s0", "1:af63f54c86021707", 5),
    ("join s0", "0:cbf29ce484222325", 3),
    ("join of one s0", "1:af63ac4c86019afc", 3),
    ("join default s0", "0:cbf29ce484222325", 2),
    ("toLocaleString s0", "1:af63a14c8601884b", 14),
    ("bind name s0", "name 6:52f5bf4caef03491", 7),
    ("repeat 0 s0", "0:cbf29ce484222325", 1),
    ("repeat 1 s0", "0:cbf29ce484222325", 1),
    ("repeat 3 s0", "0:cbf29ce484222325", 1),
    ("padStart s0", "5:3ac7a97e17e3642f", 6),
    ("padEnd s0", "5:79c9af060422ac0f", 6),
    ("padEnd to its length s0", "0:cbf29ce484222325", 1),
    ("padStart fill s0", "1:af63f54c86021707", 1),
    ("padEnd fill s0", "1:af63f54c86021707", 1),
    ("JSON.stringify s0", "2:07cc7607b4949e25", 3),
    ("JSON.stringify key s0", "7:869317f36b8a733f", 13),
    ("JSON.stringify gap s0", "11:16d4bcce10e1767e", 22),
    ("JSON.stringify raw s0", "2:07cc7607b4949e25", 3),
    ("trim s1", "0:cbf29ce484222325", 2),
    ("trimStart s1", "0:cbf29ce484222325", 2),
    ("trimEnd s1", "0:cbf29ce484222325", 2),
    ("toLowerCase s1", "1:af639d4c8601817f", 3),
    ("toUpperCase s1", "1:af639d4c8601817f", 3),
    ("toLocaleLowerCase s1", "1:af639d4c8601817f", 3),
    ("toLocaleUpperCase s1", "1:af639d4c8601817f", 3),
    ("localeCompare s1", "Number(-1.0)", 10),
    ("localeCompare this s1", "Number(1.0)", 10),
    ("Error name s1", "4:56fd6a73ba2a8a40", 5),
    ("Error message s1", "8:879f43ab73cdecb9", 10),
    ("concat s1", "3:e63fd7190483a1ec", 4),
    ("String.raw s1", "5:54db417d046ae487", 9),
    ("join s1", "3:c3b0d217ceb2bed7", 6),
    ("join of one s1", "1:af63ac4c86019afc", 3),
    ("join default s1", "1:af639d4c8601817f", 3),
    ("toLocaleString s1", "3:c3884a17ce9085ab", 16),
    ("bind name s1", "name 7:e7c8c04d422988c3", 8),
    ("repeat 0 s1", "0:cbf29ce484222325", 1),
    ("repeat 1 s1", "1:af639d4c8601817f", 2),
    ("repeat 3 s1", "3:c3b0d217ceb2bed7", 4),
    ("padStart s1", "6:c4a910429763057d", 7),
    ("padEnd s1", "6:b0802252c9f4752d", 7),
    ("padEnd to its length s1", "1:af639d4c8601817f", 1),
    ("padStart fill s1", "40:40dce0a315b6214d", 41),
    ("padEnd fill s1", "40:67fb14fd3f73c69d", 41),
    ("JSON.stringify s1", "3:d503c617d882b8c7", 4),
    ("JSON.stringify key s1", "9:4d4c55e3adaed4fb", 15),
    ("JSON.stringify gap s1", "22:79275999ee859c70", 33),
    ("JSON.stringify raw s1", "3:d503c617d882b8c7", 4),
    ("trim s31", "29:93321ce7b55667df", 61),
    ("trimStart s31", "30:748f1cb921d2b64d", 62),
    ("trimEnd s31", "30:43a7ae0e976788ed", 62),
    ("toLowerCase s31", "31:8fe8865311922117", 63),
    ("toUpperCase s31", "31:c23a7bb7bc92b457", 63),
    ("toLocaleLowerCase s31", "31:8fe8865311922117", 63),
    ("toLocaleUpperCase s31", "31:c23a7bb7bc92b457", 63),
    ("localeCompare s31", "Number(-1.0)", 100),
    ("localeCompare this s31", "Number(1.0)", 100),
    ("Error name s31", "34:5a2aa54066202de8", 35),
    ("Error message s31", "38:688ea8267f7b1f99", 40),
    ("concat s31", "63:7181aa45390d2bd4", 64),
    ("String.raw s31", "125:fc8f1c2cc0303047", 129),
    ("join s31", "93:690b614263cc2f7f", 96),
    ("join of one s31", "1:af63ac4c86019afc", 3),
    ("join default s31", "31:5d758fcb44ed7457", 33),
    ("toLocaleString s31", "63:a376d5036601f0e3", 76),
    ("bind name s31", "name 37:0e0d376d5ed0c0f3", 38),
    ("repeat 0 s31", "0:cbf29ce484222325", 1),
    ("repeat 1 s31", "31:5d758fcb44ed7457", 32),
    ("repeat 3 s31", "93:690b614263cc2f7f", 94),
    ("padStart s31", "36:cfa3d8ea679cefc5", 37),
    ("padEnd s31", "36:3719420359d33ca5", 37),
    ("padEnd to its length s31", "31:5d758fcb44ed7457", 1),
    ("padStart fill s31", "40:e68d649d49969e37", 41),
    ("padEnd fill s31", "40:dc9d3bdbae6fe78b", 41),
    ("JSON.stringify s31", "57:303dea42d3e85874", 58),
    ("JSON.stringify key s31", "117:54759d9ab455479f", 123),
    ("JSON.stringify gap s31", "67:e8d655a577996ad5", 78),
    ("JSON.stringify raw s31", "57:303dea42d3e85874", 58),
    ("trim s32", "29:93321ce7b55667df", 62),
    ("trimStart s32", "31:e1e43b94790bfb37", 64),
    ("trimEnd s32", "30:43a7ae0e976788ed", 63),
    ("toLowerCase s32", "32:1a3d7626db4e7075", 65),
    ("toUpperCase s32", "32:9c14b0356d48a635", 65),
    ("toLocaleLowerCase s32", "32:1a3d7626db4e7075", 65),
    ("toLocaleUpperCase s32", "32:9c14b0356d48a635", 65),
    ("localeCompare s32", "Number(-1.0)", 103),
    ("localeCompare this s32", "Number(1.0)", 103),
    ("Error name s32", "35:60b9bbc0c7ddd11e", 36),
    ("Error message s32", "39:2587726a9e36e75b", 41),
    ("concat s32", "65:a6c8f015ad88622c", 66),
    ("String.raw s32", "129:563a4857b0a879c7", 133),
    ("join s32", "96:c3d59ab50539fcb5", 99),
    ("join of one s32", "1:af63ac4c86019afc", 3),
    ("join default s32", "32:bc37cd661f7ce635", 34),
    ("toLocaleString s32", "65:91119d2c9cfadc33", 78),
    ("bind name s32", "name 38:b13601d81cb7a689", 39),
    ("repeat 0 s32", "0:cbf29ce484222325", 1),
    ("repeat 1 s32", "32:bc37cd661f7ce635", 33),
    ("repeat 3 s32", "96:c3d59ab50539fcb5", 97),
    ("padStart s32", "37:70597b4e0faba21f", 38),
    ("padEnd s32", "37:ee5f63d3849f8edf", 38),
    ("padEnd to its length s32", "32:bc37cd661f7ce635", 1),
    ("padStart fill s32", "40:e8cef19dd4eaf6a8", 41),
    ("padEnd fill s32", "40:4b8717e589d679d6", 41),
    ("JSON.stringify s32", "58:e1946d8e13d44668", 59),
    ("JSON.stringify key s32", "119:de4003ee27bc0009", 125),
    ("JSON.stringify gap s32", "67:e8d655a577996ad5", 78),
    ("JSON.stringify raw s32", "58:e1946d8e13d44668", 59),
    ("trim s33", "31:e1e3e094790b6096", 65),
    ("trimStart s33", "32:e1975249ae555542", 66),
    ("trimEnd s33", "32:bc375e661f7c2998", 66),
    ("toLowerCase s33", "33:e51a1f06a67a62e8", 67),
    ("toUpperCase s33", "33:7e5485c8b13223a8", 67),
    ("toLocaleLowerCase s33", "33:e51a1f06a67a62e8", 67),
    ("toLocaleUpperCase s33", "33:7e5485c8b13223a8", 67),
    ("localeCompare s33", "Number(-1.0)", 106),
    ("localeCompare this s33", "Number(1.0)", 106),
    ("Error name s33", "36:cddcba6f0b7b235d", 37),
    ("Error message s33", "40:fc3ad42ad7707256", 42),
    ("concat s33", "67:3f82654323fe86ea", 68),
    ("String.raw s33", "133:6062138997c0be9f", 137),
    ("join s33", "99:bbcb655c8ef0c016", 102),
    ("join of one s33", "1:af63ac4c86019afc", 3),
    ("join default s33", "33:4e3f1f877ffae3a8", 35),
    ("toLocaleString s33", "67:0bbe4a9d20c3208f", 80),
    ("bind name s33", "name 39:d5e74138cb9f95ec", 40),
    ("repeat 0 s33", "0:cbf29ce484222325", 1),
    ("repeat 1 s33", "33:4e3f1f877ffae3a8", 34),
    ("repeat 3 s33", "99:bbcb655c8ef0c016", 100),
    ("padStart s33", "38:92afa2a49fcbb74a", 39),
    ("padEnd s33", "38:2b157ed2189b6598", 39),
    ("padEnd to its length s33", "33:4e3f1f877ffae3a8", 1),
    ("padStart fill s33", "40:dd886433cc976204", 41),
    ("padEnd fill s33", "40:0f1f3424c0ba9986", 41),
    ("JSON.stringify s33", "59:3ca66f6bbfb8d491", 60),
    ("JSON.stringify key s33", "121:9fb8da5056fa621b", 127),
    ("JSON.stringify gap s33", "67:e8d655a577996ad5", 78),
    ("JSON.stringify raw s33", "59:3ca66f6bbfb8d491", 60),
    ("trim s1000", "997:5df7272d016a8d97", 1998),
    ("trimStart s1000", "999:a047fb4bd127c0ef", 2000),
    ("trimEnd s1000", "998:1ef25fdf627e0625", 1999),
    ("toLowerCase s1000", "1000:b7a5dd44d4de2dad", 2001),
    ("toUpperCase s1000", "1000:e66f9bd46157802d", 2001),
    ("toLocaleLowerCase s1000", "1000:b7a5dd44d4de2dad", 2001),
    ("toLocaleUpperCase s1000", "1000:e66f9bd46157802d", 2001),
    ("localeCompare s1000", "Number(-1.0)", 3007),
    ("localeCompare this s1000", "Number(1.0)", 3007),
    ("Error name s1000", "1003:7a646bc65f7a09c6", 1004),
    ("Error message s1000", "1007:0ce473a449c23c13", 1009),
    ("concat s1000", "2001:0eedc710bd9581dc", 2002),
    ("String.raw s1000", "4001:1ca92cbb50b33287", 4005),
    ("join s1000", "3000:eacc4f03ecda353d", 3003),
    ("join of one s1000", "1:af63ac4c86019afc", 3),
    ("join default s1000", "1000:e8081218918f2f6d", 1002),
    ("toLocaleString s1000", "2001:cd05789f3d64c4e3", 2014),
    ("bind name s1000", "name 1006:8c5bb5f61e9384e1", 1007),
    ("repeat 0 s1000", "0:cbf29ce484222325", 1),
    ("repeat 1 s1000", "1000:e8081218918f2f6d", 1001),
    ("repeat 3 s1000", "3000:eacc4f03ecda353d", 3001),
    ("padStart s1000", "1005:6ba01769eb022737", 1006),
    ("padEnd s1000", "1005:bee424aa904db937", 1006),
    ("padEnd to its length s1000", "1000:e8081218918f2f6d", 1),
    ("padStart fill s1000", "40:9ff11f874502e4d2", 41),
    ("padEnd fill s1000", "40:cfcfc2de43280918", 41),
    ("JSON.stringify s1000", "1730:93564e92a8fd34f8", 1731),
    ("JSON.stringify key s1000", "3463:4978ab29b3b2c7f9", 3469),
    ("JSON.stringify gap s1000", "67:e8d655a577996ad5", 78),
    ("JSON.stringify raw s1000", "1730:93564e92a8fd34f8", 1731),
    ("trim u1000", "997:37c7f971ef012894", 1998),
    ("trimStart u1000", "999:246eb02f9faf5734", 2000),
    ("trimEnd u1000", "998:b957afce36728d0a", 1999),
    ("toLowerCase u1000", "1000:096689fc19a3a81a", 2001),
    ("toUpperCase u1000", "1000:8efc88564c07005a", 2001),
    ("toLocaleLowerCase u1000", "1000:096689fc19a3a81a", 2001),
    ("toLocaleUpperCase u1000", "1000:8efc88564c07005a", 2001),
    ("localeCompare u1000", "Number(-1.0)", 3008),
    ("localeCompare this u1000", "Number(1.0)", 3008),
    ("Error name u1000", "1003:8c5212807280fff7", 1004),
    ("Error message u1000", "1007:a6e61755e3287b98", 1009),
    ("concat u1000", "2001:d4b02baa5398c6c0", 2002),
    ("String.raw u1000", "4001:8a7d1a5d38f496d7", 4005),
    ("join u1000", "3000:e0e5b203a72a4d4e", 3003),
    ("join of one u1000", "1:af63ac4c86019afc", 3),
    ("join default u1000", "1000:1b484b3365d9101a", 1002),
    ("toLocaleString u1000", "2001:b9527bf532ab91d9", 2014),
    ("bind name u1000", "name 1006:6a1daaadc34601fe", 1007),
    ("repeat 0 u1000", "0:cbf29ce484222325", 1),
    ("repeat 1 u1000", "1000:1b484b3365d9101a", 1001),
    ("repeat 3 u1000", "3000:e0e5b203a72a4d4e", 3001),
    ("padStart u1000", "1005:fba7ddcc121dc06c", 1006),
    ("padEnd u1000", "1005:8265a80c76c85bce", 1006),
    ("padEnd to its length u1000", "1000:1b484b3365d9101a", 1),
    ("padStart fill u1000", "40:9ff11f874502e4d2", 41),
    ("padEnd fill u1000", "40:cfcfc2de43280918", 41),
    ("JSON.stringify u1000", "1738:be0624eb7ee85580", 1739),
    ("JSON.stringify key u1000", "3479:a728641bc397cf41", 3485),
    ("JSON.stringify gap u1000", "67:e8d655a577996ad5", 78),
    ("JSON.stringify raw u1000", "1738:be0624eb7ee85580", 1739),
    ("Object.prototype.toString", "13:d2ce4e3d150a20a4", 14),
    ("JSON.parse 1", "Number(7.0)", 3),
    ("JSON.parse reviver 1", "Number(7.0)", 5),
    ("JSON.parse 4095", "json 3674:c88338e2b46f326c", 4330),
    (
        "JSON.parse reviver 4095",
        "json 3674:c88338e2b46f326c",
        4942,
    ),
    ("JSON.parse 4096", "json 3674:c88338e2b46f326c", 4331),
    (
        "JSON.parse reviver 4096",
        "json 3674:c88338e2b46f326c",
        4943,
    ),
    ("JSON.parse 4097", "json 3674:c88338e2b46f326c", 4332),
    (
        "JSON.parse reviver 4097",
        "json 3674:c88338e2b46f326c",
        4944,
    ),
    ("JSON.parse 20000", "json 18000:df4369503b519867", 21127),
    (
        "JSON.parse reviver 20000",
        "json 18000:df4369503b519867",
        24075,
    ),
    ("JSON.rawJSON String", "json 13:7b1697706f2a1519", 17),
    ("JSON.rawJSON number", "json 7:687688913ae12c66", 11),
    (
        "JSON.rawJSON long String",
        "json 1000:e3c9389840aadc2b",
        1004,
    ),
];

/// A guard of `story:string-builtins-charge-before-they-copy`: a charge moves before the copy
/// it pays for and never grows or shrinks. Each method of the story's points 3 to 5 on Strings
/// of 0, 1, 31, 32, 33 and 1,000 code units below 0x80 and on one of 1,000 with surrogates;
/// `JSON.parse` of valid texts of 1, 4,095, 4,096, 4,097 and 20,000 code units, each without and
/// with a reviver; `JSON.rawJSON` of a String literal, a number and a String literal of 1,000
/// code units: the answer and `last_entry_steps()` of each equal those recorded on the base.
/// Run also with the feature `collect-every-safe-point`.
#[test]
fn the_step_totals_are_unchanged() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let reviver = cx
                .new_host_function(realm_ref, "keepValue", 2, keep_value, false, None)
                .unwrap()
                .unwrap();
            let name = key(cx, "keepValue");
            cx.set(global, name, Value::Object(reviver), true)
                .unwrap()
                .unwrap();
        })
        .unwrap();
    let mut strings: Vec<(String, Vec<u16>)> = [0, 1, 31, 32, 33, 1_000]
        .into_iter()
        .map(|length| (format!("s{length}"), ascii_units(length)))
        .collect();
    strings.push(("u1000".to_string(), other_units()));
    let mut seen: Vec<(String, String, u64)> = Vec::new();
    let mut run = |agent: &mut swell::Agent<TestHost>, name: String, units: &[u16], step: Step| {
        let answer = agent
            .with_cx(&realm, |cx| {
                let global = object(cx, &global_root);
                let value = Value::String(cx.new_string_utf16(units).unwrap());
                match step(cx, global, value) {
                    Ok(value) => Ok(cx.root(value).unwrap()),
                    Err(swell::Abrupt::Throw(value)) => Err(Ok(cx.root(value).unwrap())),
                    Err(swell::Abrupt::Terminated(termination)) => Err(Err(termination)),
                }
            })
            .unwrap();
        let steps = agent.last_entry_steps().unwrap();
        let answer = answer_text(agent, &realm, &global_root, answer);
        seen.push((name, answer, steps));
    };
    for (string_name, units) in &strings {
        for (case, step) in string_cases() {
            run(&mut agent, format!("{case} {string_name}"), units, step);
        }
    }
    run(
        &mut agent,
        "Object.prototype.toString".to_string(),
        &[],
        |cx, g, _| {
            let json = get(cx, g, "JSON");
            call_proto(cx, g, "Object", "toString", json, &[])
        },
    );
    for length in [1, 4_095, 4_096, 4_097, 20_000] {
        let text = json_text(length);
        run(
            &mut agent,
            format!("JSON.parse {length}"),
            &text,
            |cx, g, t| call_path(cx, g, &["JSON", "parse"], Value::Undefined, &[t]),
        );
        run(
            &mut agent,
            format!("JSON.parse reviver {length}"),
            &text,
            |cx, g, t| {
                let reviver = get(cx, g, "keepValue");
                call_path(cx, g, &["JSON", "parse"], Value::Undefined, &[t, reviver])
            },
        );
    }
    let raw_texts = [
        (
            "JSON.rawJSON String",
            "\"ab\\nc\\u0041\"".encode_utf16().collect(),
        ),
        ("JSON.rawJSON number", "-12.5e3".encode_utf16().collect()),
        ("JSON.rawJSON long String", {
            let mut units = vec![u16::from(b'q'); 1_000];
            units[0] = u16::from(b'"');
            units[999] = u16::from(b'"');
            units
        }),
    ];
    for (name, units) in raw_texts {
        run(&mut agent, name.to_string(), &units, |cx, g, t| {
            call_path(cx, g, &["JSON", "rawJSON"], Value::Undefined, &[t])
        });
    }
    drop(run);
    if seen.as_slice() != recorded().as_slice() {
        for (name, answer, steps) in &seen {
            println!("    ({name:?}, {answer:?}, {steps}),");
        }
    }
    assert_eq!(seen, recorded());
}

/// [`RECORDED`] as owned values.
fn recorded() -> Vec<(String, String, u64)> {
    RECORDED
        .iter()
        .map(|&(name, answer, steps)| (name.to_string(), answer.to_string(), steps))
        .collect()
}

/// A script that answers whether calling `source` throws a `RangeError` (and nothing else).
fn range_error_probe(source: &str) -> String {
    format!("range(function () {{ {source} }})")
}

/// Annex B's HTML methods and `escape` (`#sec-createhtml`, `#sec-escape-string`) make a String
/// whose length they know before they copy a unit: under `string_length` 1,000 a result of
/// 1,000 code units is made and one of 1,001 or more is the `RangeError` of the limit, thrown
/// before the copy, so no charge is left held after it and the engine is not faulted
/// (`HOST-21`). `"a".repeat(limit - 1).bold()` is one such result, an attribute of quotes
/// (each `&quot;`) another, `escape` of `limit / 2` characters above 255 a third (six code
/// units each).
#[test]
fn an_html_method_of_a_long_string_throws_the_limit_error_and_not_a_fault() {
    let mut limits = support::host::limits();
    limits.string_length = 1_000;
    let mut agent = support::host::agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    // The names and the helper are made before the probe is parsed and before the first
    // reading of the heap, so that the probe makes no record the second reading lacks.
    let setup = "var full = \"a\".repeat(993).bold().length; \
                 var big = \"a\".repeat(999); var wide = \"\\u0100\".repeat(500); \
                 var quotes = \"\\\"\".repeat(400); \
                 var fits = escape(\"\\u0100\".repeat(166)).length; \
                 function range(f) { try { f(); } catch (e) { return e instanceof RangeError; } \
                 return false; }";
    assert_eq!(
        support::script::eval_text(&mut agent, &realm, setup),
        support::script::Outcome::Normal("undefined".to_string())
    );
    assert_eq!(
        support::script::eval_text(&mut agent, &realm, "full === 1000 && fits === 996;"),
        support::script::Outcome::Normal("true".to_string())
    );
    let probes = [
        range_error_probe("big.bold();"),
        range_error_probe("big.anchor(\"x\");"),
        range_error_probe("\"\".fontcolor(quotes);"),
        range_error_probe("escape(wide);"),
    ]
    .join(" && ");
    let probe = support::script::parse(&mut agent, &realm, &format!("{probes};"));
    // The probe runs twice and the reading is taken after the first run and its collection: the
    // first run's errors and Strings grow an arena once where the realm leaves it full (114,688
    // bytes at 4 host functions of `task test-realm-sizes`), and the arenas keep their capacity.
    // A charge a run leaves held is in the reading once and shows again after the second run.
    let mut readings = Vec::new();
    for _ in 0..2 {
        assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
        readings.push(agent.heap_bytes().unwrap());
        let outcome = agent.evaluate_script(&probe).unwrap();
        let answer = support::script::describe(&mut agent, &realm, outcome);
        assert_eq!(
            answer,
            support::script::Outcome::Normal("true".to_string()),
            "a result past string_length is a RangeError"
        );
    }
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    assert_eq!(agent.heap_bytes().unwrap(), readings[1], "{readings:?}");
    // The length is asked before a unit is written: the entry pays for the units it reads (500
    // of `wide`, 400 of `quotes`) and not for the up to 1,000 it would write before the limit
    // stopped it.
    for source in ["escape(wide);", "\"\".fontcolor(quotes);"] {
        let outcome = support::script::eval(&mut agent, &realm, source);
        let steps = agent.last_entry_steps().unwrap();
        assert!(
            support::stack::is_range_error_of(&mut agent, &realm, outcome),
            "{source}"
        );
        assert!(steps < 800, "{source}: {steps} steps");
    }
}

/// A String of `units` code units 'a' as the global `s`, and the agent's realm.
fn agent_with_a_string(
    steps_per_entry: u64,
    units: usize,
) -> (swell::Agent<TestHost>, swell::Realm) {
    let mut limits = support::host::limits();
    limits.steps_per_entry = steps_per_entry;
    let mut agent = support::host::agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let value = Value::String(cx.new_string_utf16(&vec![u16::from(b'a'); units]).unwrap());
            let name = key(cx, "s");
            cx.set(global, name, value, true).unwrap().unwrap();
        })
        .unwrap();
    (agent, realm)
}

/// The code units of the String the step tests read.
const STEP_UNITS: usize = 3_000;

/// A loop over a String charges a step per code unit, before it reads one
/// (`docs/design/engine.md`, "The step budget"): `escape` and `unescape` read the String and
/// write the result, so charge about twice its length; the HTML methods and `substr` copy it
/// once, `fontcolor` of that String as its attribute also reads and writes the attribute. For
/// each group of calls a budget of 1,000 steps under the cost ends the entry in
/// `Terminated(StepBudget)` and one of 1,000 over it lets the call answer, so removing a charge
/// turns a pair red.
#[test]
fn escape_unescape_the_html_methods_and_substr_charge_a_step_per_code_unit() {
    let n = u64::try_from(STEP_UNITS).unwrap();
    let groups: [(u64, &[&str]); 3] = [
        (
            n,
            &[
                "s.bold();",
                "s.anchor(\"x\");",
                "s.substr(0);",
                "s.substr(1, 5000);",
            ],
        ),
        (2 * n, &["escape(s);", "unescape(s);"]),
        (3 * n, &["s.fontcolor(s);"]),
    ];
    for (cost, sources) in groups {
        let (mut under, under_realm) = agent_with_a_string(cost - 1_000, STEP_UNITS);
        let (mut over, over_realm) = agent_with_a_string(cost + 1_000, STEP_UNITS);
        for source in sources {
            let outcome = support::script::eval(&mut under, &under_realm, source);
            assert!(
                matches!(
                    outcome,
                    swell::Outcome::Terminated(swell::Termination::StepBudget)
                ),
                "{source}: {outcome:?}"
            );
            let outcome = support::script::eval(&mut over, &over_realm, source);
            assert!(
                matches!(outcome, swell::Outcome::Normal(_)),
                "{source}: {outcome:?}"
            );
        }
    }
}

/// An agent with `steps` steps per entry and its realm.
fn agent_with_steps(steps: u64) -> (swell::Agent<TestHost>, swell::Realm) {
    let mut limits = support::host::limits();
    limits.steps_per_entry = steps;
    let mut agent = support::host::agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    (agent, realm)
}

/// The String a script answers, without its quotes; any other outcome fails the test.
fn eval_string(source: &str) -> String {
    let (mut agent, realm) = agent_with_steps(200_000_000);
    match support::script::eval_text(&mut agent, &realm, source) {
        support::script::Outcome::Normal(text) => {
            let inner = text
                .strip_prefix('"')
                .and_then(|text| text.strip_suffix('"'))
                .unwrap_or_else(|| panic!("not a String: {}", &text[..text.len().min(200)]));
            inner.to_string()
        }
        other => panic!("{other:?}"),
    }
}

/// A JavaScript String literal of `units`, every unit as a `\uXXXX` escape.
fn js_literal(units: &[u16]) -> String {
    let mut text = String::from("\"");
    for unit in units {
        text.push_str(&format!("\\u{unit:04X}"));
    }
    text.push('"');
    text
}

fn units_of_text(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Model of `escape` written from `#sec-escape-string`, on its own.
fn model_escape(string: &[u16]) -> String {
    let mut result = String::new();
    for &unit in string {
        let keep = matches!(unit, 0x30..=0x39 | 0x41..=0x5A | 0x61..=0x7A)
            || [0x40, 0x2A, 0x5F, 0x2B, 0x2D, 0x2E, 0x2F].contains(&unit);
        if keep {
            result.push(char::from_u32(u32::from(unit)).unwrap());
        } else if unit < 256 {
            result.push_str(&format!("%{unit:02X}"));
        } else {
            result.push_str(&format!("%u{unit:04X}"));
        }
    }
    result
}

fn model_hex_value(digits: &[u16]) -> Option<u16> {
    if digits.is_empty() {
        return None;
    }
    let mut value: u32 = 0;
    for &digit in digits {
        let d = match digit {
            0x30..=0x39 => digit - 0x30,
            0x41..=0x46 => digit - 0x41 + 10,
            0x61..=0x66 => digit - 0x61 + 10,
            _ => return None,
        };
        value = value * 16 + u32::from(d);
    }
    u16::try_from(value).ok()
}

/// Model of `unescape` written from `#sec-unescape-string`, on its own.
fn model_unescape(string: &[u16]) -> Vec<u16> {
    let length = string.len();
    let mut result = Vec::new();
    let mut k = 0;
    while k < length {
        let mut c = string[k];
        if c == 0x25 {
            let mut hex: &[u16] = &[];
            let mut advance = 0;
            if k + 5 < length && string[k + 1] == 0x75 {
                hex = &string[k + 2..k + 6];
                advance = 5;
            } else if k + 3 <= length {
                hex = &string[k + 1..k + 3];
                advance = 2;
            }
            if let Some(n) = model_hex_value(hex) {
                c = n;
                k += advance;
            }
        }
        result.push(c);
        k += 1;
    }
    result
}

/// `escape` of all 65,536 code units: the unescaped set is exactly `A-Za-z0-9@*_+-./`, hex
/// digits are upper case, a lone surrogate is `%uD800`, and `unescape` gives the String back.
#[test]
fn escape_of_every_code_unit_matches_the_model() {
    let all: Vec<u16> = (0..=u16::MAX).collect();
    let expected = model_escape(&all);
    assert!(expected.contains("%uD800") && expected.contains("%uDFFF"));
    let mut limits = support::host::limits();
    limits.steps_per_entry = 200_000_000;
    let source = "var e = escape(s); (unescape(e) === s ? \"same\" : \"differs\") + \":\" + e;";
    let (mut agent, realm, script) = bounded_agent(limits, source, &all);
    let outcome = agent.evaluate_script(&script).unwrap();
    let support::script::Outcome::Normal(text) =
        support::script::describe(&mut agent, &realm, outcome)
    else {
        panic!("not a normal completion");
    };
    let answer = text.trim_matches('"').to_string();
    let (verdict, escaped) = answer.split_once(':').unwrap();
    assert_eq!(verdict, "same");
    assert_eq!(escaped.len(), expected.len());
    assert!(escaped == expected, "escape differs from the model");
}

/// `unescape` against the model on named inputs and 3,000 generated ones.
/// `unescape` of every input against the model, in one script.
fn check_unescape(inputs: &[Vec<u16>]) {
    let literals: Vec<String> = inputs.iter().map(|units| js_literal(units)).collect();
    let source = format!(
        "var inputs = [{}]; var out = []; \
         for (var i = 0; i < inputs.length; i++) {{ var r = unescape(inputs[i]); var line = \"\"; \
         for (var j = 0; j < r.length; j++) line += r.charCodeAt(j) + \",\"; out.push(line); }} \
         out.join(\"|\");",
        literals.join(",")
    );
    let answer = eval_string(&source);
    let lines: Vec<&str> = answer.split('|').collect();
    assert_eq!(lines.len(), inputs.len());
    for (input, line) in inputs.iter().zip(lines) {
        let expected: String = model_unescape(input)
            .iter()
            .map(|unit| format!("{unit},"))
            .collect();
        assert_eq!(line, expected, "unescape of {input:04X?}");
    }
}

#[test]
fn unescape_matches_the_model_on_named_inputs_part_0() {
    let inputs = named_unescape_inputs();
    let half = inputs.len() / 2;
    check_unescape(&inputs[..half]);
}

#[test]
fn unescape_matches_the_model_on_named_inputs_part_1() {
    let inputs = named_unescape_inputs();
    let half = inputs.len() / 2;
    check_unescape(&inputs[half..]);
}

#[test]
fn unescape_matches_the_model_on_generated_inputs() {
    let alphabet: [u16; 22] = [
        0x25, 0x25, 0x25, 0x75, 0x55, 0x30, 0x34, 0x31, 0x41, 0x61, 0x66, 0x46, 0x47, 0x5A, 0x78,
        0x2B, 0x2D, 0xD83D, 0xDE00, 0x100, 0x39, 0x75,
    ];
    let mut state: u64 = 0x1234_5678_9abc_def0;
    let mut next = move || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        usize::try_from(state >> 33).unwrap()
    };
    let generated = if cfg!(feature = "collect-every-safe-point") {
        60
    } else {
        500
    };
    let mut inputs: Vec<Vec<u16>> = Vec::new();
    for _ in 0..generated {
        let length = next() % 13;
        inputs.push(
            (0..length)
                .map(|_| alphabet[next() % alphabet.len()])
                .collect(),
        );
    }
    check_unescape(&inputs);
}

fn named_unescape_inputs() -> Vec<Vec<u16>> {
    let named = [
        "%",
        "a%",
        "%4",
        "%4G",
        "%G4",
        "%u",
        "%u004",
        "%u004G",
        "%U0041",
        "%u00410",
        "%%41",
        "%25%34%31",
        "%uZZ41",
        "%u41ZZ",
        "%41",
        "x%41",
        "%41%",
        "%u0041",
        "%uD83D%uDE00",
        "%ud83d%ude00",
        "%uabcd",
        "%uABCD",
        "%aB",
        "%Ab",
        "%u00zz",
        "%u0041x",
        "%u 041",
        "%+1",
        "%-1",
        "%0x",
        "%u+041",
        "%u-041",
        "%ux041",
        "%u0x41",
        "%u00_1",
        "%u004",
        "%4%4",
        "%u%u0041",
        "%u0041%u004",
        "%%%",
        "%%u0041",
        "%uu0041",
        "%u0041u",
        "%00",
        "%0",
        "",
        "%20%u0020",
        "abc%",
        "ab%4",
        "ab%41",
        "%u12345",
        "%uFFFF%u0000",
        "%ff%FF%Ff",
    ];
    let mut inputs: Vec<Vec<u16>> = named.iter().map(|text| units_of_text(text)).collect();
    inputs.push(vec![0x25, 0xD83D, 0xDE00, 0x25, 0x75, 0xD83D]);
    inputs
}

/// The two functions of Annex B.2.1: properties of the global object, arguments, conversions.
#[test]
fn escape_and_unescape_properties_and_arguments() {
    let line = "function,true,false,true,true,1,NAME,false,false,true,false,false,true,false,\
                TypeError,true";
    let (sloppy, strict) = support::script::run_both(
        "var out = []; var names = [\"escape\", \"unescape\"]; \
         for (var i = 0; i < 2; i++) { var n = names[i], f = globalThis[n], \
         d = Object.getOwnPropertyDescriptor(globalThis, n), \
         cd = Object.getOwnPropertyDescriptor(f, \"length\"), \
         nd = Object.getOwnPropertyDescriptor(f, \"name\"); var ctor; \
         try { new f(); ctor = \"constructs\"; } catch (e) { ctor = e instanceof TypeError ? \"TypeError\" : \"other\"; } \
         out.push([typeof f, d.writable, d.enumerable, d.configurable, \"value\" in d, f.length, \
         f.name, cd.writable, cd.enumerable, cd.configurable, nd.writable, nd.enumerable, \
         nd.configurable, f.hasOwnProperty(\"prototype\"), ctor, \
         Object.getPrototypeOf(f) === Function.prototype].join(\",\")); } out.join(\"|\");",
    );
    let expected = format!(
        "\"{}|{}\"",
        line.replace("NAME", "escape"),
        line.replace("NAME", "unescape")
    );
    assert_eq!(sloppy, support::script::Outcome::Normal(expected.clone()));
    assert_eq!(strict, support::script::Outcome::Normal(expected));
    let source = "var r = []; r.push(escape()); r.push(unescape()); \
         try { escape(Symbol()); r.push(\"no\"); } catch (e) { r.push(e instanceof TypeError ? \"TE\" : \"other\"); } \
         try { unescape(Symbol()); r.push(\"no\"); } catch (e) { r.push(e instanceof TypeError ? \"TE\" : \"other\"); } \
         var n = 0; var o = { toString: function () { n++; return \"a b%41\"; } }; \
         r.push(escape(o)); r.push(n); r.push(unescape(o)); r.push(n); r.push(escape(null)); \
         r.push(escape(12.5)); r.push(unescape(-0)); \
         try { escape({ toString: function () { throw 7; } }); } catch (e) { r.push(e); } \
         r.join(\"|\");";
    let (sloppy, strict) = support::script::run_both(source);
    let expected = support::script::Outcome::Normal(
        "\"undefined|undefined|TE|TE|a%20b%2541|1|a bA|2|null|12.5|0|7\"".to_string(),
    );
    assert_eq!(sloppy, expected);
    assert_eq!(strict, expected);
}

/// The thirteen CreateHTML methods: (name, tag, attribute).
const HTML_METHODS: [(&str, &str, Option<&str>); 13] = [
    ("anchor", "a", Some("name")),
    ("big", "big", None),
    ("blink", "blink", None),
    ("bold", "b", None),
    ("fixed", "tt", None),
    ("fontcolor", "font", Some("color")),
    ("fontsize", "font", Some("size")),
    ("italics", "i", None),
    ("link", "a", Some("href")),
    ("small", "small", None),
    ("strike", "strike", None),
    ("sub", "sub", None),
    ("sup", "sup", None),
];

fn model_html(tag: &str, attribute: Option<&str>, this: &str, value: &str) -> String {
    match attribute {
        Some(attribute) => format!(
            "<{tag} {attribute}=\"{}\">{this}</{tag}>",
            value.replace('"', "&quot;")
        ),
        None => format!("<{tag}>{this}</{tag}>"),
    }
}

/// Each HTML method: text with and without argument, `"` escaped alone, name, length,
/// attributes, the order of the conversions and a `this` of undefined, null or a Symbol.
#[test]
fn html_methods_match_the_clause() {
    let mut source = String::from(
        "var log = []; function mk(t) { return { toString: function () { log.push(t); return t; } }; } \
         var lines = [];",
    );
    for (name, _, _attribute) in HTML_METHODS {
        source.push_str(&format!(
            "(function () {{ var f = String.prototype.{name}; \
             var d = Object.getOwnPropertyDescriptor(String.prototype, \"{name}\"); \
             var res = [\"abc\".{name}(), \"abc\".{name}('q\"x\"&<\\'>'), \"abc\".{name}(undefined), \
             \"\".{name}(), \"abc\".{name}(null), String.prototype.{name}.call(12, 3), \
             \"abc\".{name}(\"\\\"\"), \"abc\".{name}('')]; \
             lines.push([f.name, f.length, d.writable, d.enumerable, d.configurable, \
             f.hasOwnProperty(\"prototype\"), res.join(\"#\")].join(\",\")); }})(); \
             (function () {{ log = []; var r = String.prototype.{name}.call(mk(\"T\"), mk(\"A\")); \
             var s = [r, log.join(\"+\")]; \
             var bad = [undefined, null]; \
             for (var i = 0; i < 2; i++) {{ log = []; try {{ String.prototype.{name}.call(bad[i], mk(\"A\")); \
             s.push(\"noThrow\"); }} catch (e) {{ s.push((e instanceof TypeError ? \"TE\" : \"other\") + log.join(\"+\")); }} }} \
             log = []; try {{ String.prototype.{name}.call({{ toString: function () {{ log.push(\"T\"); throw 5; }} }}, mk(\"A\")); }} \
             catch (e) {{ s.push(\"thrown\" + e + log.join(\"+\")); }} \
             try {{ String.prototype.{name}.call(Symbol(), \"x\"); s.push(\"noThrow\"); }} \
             catch (e) {{ s.push(e instanceof TypeError ? \"TE\" : \"other\"); }} \
             try {{ \"x\".{name}(Symbol()); s.push(\"ok\"); }} \
             catch (e) {{ s.push(e instanceof TypeError ? \"TE\" : \"other\"); }} \
             lines.push(s.join(\"~\")); }})();"
        ));
    }
    source.push_str("lines.join(\"\\n\");");
    let answer = eval_string(&source);
    let lines: Vec<&str> = answer.split('\n').collect();
    assert_eq!(lines.len(), 26);
    for (index, (name, tag, attribute)) in HTML_METHODS.iter().enumerate() {
        let html = |this: &str, value: &str| model_html(tag, *attribute, this, value);
        let length = usize::from(attribute.is_some());
        let results = [
            html("abc", "undefined"),
            html("abc", "q\"x\"&<'>"),
            html("abc", "undefined"),
            html("", "undefined"),
            html("abc", "null"),
            html("12", "3"),
            html("abc", "\""),
            html("abc", ""),
        ];
        let expected = format!(
            "{name},{length},true,false,true,false,{}",
            results.join("#")
        );
        assert_eq!(lines[2 * index], expected, "{name}");
        let (first, log) = match attribute {
            Some(_) => (html("T", "A"), "T+A"),
            None => (html("T", "A"), "T"),
        };
        let symbol_value = if attribute.is_some() { "TE" } else { "ok" };
        let expected = format!("{first}~{log}~TE~TE~thrown5T~TE~{symbol_value}");
        assert_eq!(lines[2 * index + 1], expected, "{name}");
    }
}

/// `trimLeft` and `trimRight` are `trimStart` and `trimEnd`; no key twice.
#[test]
fn trim_aliases_and_key_order() {
    let source = "var p = String.prototype; var names = Object.getOwnPropertyNames(p); \
         var seen = Object.create(null); var dup = \"\"; for (var i = 0; i < names.length; i++) { \
         if (seen[names[i]]) dup += names[i]; seen[names[i]] = true; } \
         var dl = Object.getOwnPropertyDescriptor(p, \"trimLeft\"), \
         dr = Object.getOwnPropertyDescriptor(p, \"trimRight\"); \
         [p.trimLeft === p.trimStart, p.trimRight === p.trimEnd, p.trimLeft.name, p.trimRight.name, \
         p.trimStart.name, p.trimEnd.name, p.trimLeft.length, dup === \"\", \
         dl.writable, dl.enumerable, dl.configurable, dr.writable, dr.enumerable, dr.configurable, \
         p.trimLeft === p.trimRight, names.indexOf(\"trimLeft\") > names.indexOf(\"trimStart\"), \
         String.prototype.substr.length, String.prototype.substr.name, \
         Object.getOwnPropertyNames(String).indexOf(\"substr\") ].join();";
    let (sloppy, strict) = support::script::run_both(source);
    let expected = support::script::Outcome::Normal(
        "\"true,true,trimStart,trimEnd,trimStart,trimEnd,0,true,true,false,true,true,false,true,false,true,2,substr,-1\""
            .to_string(),
    );
    assert_eq!(sloppy, expected);
    assert_eq!(strict, expected);
}

fn model_to_integer(number: f64) -> f64 {
    if number.is_nan() {
        0.0
    } else if number.is_infinite() {
        number
    } else {
        number.trunc()
    }
}

/// Model of `substr` from `#sec-string.prototype.substr`.
fn model_substr(string: &[u16], start: f64, length: Option<f64>) -> Vec<u16> {
    let size = string.len() as f64;
    let mut int_start = model_to_integer(start);
    if int_start == f64::NEG_INFINITY {
        int_start = 0.0;
    } else if int_start < 0.0 {
        int_start = (size + int_start).max(0.0);
    } else {
        int_start = int_start.min(size);
    }
    let int_length = match length {
        None => size,
        Some(length) => model_to_integer(length).max(0.0).min(size),
    };
    let int_end = (int_start + int_length).min(size);
    string[int_start as usize..int_end as usize].to_vec()
}

/// `substr` over a table of `start` and `length` values against the model: the `start` values
/// whose index is `part` modulo `parts`, every `length` value, one of two Strings.
fn substr_table(string_index: usize, part: usize, parts: usize) {
    let values: [(&str, f64); 27] = [
        ("0", 0.0),
        ("-0", -0.0),
        ("1", 1.0),
        ("3", 3.0),
        ("9", 9.0),
        ("10", 10.0),
        ("11", 11.0),
        ("-1", -1.0),
        ("-3", -3.0),
        ("-10", -10.0),
        ("-11", -11.0),
        ("NaN", f64::NAN),
        ("Infinity", f64::INFINITY),
        ("-Infinity", f64::NEG_INFINITY),
        ("1.9", 1.9),
        ("-1.9", -1.9),
        ("0.9", 0.9),
        ("-0.5", -0.5),
        ("2**53", 9007199254740992.0),
        ("-(2**53)", -9007199254740992.0),
        ("'2'", 2.0),
        ("'abc'", f64::NAN),
        ("null", 0.0),
        ("true", 1.0),
        ("[3]", 3.0),
        ("1e21", 1e21),
        ("-1e21", -1e21),
    ];
    let strings: [(&str, Vec<u16>); 2] = [
        ("s", (0x30..0x3A).collect()),
        ("p", vec![0x61, 0xD83D, 0xDE00, 0x62]),
    ];
    let mut statements = String::new();
    let mut expected = Vec::new();
    for (ident, units) in strings.iter().skip(string_index).take(1) {
        let mut calls: Vec<(String, Vec<u16>)> = Vec::new();
        if part == 0 {
            calls.push((
                format!("{ident}.substr()"),
                model_substr(units, f64::NAN, None),
            ));
        }
        for (start_js, start) in values.into_iter().skip(part).step_by(parts) {
            calls.push((
                format!("{ident}.substr({start_js})"),
                model_substr(units, start, None),
            ));
            calls.push((
                format!("{ident}.substr({start_js}, undefined)"),
                model_substr(units, start, None),
            ));
            for (length_js, length) in values {
                calls.push((
                    format!("{ident}.substr({start_js}, {length_js})"),
                    model_substr(units, start, Some(length)),
                ));
            }
        }
        for (call, units) in calls {
            statements.push_str(&format!("out.push(codes({call}));"));
            expected.push(
                units
                    .iter()
                    .map(|unit| format!("{unit},"))
                    .collect::<String>(),
            );
        }
    }
    let source = format!(
        "var s = \"0123456789\", p = \"a\\uD83D\\uDE00b\"; var out = []; \
         function codes(r) {{ var l = \"\"; for (var i = 0; i < r.length; i++) l += r.charCodeAt(i) + \",\"; return l; }} \
         {statements} out.join(\"|\");"
    );
    let answer = eval_string(&source);
    let lines: Vec<&str> = answer.split('|').collect();
    assert_eq!(lines.len(), expected.len());
    for (index, (line, expected)) in lines.iter().zip(&expected).enumerate() {
        assert_eq!(line, expected, "call {index}");
    }
}

#[test]
fn substr_matches_the_model_on_digits_part_0() {
    substr_table(0, 0, 3);
}

#[test]
fn substr_matches_the_model_on_digits_part_1() {
    substr_table(0, 1, 3);
}

#[test]
fn substr_matches_the_model_on_digits_part_2() {
    substr_table(0, 2, 3);
}

#[test]
fn substr_matches_the_model_on_a_surrogate_pair_part_0() {
    substr_table(1, 0, 3);
}

#[test]
fn substr_matches_the_model_on_a_surrogate_pair_part_1() {
    substr_table(1, 1, 3);
}

#[test]
fn substr_matches_the_model_on_a_surrogate_pair_part_2() {
    substr_table(1, 2, 3);
}

/// The order of the conversions of `substr` (this, start, length), a Number `this`, abrupt
/// conversions, name and length.
#[test]
fn substr_conversion_order() {
    let source = "var log = []; \
        var t = { toString: function () { log.push(\"this\"); return \"abcdef\"; } }; \
        var a = { valueOf: function () { log.push(\"start\"); return 1; } }; \
        var b = { valueOf: function () { log.push(\"length\"); return 2; } }; \
        var out = [String.prototype.substr.call(t, a, b), log.join(\"+\")]; \
        out.push(String.prototype.substr.call(12345, 1, 2)); \
        log = []; try { String.prototype.substr.call(undefined, a, b); out.push(\"no\"); } \
        catch (e) { out.push((e instanceof TypeError ? \"TE\" : \"o\") + log.join(\"+\")); } \
        log = []; try { String.prototype.substr.call(null, a, b); out.push(\"no\"); } \
        catch (e) { out.push((e instanceof TypeError ? \"TE\" : \"o\") + log.join(\"+\")); } \
        log = []; try { String.prototype.substr.call(t, { valueOf: function () { throw 9; } }, b); } \
        catch (e) { out.push(\"x\" + e + log.join(\"+\")); } \
        log = []; try { String.prototype.substr.call(t, Symbol(), b); } \
        catch (e) { out.push((e instanceof TypeError ? \"TE\" : \"o\") + log.join(\"+\")); } \
        log = []; try { String.prototype.substr.call(t, a, Symbol()); } \
        catch (e) { out.push((e instanceof TypeError ? \"TE\" : \"o\") + log.join(\"+\")); } \
        out.push(String.prototype.substr.call(true, 1)); \
        out.join(\"|\");";
    let (sloppy, strict) = support::script::run_both(source);
    let expected = support::script::Outcome::Normal(
        "\"bc|this+start+length|23|TE|TE|x9this|TEthis|TEthis+start|rue\"".to_string(),
    );
    assert_eq!(sloppy, expected);
    assert_eq!(strict, expected);
}

/// Around `string_length` 1,000: the HTML methods (each tag, attribute values with `"`), and
/// `escape` of Strings whose result is below, at and over the limit, against the length the
/// clauses give: the length when it fits, a `RangeError` when it does not.
#[test]
fn results_at_the_string_limit() {
    let limit = 1_000_usize;
    let mut limits = support::host::limits();
    limits.string_length = 1_000;
    let mut agent = support::host::agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    let mut source = String::from(
        "function t(f) { try { return String(f().length); } catch (e) { return e instanceof RangeError ? \"R\" : \"E\"; } } \
         var out = [];",
    );
    let mut expected: Vec<String> = Vec::new();
    for (name, tag, attribute) in HTML_METHODS {
        let base = 2 * tag.len() + 5;
        let combos: &[(usize, usize)] = if attribute.is_some() {
            &[(0, 0), (1, 0), (3, 2), (100, 7), (190, 0), (0, 900)]
        } else {
            &[(0, 0)]
        };
        for &(quotes, other) in combos {
            let overhead = base
                + attribute
                    .map(|attribute| attribute.len() + 4 + quotes * 6 + other)
                    .unwrap_or(0);
            for delta in -2_i64..=2 {
                let n = usize::try_from(
                    (i64::try_from(limit).unwrap() - i64::try_from(overhead).unwrap() + delta)
                        .max(0),
                )
                .unwrap();
                let total = overhead + n;
                let value = if attribute.is_some() {
                    format!("'\"'.repeat({quotes}) + 'x'.repeat({other})")
                } else {
                    String::new()
                };
                source.push_str(&format!(
                    "out.push(t(function () {{ return \"a\".repeat({n}).{name}({value}); }}));"
                ));
                expected.push(if total <= limit {
                    total.to_string()
                } else {
                    "R".to_string()
                });
            }
        }
    }
    for c in [0_usize, 50, 165, 166, 167] {
        for b in [0_usize, 1, 2, 3, 4, 100, 330, 333, 334] {
            for a in 0_usize..=5 {
                if a + b + c > limit {
                    continue;
                }
                source.push_str(&format!(
                    "out.push(t(function () {{ return escape(\"a\".repeat({a}) + \"\\u00ff\".repeat({b}) + \"\\u0100\".repeat({c})); }}));"
                ));
                let total = a + 3 * b + 6 * c;
                expected.push(if total <= limit {
                    total.to_string()
                } else {
                    "R".to_string()
                });
            }
        }
    }
    source.push_str("out.length;");
    let outcome = support::script::eval_text(&mut agent, &realm, &source);
    assert_eq!(
        outcome,
        support::script::Outcome::Normal(expected.len().to_string())
    );
    let mut lines: Vec<String> = Vec::new();
    for from in (0..expected.len()).step_by(100) {
        let chunk = support::script::eval_text(
            &mut agent,
            &realm,
            &format!("out.slice({from}, {}).join(\"|\");", from + 100),
        );
        let support::script::Outcome::Normal(text) = chunk else {
            panic!("{chunk:?}");
        };
        lines.extend(text.trim_matches('"').split('|').map(str::to_string));
    }
    assert_eq!(lines.len(), expected.len());
    for (index, (line, expected)) in lines.iter().zip(&expected).enumerate() {
        assert_eq!(line, expected, "case {index}");
    }
}

/// The units of the String the sweeps read: a mix of the forms every function treats.
fn pattern_units(units: usize) -> Vec<u16> {
    let pattern = [0x61_u16, 0x22, 0x100, 0x25, 0x34, 0x31];
    (0..units).map(|i| pattern[i % pattern.len()]).collect()
}

/// An agent with `limits`, its realm, the global `s` of `units`, and `source` parsed, settled.
fn bounded_agent(
    limits: swell::Limits,
    source: &str,
    units: &[u16],
) -> (swell::Agent<TestHost>, swell::Realm, swell::Script) {
    let mut agent = support::host::agent_with(limits).unwrap();
    let realm = support::host::realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let value = Value::String(cx.new_string_utf16(units).unwrap());
            let name = key(cx, "s");
            cx.set(global, name, value, true).unwrap().unwrap();
        })
        .unwrap();
    let script = support::script::parse(&mut agent, &realm, source);
    assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
    (agent, realm, script)
}

/// Memory sweep of `source` over a String of 50,000 units (100,000 with a collection at every
/// safe point, where it is cheaper): the least budget that completes
/// found by bisection, then every budget from 2 KiB under it up in steps of 64 bytes ends in
/// `Terminated(MemoryBudget)` or completes, and a terminated run leaves the heap as it was.
fn memory_sweep(source: &str) {
    let size = if cfg!(feature = "collect-every-safe-point") {
        100_000
    } else {
        50_000
    };
    let units = pattern_units(size);
    let mut roomy = support::host::limits();
    roomy.steps_per_entry = 100_000_000;
    let (reference, _realm, _script) = bounded_agent(roomy, source, &units);
    let reading = reference.heap_bytes().unwrap();
    drop(reference);
    let run = |extra: u64| -> bool {
        let mut limits = roomy;
        limits.memory_bytes = reading + extra;
        let (mut agent, _realm, script) = bounded_agent(limits, source, &units);
        let base = agent.heap_bytes().unwrap();
        match agent.evaluate_script(&script).unwrap() {
            swell::Outcome::Normal(_) => true,
            swell::Outcome::Terminated(swell::Termination::MemoryBudget) => {
                assert_eq!(agent.state(), swell::AgentState::Alive, "{source} +{extra}");
                assert!(matches!(agent.collect(), Ok(swell::Outcome::Normal(_))));
                assert_eq!(agent.heap_bytes().unwrap(), base, "{source} +{extra}");
                false
            }
            other => panic!("{source} +{extra}: {other:?}"),
        }
    };
    let mut low = 65_536_u64;
    let mut high = 8 << 20;
    assert!(!run(low), "{source}: completes in {low} bytes");
    assert!(run(high), "{source}: does not complete in {high} bytes");
    while high - low > 64 {
        let middle = (low + high) / 2;
        if run(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    println!("{source}: needs {high} bytes over the reading {reading}");
    let mut completed = false;
    let mut extra = high - 2_048;
    while extra <= high + 256 {
        let done = run(extra);
        assert!(done || !completed, "{source} +{extra}: not monotone");
        completed |= done;
        extra += 64;
    }
}

#[test]
fn memory_sweep_escape() {
    memory_sweep("escape(s);");
}

#[test]
fn memory_sweep_unescape() {
    memory_sweep("unescape(s);");
}

#[test]
fn memory_sweep_fontcolor() {
    memory_sweep("s.fontcolor(s);");
}

#[test]
fn memory_sweep_substr() {
    memory_sweep("s.substr(1);");
}

/// Run `source` over the global `s` of `units` with a step budget: whether it completed, and
/// the steps it spent.
fn steps_of(source: &str, units: &[u16], budget: u64) -> (bool, u64) {
    let mut limits = support::host::limits();
    limits.steps_per_entry = budget;
    let (mut agent, _realm, script) = bounded_agent(limits, source, units);
    match agent.evaluate_script(&script).unwrap() {
        swell::Outcome::Normal(_) => (true, agent.last_entry_steps().unwrap()),
        swell::Outcome::Terminated(swell::Termination::StepBudget) => (false, budget),
        other => panic!("{source}: {other:?}"),
    }
}

#[test]
fn escape_steps_are_linear_and_exact() {
    steps_are_linear_and_exact("escape(s);");
}

#[test]
fn unescape_steps_are_linear_and_exact() {
    steps_are_linear_and_exact("unescape(s);");
}

#[test]
fn fontcolor_steps_are_linear_and_exact() {
    steps_are_linear_and_exact("s.fontcolor(s);");
}

#[test]
fn substr_steps_are_linear_and_exact() {
    steps_are_linear_and_exact("s.substr(1);");
}

/// Steps: linear in the units read, a budget of exactly the steps completes and one under
/// ends in the step budget.
fn steps_are_linear_and_exact(single: &str) {
    {
        let tripled = format!("{single} {single} {single}");
        let source = tripled.as_str();
        let measure = |n: usize| {
            let (done, steps) = steps_of(source, &pattern_units(n), 100_000_000);
            assert!(done);
            steps
        };
        let (s5, s10, s20) = (measure(5_000), measure(10_000), measure(20_000));
        println!("{source}: {s5} {s10} {s20}");
        assert!(s20 <= 24 * 20_000, "{source}: {s20}");
        let first = (s10 - s5) as f64;
        let second = (s20 - s10) as f64;
        assert!(
            (second / first - 2.0).abs() < 0.1,
            "{source}: not linear: {s5} {s10} {s20}"
        );
        let units = pattern_units(10_000);
        let (done, _) = steps_of(source, &units, s10 - 1);
        assert!(!done, "{source}: {} steps are enough", s10 - 1);
        let (done, _) = steps_of(source, &units, s10);
        assert!(done, "{source}: {s10} steps are not enough");
        for k in 8..=17_u64 {
            let (done, _) = steps_of(source, &units, s10 * k / 16);
            assert_eq!(done, s10 * k / 16 >= s10, "{source} {k}");
        }
    }
}

/// `unescape` of a million units of `%` signs and of dense sequences spends no more than four
/// steps a unit.
#[test]
fn unescape_of_a_million_units_costs_at_most_four_steps_a_unit() {
    let pieces: [(&str, Vec<u16>); 3] = [
        ("percent", vec![0x25]),
        ("pairs", vec![0x25, 0x34, 0x31]),
        ("wide", vec![0x25, 0x75, 0x30, 0x30, 0x34, 0x31]),
    ];
    for (name, piece) in pieces {
        let units: Vec<u16> = piece.iter().copied().cycle().take(999_999).collect();
        let (done, steps) = steps_of("unescape(s);", &units, 50_000_000);
        println!("unescape {name}: {steps}");
        assert!(done, "{name}");
        assert!(steps <= 4 * 999_999, "{name}: {steps} steps");
    }
}

/// The receiver and the attribute Strings across an argument whose conversion allocates.
#[test]
fn strings_survive_conversions_that_allocate() {
    let source = "var junk = []; \
        function churn() { for (var i = 0; i < CHURN; i++) junk[i % 10] = (\"k\" + i).repeat(20) + {}; return \"red\"; } \
        var res = []; \
        for (var i = 0; i < ROUNDS; i++) { (function (i) { \
          var recv = { toString: function () { return (\"q\" + i).repeat(30) + \"!\" + i; } }; \
          var arg = { toString: function () { return churn() + (\"v\" + i).repeat(5); } }; \
          var from = { valueOf: function () { churn(); return 1; } }; \
          var len = { valueOf: function () { churn(); return 3; } }; \
          res.push(String.prototype.fontcolor.call(recv, arg)); \
          res.push(String.prototype.link.call(recv, arg)); \
          res.push(String.prototype.substr.call(recv, from, len)); \
        })(i); } res.join(\"\\n\");";
    let (rounds, churn) = if cfg!(feature = "collect-every-safe-point") {
        (3_usize, 10_usize)
    } else {
        (10, 100)
    };
    let source = source
        .replace("ROUNDS", &rounds.to_string())
        .replace("CHURN", &churn.to_string());
    let answer = eval_string(&source);
    let lines: Vec<&str> = answer.split('\n').collect();
    assert_eq!(lines.len(), 3 * rounds);
    for i in 0..rounds {
        let recv = format!("{}!{i}", format!("q{i}").repeat(30));
        let value = format!("red{}", format!("v{i}").repeat(5));
        assert_eq!(
            lines[3 * i],
            model_html("font", Some("color"), &recv, &value)
        );
        assert_eq!(
            lines[3 * i + 1],
            model_html("a", Some("href"), &recv, &value)
        );
        assert_eq!(lines[3 * i + 2], &recv[1..4]);
    }
}
