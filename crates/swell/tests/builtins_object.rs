//! The Object builtins the harness files call (ECMA-262 20.1, `#sec-object-objects`):
//! `Object.defineProperty` (`#sec-object.defineproperty`) with ToPropertyDescriptor
//! (`#sec-topropertydescriptor`), `Object.getOwnPropertyDescriptor`
//! (`#sec-object.getownpropertydescriptor`) with FromPropertyDescriptor
//! (`#sec-frompropertydescriptor`), `Object.getOwnPropertyNames`
//! (`#sec-object.getownpropertynames`), `Object.getPrototypeOf` (`#sec-object.getprototypeof`),
//! the `Object` constructor (`#sec-object-value`) and `Object.prototype.hasOwnProperty`,
//! `.propertyIsEnumerable` and `.toString` (`#sec-object.prototype.hasownproperty`,
//! `#sec-object.prototype.propertyisenumerable`, `#sec-object.prototype.tostring`). No script
//! runs: the tests call the builtins through `Cx` with host functions as callbacks.
#![cfg(test)]

use crate::support;

use support::host::{
    TestHost, agent, agent_with, data, get, get_object, global, is_error_of, key, limits, object,
    realm, string, text, thrown,
};
use swell::{
    Abrupt, Agent, Completion, Cx, ErrorKind, HostCall, ObjectRef, PropertyDescriptor, Realm, Root,
    Termination, Value,
};

/// `object[name](args)`, the method read from `object`.
fn invoke(
    cx: &mut Cx<'_, TestHost>,
    object: ObjectRef,
    name: &str,
    args: &[Value],
) -> Completion<Value> {
    let method = get(cx, object, name);
    cx.call(method, Value::Object(object), args).unwrap()
}

/// `function.call(this, args)` of the method `name` of `holder`: the method called with `this`.
fn call_with(
    cx: &mut Cx<'_, TestHost>,
    holder: ObjectRef,
    name: &str,
    this: Value,
    args: &[Value],
) -> Completion<Value> {
    let method = get(cx, holder, name);
    cx.call(method, this, args).unwrap()
}

/// A new ordinary object, made by `Object()`.
fn new_object(cx: &mut Cx<'_, TestHost>, global: ObjectRef) -> ObjectRef {
    let constructor = get(cx, global, "Object");
    match cx
        .call(constructor, Value::Undefined, &[])
        .unwrap()
        .unwrap()
    {
        Value::Object(made) => made,
        other => panic!("Object() answered {other:?}"),
    }
}

/// A getter that records the name it was made with (its "name") in the host and answers it.
fn named_getter(cx: &mut Cx<'_, TestHost>, call: HostCall<'_>) -> Completion<Value> {
    let name = get(cx, call.callee, "name");
    let name_text = text(cx, name);
    cx.host_mut().calls.push(name_text.clone());
    match name_text.as_str() {
        "enumerable" | "configurable" | "writable" => Ok(Value::Boolean(true)),
        _ => Ok(Value::Number(7.0)),
    }
}

/// A host function that answers 1.
fn one(_cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    Ok(Value::Number(1.0))
}

/// A host function that records "toString" and answers the String "k".
fn key_to_string(cx: &mut Cx<'_, TestHost>, _call: HostCall<'_>) -> Completion<Value> {
    cx.host_mut().calls.push("toString".to_string());
    Ok(Value::String(cx.new_string("k").unwrap()))
}

/// The field `name` of a descriptor object, `None` when it has no such own property.
fn field(
    cx: &mut Cx<'_, TestHost>,
    object_constructor: ObjectRef,
    descriptor: ObjectRef,
    name: &str,
) -> Option<Value> {
    let name_value = string(cx, name);
    let own = call_with(
        cx,
        object_constructor,
        "getOwnPropertyDescriptor",
        Value::Undefined,
        &[Value::Object(descriptor), name_value],
    )
    .unwrap();
    match own {
        Value::Undefined => None,
        Value::Object(_) => Some(get(cx, descriptor, name)),
        other => panic!("{other:?}"),
    }
}

/// The names of `object`'s own String keys, as `Object.getOwnPropertyNames` lists them.
fn names(cx: &mut Cx<'_, TestHost>, object_constructor: ObjectRef, value: Value) -> Vec<String> {
    let list = call_with(
        cx,
        object_constructor,
        "getOwnPropertyNames",
        Value::Undefined,
        &[value],
    )
    .unwrap();
    let Value::Object(list) = list else {
        panic!("{list:?}");
    };
    let Value::Number(length) = get(cx, list, "length") else {
        panic!("no length");
    };
    (0..length as u32)
        .map(|index| {
            let element = get(cx, list, &index.to_string());
            text(cx, element)
        })
        .collect()
}

/// `#sec-object.defineproperty` with `#sec-topropertydescriptor` and the cases of
/// ValidateAndApplyPropertyDescriptor (`#sec-validateandapplypropertydescriptor`): a target or
/// attributes that are not objects, a getter that is not callable and a descriptor with accessor
/// and data fields throw a TypeError; the fields are read in the clause's order
/// (enumerable, configurable, value, writable, get, set), each by HasProperty then Get, through
/// accessors too; a generic descriptor makes a data property of undefined with every attribute
/// false; a data and an accessor descriptor; a non-configurable property refuses a change of
/// kind or of value and accepts the same value; an Array index past the length moves the length
/// and a length that is not a uint32 throws a RangeError; the key goes through ToPropertyKey;
/// the result is the target.
#[test]
fn define_property_every_descriptor_case() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    let calls = agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let object_constructor = get_object(cx, global, "Object");
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let target = new_object(cx, global);
            let define =
                |cx: &mut Cx<'_, TestHost>, target: Value, name: Value, attributes: Value| {
                    call_with(
                        cx,
                        object_constructor,
                        "defineProperty",
                        Value::Undefined,
                        &[target, name, attributes],
                    )
                };
            let is_type_error = |cx: &mut Cx<'_, TestHost>, completion: Completion<Value>| {
                let error = thrown(completion);
                is_error_of(cx, global, error, "TypeError")
            };

            // Not an object, as target or as attributes.
            let a = string(cx, "a");
            let attributes = Value::Object(new_object(cx, global));
            let defined = define(cx, Value::Number(1.0), a, attributes);
            assert!(is_type_error(cx, defined));
            let defined = define(cx, Value::Object(target), a, Value::Number(1.0));
            assert!(is_type_error(cx, defined));
            let defined = define(cx, Value::Object(target), a, Value::Undefined);
            assert!(is_type_error(cx, defined));

            // A getter that is neither callable nor undefined; get with value; set with writable.
            let bad_getter = new_object(cx, global);
            let get_key = key(cx, "get");
            cx.set(bad_getter, get_key, Value::Number(1.0), true)
                .unwrap()
                .unwrap();
            let defined = define(cx, Value::Object(target), a, Value::Object(bad_getter));
            assert!(is_type_error(cx, defined));
            let getter = cx
                .new_host_function(realm_ref, "one", 0, one, false, None)
                .unwrap()
                .unwrap();
            let mixed = new_object(cx, global);
            cx.set(mixed, get_key, Value::Object(getter), true)
                .unwrap()
                .unwrap();
            let value_key = key(cx, "value");
            cx.set(mixed, value_key, Value::Number(2.0), true)
                .unwrap()
                .unwrap();
            let defined = define(cx, Value::Object(target), a, Value::Object(mixed));
            assert!(is_type_error(cx, defined));
            let mixed = new_object(cx, global);
            let set_key = key(cx, "set");
            cx.set(mixed, set_key, Value::Undefined, true)
                .unwrap()
                .unwrap();
            let writable_key = key(cx, "writable");
            cx.set(mixed, writable_key, Value::Boolean(false), true)
                .unwrap()
                .unwrap();
            let defined = define(cx, Value::Object(target), a, Value::Object(mixed));
            assert!(is_type_error(cx, defined));
            assert_eq!(
                names(cx, object_constructor, Value::Object(target)),
                Vec::<String>::new()
            );

            // The fields are read in the clause's order, each through its accessor, whatever
            // the order the properties were made in.
            let ordered = new_object(cx, global);
            for name in ["writable", "value", "configurable", "enumerable"] {
                let accessor = cx
                    .new_host_function(realm_ref, name, 0, named_getter, false, None)
                    .unwrap()
                    .unwrap();
                let name_key = key(cx, name);
                cx.define_property_or_throw(
                    ordered,
                    name_key,
                    PropertyDescriptor {
                        get: Some(Value::Object(accessor)),
                        enumerable: Some(true),
                        configurable: Some(true),
                        ..PropertyDescriptor::default()
                    },
                )
                .unwrap()
                .unwrap();
            }
            let b = string(cx, "b");
            let answer = define(cx, Value::Object(target), b, Value::Object(ordered)).unwrap();
            assert_eq!(
                answer,
                Value::Object(target),
                "defineProperty answers its target"
            );
            let read = get(cx, target, "b");
            assert_eq!(read, Value::Number(7.0));
            let descriptor = call_with(
                cx,
                object_constructor,
                "getOwnPropertyDescriptor",
                Value::Undefined,
                &[Value::Object(target), b],
            )
            .unwrap();
            let Value::Object(descriptor) = descriptor else {
                panic!("{descriptor:?}");
            };
            for name in ["writable", "enumerable", "configurable"] {
                assert_eq!(get(cx, descriptor, name), Value::Boolean(true), "{name}");
            }

            // A generic descriptor makes a data property of undefined, every attribute false.
            let c = string(cx, "c");
            let empty = Value::Object(new_object(cx, global));
            define(cx, Value::Object(target), c, empty).unwrap();
            let descriptor = call_with(
                cx,
                object_constructor,
                "getOwnPropertyDescriptor",
                Value::Undefined,
                &[Value::Object(target), c],
            )
            .unwrap();
            let Value::Object(descriptor) = descriptor else {
                panic!("{descriptor:?}");
            };
            assert_eq!(
                field(cx, object_constructor, descriptor, "value"),
                Some(Value::Undefined)
            );
            for name in ["writable", "enumerable", "configurable"] {
                assert_eq!(
                    field(cx, object_constructor, descriptor, name),
                    Some(Value::Boolean(false)),
                    "{name}"
                );
            }

            // An accessor property: Get calls its getter.
            let accessor = new_object(cx, global);
            cx.set(accessor, get_key, Value::Object(getter), true)
                .unwrap()
                .unwrap();
            let d = string(cx, "d");
            define(cx, Value::Object(target), d, Value::Object(accessor)).unwrap();
            assert_eq!(get(cx, target, "d"), Value::Number(1.0));

            // Non-configurable "c": a change of value or of kind is refused, the same value is
            // accepted, and an accessor descriptor on it throws.
            let same = new_object(cx, global);
            cx.set(same, value_key, Value::Undefined, true)
                .unwrap()
                .unwrap();
            define(cx, Value::Object(target), c, Value::Object(same)).unwrap();
            let other = new_object(cx, global);
            cx.set(other, value_key, Value::Number(3.0), true)
                .unwrap()
                .unwrap();
            let defined = define(cx, Value::Object(target), c, Value::Object(other));
            assert!(is_type_error(cx, defined));
            let defined = define(cx, Value::Object(target), c, Value::Object(accessor));
            assert!(is_type_error(cx, defined));
            assert_eq!(get(cx, target, "c"), Value::Undefined);

            // The key goes through ToPropertyKey: the Number 5 names "5".
            let five = new_object(cx, global);
            cx.set(five, value_key, Value::Number(5.0), true)
                .unwrap()
                .unwrap();
            define(
                cx,
                Value::Object(target),
                Value::Number(5.0),
                Value::Object(five),
            )
            .unwrap();
            assert_eq!(get(cx, target, "5"), Value::Number(5.0));

            // An Array: an index past the length moves it; a length that is not a uint32 is a
            // RangeError.
            let array_constructor = get(cx, global, "Array");
            let Value::Object(array) = cx
                .call(array_constructor, Value::Undefined, &[])
                .unwrap()
                .unwrap()
            else {
                panic!("Array() is not an object");
            };
            define(
                cx,
                Value::Object(array),
                Value::Number(3.0),
                Value::Object(five),
            )
            .unwrap();
            assert_eq!(get(cx, array, "length"), Value::Number(4.0));
            let bad_length = new_object(cx, global);
            cx.set(bad_length, value_key, Value::Number(1.5), true)
                .unwrap()
                .unwrap();
            let length = string(cx, "length");
            let error = thrown(define(
                cx,
                Value::Object(array),
                length,
                Value::Object(bad_length),
            ));
            assert!(is_error_of(cx, global, error, "RangeError"));

            // Object.defineProperty is a builtin of length 3 named "defineProperty".
            let define_property = get_object(cx, object_constructor, "defineProperty");
            assert_eq!(get(cx, define_property, "length"), Value::Number(3.0));
            let name = get(cx, define_property, "name");
            assert_eq!(text(cx, name), "defineProperty");
            cx.host().calls.clone()
        })
        .unwrap();
    assert_eq!(calls, ["enumerable", "configurable", "value", "writable"]);
}

/// `#sec-object.getownpropertydescriptor` with `#sec-frompropertydescriptor`: a data property
/// answers "value", "writable", "enumerable", "configurable" in that order, an accessor "get",
/// "set", "enumerable", "configurable"; an absent property answers undefined; a primitive goes
/// through ToObject (a String's index and "length"); undefined throws a TypeError; a descriptor
/// read back and defined on another object makes the same property. With
/// `Object.getPrototypeOf` (`#sec-object.getprototypeof`) and the `Object` constructor
/// (`#sec-object-value`).
#[test]
fn get_own_property_descriptor_round_trips() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let object_constructor = get_object(cx, global, "Object");
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let describe = |cx: &mut Cx<'_, TestHost>, target: Value, name: Value| {
                call_with(
                    cx,
                    object_constructor,
                    "getOwnPropertyDescriptor",
                    Value::Undefined,
                    &[target, name],
                )
            };
            let source = new_object(cx, global);
            let x = key(cx, "x");
            cx.define_property_or_throw(source, x, data(Value::Number(1.0), false, true, false))
                .unwrap()
                .unwrap();
            let getter = cx
                .new_host_function(realm_ref, "one", 0, one, false, None)
                .unwrap()
                .unwrap();
            let y = key(cx, "y");
            cx.define_property_or_throw(
                source,
                y,
                PropertyDescriptor {
                    get: Some(Value::Object(getter)),
                    set: Some(Value::Undefined),
                    enumerable: Some(false),
                    configurable: Some(true),
                    ..PropertyDescriptor::default()
                },
            )
            .unwrap()
            .unwrap();

            let x_name = string(cx, "x");
            let Value::Object(x_descriptor) = describe(cx, Value::Object(source), x_name).unwrap()
            else {
                panic!("no descriptor of x");
            };
            assert_eq!(
                names(cx, object_constructor, Value::Object(x_descriptor)),
                ["value", "writable", "enumerable", "configurable"]
            );
            assert_eq!(get(cx, x_descriptor, "value"), Value::Number(1.0));
            assert_eq!(get(cx, x_descriptor, "writable"), Value::Boolean(false));
            assert_eq!(get(cx, x_descriptor, "enumerable"), Value::Boolean(true));
            assert_eq!(get(cx, x_descriptor, "configurable"), Value::Boolean(false));
            let object_prototype = get(cx, object_constructor, "prototype");
            let prototype = call_with(
                cx,
                object_constructor,
                "getPrototypeOf",
                Value::Undefined,
                &[Value::Object(x_descriptor)],
            )
            .unwrap();
            assert_eq!(prototype, object_prototype);

            let y_name = string(cx, "y");
            let Value::Object(y_descriptor) = describe(cx, Value::Object(source), y_name).unwrap()
            else {
                panic!("no descriptor of y");
            };
            assert_eq!(
                names(cx, object_constructor, Value::Object(y_descriptor)),
                ["get", "set", "enumerable", "configurable"]
            );
            assert_eq!(get(cx, y_descriptor, "get"), Value::Object(getter));
            assert_eq!(get(cx, y_descriptor, "set"), Value::Undefined);

            let absent = string(cx, "absent");
            assert_eq!(
                describe(cx, Value::Object(source), absent).unwrap(),
                Value::Undefined
            );

            // A primitive goes through ToObject.
            let ab = string(cx, "ab");
            let Value::Object(unit) = describe(cx, ab, Value::Number(1.0)).unwrap() else {
                panic!("no descriptor of \"ab\"[1]");
            };
            let unit_value = get(cx, unit, "value");
            assert_eq!(text(cx, unit_value), "b");
            assert_eq!(get(cx, unit, "writable"), Value::Boolean(false));
            assert_eq!(get(cx, unit, "enumerable"), Value::Boolean(true));
            assert_eq!(get(cx, unit, "configurable"), Value::Boolean(false));
            let length = string(cx, "length");
            let Value::Object(length_descriptor) = describe(cx, ab, length).unwrap() else {
                panic!("no descriptor of \"ab\".length");
            };
            assert_eq!(get(cx, length_descriptor, "value"), Value::Number(2.0));
            let error = thrown(describe(cx, Value::Undefined, length));
            assert!(is_error_of(cx, global, error, "TypeError"));
            let error = thrown(call_with(
                cx,
                object_constructor,
                "getPrototypeOf",
                Value::Undefined,
                &[Value::Null],
            ));
            assert!(is_error_of(cx, global, error, "TypeError"));

            // Round trip: each descriptor defines the same property on another object.
            let copy = new_object(cx, global);
            for (name, descriptor) in [("x", x_descriptor), ("y", y_descriptor)] {
                let name_value = string(cx, name);
                call_with(
                    cx,
                    object_constructor,
                    "defineProperty",
                    Value::Undefined,
                    &[Value::Object(copy), name_value, Value::Object(descriptor)],
                )
                .unwrap();
                let Value::Object(again) = describe(cx, Value::Object(copy), name_value).unwrap()
                else {
                    panic!("no descriptor of the copy's {name}");
                };
                let fields = names(cx, object_constructor, Value::Object(descriptor));
                assert_eq!(names(cx, object_constructor, Value::Object(again)), fields);
                for field_name in fields {
                    assert_eq!(
                        get(cx, again, &field_name),
                        get(cx, descriptor, &field_name),
                        "{name}.{field_name}"
                    );
                }
            }

            // Object(value): undefined and null make a new object, an object is itself, a
            // primitive is wrapped; new Object() with another new target takes its prototype.
            let made = cx
                .call(
                    Value::Object(object_constructor),
                    Value::Undefined,
                    &[Value::Null],
                )
                .unwrap()
                .unwrap();
            let Value::Object(made) = made else {
                panic!("{made:?}");
            };
            let prototype = call_with(
                cx,
                object_constructor,
                "getPrototypeOf",
                Value::Undefined,
                &[Value::Object(made)],
            )
            .unwrap();
            assert_eq!(prototype, object_prototype);
            let itself = cx
                .call(
                    Value::Object(object_constructor),
                    Value::Undefined,
                    &[Value::Object(source)],
                )
                .unwrap()
                .unwrap();
            assert_eq!(itself, Value::Object(source));
            let wrapped = cx
                .call(
                    Value::Object(object_constructor),
                    Value::Undefined,
                    &[Value::Boolean(true)],
                )
                .unwrap()
                .unwrap();
            let to_string = get_object(cx, object_constructor, "prototype");
            let tag = call_with(cx, to_string, "toString", wrapped, &[]).unwrap();
            assert_eq!(text(cx, tag), "[object Boolean]");
            let array_constructor = get(cx, global, "Array");
            let constructed = cx
                .construct(
                    Value::Object(object_constructor),
                    &[Value::Number(1.0)],
                    Some(array_constructor),
                )
                .unwrap()
                .unwrap();
            let Value::Object(constructed) = constructed else {
                panic!("{constructed:?}");
            };
            let Value::Object(array_constructor) = array_constructor else {
                unreachable!()
            };
            let array_prototype = get(cx, array_constructor, "prototype");
            let prototype = call_with(
                cx,
                object_constructor,
                "getPrototypeOf",
                Value::Undefined,
                &[Value::Object(constructed)],
            )
            .unwrap();
            assert_eq!(prototype, array_prototype);
            assert_eq!(get(cx, object_constructor, "length"), Value::Number(1.0));
        })
        .unwrap();
}

/// `#sec-object.getownpropertynames` with GetOwnPropertyKeys (`#sec-getownpropertykeys`) and
/// OrdinaryOwnPropertyKeys (`#sec-ordinaryownpropertykeys`): the array indices ascending, then
/// the Strings in creation order, non-enumerable ones too; a String's indices then "length"; an
/// Array's indices then "length"; a Number has none; undefined throws a TypeError. The answer
/// is an Array (`Array.isArray`, `#sec-array.isarray`).
#[test]
fn own_property_names_order() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let object_constructor = get_object(cx, global, "Object");
            let target = new_object(cx, global);
            for name in ["b", "2", "a", "0", "1"] {
                let name_key = key(cx, name);
                cx.define_property_or_throw(
                    target,
                    name_key,
                    data(Value::Null, true, name != "a", true),
                )
                .unwrap()
                .unwrap();
            }
            assert_eq!(
                names(cx, object_constructor, Value::Object(target)),
                ["0", "1", "2", "b", "a"]
            );
            let xy = string(cx, "xy");
            assert_eq!(names(cx, object_constructor, xy), ["0", "1", "length"]);
            assert_eq!(
                names(cx, object_constructor, Value::Number(1.0)),
                Vec::<String>::new()
            );
            let array_constructor = get_object(cx, global, "Array");
            let array = cx
                .call(
                    Value::Object(array_constructor),
                    Value::Undefined,
                    &[Value::Number(1.0), Value::Number(2.0)],
                )
                .unwrap()
                .unwrap();
            assert_eq!(names(cx, object_constructor, array), ["0", "1", "length"]);
            let error = thrown(call_with(
                cx,
                object_constructor,
                "getOwnPropertyNames",
                Value::Undefined,
                &[Value::Undefined],
            ));
            assert!(is_error_of(cx, global, error, "TypeError"));
            let list = call_with(
                cx,
                object_constructor,
                "getOwnPropertyNames",
                Value::Undefined,
                &[Value::Object(target)],
            )
            .unwrap();
            assert_eq!(
                call_with(cx, array_constructor, "isArray", Value::Undefined, &[list]).unwrap(),
                Value::Boolean(true)
            );
            assert_eq!(
                call_with(
                    cx,
                    array_constructor,
                    "isArray",
                    Value::Undefined,
                    &[Value::Object(target)]
                )
                .unwrap(),
                Value::Boolean(false)
            );
        })
        .unwrap();
}

/// `#sec-object.prototype.tostring`: "[object Undefined]" and "[object Null]", and the builtin
/// tag of each kind this slice has (Array, Function for a host function and a bound function,
/// Error, Boolean, Number, String, Object), and `Math` and `JSON`, whose @@toStringTag
/// (`#sec-math-%symbol.tostringtag%`, `#sec-json-%symbol.tostringtag%`) gives their tag.
#[test]
fn to_string_tags_of_each_kind() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let object_constructor = get_object(cx, global, "Object");
            let object_prototype = get_object(cx, object_constructor, "prototype");
            let array_constructor = get(cx, global, "Array");
            let array = cx
                .call(array_constructor, Value::Undefined, &[])
                .unwrap()
                .unwrap();
            let function = cx
                .new_host_function(realm_ref, "one", 0, one, false, None)
                .unwrap()
                .unwrap();
            let bind = {
                let function_prototype = cx.to_object(Value::Object(function)).unwrap().unwrap();
                get(cx, function_prototype, "bind")
            };
            let bound = cx
                .call(bind, Value::Object(function), &[])
                .unwrap()
                .unwrap();
            let error = cx
                .new_error(realm_ref, ErrorKind::TypeError, "e")
                .unwrap()
                .unwrap();
            let boolean = cx.to_object(Value::Boolean(false)).unwrap().unwrap();
            let number = cx.to_object(Value::Number(2.0)).unwrap().unwrap();
            let ab = string(cx, "ab");
            let plain = new_object(cx, global);
            let math = get(cx, global, "Math");
            let json = get(cx, global, "JSON");
            let cases = [
                (Value::Undefined, "[object Undefined]"),
                (Value::Null, "[object Null]"),
                (array, "[object Array]"),
                (Value::Object(function), "[object Function]"),
                (bound, "[object Function]"),
                (Value::Object(error), "[object Error]"),
                (Value::Object(boolean), "[object Boolean]"),
                (Value::Boolean(true), "[object Boolean]"),
                (Value::Object(number), "[object Number]"),
                (Value::Number(1.0), "[object Number]"),
                (ab, "[object String]"),
                (Value::Object(plain), "[object Object]"),
                (Value::Object(global), "[object Object]"),
                (math, "[object Math]"),
                (json, "[object JSON]"),
            ];
            for (value, expected) in cases {
                let tag = call_with(cx, object_prototype, "toString", value, &[]).unwrap();
                assert_eq!(text(cx, tag), expected, "{value:?}");
            }
            let to_string = get_object(cx, object_prototype, "toString");
            assert_eq!(get(cx, to_string, "length"), Value::Number(0.0));
            assert_eq!(
                get(cx, object_prototype, "constructor"),
                Value::Object(object_constructor)
            );
        })
        .unwrap();
}

/// `#sec-object.prototype.hasownproperty` and `#sec-object.prototype.propertyisenumerable`: an
/// own property, not an inherited one; enumerable or not; a String's index (enumerable) and its
/// "length" (not); an Array's "length" (not enumerable); the key goes through ToPropertyKey
/// before the this value through ToObject, so a key's toString runs before the TypeError of an
/// undefined this.
#[test]
fn has_own_and_property_is_enumerable() {
    let mut agent = agent().unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    let calls = agent
        .with_cx(&realm, |cx| {
            let global = object(cx, &global_root);
            let realm_ref = cx.realm_ref(&realm).unwrap();
            let object_constructor = get_object(cx, global, "Object");
            let object_prototype = get_object(cx, object_constructor, "prototype");
            let parent = new_object(cx, global);
            let inherited = key(cx, "inherited");
            cx.set(parent, inherited, Value::Null, true)
                .unwrap()
                .unwrap();
            let child = cx
                .call(Value::Object(object_constructor), Value::Undefined, &[])
                .unwrap()
                .unwrap();
            let Value::Object(child) = child else {
                panic!("{child:?}");
            };
            // An object that inherits from parent: `new Object()` with a new target whose
            // "prototype" is parent (`#sec-object-value`, step 1).
            let realm_function = cx
                .new_host_function(realm_ref, "F", 0, one, true, None)
                .unwrap()
                .unwrap();
            let prototype_key = key(cx, "prototype");
            cx.set(realm_function, prototype_key, Value::Object(parent), true)
                .unwrap()
                .unwrap();
            let derived = cx
                .construct(
                    Value::Object(object_constructor),
                    &[],
                    Some(Value::Object(realm_function)),
                )
                .unwrap()
                .unwrap();
            let own = key(cx, "own");
            cx.set(child, own, Value::Null, true).unwrap().unwrap();
            let hidden = key(cx, "hidden");
            cx.define_property_or_throw(child, hidden, data(Value::Null, true, false, true))
                .unwrap()
                .unwrap();
            let has_own = |cx: &mut Cx<'_, TestHost>, this: Value, name: Value| {
                call_with(cx, object_prototype, "hasOwnProperty", this, &[name]).unwrap()
            };
            let is_enumerable = |cx: &mut Cx<'_, TestHost>, this: Value, name: Value| {
                call_with(cx, object_prototype, "propertyIsEnumerable", this, &[name]).unwrap()
            };
            let [
                own_name,
                hidden_name,
                inherited_name,
                absent_name,
                length_name,
            ] = ["own", "hidden", "inherited", "absent", "length"].map(|name| string(cx, name));
            let child_value = Value::Object(child);
            assert_eq!(has_own(cx, child_value, own_name), Value::Boolean(true));
            assert_eq!(has_own(cx, child_value, hidden_name), Value::Boolean(true));
            assert_eq!(has_own(cx, child_value, absent_name), Value::Boolean(false));
            assert_eq!(has_own(cx, derived, inherited_name), Value::Boolean(false));
            assert_eq!(get(cx, parent, "inherited"), Value::Null);
            let Value::Object(derived_object) = derived else {
                unreachable!()
            };
            assert_eq!(get(cx, derived_object, "inherited"), Value::Null);
            assert_eq!(
                is_enumerable(cx, child_value, own_name),
                Value::Boolean(true)
            );
            assert_eq!(
                is_enumerable(cx, child_value, hidden_name),
                Value::Boolean(false)
            );
            assert_eq!(
                is_enumerable(cx, child_value, absent_name),
                Value::Boolean(false)
            );
            assert_eq!(
                is_enumerable(cx, derived, inherited_name),
                Value::Boolean(false)
            );

            let abc = string(cx, "abc");
            assert_eq!(has_own(cx, abc, Value::Number(1.0)), Value::Boolean(true));
            assert_eq!(has_own(cx, abc, Value::Number(3.0)), Value::Boolean(false));
            assert_eq!(has_own(cx, abc, length_name), Value::Boolean(true));
            assert_eq!(
                is_enumerable(cx, abc, Value::Number(1.0)),
                Value::Boolean(true)
            );
            assert_eq!(is_enumerable(cx, abc, length_name), Value::Boolean(false));
            let array_constructor = get(cx, global, "Array");
            let array = cx
                .call(array_constructor, Value::Undefined, &[])
                .unwrap()
                .unwrap();
            assert_eq!(has_own(cx, array, length_name), Value::Boolean(true));
            assert_eq!(is_enumerable(cx, array, length_name), Value::Boolean(false));

            // ToPropertyKey of the key comes before ToObject of an undefined this.
            let key_object = new_object(cx, global);
            let converter = cx
                .new_host_function(realm_ref, "toString", 0, key_to_string, false, None)
                .unwrap()
                .unwrap();
            let to_string_key = key(cx, "toString");
            cx.set(key_object, to_string_key, Value::Object(converter), true)
                .unwrap()
                .unwrap();
            for name in ["hasOwnProperty", "propertyIsEnumerable"] {
                let error = thrown(call_with(
                    cx,
                    object_prototype,
                    name,
                    Value::Undefined,
                    &[Value::Object(key_object)],
                ));
                assert!(is_error_of(cx, global, error, "TypeError"), "{name}");
            }
            let k = key(cx, "k");
            cx.set(child, k, Value::Null, true).unwrap().unwrap();
            assert_eq!(
                invoke(cx, child, "hasOwnProperty", &[Value::Object(key_object)]).unwrap(),
                Value::Boolean(true)
            );
            cx.host().calls.clone()
        })
        .unwrap();
    assert_eq!(calls, ["toString", "toString", "toString"]);
}

/// The steps one entry may spend in the chain test below, and the links one entry makes of the
/// chain: each link is an `Object.create` call, a few steps, so an entry stays far under the
/// limit while the chain, made over several entries, is longer than one entry may walk.
const CHAIN_LIMIT: u64 = 500;
const LINKS_PER_ENTRY: u64 = 100;

/// `links` more objects on top of `head` (`Object.create(head)` each; the end of a new chain is
/// null), in one entry; the root of the last one made.
fn extend_chain(
    agent: &mut Agent<TestHost>,
    realm: &Realm,
    global_root: &Root,
    head: Option<&Root>,
    links: u64,
) -> Root {
    agent
        .with_cx(realm, |cx| {
            let global = object(cx, global_root);
            let constructor = get_object(cx, global, "Object");
            let mut prototype = match head {
                Some(head) => Value::Object(object(cx, head)),
                None => Value::Null,
            };
            for _ in 0..links {
                prototype = invoke(cx, constructor, "create", &[prototype]).unwrap();
            }
            cx.root(prototype).unwrap()
        })
        .unwrap()
}

/// `Object.prototype[method]` called with `chain`'s object as the this value and the key
/// "absent".
fn lookup_absent(
    agent: &mut Agent<TestHost>,
    realm: &Realm,
    global_root: &Root,
    chain: &Root,
    method: &str,
) -> Completion<Value> {
    agent
        .with_cx(realm, |cx| {
            let global = object(cx, global_root);
            let object_constructor = get_object(cx, global, "Object");
            let prototype = get_object(cx, object_constructor, "prototype");
            let this = Value::Object(object(cx, chain));
            let absent = string(cx, "absent");
            call_with(cx, prototype, method, this, &[absent])
        })
        .unwrap()
}

/// `#sec-object.prototype.__lookupgetter__` and `__lookupSetter__` walk the prototype chain with
/// [[GetPrototypeOf]] and charge a step per object they pass, as every walk of a chain does
/// (decision 2): a lookup of an absent key through 100 objects answers undefined, one through
/// more objects than an entry has steps ends in `Terminated(StepBudget)`, not in a fault or a
/// hang, and the next entry runs afresh.
#[test]
fn a_lookup_of_a_long_prototype_chain_charges_a_step_per_hop() {
    let mut limits = limits();
    limits.steps_per_entry = CHAIN_LIMIT;
    let mut agent = agent_with(limits).unwrap();
    let realm = realm(&mut agent);
    let global_root = global(&mut agent, &realm);
    let short = extend_chain(&mut agent, &realm, &global_root, None, LINKS_PER_ENTRY);
    let mut long = agent.duplicate(&short).unwrap();
    let mut links = LINKS_PER_ENTRY;
    while links < CHAIN_LIMIT + LINKS_PER_ENTRY {
        long = extend_chain(
            &mut agent,
            &realm,
            &global_root,
            Some(&long),
            LINKS_PER_ENTRY,
        );
        links += LINKS_PER_ENTRY;
    }
    for method in ["__lookupGetter__", "__lookupSetter__"] {
        assert_eq!(
            lookup_absent(&mut agent, &realm, &global_root, &short, method),
            Ok(Value::Undefined),
            "{method}: a chain of {LINKS_PER_ENTRY} objects"
        );
        assert_eq!(
            lookup_absent(&mut agent, &realm, &global_root, &long, method),
            Err(Abrupt::Terminated(Termination::StepBudget)),
            "{method}: a chain of {links} objects, past the {CHAIN_LIMIT} steps of an entry"
        );
        assert_eq!(
            lookup_absent(&mut agent, &realm, &global_root, &short, method),
            Ok(Value::Undefined),
            "{method}: the next entry runs afresh"
        );
    }
}

// ---- `legacy.rs` against its clauses ----

/// The prelude of the scripts below: `p` records a String, `t` runs a function and answers the
/// name of what it threw or "ok:" and its answer.
const PRELUDE: &str = r#"
var r = [];
function p(x) { r.push(String(x)); }
function t(f) { try { return "ok:" + String(f()); } catch (e) { return e.name; } }
var OP = Object.prototype;
var D = Object.getOwnPropertyDescriptor(OP, "__proto__");
function gf() { return 7; }
function sf(v) {}
"#;

/// `body` after the prelude, in both modes, must answer the String `expected`.
fn expect_script(body: &str, expected: &str) {
    let source = format!("{PRELUDE}{body}\nr.join();");
    let (sloppy, strict) = support::script::run_both(&source);
    let want = support::script::Outcome::Normal(format!("\"{expected}\""));
    assert_eq!(sloppy, want, "sloppy");
    assert_eq!(strict, want, "strict");
}

/// `#sec-get-object.prototype.__proto__`: ToObject of the this value, then [[GetPrototypeOf]].
#[test]
fn get_proto_against_its_clause() {
    expect_script(
        r#"
p(t(function () { return D.get.call(undefined); }));
p(t(function () { return D.get.call(null); }));
p(t(function () { return D.get.call(); }));
p(D.get.call(1) === Number.prototype);
p(D.get.call(Symbol()) === Symbol.prototype);
p(D.get.call(1n) === BigInt.prototype);
p(D.get.call("s") === String.prototype);
p(D.get.call(true) === Boolean.prototype);
var n = 0, pr = {};
var px = new Proxy({}, { getPrototypeOf: function () { n++; return pr; } });
p(D.get.call(px) === pr); p(n);
p(px.__proto__ === pr); p(n);
var c = Object.create(null);
p(c.__proto__); p("__proto__" in c); p(D.get.call(c));
p(D.get.call(function () {}) === Function.prototype);
"#,
        "TypeError,TypeError,TypeError,true,true,true,true,true,true,1,true,2,undefined,false,null,true",
    );
}

/// `#sec-set-object.prototype.__proto__`: RequireObjectCoercible first, then the type of proto,
/// then the type of the this value, then [[SetPrototypeOf]] with a TypeError on false.
#[test]
fn set_proto_against_its_clause() {
    expect_script(
        r#"
p(t(function () { return D.set.call(undefined, 1); }));
p(t(function () { return D.set.call(null, {}); }));
p(t(function () { return D.set.call(undefined, Symbol()); }));
var calls = 0;
var tp = new Proxy({}, {
  setPrototypeOf: function () { calls++; return true; },
  getPrototypeOf: function () { calls++; return null; }
});
p(D.set.call(tp, 1)); p(D.set.call(tp, undefined)); p(D.set.call(tp, "x"));
p(D.set.call(tp, Symbol())); p(D.set.call(tp, 1n)); p(D.set.call(tp));
p(calls);
p(D.set.call(1, {})); p(D.set.call("a", null)); p(D.set.call(true, 3));
var a = {}, b = Object.create(a);
p(t(function () { return D.set.call(a, b); }));
p(t(function () { return D.set.call(a, a); }));
var ne = Object.preventExtensions({});
p(t(function () { return D.set.call(ne, {}); }));
p(t(function () { return D.set.call(ne, Object.prototype); }));
var pf = new Proxy({}, { setPrototypeOf: function () { return false; } });
p(t(function () { return D.set.call(pf, {}); }));
p(t(function () { return D.set.call(OP, {}); }));
p(t(function () { return D.set.call(OP, null); }));
p(Object.getPrototypeOf(OP));
var q = {}, w = {};
q.__proto__ = w; p(Object.getPrototypeOf(q) === w);
q.__proto__ = 5; p(Object.getPrototypeOf(q) === w);
q.__proto__ = null; p(Object.getPrototypeOf(q));
var rcv = {}, tgt = {};
p(Reflect.set(tgt, "__proto__", w, rcv));
p(Object.getPrototypeOf(rcv) === w);
p(Object.getPrototypeOf(tgt) === OP);
p(Reflect.set({}, "__proto__", {}, 1));
p(t(function () { return Reflect.set({}, "__proto__", {}, undefined); }));
p(t(function () { return Reflect.set({}, "__proto__", {}, null); }));
"#,
        "TypeError,TypeError,TypeError,undefined,undefined,undefined,undefined,undefined,undefined,0,\
         undefined,undefined,undefined,TypeError,TypeError,TypeError,ok:undefined,TypeError,TypeError,\
         ok:undefined,null,true,true,null,true,true,true,true,TypeError,TypeError",
    );
}

/// The attributes, names, lengths and constructor-ness of the five properties.
#[test]
fn the_five_properties_have_the_attributes_of_their_clauses() {
    expect_script(
        r#"
p(D.enumerable); p(D.configurable); p(typeof D.get); p(typeof D.set);
p(D.get.name); p(D.set.name); p(D.get.length); p(D.set.length);
p(D.get.hasOwnProperty("prototype")); p(D.set.hasOwnProperty("prototype"));
p(t(function () { return new D.get(); })); p(t(function () { return new D.set(); }));
p(t(function () { return Reflect.construct(function () {}, [], D.get); }));
var nd = Object.getOwnPropertyDescriptor(D.get, "name");
p(nd.writable + "," + nd.enumerable + "," + nd.configurable);
var ld = Object.getOwnPropertyDescriptor(D.set, "length");
p(ld.writable + "," + ld.enumerable + "," + ld.configurable);
p(Object.getPrototypeOf(D.get) === Function.prototype);
p(OP.hasOwnProperty("__proto__"));
p(Object.keys(OP).length);
var seen = 0; for (var k in {}) seen++; p(seen);
p(Object.getOwnPropertyNames(OP).sort().join("+"));
["__defineGetter__", "__defineSetter__", "__lookupGetter__", "__lookupSetter__"].forEach(function (k) {
  var d = Object.getOwnPropertyDescriptor(OP, k);
  p(k + ":" + d.writable + d.enumerable + d.configurable + ":" + OP[k].name + OP[k].length + ":" +
    OP[k].hasOwnProperty("prototype") + ":" + t(function () { return new OP[k](); }));
});
"#,
        "false,true,function,function,get __proto__,set __proto__,0,1,false,false,TypeError,TypeError,\
         TypeError,false,false,true,false,false,true,true,true,0,0,\
         __defineGetter__+__defineSetter__+__lookupGetter__+__lookupSetter__+__proto__+constructor+\
         hasOwnProperty+isPrototypeOf+propertyIsEnumerable+toLocaleString+toString+valueOf,\
         __defineGetter__:truefalsetrue:__defineGetter__2:false:TypeError,\
         __defineSetter__:truefalsetrue:__defineSetter__2:false:TypeError,\
         __lookupGetter__:truefalsetrue:__lookupGetter__1:false:TypeError,\
         __lookupSetter__:truefalsetrue:__lookupSetter__1:false:TypeError",
    );
}

/// `#sec-object.prototype.__definegetter__` and `__definesetter__`: the order of the steps and
/// the descriptor they define.
#[test]
fn define_accessor_against_its_clause() {
    expect_script(
        r#"
var log = [];
var key = { toString: function () { log.push("key"); return "k"; } };
p(t(function () { return OP.__defineGetter__.call(undefined, key, function () {}); }));
p(t(function () { return OP.__defineSetter__.call(null, key, 1); }));
p(t(function () { return ({}).__defineGetter__(key, 1); }));
p(t(function () { return ({}).__defineSetter__(key, undefined); }));
p(t(function () { return ({}).__defineGetter__(key, {}); }));
p(t(function () { return ({}).__defineSetter__(key); }));
p(log.length);
p(t(function () { return ({}).__defineGetter__({ toString: function () { throw new RangeError("x"); } }, function () {}); }));
var o = {};
p(o.__defineGetter__(key, gf));
p(log.join());
var d = Object.getOwnPropertyDescriptor(o, "k");
p(d.get === gf); p(d.set); p(d.enumerable); p(d.configurable);
p(Object.keys(o).join());
var o2 = { a: 1 }; o2.__defineGetter__("a", gf);
d = Object.getOwnPropertyDescriptor(o2, "a");
p(d.get === gf); p("value" in d); p("set" in d); p(d.set);
var o3 = {}; o3.__defineSetter__("a", sf); o3.__defineGetter__("a", gf);
d = Object.getOwnPropertyDescriptor(o3, "a"); p(d.get === gf && d.set === sf);
var o3b = {}; o3b.__defineGetter__("a", gf); o3b.__defineSetter__("a", sf);
d = Object.getOwnPropertyDescriptor(o3b, "a"); p(d.get === gf && d.set === sf); p(d.enumerable && d.configurable);
var o4 = Object.defineProperty({}, "a", { value: 1 });
p(t(function () { return o4.__defineGetter__("a", gf); }));
var o5 = Object.defineProperty({}, "a", { get: gf });
p(t(function () { return o5.__defineSetter__("a", sf); }));
p(t(function () { return Object.preventExtensions({}).__defineGetter__("a", gf); }));
var seen = [];
var px = new Proxy({}, { defineProperty: function (tg, k, desc) {
  seen.push(Object.keys(desc).sort().join("+") + ":" + desc.enumerable + desc.configurable + (desc.get === gf) + (desc.set === sf));
  return true; } });
px.__defineGetter__("z", gf); px.__defineSetter__("z", sf);
p(seen.join("|"));
p(t(function () { return new Proxy({}, { defineProperty: function () { return false; } }).__defineGetter__("z", gf); }));
var arr = []; arr.__defineGetter__("1", gf); p(arr.length); p(arr[1]);
p(t(function () { return [].__defineGetter__("length", gf); }));
p(t(function () { return [].__defineSetter__("length", sf); }));
var sym = Symbol(); var os = {}; os.__defineGetter__(sym, gf); p(os[sym]); p(Object.getOwnPropertySymbols(os).length);
p((1).__defineGetter__("a", gf)); p(Number.prototype.hasOwnProperty("a"));
p(t(function () { return "x".__defineGetter__("length", gf); }));
p(t(function () { return "x".__defineGetter__("0", gf); }));
p(t(function () { return "x".__defineGetter__("5", gf); }));
p(t(function () { return OP.__defineGetter__.call(undefined, key, 1); }));
p(log.length);
var cp = new Proxy(function () {}, {}); var o6 = {}; o6.__defineGetter__("a", cp);
p(Object.getOwnPropertyDescriptor(o6, "a").get === cp);
var o7 = {}; o7.__defineGetter__(1, gf); p(o7[1]);
"#,
        "TypeError,TypeError,TypeError,TypeError,TypeError,TypeError,0,RangeError,undefined,key,\
         true,undefined,true,true,k,true,false,true,undefined,true,true,true,TypeError,TypeError,TypeError,\
         configurable+enumerable+get:truetruetruefalse|configurable+enumerable+set:truetruefalsetrue,\
         TypeError,2,7,TypeError,TypeError,7,1,undefined,false,TypeError,TypeError,ok:undefined,TypeError,1,\
         true,7",
    );
}

/// `#sec-object.prototype.__lookupgetter__` and `__lookupsetter__`.
#[test]
fn lookup_accessor_against_its_clause() {
    expect_script(
        r#"
var log = [];
var key = { toString: function () { log.push("key"); return "a"; } };
var base = { get a() { return 1; }, set b(v) {} };
var child = Object.create(base);
var bd = Object.getOwnPropertyDescriptor(base, "a");
p(base.__lookupGetter__("a") === bd.get);
p(base.__lookupSetter__("a"));
p(child.__lookupGetter__("a") === bd.get);
p(base.__lookupSetter__("b") === Object.getOwnPropertyDescriptor(base, "b").set);
p(base.__lookupGetter__("b"));
Object.defineProperty(child, "a", { value: 1 });
p(child.__lookupGetter__("a"));
p(child.__lookupSetter__("a"));
var mid = Object.create(Object.create({ get c() { return 1; } }));
Object.defineProperty(mid, "c", { set: function (v) {} });
p(mid.__lookupGetter__("c"));
p(typeof mid.__lookupSetter__("c"));
p(t(function () { return OP.__lookupGetter__.call(undefined, key); }));
p(t(function () { return OP.__lookupSetter__.call(null, key); }));
p(log.length);
p(base.__lookupGetter__(key) === bd.get);
p(log.join());
p(t(function () { return base.__lookupGetter__({ toString: function () { throw new RangeError("x"); } }); }));
p((1).__lookupGetter__("a"));
Object.defineProperty(Number.prototype, "zz", { get: gf, configurable: true });
p((1).__lookupGetter__("zz") === gf);
delete Number.prototype.zz;
p(OP.__lookupGetter__.call(Object.create(null), "a"));
p(OP.__lookupGetter__.call({}, "__proto__") === D.get);
p(OP.__lookupSetter__.call({}, "__proto__") === D.set);
p(OP.__lookupGetter__.call({}));
var sy = Symbol(); var so = { get [sy]() { return 1; } };
p(typeof so.__lookupGetter__(sy));
p(typeof ({ get 0() { return 1; } }).__lookupGetter__(0));
p([].__lookupGetter__("length"));
var order = [];
var inner = new Proxy({}, {
  getOwnPropertyDescriptor: function (tg, k) { order.push("gopd-inner:" + k); return undefined; },
  getPrototypeOf: function () { order.push("gpo-inner"); return null; }
});
var outer = new Proxy({}, {
  getOwnPropertyDescriptor: function (tg, k) { order.push("gopd-outer:" + k); return undefined; },
  getPrototypeOf: function () { order.push("gpo-outer"); return inner; }
});
p(OP.__lookupGetter__.call(outer, "k"));
p(order.join());
var ap = new Proxy({}, { getOwnPropertyDescriptor: function () { return { get: gf, configurable: true }; } });
p(OP.__lookupGetter__.call(ap, "k") === gf);
p(OP.__lookupSetter__.call(ap, "k"));
var th = new Proxy({}, { getOwnPropertyDescriptor: function () { throw new RangeError("t"); } });
p(t(function () { return OP.__lookupGetter__.call(th, "k"); }));
var th2 = new Proxy({}, { getPrototypeOf: function () { throw new SyntaxError("t"); } });
p(t(function () { return OP.__lookupGetter__.call(th2, "k"); }));
var rv = Proxy.revocable({}, {}); rv.revoke();
p(t(function () { return OP.__lookupGetter__.call(rv.proxy, "k"); }));
p(t(function () { return OP.__lookupGetter__.call(Object.create(rv.proxy), "k"); }));
p(t(function () { return OP.__lookupSetter__.call(Object.create(rv.proxy), "k"); }));
"#,
        "true,undefined,true,true,undefined,undefined,undefined,undefined,function,TypeError,TypeError,0,\
         true,key,RangeError,undefined,true,undefined,true,true,undefined,function,function,undefined,\
         undefined,gopd-outer:k,gpo-outer,gopd-inner:k,gpo-inner,true,undefined,RangeError,SyntaxError,\
         TypeError,TypeError,TypeError",
    );
}

/// Whether the lane `slow` asks for the full count (`SWELL_FULL_COUNTS=1`).
fn full_counts() -> bool {
    std::env::var("SWELL_FULL_COUNTS").is_ok_and(|value| value == "1")
}

/// The levels of the chains of [`a_lookup_through_fresh_proxies_survives_collections`]: 50 in
/// the lane `slow` (`SWELL_FULL_COUNTS=1`), 10 in the gate. A walk that keeps only its first
/// levels fails the chain longer than what it keeps: 10 levels show a walk that keeps 5, 50
/// show one that keeps 10 or 30; with 50 the test took 3.8 s in the gate's collect mode, over
/// the 2 s of a test of that step.
fn proxy_levels() -> u32 {
    if full_counts() { 50 } else { 10 }
}

/// A walk through fresh Proxies that nothing else holds, each trap making garbage: with a
/// collection at every safe point (feature `collect-every-safe-point`) every level is still alive
/// when the walk reads its prototype after its [[GetOwnProperty]] trap ran. A level held by
/// nothing dies at the first safe point of its walk. The chains have [`proxy_levels`] levels.
#[test]
fn a_lookup_through_fresh_proxies_survives_collections() {
    let levels = proxy_levels();
    expect_script(
        &format!("var LEVELS = {levels};\n{PROXY_WALK}"),
        "function,undefined,undefined,function,true,undefined,function",
    );
}

/// The script of [`a_lookup_through_fresh_proxies_survives_collections`], after `var LEVELS`.
const PROXY_WALK: &str = r#"
function junk() { var j = []; for (var i = 0; i < 6; i++) j.push({ i: i, s: "x" + i, a: [i] }); return j.length; }
function make(n) {
  return new Proxy({}, {
    getOwnPropertyDescriptor: function (tg, k) { junk(); return undefined; },
    getPrototypeOf: function () { junk(); return n > 0 ? make(n - 1) : { get k() { return 1; } }; }
  });
}
p(typeof OP.__lookupGetter__.call(make(LEVELS), "k"));
p(typeof OP.__lookupSetter__.call(make(LEVELS), "k"));
function make2(n) {
  return new Proxy({}, {
    getOwnPropertyDescriptor: function (tg, k) { junk(); return undefined; },
    getPrototypeOf: function () { junk(); return n > 0 ? make2(n - 1) : null; }
  });
}
p(OP.__lookupGetter__.call(make2(LEVELS), "k"));
p(typeof (1).__lookupGetter__({ toString: function () { junk(); return "__proto__"; } }));
Object.defineProperty(Number.prototype, "zz", { get: gf, configurable: true });
p((1).__lookupGetter__({ toString: function () { junk(); return "zz"; } }) === gf);
p((1).__defineGetter__({ toString: function () { junk(); return "q"; } }, function () { junk(); }));
var pd = new Proxy({}, { defineProperty: function (tg, k, d) { junk(); return Reflect.defineProperty(tg, k, d); } });
pd.__defineSetter__({ toString: function () { junk(); return "w"; } }, function () { junk(); });
p(typeof Object.getOwnPropertyDescriptor(pd, "w").set);
"#;

/// An endless chain ends in the step budget, never in a hang.
#[test]
fn an_endless_proxy_chain_ends_in_the_step_budget() {
    for source in [
        r#"var self = new Proxy({}, { getPrototypeOf: function () { return self; } });
           Object.prototype.__lookupGetter__.call(self, "k");"#,
        r#"function mk() { return new Proxy({}, { getPrototypeOf: mk }); }
           Object.prototype.__lookupSetter__.call(mk(), "k");"#,
        r#"var self = new Proxy({}, { getOwnPropertyDescriptor: function () { return undefined; },
                                      getPrototypeOf: function () { return self; } });
           Object.prototype.__lookupSetter__.call(self, "k");"#,
    ] {
        let mut limits = limits();
        limits.steps_per_entry = 3_000;
        limits.memory_bytes = 8 * 1024 * 1024;
        assert_eq!(
            support::script::run(limits, source),
            support::script::Outcome::Terminated(Termination::StepBudget),
            "{source}"
        );
    }
}

/// An endless chain whose traps keep what they make ends in the memory budget.
#[test]
fn an_endless_proxy_chain_that_grows_ends_in_the_memory_budget() {
    let source = r#"var hold = [];
           function mk() { hold.push("x".repeat(200000)); return new Proxy({}, { getPrototypeOf: mk }); }
           Object.prototype.__lookupGetter__.call(mk(), "k");"#;
    let mut limits = limits();
    limits.steps_per_entry = 1_000_000_000;
    limits.memory_bytes = 8 * 1024 * 1024;
    assert_eq!(
        support::script::run(limits, source),
        support::script::Outcome::Terminated(Termination::MemoryBudget)
    );
}

/// Object literals, JSON and `Object.assign` with the accessor in the realm, and a realm whose
/// `Object.prototype.__proto__` was deleted or replaced.
#[test]
fn literals_json_and_assign_with_the_accessor() {
    expect_script(
        r#"
var pp = {};
var lit = { __proto__: pp }; p(Object.getPrototypeOf(lit) === pp); p(lit.hasOwnProperty("__proto__"));
var lit2 = { "__proto__": pp }; p(Object.getPrototypeOf(lit2) === pp);
var lit3 = { ["__proto__"]: pp }; p(Object.getPrototypeOf(lit3) === OP); p(lit3.hasOwnProperty("__proto__"));
(function () { var __proto__ = pp; var lit4 = { __proto__ }; p(Object.getPrototypeOf(lit4) === OP); p(lit4.hasOwnProperty("__proto__")); })();
var j = JSON.parse('{"__proto__": 1}');
p(Object.getPrototypeOf(j) === OP); p(j.hasOwnProperty("__proto__")); p(j.__proto__);
var as = Object.assign({}, JSON.parse('{"__proto__": {"x": 1}}'));
p(as.x); p(as.hasOwnProperty("__proto__"));
var sp = { ...JSON.parse('{"__proto__": {"x": 1}}') };
p(sp.x); p(sp.hasOwnProperty("__proto__"));
delete OP.__proto__;
var lit5 = { __proto__: pp }; p(Object.getPrototypeOf(lit5) === pp);
var z = {}; z.__proto__ = pp; p(Object.getPrototypeOf(z) === OP); p(z.hasOwnProperty("__proto__"));
Object.defineProperty(OP, "__proto__", { get: function () { return 5; }, configurable: true });
var lit6 = { __proto__: pp }; p(Object.getPrototypeOf(lit6) === pp);
var lit7 = { __proto__: 5 }; p(Object.getPrototypeOf(lit7) === OP);
"#,
        "true,false,true,true,true,true,true,true,true,1,1,false,undefined,true,true,true,true,true,true",
    );
}

/// The getter of another realm wraps a primitive in the Number.prototype of its own realm.
#[test]
fn the_getter_of_another_realm_uses_its_own_realm() {
    let mut agent = agent().unwrap();
    let first = realm(&mut agent);
    let second = realm(&mut agent);
    let take =
        |agent: &mut Agent<TestHost>, realm: &Realm, source: &str| match support::script::eval(
            agent, realm, source,
        ) {
            swell::Outcome::Normal(root) => root,
            other => panic!("{other:?}"),
        };
    let getter = take(
        &mut agent,
        &second,
        r#"Object.getOwnPropertyDescriptor(Object.prototype, "__proto__").get"#,
    );
    let other_number_prototype = take(&mut agent, &second, "Number.prototype");
    let own_number_prototype = take(&mut agent, &first, "Number.prototype");
    let (answer, other, own) = agent
        .with_cx(&first, |cx| {
            let function = cx.get(&getter).unwrap();
            let answer = cx.call(function, Value::Number(1.0), &[]).unwrap().unwrap();
            (
                answer,
                cx.get(&other_number_prototype).unwrap(),
                cx.get(&own_number_prototype).unwrap(),
            )
        })
        .unwrap();
    assert_eq!(answer, other, "the getter of the second realm");
    assert_ne!(answer, own);
}

/// The smallest walk through a fresh Proxy that only the walk holds: the `getPrototypeOf` trap of
/// the first level answers a new Proxy whose `getOwnPropertyDescriptor` trap makes garbage; the
/// walk then asks that Proxy for its prototype.
#[test]
fn a_fresh_proxy_level_survives_its_own_get_own_property_trap() {
    expect_script(
        r#"
function junk() { var j = []; for (var i = 0; i < 6; i++) j.push({ i: i, s: "x" + i, a: [i] }); return j.length; }
var A = new Proxy({}, { getPrototypeOf: function () {
  return new Proxy({}, { getOwnPropertyDescriptor: function () { junk(); return undefined; } });
} });
p(OP.__lookupGetter__.call(A, "k"));
"#,
        "undefined",
    );
}

/// The same with an ordinary fresh object between: the walk holds only the object, and the
/// object holds the Proxy whose trap makes garbage.
#[test]
fn a_proxy_held_only_by_a_fresh_object_survives_its_trap() {
    expect_script(
        r#"
function junk() { var j = []; for (var i = 0; i < 6; i++) j.push({ i: i, s: "x" + i, a: [i] }); return j.length; }
var A = new Proxy({}, { getPrototypeOf: function () {
  return Object.create(new Proxy({}, { getOwnPropertyDescriptor: function () { junk(); return undefined; } }));
} });
p(OP.__lookupGetter__.call(A, "k"));
"#,
        "undefined",
    );
}

/// A primitive this value: the wrapper ToObject makes is held by the walk only, while the key's
/// `toString` makes garbage.
#[test]
fn a_wrapper_survives_the_key_conversion_of_a_lookup() {
    expect_script(
        r#"
function junk() { var j = []; for (var i = 0; i < 6; i++) j.push({ i: i, s: "x" + i, a: [i] }); return j.length; }
p(typeof (1).__lookupGetter__({ toString: function () { junk(); return "__proto__"; } }));
"#,
        "function",
    );
}

/// A primitive this value of `__defineGetter__`: the wrapper is held by the call only, while the
/// key's `toString` makes garbage; the call then defines on the wrapper.
#[test]
fn a_wrapper_survives_the_key_conversion_of_a_define() {
    expect_script(
        r#"
function junk() { var j = []; for (var i = 0; i < 6; i++) j.push({ i: i, s: "x" + i, a: [i] }); return j.length; }
p((1).__defineGetter__({ toString: function () { junk(); return "q"; } }, function () { junk(); }));
p("x".__defineSetter__({ toString: function () { junk(); return "9"; } }, function () { junk(); }));
"#,
        "undefined,undefined",
    );
}

/// A Proxy receiver of `__defineSetter__` whose trap makes garbage, with a key whose `toString`
/// makes garbage first.
#[test]
fn a_define_through_a_proxy_survives_collections() {
    expect_script(
        r#"
function junk() { var j = []; for (var i = 0; i < 6; i++) j.push({ i: i, s: "x" + i, a: [i] }); return j.length; }
var pd = new Proxy({}, { defineProperty: function (tg, k, d) { junk(); return Reflect.defineProperty(tg, k, d); } });
pd.__defineSetter__({ toString: function () { junk(); return "w"; } }, function () { junk(); });
p(typeof Object.getOwnPropertyDescriptor(pd, "w").set);
"#,
        "function",
    );
}
