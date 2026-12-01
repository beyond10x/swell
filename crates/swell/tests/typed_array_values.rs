//! The values of the typed arrays (`story:typed-array-ground`; ECMA-262 23.2 and 10.4.5,
//! `#sec-typedarray-objects`, `#sec-integer-indexed-exotic-objects`): the bytes a write leaves
//! and a read gives through a second view of the same buffer, NaN patterns, the five argument
//! forms of the constructors, the integer-indexed internal methods, length tracking and a buffer
//! that was detached or resized.
#![cfg(test)]

use crate::support;

use support::host::{agent, realm as new_realm};
use support::script::{Outcome, eval_text};

/// The text of a String the script answers, as `support::script::show` writes it.
fn text(of: &str) -> Outcome {
    Outcome::Normal(format!("\"{of}\""))
}

/// Run `script` in a new agent and realm and require the String `expected`.
fn answers(script: &str, expected: &str) {
    let mut agent = agent().unwrap();
    let realm = new_realm(&mut agent);
    assert_eq!(
        eval_text(&mut agent, &realm, script),
        text(expected),
        "{script}"
    );
}

/// A write of a NaN is the canonical NaN of the width, and a NaN of any pattern read through a
/// second view is a NaN that `Object.is`, a Set, `includes` and a Map key treat as `NaN`
/// (`#sec-numerictorawbytes`, `#sec-rawbytestonumeric`).
#[test]
fn a_nan_pattern_reads_as_the_nan_and_a_write_is_the_canonical_nan() {
    answers(
        "const buf = new ArrayBuffer(8); const u = new Uint8Array(buf);
         u[0] = 1; u[6] = 0xf8; u[7] = 0x7f;
         const f = new Float64Array(buf);
         [Object.is(f[0], NaN), new Set([f[0], NaN]).size, [f[0]].includes(NaN),
          new Map([[NaN, 7]]).get(f[0])].join()",
        "true,1,true,7",
    );
    answers(
        "const buf = new ArrayBuffer(4); const u = new Uint8Array(buf);
         u[0] = 1; u[2] = 0xc0; u[3] = 0x7f;
         const f = new Float32Array(buf);
         [Object.is(f[0], NaN), new Set([f[0], NaN]).size].join()",
        "true,1",
    );
    answers(
        "const buf = new ArrayBuffer(8); const u = new Uint8Array(buf);
         const f = new Float64Array(buf); f[0] = NaN;
         Array.from(u).join()",
        "0,0,0,0,0,0,248,127",
    );
    answers(
        "const buf = new ArrayBuffer(4); const u = new Uint8Array(buf);
         const f = new Float32Array(buf); f[0] = NaN;
         Array.from(u).join()",
        "0,0,192,127",
    );
    answers(
        "const buf = new ArrayBuffer(2); const u = new Uint8Array(buf);
         const f = new Float16Array(buf); f[0] = NaN;
         Array.from(u).join()",
        "0,126",
    );
}

/// The bytes a write leaves, read through a second view: the conversion of each element type
/// (`#table-the-typedarray-constructors`, ToInt8 and the rest, ToUint8Clamp with the round half
/// to even), and BigInt types modulo 2^64.
#[test]
fn a_write_leaves_the_bytes_of_its_conversion_in_the_buffer() {
    let bytes = |construct: &str, value: &str| {
        format!(
            "const buf = new ArrayBuffer(8); const u = new Uint8Array(buf);
             const t = new {construct}(buf); t[0] = {value};
             Array.from(u).join()"
        )
    };
    answers(&bytes("Int8Array", "-1"), "255,0,0,0,0,0,0,0");
    answers(&bytes("Uint8Array", "300"), "44,0,0,0,0,0,0,0");
    answers(&bytes("Uint8ClampedArray", "300"), "255,0,0,0,0,0,0,0");
    answers(&bytes("Uint8ClampedArray", "-5"), "0,0,0,0,0,0,0,0");
    answers(&bytes("Uint8ClampedArray", "1.5"), "2,0,0,0,0,0,0,0");
    answers(&bytes("Uint8ClampedArray", "2.5"), "2,0,0,0,0,0,0,0");
    answers(&bytes("Int16Array", "-2"), "254,255,0,0,0,0,0,0");
    answers(&bytes("Uint16Array", "65537"), "1,0,0,0,0,0,0,0");
    answers(&bytes("Int32Array", "-2"), "254,255,255,255,0,0,0,0");
    answers(&bytes("Uint32Array", "4294967297"), "1,0,0,0,0,0,0,0");
    answers(&bytes("Float32Array", "1.5"), "0,0,192,63,0,0,0,0");
    answers(&bytes("Float64Array", "1.5"), "0,0,0,0,0,0,248,63");
    answers(&bytes("Float16Array", "1.5"), "0,62,0,0,0,0,0,0");
    answers(
        &bytes("BigInt64Array", "-1n"),
        "255,255,255,255,255,255,255,255",
    );
    answers(
        &bytes("BigUint64Array", "2n ** 64n + 5n"),
        "5,0,0,0,0,0,0,0",
    );
    answers(&bytes("BigInt64Array", "2n ** 63n"), "0,0,0,0,0,0,0,128");
    // A write the other way round is a TypeError, and a read gives back what was written.
    answers(
        "const a = new BigInt64Array(1); const b = new Int8Array(1);
         let r = [];
         try { a[0] = 1; } catch (e) { r.push(e instanceof TypeError); }
         try { b[0] = 1n; } catch (e) { r.push(e instanceof TypeError); }
         a[0] = -5n; b[0] = 200;
         r.push(a[0], b[0]); r.join()",
        "true,true,-5,-56",
    );
}

/// The five argument forms of the constructors (`#sec-typedarray`): none, a length, a typed
/// array (converted element by element, a BigInt array only from a BigInt array), an
/// ArrayBuffer with an offset and a length, and an iterable or an array-like.
#[test]
fn the_constructors_take_their_five_argument_forms() {
    answers(
        "[new Uint8Array().length, new Uint8Array(3).length, new Uint8Array(undefined).length,
          new Uint8Array('2').length, new Uint8Array(null).length].join()",
        "0,3,0,2,0",
    );
    answers(
        "Array.from(new Uint8Array(new Int16Array([-1, 300, 2.7]))).join()",
        "255,44,2",
    );
    answers(
        "Array.from(new Int8Array(new Float64Array([1.9, -1.9, NaN, 200]))).join()",
        "1,-1,0,-56",
    );
    answers(
        "const big = new BigUint64Array(new BigInt64Array([-1n, 5n]));
         [big[0], big[1], big.length].join()",
        "18446744073709551615,5,2",
    );
    answers(
        "let r = [];
         try { new BigInt64Array(new Int8Array(1)); } catch (e) { r.push(e instanceof TypeError); }
         try { new Int8Array(new BigInt64Array(1)); } catch (e) { r.push(e instanceof TypeError); }
         r.join()",
        "true,true",
    );
    answers(
        "const a = new Int16Array([1, 2, 3]); const b = new Int16Array(a);
         b[0] = 9; [a[0], b[0], a.buffer === b.buffer].join()",
        "1,9,false",
    );
    answers(
        "const buf = new ArrayBuffer(16); const a = new Int16Array(buf, 4, 3);
         [a.byteOffset, a.length, a.byteLength, a.buffer === buf,
          new Int16Array(buf, 4).length, new Int16Array(buf).length].join()",
        "4,3,6,true,6,8",
    );
    answers(
        "const err = (f) => { try { f(); return 'none'; } catch (e) { return e.constructor.name; } };
         const buf = new ArrayBuffer(16);
         [err(() => new Int16Array(buf, 3)), err(() => new Int16Array(buf, 18)),
          err(() => new Int16Array(buf, 0, 9)), err(() => new Int16Array(new ArrayBuffer(3))),
          err(() => new Int16Array(-1)), err(() => new Int16Array(buf, -2)),
          err(() => Int16Array(1))].join()",
        "RangeError,RangeError,RangeError,RangeError,RangeError,RangeError,TypeError",
    );
    answers(
        "const set = new Set([5, 6, 7]);
         const like = { length: 2, 0: 'a', 1: 4 };
         [Array.from(new Uint8Array(set)).join('+'), Array.from(new Uint8Array(like)).join('+'),
          Array.from(new Uint8Array([1, 2, 3])).join('+'),
          Array.from(new Uint8Array((function* () { yield 8; yield 9; })())).join('+')].join()",
        "5+6+7,0+4,1+2+3,8+9",
    );
    // The iterator is read once: GetMethod runs once, and a getter on the array-like's
    // elements runs once per element, in order.
    answers(
        "let log = [];
         const like = { length: 2, get 0() { log.push('g0'); return 1; },
                        get 1() { log.push('g1'); return 2; } };
         new Uint8Array(like); log.join()",
        "g0,g1",
    );
    answers(
        "let log = [];
         const nt = function () {}.bind();
         const proto = new Proxy({}, { get(t, k) { log.push(String(k)); return undefined; } });
         Object.defineProperty(nt, 'prototype', { get() { log.push('prototype'); return proto; } });
         try { Reflect.construct(Uint8Array, [{ length: 1 }], nt); } catch (e) {}
         Reflect.construct(Uint8Array, [2], nt); log.join()",
        "prototype,prototype",
    );
}

/// The integer-indexed exotic object (`#sec-integer-indexed-exotic-objects`): no property named
/// by a canonical numeric string is ever stored, an index out of range reads `undefined` and
/// writes nothing, and the other internal methods follow their clauses.
#[test]
fn the_integer_indexed_internal_methods_follow_their_clauses() {
    answers(
        "const t = new Uint8Array([10, 20, 30]);
         [t[0], t[2], t[3], t[-1], t[1.5], t['-0'], t['1'], t['01'], '2' in t, '3' in t,
          '-0' in t, 'x' in t, Object.keys(t).join('+'),
          Object.getOwnPropertyNames(t).join('+'),
          t.hasOwnProperty('0'), t.hasOwnProperty(3)].join()",
        "10,30,,,,,20,,true,false,false,false,0+1+2,0+1+2,true,false",
    );
    answers(
        "const t = new Uint8Array(2);
         t[5] = 1; t[-1] = 1; t[1.5] = 1; t['-0'] = 1; t.foo = 7; t[1] = 4;
         [Object.keys(t).join('+'), t.foo, t[5], t[1], t.length].join()",
        "0+1+foo,7,,4,2",
    );
    answers(
        "const d = Object.getOwnPropertyDescriptor(new Uint8Array([7]), '0');
         [d.value, d.writable, d.enumerable, d.configurable,
          Object.getOwnPropertyDescriptor(new Uint8Array(1), '1'),
          Reflect.defineProperty(new Uint8Array(1), '0', { value: 3 }),
          Reflect.defineProperty(new Uint8Array(1), '1', { value: 3 }),
          Reflect.defineProperty(new Uint8Array(1), '0', { value: 3, configurable: false }),
          Reflect.defineProperty(new Uint8Array(1), '0', { value: 3, enumerable: false }),
          Reflect.defineProperty(new Uint8Array(1), '0', { get() {} })].join()",
        "7,true,true,true,,true,false,false,false,false",
    );
    answers(
        "const t = new Uint8Array([1, 2]);
         const strict = (function () { 'use strict'; try { delete t[0]; return 'ok'; }
                                       catch (e) { return e.constructor.name; } })();
         [Reflect.deleteProperty(t, '0'), Reflect.deleteProperty(t, '2'),
          Reflect.deleteProperty(t, '-0'), Reflect.deleteProperty(t, 'foo'), strict].join()",
        "false,true,true,true,TypeError",
    );
    answers(
        "const err = (f) => { try { f(); return 'none'; } catch (e) { return e.constructor.name; } };
         [err(() => Object.freeze(new Uint8Array(1))), err(() => Object.freeze(new Uint8Array(0))),
          err(() => Object.seal(new Uint8Array(1))),
          Object.isFrozen(Object.freeze(new Uint8Array(0))),
          Reflect.preventExtensions(new Uint8Array(2)),
          Reflect.preventExtensions(new Uint8Array(new ArrayBuffer(4, { maxByteLength: 8 }))),
          err(() => Object.preventExtensions(new Uint8Array(new ArrayBuffer(4, { maxByteLength: 8 })))),
         ].join()",
        "TypeError,none,TypeError,true,true,false,TypeError",
    );
    // The receiver of a Set that is not the typed array itself: the clause 10.4.5.5 steps.
    answers(
        "const t = new Uint8Array(1); const o = Object.create(t);
         o[0] = 5; o[3] = 6;
         [t[0], o.hasOwnProperty('0'), o.hasOwnProperty('3'), Reflect.set(t, 0, 9, {}),
          t[0], Reflect.set(t, 4, 9, {}), Reflect.set(t, 0, 3, t), t[0]].join()",
        "0,true,false,true,0,true,true,3",
    );
}

/// The prototype chain, the names, the lengths and the accessors of the constructors and of
/// `%TypedArray.prototype%` (`#sec-properties-of-the-typedarray-constructors`,
/// `#sec-properties-of-the-typedarray-prototype-objects`, `#sec-%typedarray%-intrinsic-object`).
#[test]
fn the_constructors_and_the_prototype_have_the_shape_the_spec_gives() {
    answers(
        "const TA = Object.getPrototypeOf(Int8Array);
         const names = ['Int8Array', 'Uint8Array', 'Uint8ClampedArray', 'Int16Array',
           'Uint16Array', 'Int32Array', 'Uint32Array', 'Float16Array', 'Float32Array',
           'Float64Array', 'BigInt64Array', 'BigUint64Array'];
         const sizes = [1, 1, 1, 2, 2, 4, 4, 2, 4, 8, 8, 8];
         String(names.every((n, i) => { const C = globalThis[n];
           return [Object.getPrototypeOf(C) === TA, C.name, C.length, C.BYTES_PER_ELEMENT === sizes[i],
             C.prototype.BYTES_PER_ELEMENT === sizes[i],
             Object.getPrototypeOf(C.prototype) === TA.prototype,
             C.prototype.constructor === C, Object.keys(C).length].join('/')
             === [true, n, 3, true, true, true, true, 0].join('/'); }))",
        "true",
    );
    answers(
        "const TA = Object.getPrototypeOf(Int8Array);
         const err = (f) => { try { f(); return 'none'; } catch (e) { return e.constructor.name; } };
         [TA.name, TA.length, err(() => new TA()), err(() => TA()),
          TA.prototype.values === TA.prototype[Symbol.iterator],
          TA.prototype.values.name, TA.prototype.keys.name, TA.prototype.entries.name,
          TA.prototype.values.length, TA[Symbol.species] === TA,
          Object.getOwnPropertyDescriptor(TA, Symbol.species).get.name,
          Object.prototype.toString.call(new Float32Array(1)),
          TA.prototype[Symbol.toStringTag], new Uint8Array(1)[Symbol.toStringTag]].join()",
        "TypedArray,0,TypeError,TypeError,true,values,keys,entries,0,true,get [Symbol.species],\
         [object Float32Array],,Uint8Array",
    );
    answers(
        "const TA = Object.getPrototypeOf(Int8Array);
         ['buffer', 'byteLength', 'byteOffset', 'length'].map((k) => {
           const d = Object.getOwnPropertyDescriptor(TA.prototype, k);
           return [d.get.name, d.set, d.enumerable, d.configurable].join('/'); }).join(',')",
        "get buffer//false/true,get byteLength//false/true,\
         get byteOffset//false/true,get length//false/true",
    );
    answers(
        "const TA = Object.getPrototypeOf(Int8Array);
         const err = (f) => { try { f(); return 'none'; } catch (e) { return e.constructor.name; } };
         const length = Object.getOwnPropertyDescriptor(TA.prototype, 'length').get;
         [err(() => length.call({})), err(() => length.call(1)), length.call(new Int8Array(3)),
          Object.getOwnPropertyDescriptor(TA.prototype, Symbol.toStringTag).get.call(3)].join()",
        "TypeError,TypeError,3,",
    );
}

/// `values`, `keys`, `entries` and `[ %Symbol.iterator% ]` over the Array Iterator, whose `next`
/// reads the length through TypedArrayLength: the elements as of the time of the call, a typed
/// array that was detached, or went out of bounds, is a TypeError at the next step.
#[test]
fn the_iterators_read_the_array_as_it_is_at_each_step() {
    answers(
        "const t = new Uint8Array([4, 5, 6]);
         [[...t].join('+'), [...t.keys()].join('+'), [...t.entries()].join('+'),
          [...t.values()].join('+'), Array.from(t).join('+')].join()",
        "4+5+6,0+1+2,0,4+1,5+2,6,4+5+6,4+5+6",
    );
    answers(
        "const err = (f) => { try { f(); return 'none'; } catch (e) { return e.constructor.name; } };
         const buf = new ArrayBuffer(4); const t = new Uint8Array(buf);
         const it = t.values(); it.next();
         const moved = buf.transfer();
         [err(() => it.next()), t.length, t.byteLength, t.byteOffset, t[0],
          err(() => t.values()), err(() => t.keys()), err(() => t.entries())].join()",
        "TypeError,0,0,0,,TypeError,TypeError,TypeError",
    );
    answers(
        "const err = (f) => { try { f(); return 'none'; } catch (e) { return e.constructor.name; } };
         const buf = new ArrayBuffer(8, { maxByteLength: 16 });
         const tracking = new Uint8Array(buf);
         const fixed = new Uint8Array(buf, 4, 4);
         const log = [tracking.length, fixed.length];
         buf.resize(16); log.push(tracking.length, fixed.length);
         buf.resize(6); log.push(tracking.length, fixed.length, fixed.byteOffset, fixed.byteLength,
                                 err(() => fixed.values()), err(() => tracking.values()));
         buf.resize(2); log.push(tracking.length, err(() => tracking.values()));
         buf.resize(8); log.push(fixed.length, fixed.byteOffset, err(() => fixed.values()));
         log.join()",
        "8,4,16,4,6,0,0,0,TypeError,none,2,none,4,4,none",
    );
    // A tracking array whose offset is past the end of the shrunk buffer is out of bounds.
    answers(
        "const err = (f) => { try { f(); return 'none'; } catch (e) { return e.constructor.name; } };
         const buf = new ArrayBuffer(8, { maxByteLength: 16 });
         const t = new Uint8Array(buf, 6);
         const log = [t.length, t.byteOffset]; buf.resize(4);
         log.push(t.length, t.byteOffset, t.byteLength, err(() => t.values()), t[0]);
         log.join()",
        "2,6,0,0,0,TypeError,",
    );
}
