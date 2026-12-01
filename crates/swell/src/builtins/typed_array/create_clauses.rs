//! Cases over the helpers of `create.rs` that only unit tests call, against the clauses of the
//! pinned draft (`#sec-validatetypedarray`, `#sec-typedarraycreatefromconstructor`,
//! `#sec-typedarrayspeciescreate`, `#sec-typedarray-create-same-type`, `#sec-getvaluefrombuffer`,
//! `#sec-setvalueinbuffer`, `#sec-numerictorawbytes`, `#sec-rawbytestonumeric`).

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use swell_num::bigint::BigInt;
use swell_num::element::ElementType;

use crate::host::agent::Agent;
use crate::host::hooks::test_host::{NoHooks, agent_with_realm, enter};
use crate::host::outcome::Completion;
use crate::host::{Abrupt, ErrorKind, Outcome, Parsed, Source, Termination};
use crate::realm::intrinsics::Intrinsic;
use crate::value::{ObjectRef, Realm, Value};

/// 2^`exponent` for an exponent of the normal range (-1022 to 1023), built from the bits of its
/// biased exponent: exact, and no float function (`powi` is of unspecified precision).
const fn two_to(exponent: i32) -> f64 {
    assert!(exponent >= -1022 && exponent <= 1023);
    f64::from_bits(((exponent + 1023) as u64) << 52)
}

/// The value of the script `source`, kept; the entry is made again afterwards.
fn js(agent: &mut Agent<NoHooks>, realm: &Realm, source: &str) -> Value {
    let Parsed::Parsed(script) = agent
        .parse_script(realm, Source::Utf8(source), None)
        .unwrap()
    else {
        panic!("{source} did not parse");
    };
    let Outcome::Normal(root) = agent.evaluate_script(&script).unwrap() else {
        panic!("{source} did not answer normally");
    };
    let value = agent.heap.roots.get(&root).unwrap();
    agent.keep(value);
    enter(agent, realm);
    value
}

/// The object a script answers.
fn object(agent: &mut Agent<NoHooks>, realm: &Realm, source: &str) -> ObjectRef {
    match js(agent, realm, source) {
        Value::Object(object) => object,
        other => panic!("{source} answered {other:?}"),
    }
}

/// Whether `answer` is a throw of an error of `kind`.
fn throws<T: core::fmt::Debug>(
    agent: &mut Agent<NoHooks>,
    answer: Completion<T>,
    kind: ErrorKind,
) -> bool {
    let Err(Abrupt::Throw(Value::Object(error))) = answer else {
        return false;
    };
    let expected = agent
        .current_intrinsic(Intrinsic::ErrorPrototype(kind))
        .unwrap();
    agent.get_prototype_of(error).unwrap() == Some(expected)
}

/// ValidateTypedArray: a non-object, an object that is no TypedArray, a detached buffer, an
/// out-of-bounds array; a length-tracking array at an offset equal to the buffer's length is in
/// bounds, with length 0.
#[test]
fn validate_typed_array_follows_its_clauses() {
    let (mut agent, realm) = agent_with_realm();
    enter(&mut agent, &realm);
    for source in [
        "({})",
        "[]",
        "new ArrayBuffer(8)",
        "new Proxy(new Uint8Array(4), {})",
        "Object.create(new Uint8Array(4))",
        "Uint8Array",
        "Uint8Array.prototype",
        "Object.getPrototypeOf(Uint8Array).prototype",
    ] {
        let value = js(&mut agent, &realm, source);
        let answer = agent.validate_typed_array(value);
        assert!(throws(&mut agent, answer, ErrorKind::TypeError), "{source}");
    }
    for value in [
        Value::Undefined,
        Value::Null,
        Value::Number(1.0),
        Value::Boolean(true),
    ] {
        let answer = agent.validate_typed_array(value);
        assert!(
            throws(&mut agent, answer, ErrorKind::TypeError),
            "{value:?}"
        );
    }
    let detached = js(
        &mut agent,
        &realm,
        "var d = new Uint8Array(4); d.buffer.transfer(); d",
    );
    let answer = agent.validate_typed_array(detached);
    assert!(throws(&mut agent, answer, ErrorKind::TypeError));

    js(
        &mut agent,
        &realm,
        "var rab = new ArrayBuffer(8, { maxByteLength: 16 });
         var fixed = new Uint8Array(rab, 4, 4);
         var tracking = new Uint8Array(rab, 8);
         var tracking2 = new Uint16Array(rab, 2);
         'ok'",
    );
    let fixed = js(&mut agent, &realm, "fixed");
    let tracking = js(&mut agent, &realm, "tracking");
    let tracking2 = js(&mut agent, &realm, "tracking2");
    let witness = agent.validate_typed_array(fixed).unwrap();
    assert_eq!((witness.length(), witness.byte_length()), (4, 4));
    // The array at the end of the buffer: in bounds, length 0.
    let witness = agent.validate_typed_array(tracking).unwrap();
    assert!(!witness.is_out_of_bounds());
    assert_eq!((witness.length(), witness.byte_length()), (0, 0));
    let witness = agent.validate_typed_array(tracking2).unwrap();
    assert_eq!((witness.length(), witness.byte_length()), (3, 6));
    // The buffer shrinks below the fixed array's end: out of bounds; at its end: in bounds.
    js(&mut agent, &realm, "rab.resize(7); 0");
    let answer = agent.validate_typed_array(fixed);
    assert!(throws(&mut agent, answer, ErrorKind::TypeError));
    js(&mut agent, &realm, "rab.resize(8); 0");
    assert!(agent.validate_typed_array(fixed).is_ok());
    // Below the offset of the tracking array: out of bounds; the other still in bounds.
    js(&mut agent, &realm, "rab.resize(7); 0");
    let answer = agent.validate_typed_array(tracking);
    assert!(throws(&mut agent, answer, ErrorKind::TypeError));
    let witness = agent.validate_typed_array(tracking2).unwrap();
    // (7 - 2) / 2, rounded down; the byte length is a multiple of the element size.
    assert_eq!((witness.length(), witness.byte_length()), (2, 4));
    js(&mut agent, &realm, "rab.resize(8); 0");
    let witness = agent.validate_typed_array(tracking).unwrap();
    assert_eq!(witness.length(), 0);
}

/// TypedArrayCreateFromConstructor and TypedArraySpeciesCreate: what the constructor answers, the
/// length check of a single Number argument, the content type check of species create only, the
/// species getter and the `constructor` property.
#[test]
fn create_from_constructor_and_species_create_follow_their_clauses() {
    let (mut agent, realm) = agent_with_realm();
    enter(&mut agent, &realm);
    js(
        &mut agent,
        &realm,
        "function NonTA() { return {}; }
         function Oob(n) { var b = new ArrayBuffer(8, { maxByteLength: 8 }); var t = new Uint8Array(b, 4, 4); b.resize(5); return t; }
         function Short(n) { return new Uint8Array(Math.max(0, n - 1)); }
         function Exact(n) { return new Uint8Array(n); }
         function Long(n) { return new Uint8Array(n + 5); }
         function Big(n) { return new BigInt64Array(n); }
         function Detached(n) { var t = new Uint8Array(4); t.buffer.transfer(); return t; }
         function Primitive(n) { return 5; }
         var ex = new Uint8Array(8);
         'ok'",
    );
    let ctor = |agent: &mut Agent<NoHooks>, name: &str| object(agent, &realm, name);
    let non_ta = ctor(&mut agent, "NonTA");
    let oob = ctor(&mut agent, "Oob");
    let short = ctor(&mut agent, "Short");
    let exact = ctor(&mut agent, "Exact");
    let long = ctor(&mut agent, "Long");
    let big = ctor(&mut agent, "Big");
    let detached = ctor(&mut agent, "Detached");
    let four = Value::Number(4.0);
    for (name, constructor) in [
        ("not a typed array", non_ta),
        ("out of bounds", oob),
        ("detached", detached),
    ] {
        let answer = agent.typed_array_create_from_constructor(constructor, &[four]);
        assert!(throws(&mut agent, answer, ErrorKind::TypeError), "{name}");
        let answer = agent.typed_array_create_from_constructor(constructor, &[]);
        assert!(
            throws(&mut agent, answer, ErrorKind::TypeError),
            "{name}, no argument"
        );
    }
    // A single Number argument: shorter is a TypeError, as long and longer are accepted.
    let answer = agent.typed_array_create_from_constructor(short, &[four]);
    assert!(throws(&mut agent, answer, ErrorKind::TypeError), "shorter");
    for constructor in [exact, long] {
        let made = agent
            .typed_array_create_from_constructor(constructor, &[four])
            .unwrap();
        agent.keep(Value::Object(made));
    }
    // Zero length asked: an array of length 0 is as long as the length.
    assert!(
        agent
            .typed_array_create_from_constructor(short, &[Value::Number(0.0)])
            .is_ok()
    );
    // A single argument that is not a Number, and two arguments: no length check.
    let text = js(&mut agent, &realm, "'4'");
    for args in [
        vec![text],
        vec![four, four],
        vec![Value::Undefined],
        vec![Value::Boolean(true)],
        vec![],
    ] {
        assert!(
            agent
                .typed_array_create_from_constructor(short, &args)
                .is_ok(),
            "{args:?}"
        );
    }
    // A constructor of the other content type is no error of the create function.
    assert!(
        agent
            .typed_array_create_from_constructor(big, &[four])
            .is_ok()
    );
    // A constructor that answers a primitive: `new` answers the object it makes, so this is fine
    // for the constructor and not a typed array.
    let primitive = ctor(&mut agent, "Primitive");
    let answer = agent.typed_array_create_from_constructor(primitive, &[four]);
    assert!(
        throws(&mut agent, answer, ErrorKind::TypeError),
        "primitive answer"
    );

    // Species create.
    let exemplar = object(&mut agent, &realm, "ex");
    let set_species = |agent: &mut Agent<NoHooks>, species: &str| {
        js(
            agent,
            &realm,
            &format!(
                "Object.defineProperty(ex, 'constructor', {{ value: {{ get [Symbol.species]() {species} }}, configurable: true }}); 0"
            ),
        );
    };
    // The species constructor makes a Uint8Array of the asked length.
    set_species(&mut agent, "{ return Exact; }");
    let made = agent.typed_array_species_create(exemplar, &[four]).unwrap();
    agent.keep(Value::Object(made));
    assert_eq!(
        agent.typed_array_record(made).unwrap().array_length,
        Some(4)
    );
    // The content type check belongs to species create.
    set_species(&mut agent, "{ return Big; }");
    let answer = agent.typed_array_species_create(exemplar, &[four]);
    assert!(
        throws(&mut agent, answer, ErrorKind::TypeError),
        "content type"
    );
    js(
        &mut agent,
        &realm,
        "Object.defineProperty(bigs0 = new BigInt64Array(4), 'constructor', { value: { get [Symbol.species]() { return Exact; } }, configurable: true }); 0",
    );
    let bigs = object(&mut agent, &realm, "bigs0");
    let answer = agent.typed_array_species_create(bigs, &[four]);
    assert!(
        throws(&mut agent, answer, ErrorKind::TypeError),
        "content type the other way"
    );
    // The species getter throws, answers undefined or null (the default constructor), or
    // answers a non-constructor.
    set_species(&mut agent, "{ throw new RangeError('species'); }");
    let answer = agent.typed_array_species_create(exemplar, &[four]);
    assert!(
        throws(&mut agent, answer, ErrorKind::RangeError),
        "throwing getter"
    );
    for species in ["{ return undefined; }", "{ return null; }"] {
        set_species(&mut agent, species);
        let made = agent.typed_array_species_create(exemplar, &[four]).unwrap();
        agent.keep(Value::Object(made));
        let record = agent.typed_array_record(made).unwrap();
        assert_eq!(
            (record.element, record.array_length),
            (ElementType::Uint8, Some(4)),
            "{species}"
        );
    }
    for species in [
        "{ return {}; }",
        "{ return 5; }",
        "{ return () => 1; }",
        "{ return 'x'; }",
    ] {
        set_species(&mut agent, species);
        let answer = agent.typed_array_species_create(exemplar, &[four]);
        assert!(
            throws(&mut agent, answer, ErrorKind::TypeError),
            "{species}"
        );
    }
    // `constructor` undefined: the default constructor of the exemplar's type; a non-object
    // (null included) is a TypeError.
    js(
        &mut agent,
        &realm,
        "Object.defineProperty(ex, 'constructor', { value: undefined, configurable: true }); 0",
    );
    let made = agent.typed_array_species_create(exemplar, &[four]).unwrap();
    agent.keep(Value::Object(made));
    assert_eq!(
        agent.typed_array_record(made).unwrap().element,
        ElementType::Uint8
    );
    for constructor in ["null", "5", "'s'", "true", "Symbol()"] {
        js(
            &mut agent,
            &realm,
            &format!(
                "Object.defineProperty(ex, 'constructor', {{ value: {constructor}, configurable: true }}); 0"
            ),
        );
        let answer = agent.typed_array_species_create(exemplar, &[four]);
        assert!(
            throws(&mut agent, answer, ErrorKind::TypeError),
            "constructor {constructor}"
        );
    }
    // A species constructor that detaches the exemplar: the result is still accepted (the
    // clause reads no bound of the exemplar after the construction).
    js(
        &mut agent,
        &realm,
        "var ex2 = new Uint8Array(8);
         Object.defineProperty(ex2, 'constructor', { value: { get [Symbol.species]() {
           return function (n) { ex2.buffer.transfer(); return new Uint8Array(n); }; } }, configurable: true }); 0",
    );
    let ex2 = object(&mut agent, &realm, "ex2");
    let made = agent.typed_array_species_create(ex2, &[four]).unwrap();
    agent.keep(Value::Object(made));
    assert_eq!(
        agent.typed_array_record(made).unwrap().array_length,
        Some(4)
    );
}

/// TypedArrayCreateSameType: the intrinsic constructor of the exemplar's type of the current realm,
/// never `exemplar.constructor`, a replaced global or a species.
#[test]
fn create_same_type_uses_the_intrinsic_of_the_current_realm() {
    let (mut agent, realm) = agent_with_realm();
    enter(&mut agent, &realm);
    js(
        &mut agent,
        &realm,
        "var ex = new Int16Array(3);
         Object.defineProperty(ex, 'constructor', { value: Float64Array, configurable: true });
         Object.defineProperty(Int16Array, Symbol.species, { value: Float64Array, configurable: true });
         var Int16Array_saved = Int16Array;
         globalThis.Int16Array = function () { throw 1; };
         'ok'",
    );
    let exemplar = object(&mut agent, &realm, "ex");
    let same = agent.typed_array_create_same_type(exemplar, 5).unwrap();
    agent.keep(Value::Object(same));
    let record = agent.typed_array_record(same).unwrap();
    assert_eq!(
        (record.element, record.array_length),
        (ElementType::Int16, Some(5))
    );
    let intrinsic = agent
        .current_intrinsic(Intrinsic::TypedArrayConstructorPrototype(
            ElementType::Int16,
        ))
        .unwrap();
    assert_eq!(agent.get_prototype_of(same).unwrap(), Some(intrinsic));
    // A length of 0 and a length that the budget refuses.
    let empty = agent.typed_array_create_same_type(exemplar, 0).unwrap();
    agent.keep(Value::Object(empty));
    let answer = agent.typed_array_create_same_type(exemplar, 1 << 40);
    assert!(throws(&mut agent, answer, ErrorKind::RangeError));

    // Another realm: the intrinsic of the current realm builds the result.
    let other = crate::host::hooks::test_host::new_realm(&mut agent);
    enter(&mut agent, &realm);
    let in_a = object(&mut agent, &realm, "new Uint8Array(2)");
    enter(&mut agent, &other);
    let made = agent.typed_array_create_same_type(in_a, 3).unwrap();
    agent.keep(Value::Object(made));
    let proto_b = agent
        .current_intrinsic(Intrinsic::TypedArrayConstructorPrototype(
            ElementType::Uint8,
        ))
        .unwrap();
    assert_eq!(agent.get_prototype_of(made).unwrap(), Some(proto_b));
    enter(&mut agent, &realm);
    let proto_a = agent
        .current_intrinsic(Intrinsic::TypedArrayConstructorPrototype(
            ElementType::Uint8,
        ))
        .unwrap();
    assert_ne!(proto_a, proto_b);
}

/// A fresh buffer of `length` bytes, kept.
fn buffer(agent: &mut Agent<NoHooks>, length: u64) -> ObjectRef {
    let constructor = agent.current_intrinsic(Intrinsic::ArrayBuffer).unwrap();
    let buffer = agent
        .allocate_array_buffer(constructor, length, None)
        .unwrap();
    agent.keep(Value::Object(buffer));
    buffer
}

/// The bytes of `buffer` from `at`, `len` of them.
fn bytes(agent: &Agent<NoHooks>, buffer: ObjectRef, at: usize, len: usize) -> Vec<u8> {
    agent.read_bytes(buffer, at, len).unwrap().to_vec()
}

/// The Number of `value`.
fn number(value: Value) -> f64 {
    match value {
        Value::Number(number) => number,
        other => panic!("{other:?} is no Number"),
    }
}

/// SetValueInBuffer then GetValueFromBuffer for each type and each byte order: the bytes written
/// by hand and the value read back (NumericToRawBytes, RawBytesToNumeric).
#[test]
fn values_of_the_buffer_in_both_byte_orders() {
    let (mut agent, realm) = agent_with_realm();
    enter(&mut agent, &realm);
    let _ = &realm;
    let buf = buffer(&mut agent, 16);
    // (type, value written, bytes in little-endian order, value read back)
    let nan = f64::NAN;
    let cases: &[(ElementType, f64, &[u8], f64)] = &[
        (ElementType::Int8, -1.0, &[0xff], -1.0),
        (ElementType::Int8, 128.0, &[0x80], -128.0),
        (ElementType::Int8, 2_147_483_648.0, &[0x00], 0.0),
        (ElementType::Int8, nan, &[0], 0.0),
        (ElementType::Uint8, 256.0, &[0], 0.0),
        (ElementType::Uint8, -1.0, &[0xff], 255.0),
        (ElementType::Uint8, f64::INFINITY, &[0], 0.0),
        (ElementType::Uint8, f64::NEG_INFINITY, &[0], 0.0),
        (ElementType::Uint8, -0.0, &[0], 0.0),
        (ElementType::Uint8, 4_294_967_296.0, &[0], 0.0),
        (ElementType::Uint8, 9_007_199_254_740_992.0, &[0], 0.0),
        (ElementType::Uint8, 255.9, &[255], 255.0),
        (ElementType::Uint8, -0.9, &[0], 0.0),
        (ElementType::Uint8Clamped, 0.5, &[0], 0.0),
        (ElementType::Uint8Clamped, 1.5, &[2], 2.0),
        (ElementType::Uint8Clamped, 2.5, &[2], 2.0),
        (ElementType::Uint8Clamped, 254.5, &[254], 254.0),
        (ElementType::Uint8Clamped, 255.5, &[255], 255.0),
        (ElementType::Uint8Clamped, nan, &[0], 0.0),
        (ElementType::Uint8Clamped, -0.5, &[0], 0.0),
        (ElementType::Uint8Clamped, f64::INFINITY, &[255], 255.0),
        (ElementType::Uint8Clamped, f64::NEG_INFINITY, &[0], 0.0),
        (ElementType::Uint8Clamped, 0.5000000000000001, &[1], 1.0),
        (ElementType::Int16, 32768.0, &[0x00, 0x80], -32768.0),
        (ElementType::Int16, -1.0, &[0xff, 0xff], -1.0),
        (ElementType::Uint16, 65537.0, &[1, 0], 1.0),
        (ElementType::Uint16, -1.0, &[0xff, 0xff], 65535.0),
        (
            ElementType::Int32,
            2_147_483_648.0,
            &[0, 0, 0, 0x80],
            -2_147_483_648.0,
        ),
        (ElementType::Int32, 4_294_967_296.0, &[0, 0, 0, 0], 0.0),
        (
            ElementType::Int32,
            9_007_199_254_740_994.0,
            &[2, 0, 0, 0],
            2.0,
        ),
        (ElementType::Int32, -1.0, &[0xff; 4], -1.0),
        (ElementType::Int32, nan, &[0; 4], 0.0),
        (ElementType::Int32, f64::INFINITY, &[0; 4], 0.0),
        (ElementType::Int32, -0.0, &[0; 4], 0.0),
        (ElementType::Uint32, -1.0, &[0xff; 4], 4_294_967_295.0),
        (ElementType::Uint32, 4_294_967_297.0, &[1, 0, 0, 0], 1.0),
        (
            ElementType::Uint32,
            2_147_483_648.0,
            &[0, 0, 0, 0x80],
            2_147_483_648.0,
        ),
        (ElementType::Float32, 1.5, &[0, 0, 0xc0, 0x3f], 1.5),
        (
            ElementType::Float32,
            16_777_217.0,
            &[0, 0, 0x80, 0x4b],
            16_777_216.0,
        ),
        // A tie to even, and a value above the tie by less than a float32 can see.
        (
            ElementType::Float32,
            1.0 + two_to(-24),
            &[0, 0, 0x80, 0x3f],
            1.0,
        ),
        (
            ElementType::Float32,
            1.0 + two_to(-24) + two_to(-50),
            &[1, 0, 0x80, 0x3f],
            1.000_000_119_209_289_6,
        ),
        (
            ElementType::Float32,
            1e300,
            &[0, 0, 0x80, 0x7f],
            f64::INFINITY,
        ),
        (ElementType::Float32, -0.0, &[0, 0, 0, 0x80], -0.0),
        (ElementType::Float32, nan, &[0, 0, 0xc0, 0x7f], nan),
        (ElementType::Float32, 1e-46, &[0, 0, 0, 0], 0.0),
        (
            ElementType::Float64,
            1.5,
            &[0, 0, 0, 0, 0, 0, 0xf8, 0x3f],
            1.5,
        ),
        (
            ElementType::Float64,
            nan,
            &[0, 0, 0, 0, 0, 0, 0xf8, 0x7f],
            nan,
        ),
        (
            ElementType::Float64,
            -0.0,
            &[0, 0, 0, 0, 0, 0, 0, 0x80],
            -0.0,
        ),
        (ElementType::Float16, 1.5, &[0x00, 0x3e], 1.5),
        (ElementType::Float16, 65504.0, &[0xff, 0x7b], 65504.0),
        (ElementType::Float16, 65519.0, &[0xff, 0x7b], 65504.0),
        (ElementType::Float16, 65520.0, &[0x00, 0x7c], f64::INFINITY),
        (ElementType::Float16, 1e10, &[0x00, 0x7c], f64::INFINITY),
        (
            ElementType::Float16,
            f64::NEG_INFINITY,
            &[0x00, 0xfc],
            f64::NEG_INFINITY,
        ),
        (ElementType::Float16, -0.0, &[0x00, 0x80], -0.0),
        (ElementType::Float16, nan, &[0x00, 0x7e], nan),
        // Subnormals: 2^-24 is the least, 2^-14 the least normal.
        (
            ElementType::Float16,
            two_to(-24),
            &[0x01, 0x00],
            two_to(-24),
        ),
        (ElementType::Float16, two_to(-25), &[0x00, 0x00], 0.0),
        (
            ElementType::Float16,
            two_to(-25) + two_to(-60),
            &[0x01, 0x00],
            two_to(-24),
        ),
        (
            ElementType::Float16,
            3.0 * two_to(-25),
            &[0x02, 0x00],
            two_to(-23),
        ),
        (
            ElementType::Float16,
            1023.0 * two_to(-24),
            &[0xff, 0x03],
            1023.0 * two_to(-24),
        ),
        (
            ElementType::Float16,
            two_to(-14),
            &[0x00, 0x04],
            two_to(-14),
        ),
        (
            ElementType::Float16,
            1023.5 * two_to(-24),
            &[0x00, 0x04],
            two_to(-14),
        ),
        // Ties at the half precision: to even, and above a tie by less than a float32 sees.
        (ElementType::Float16, 1.0 + two_to(-11), &[0x00, 0x3c], 1.0),
        (
            ElementType::Float16,
            1.0 + 3.0 * two_to(-11),
            &[0x02, 0x3c],
            1.0 + two_to(-9),
        ),
        (
            ElementType::Float16,
            1.0 + two_to(-11) + two_to(-40),
            &[0x01, 0x3c],
            1.0 + two_to(-10),
        ),
        (
            ElementType::Float16,
            1.0 + two_to(-11) - two_to(-40),
            &[0x00, 0x3c],
            1.0,
        ),
        (
            ElementType::Float16,
            0.1,
            &[0x66, 0x2e],
            0.099_975_585_937_5,
        ),
    ];
    let same = |a: f64, b: f64| a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan());
    for &(element, written, little, read) in cases {
        let size = element.size();
        for little_endian in [true, false] {
            agent.write_bytes(buf, 0, &[0xaa; 16]);
            agent
                .set_value_in_buffer(buf, 4, element, Value::Number(written), little_endian)
                .unwrap();
            let mut expected = little.to_vec();
            if !little_endian {
                expected.reverse();
            }
            assert_eq!(
                bytes(&agent, buf, 4, size),
                expected,
                "{element:?} {written:?} little_endian {little_endian}"
            );
            assert_eq!(
                bytes(&agent, buf, 0, 4),
                [0xaa; 4],
                "wrote before the index"
            );
            assert_eq!(
                bytes(&agent, buf, 4 + size, 4),
                [0xaa; 4],
                "wrote past the element"
            );
            let value = number(
                agent
                    .get_value_from_buffer(buf, 4, element, little_endian)
                    .unwrap(),
            );
            assert!(
                same(value, read),
                "{element:?} {written:?} read back {value:?}, {read:?} expected"
            );
        }
        // Bytes written by hand read the same value in each order.
        agent.write_bytes(buf, 6, little);
        let value = number(agent.get_value_from_buffer(buf, 6, element, true).unwrap());
        let mut reversed = little.to_vec();
        reversed.reverse();
        agent.write_bytes(buf, 6, &reversed);
        let again = number(agent.get_value_from_buffer(buf, 6, element, false).unwrap());
        assert!(same(value, again), "{element:?} {little:?}");
    }
    // Every NaN pattern of a float type reads as a NaN.
    for (element, pattern) in [
        (ElementType::Float32, vec![0x01, 0x00, 0x80, 0x7f]),
        (ElementType::Float32, vec![0xff, 0xff, 0xff, 0xff]),
        (ElementType::Float64, vec![1, 0, 0, 0, 0, 0, 0xf0, 0x7f]),
        (ElementType::Float16, vec![0x01, 0x7c]),
        (ElementType::Float16, vec![0xff, 0xff]),
    ] {
        agent.write_bytes(buf, 0, &pattern);
        let value = number(agent.get_value_from_buffer(buf, 0, element, true).unwrap());
        assert!(value.is_nan(), "{element:?} {pattern:?}");
    }
}

/// The BigInt types: the 64 bits of a value modulo 2^64, in both byte orders.
#[test]
fn bigint_values_of_the_buffer() {
    let (mut agent, realm) = agent_with_realm();
    enter(&mut agent, &realm);
    let buf = buffer(&mut agent, 16);
    let one = BigInt::from_u64(1).unwrap();
    let _ = one;
    let value = js(
        &mut agent,
        &realm,
        "[-1n, 2n ** 63n, 2n ** 64n, 2n ** 64n - 1n, 0n, -(2n ** 63n), -(2n ** 64n), -(2n ** 64n) - 1n, 2n ** 64n + 5n, 2n ** 200n + 7n, -(2n ** 200n) - 7n]",
    );
    let Value::Object(list) = value else { panic!() };
    // The bytes of each value modulo 2^64, little-endian.
    let expected: [[u8; 8]; 11] = [
        [0xff; 8],
        [0, 0, 0, 0, 0, 0, 0, 0x80],
        [0; 8],
        [0xff; 8],
        [0; 8],
        [0, 0, 0, 0, 0, 0, 0, 0x80],
        [0; 8],
        [0xff; 8],
        [5, 0, 0, 0, 0, 0, 0, 0],
        [7, 0, 0, 0, 0, 0, 0, 0],
        [0xf9, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
    ];
    for (index, expected) in expected.iter().enumerate() {
        let key = agent.index_key(index as f64).unwrap();
        let element = agent.get(list, key).unwrap();
        for element_type in [ElementType::BigInt64, ElementType::BigUint64] {
            for little_endian in [true, false] {
                agent.write_bytes(buf, 0, &[0x55; 16]);
                agent
                    .set_value_in_buffer(buf, 8, element_type, element, little_endian)
                    .unwrap();
                let mut want = expected.to_vec();
                if !little_endian {
                    want.reverse();
                }
                assert_eq!(
                    bytes(&agent, buf, 8, 8),
                    want,
                    "{index} {element_type:?} {little_endian}"
                );
                assert_eq!(bytes(&agent, buf, 0, 8), [0x55; 8]);
                let read = agent
                    .get_value_from_buffer(buf, 8, element_type, little_endian)
                    .unwrap();
                let Value::BigInt(read) = read else {
                    panic!("{read:?}")
                };
                let bits = u64::from_le_bytes(*expected);
                let want = if element_type == ElementType::BigInt64 {
                    BigInt::from_i64(bits.cast_signed()).unwrap()
                } else {
                    BigInt::from_u64(bits).unwrap()
                };
                let got = agent.heap.bigint(read).unwrap();
                assert_eq!(
                    got.is_negative(),
                    want.is_negative(),
                    "{index} {element_type:?}"
                );
                assert_eq!(got.limbs(), want.limbs(), "{index} {element_type:?}");
            }
        }
    }
    // A Number for a BigInt type, and a BigInt for a Number type, are broken invariants: a fault,
    // never a panic.
    for (element_type, value) in [
        (ElementType::BigInt64, Value::Number(1.0)),
        (ElementType::Int8, element_of(&mut agent, list)),
        (ElementType::Float64, Value::Undefined),
        (ElementType::Uint8, Value::Boolean(true)),
    ] {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let buf = buffer(&mut agent, 16);
        let list = object(&mut agent, &realm, "[1n]");
        let value = if matches!(value, Value::BigInt(_)) {
            element_of(&mut agent, list)
        } else {
            value
        };
        let answer = agent.set_value_in_buffer(buf, 0, element_type, value, true);
        assert_eq!(
            answer,
            Err(Abrupt::Terminated(Termination::EngineFault)),
            "{element_type:?} {value:?}"
        );
    }
}

/// The first element of `list`, a BigInt.
fn element_of(agent: &mut Agent<NoHooks>, list: ObjectRef) -> Value {
    let key = agent.index_key(0.0).unwrap();
    agent.get(list, key).unwrap()
}

/// A byte index past the block, an index that overflows, a detached buffer: a fault or a refusal,
/// never a panic.
#[test]
fn a_byte_index_past_the_block_is_a_fault() {
    for (index, element) in [
        (8_usize, ElementType::Uint8),
        (7, ElementType::Uint16),
        (5, ElementType::Float64),
        (usize::MAX, ElementType::Uint8),
        (usize::MAX - 1, ElementType::Uint16),
        (usize::MAX - 3, ElementType::Float64),
        (usize::MAX, ElementType::BigInt64),
    ] {
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let buf = buffer(&mut agent, 8);
        let value = if element.is_bigint() {
            Value::BigInt(match js(&mut agent, &realm, "1n") {
                Value::BigInt(value) => value,
                other => panic!("{other:?}"),
            })
        } else {
            Value::Number(1.0)
        };
        let answer = agent.set_value_in_buffer(buf, index, element, value, true);
        assert_eq!(
            answer,
            Err(Abrupt::Terminated(Termination::EngineFault)),
            "set {index} {element:?}"
        );
        let (mut agent, realm) = agent_with_realm();
        enter(&mut agent, &realm);
        let buf = buffer(&mut agent, 8);
        let answer = agent.get_value_from_buffer(buf, index, element, true);
        assert_eq!(
            answer,
            Err(Abrupt::Terminated(Termination::EngineFault)),
            "get {index} {element:?}"
        );
    }
    let (mut agent, realm) = agent_with_realm();
    enter(&mut agent, &realm);
    let buf = buffer(&mut agent, 8);
    agent.detach_array_buffer(buf, None).unwrap();
    let answer = agent.get_value_from_buffer(buf, 0, ElementType::Uint8, true);
    assert_eq!(answer, Err(Abrupt::Terminated(Termination::EngineFault)));
    let _ = realm;
}

/// RelativeStart and RelativeEnd: the values of the clause, `undefined` with its default, a
/// `valueOf` that throws.
#[test]
fn relative_index_follows_its_clause() {
    let (mut agent, realm) = agent_with_realm();
    enter(&mut agent, &realm);
    let n = Value::Number;
    for (value, length, default, expected) in [
        (n(f64::NEG_INFINITY), 10, 7, 0),
        (n(f64::INFINITY), 10, 7, 10),
        (n(f64::NAN), 10, 7, 0),
        (n(-0.0), 10, 7, 0),
        (n(0.0), 10, 7, 0),
        (n(-1.0), 10, 7, 9),
        (n(-9.0), 10, 7, 1),
        (n(-10.0), 10, 7, 0),
        (n(-11.0), 10, 7, 0),
        (n(-1e300), 10, 7, 0),
        (n(9.0), 10, 7, 9),
        (n(10.0), 10, 7, 10),
        (n(11.0), 10, 7, 10),
        (n(1e300), 10, 7, 10),
        (n(9.99), 10, 7, 9),
        (n(-9.99), 10, 7, 1),
        (n(-0.99), 10, 7, 0),
        (n(5.0), 0, 0, 0),
        (n(-5.0), 0, 0, 0),
        (n(0.0), 0, 5, 0),
        (Value::Undefined, 10, 7, 7),
        (Value::Undefined, 3, 7, 3),
        (Value::Undefined, 0, 0, 0),
        (Value::Null, 10, 7, 0),
        (Value::Boolean(true), 10, 7, 1),
        (
            n(9_007_199_254_740_991.0),
            9_007_199_254_740_991,
            0,
            9_007_199_254_740_991,
        ),
        (n(-9_007_199_254_740_991.0), 9_007_199_254_740_991, 0, 0),
        (n(-4.0), 9_007_199_254_740_991, 0, 9_007_199_254_740_987),
    ] {
        assert_eq!(
            agent.relative_index(value, length, default),
            Ok(expected),
            "{value:?} of {length}, default {default}"
        );
    }
    let text = js(&mut agent, &realm, "'-3'");
    assert_eq!(agent.relative_index(text, 10, 0), Ok(7));
    let object = js(&mut agent, &realm, "({ valueOf() { return -2; } })");
    assert_eq!(agent.relative_index(object, 10, 0), Ok(8));
    for source in [
        "({ valueOf() { throw new RangeError('x'); } })",
        "1n",
        "Symbol()",
    ] {
        let value = js(&mut agent, &realm, source);
        let answer = agent.relative_index(value, 10, 0);
        let kind = if source.starts_with("({") {
            ErrorKind::RangeError
        } else {
            ErrorKind::TypeError
        };
        assert!(throws(&mut agent, answer, kind), "{source}");
    }
}

/// `typed_array_element_get` and `typed_array_element_set` with an index at and past the length,
/// and a value whose conversion shrinks the buffer.
#[test]
fn the_element_helpers_at_and_past_the_length() {
    let (mut agent, realm) = agent_with_realm();
    enter(&mut agent, &realm);
    let ta = object(&mut agent, &realm, "new Uint8Array([1, 2, 3])");
    let big = object(&mut agent, &realm, "new BigInt64Array([1n, 2n])");
    for index in [0_usize, 2] {
        assert_eq!(
            agent.typed_array_element_get(ta, index),
            Ok(Value::Number(index as f64 + 1.0))
        );
    }
    for index in [3_usize, 4, 1 << 40, usize::MAX] {
        assert_eq!(
            agent.typed_array_element_get(ta, index),
            Ok(Value::Undefined),
            "{index}"
        );
        assert_eq!(
            agent.typed_array_element_get(big, index),
            Ok(Value::Undefined),
            "{index}"
        );
        assert_eq!(
            agent.typed_array_element_set(ta, index, Value::Number(9.0)),
            Ok(()),
            "{index}"
        );
    }
    assert_eq!(
        agent.typed_array_element_set(ta, 2, Value::Number(300.0)),
        Ok(())
    );
    assert_eq!(
        agent.typed_array_element_get(ta, 2),
        Ok(Value::Number(44.0))
    );
    // A write whose conversion throws leaves the array as it was, and one for an index past the
    // length still converts.
    let thrower = js(
        &mut agent,
        &realm,
        "({ valueOf() { throw new RangeError('x'); } })",
    );
    let answer = agent.typed_array_element_set(ta, 7, thrower);
    assert!(throws(&mut agent, answer, ErrorKind::RangeError));
    let answer = agent.typed_array_element_set(big, 0, Value::Number(1.0));
    assert!(throws(&mut agent, answer, ErrorKind::TypeError));
    let one_n = js(&mut agent, &realm, "1n");
    let answer = agent.typed_array_element_set(ta, 0, one_n);
    assert!(throws(&mut agent, answer, ErrorKind::TypeError));
    // The conversion shrinks the buffer under the element.
    js(
        &mut agent,
        &realm,
        "var rab = new ArrayBuffer(8, { maxByteLength: 8 }); var tr = new Uint8Array(rab);
         var shrink = { valueOf() { rab.resize(2); return 7; } }; 0",
    );
    let tr = object(&mut agent, &realm, "tr");
    let shrink = js(&mut agent, &realm, "shrink");
    assert_eq!(agent.typed_array_element_set(tr, 5, shrink), Ok(()));
    assert_eq!(agent.typed_array_element_get(tr, 5), Ok(Value::Undefined));
    assert_eq!(agent.typed_array_element_get(tr, 1), Ok(Value::Number(0.0)));
    let _ = Termination::EngineFault;
}
