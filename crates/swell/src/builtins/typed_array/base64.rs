//! `Uint8Array.fromBase64`, `Uint8Array.fromHex`, `Uint8Array.prototype.setFromBase64`,
//! `setFromHex`, `toBase64` and `toHex` (the proposal `uint8array-base64`, clauses 23.3.1 to
//! 23.3.3 of the pinned draft: `#sec-uint8array.frombase64`, `#sec-uint8array.fromhex`,
//! `#sec-uint8array.prototype.setfrombase64`, `#sec-uint8array.prototype.setfromhex`,
//! `#sec-uint8array.prototype.tobase64` and `#sec-uint8array.prototype.tohex`), written by
//! `story:uint8-array-base64-and-hex`. The functions are installed on `Uint8Array` and on
//! `Uint8Array.prototype` by [`install`], last of everything a realm's typed arrays define.
//!
//! The decoders (FromBase64, `#sec-frombase64`, and FromHex, `#sec-fromhex`) read the String one
//! code unit at a time and charge one step for each unit they read; the list of bytes they make
//! is charged to the memory budget, at the most the String can make, before it is made. The
//! encoders compare the length of their result String with `Limits.string_length` (a
//! `RangeError`), charge it before they build it, and charge one step for each source byte.
//! A decoder charges its list from the length of the input before it reads the input (the bound
//! of the list is taken before the walk; a walk first would read every unit twice), so an
//! invalid String longer than the budget's room ends in `Terminated(MemoryBudget)` where the
//! clause ends in a `SyntaxError`.
//! No decoder runs script, so a list of bytes is never stale; the options object may, so a
//! method that reads options reads the typed array again after them, as the clauses say.
//! The two `keep`s of a fresh object (the result object, the buffer) hold a value no test can
//! lose: a safe point comes only at a builtin call boundary and in the interpreter's dispatch,
//! and no code between the allocation and the release reaches one; the activation's `this` and
//! arguments are rooted by the call. The keeps stand for the day a safe point moves.

use swell_num::element::ElementType;

use super::TypedArrayBuiltin;
use crate::heap::accounting::{ChargedVec, Full};
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host};
use crate::object::builtin_function::BuiltinId;
use crate::object::ordinary::OrdinaryData;
use crate::object::typed_array::{TypedArray, TypedArrayWitness};
use crate::realm::intrinsics::{Intrinsic, Making};
use crate::value::{ObjectRef, StringRef, Value};

/// The builtins of this file, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Base64Builtin {
    /// `Uint8Array.fromBase64 ( string [ , options ] )` (`#sec-uint8array.frombase64`).
    FromBase64,
    /// `Uint8Array.fromHex ( string )` (`#sec-uint8array.fromhex`).
    FromHex,
    /// `Uint8Array.prototype.toBase64 ( [ options ] )` (`#sec-uint8array.prototype.tobase64`).
    ToBase64,
    /// `Uint8Array.prototype.toHex ( )` (`#sec-uint8array.prototype.tohex`).
    ToHex,
    /// `Uint8Array.prototype.setFromBase64 ( string [ , options ] )`
    /// (`#sec-uint8array.prototype.setfrombase64`).
    SetFromBase64,
    /// `Uint8Array.prototype.setFromHex ( string )` (`#sec-uint8array.prototype.setfromhex`).
    SetFromHex,
}

/// The `alphabet` option: the 64 characters and their padding of RFC 4648 section 4 or 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Alphabet {
    /// `"base64"`.
    Base64,
    /// `"base64url"`.
    Base64Url,
}

/// The `lastChunkHandling` option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LastChunk {
    /// `"loose"`.
    Loose,
    /// `"strict"`.
    Strict,
    /// `"stop-before-partial"`.
    StopBeforePartial,
}

/// The Record FromBase64 and FromHex answer: `[[Read]]`, `[[Bytes]]` and whether `[[Error]]` is a
/// SyntaxError (`false` is `none`). The bytes are held charged while the Record lives.
struct Decoded {
    read: usize,
    bytes: ChargedVec<u8>,
    failed: bool,
}

/// The tab, line feed, form feed, carriage return and space of SkipAsciiWhitespace
/// (`#sec-skipasciiwhitespace`).
fn is_ascii_whitespace(unit: u16) -> bool {
    matches!(unit, 0x0009 | 0x000A | 0x000C | 0x000D | 0x0020)
}

/// The value of a character of the alphabet, from 0 to 63: the standard base64 alphabet for
/// `"base64"`, and for `"base64url"` the same with `-` for `+` and `_` for `/`, which refuses
/// `+` and `/` (`#sec-frombase64`, step 10.k). `None` for any other code unit.
fn sextet(unit: u16, alphabet: Alphabet) -> Option<u8> {
    let byte = u8::try_from(unit).ok()?;
    match (byte, alphabet) {
        (b'A'..=b'Z', _) => Some(byte - b'A'),
        (b'a'..=b'z', _) => Some(byte - b'a' + 26),
        (b'0'..=b'9', _) => Some(byte - b'0' + 52),
        (b'+', Alphabet::Base64) | (b'-', Alphabet::Base64Url) => Some(62),
        (b'/', Alphabet::Base64) | (b'_', Alphabet::Base64Url) => Some(63),
        _ => None,
    }
}

/// The value of a hexit, `0123456789abcdefABCDEF` (`#sec-fromhex`, step 8.b).
fn hexit(unit: u16) -> Option<u8> {
    let byte = u8::try_from(unit).ok()?;
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// The character of `value`, from 0 to 63, in `alphabet`.
fn base64_char(value: u8, alphabet: Alphabet) -> u8 {
    match value {
        0..=25 => b'A' + value,
        26..=51 => b'a' + (value - 26),
        52..=61 => b'0' + (value - 52),
        62 => match alphabet {
            Alphabet::Base64 => b'+',
            Alphabet::Base64Url => b'-',
        },
        _ => match alphabet {
            Alphabet::Base64 => b'/',
            Alphabet::Base64Url => b'_',
        },
    }
}

/// The argument at `index`, `undefined` when there is none.
fn argument(args: &[Value], index: usize) -> Value {
    args.get(index).copied().unwrap_or(Value::Undefined)
}

impl<H: Host> Agent<H> {
    /// The steps of the builtin `id` of this file.
    pub(crate) fn run_base64_builtin(
        &mut self,
        id: Base64Builtin,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id {
            Base64Builtin::FromBase64 => self.uint8_array_from_base64(args),
            Base64Builtin::FromHex => self.uint8_array_from_hex(args),
            Base64Builtin::ToBase64 => self.uint8_array_to_base64(this, args),
            Base64Builtin::ToHex => self.uint8_array_to_hex(this),
            Base64Builtin::SetFromBase64 => self.uint8_array_set_from_base64(this, args),
            Base64Builtin::SetFromHex => self.uint8_array_set_from_hex(this, args),
        }
    }

    /// `Uint8Array.fromBase64 ( string [ , options ] )` (`#sec-uint8array.frombase64`).
    fn uint8_array_from_base64(&mut self, args: &[Value]) -> Completion<Value> {
        // 1. If string is not a String, throw a TypeError exception.
        let string = self.base64_string_argument(argument(args, 0))?;
        // 2. Let optionsObj be ? GetOptionsObject(options). 3. Let alphabet be ?
        // GetStringOption(optionsObj, "alphabet", reject, « "base64", "base64url" », "base64").
        // 4. Let lastChunkHandling be ? GetStringOption(optionsObj, "lastChunkHandling", reject,
        // « "loose", "strict", "stop-before-partial" », "loose").
        let options = self.options_object(argument(args, 1))?;
        let alphabet = self.alphabet_option(options)?;
        let last_chunk = self.last_chunk_option(options)?;
        // 5. Let result be FromBase64(string, alphabet, lastChunkHandling). 6. If
        // result.[[Error]] is not none, then a. Throw result.[[Error]].
        let decoded = self.run_from_base64(string, alphabet, last_chunk, usize::MAX)?;
        if decoded.failed {
            return Err(self.throw_error(ErrorKind::SyntaxError, "the string is not base64"));
        }
        // 7. to 11. AllocateTypedArray of the length of result.[[Bytes]], and its bytes.
        self.new_uint8_array_of_bytes(&decoded.bytes)
    }

    /// `Uint8Array.fromHex ( string )` (`#sec-uint8array.fromhex`).
    fn uint8_array_from_hex(&mut self, args: &[Value]) -> Completion<Value> {
        // 1. If string is not a String, throw a TypeError exception.
        let string = self.base64_string_argument(argument(args, 0))?;
        // 2. Let result be FromHex(string). 3. If result.[[Error]] is not none, then a. Throw
        // result.[[Error]].
        let decoded = self.run_from_hex(string, usize::MAX)?;
        if decoded.failed {
            return Err(self.throw_error(ErrorKind::SyntaxError, "the string is not hex"));
        }
        // 4. to 8. AllocateTypedArray of the length of result.[[Bytes]], and its bytes.
        self.new_uint8_array_of_bytes(&decoded.bytes)
    }

    /// `Uint8Array.prototype.setFromBase64 ( string [ , options ] )`
    /// (`#sec-uint8array.prototype.setfrombase64`).
    fn uint8_array_set_from_base64(&mut self, this: Value, args: &[Value]) -> Completion<Value> {
        // 1. Let into be the this value. 2. Perform ? ValidateUint8Array(into).
        let into = self.validate_uint8_array(this)?;
        // 3. If string is not a String, throw a TypeError exception.
        let string = self.base64_string_argument(argument(args, 0))?;
        // 4. to 6. The options, in the order of the clause.
        let options = self.options_object(argument(args, 1))?;
        let alphabet = self.alphabet_option(options)?;
        let last_chunk = self.last_chunk_option(options)?;
        // 7. Let taRecord be ? ValidateTypedArrayBounds(into, seq-cst): after the options, which
        // may have run script that detached or resized the buffer. 8. Let byteLength be
        // TypedArrayLength(taRecord).
        let witness = self.validate_typed_array(Value::Object(into))?;
        // 9. Let result be FromBase64(string, alphabet, lastChunkHandling, byteLength).
        let decoded = self.run_from_base64(string, alphabet, last_chunk, witness.length())?;
        self.set_uint8_array_bytes_and_answer(&witness, decoded)
    }

    /// `Uint8Array.prototype.setFromHex ( string )` (`#sec-uint8array.prototype.setfromhex`).
    fn uint8_array_set_from_hex(&mut self, this: Value, args: &[Value]) -> Completion<Value> {
        // 1. Let into be the this value. 2. Perform ? ValidateUint8Array(into).
        let into = self.validate_uint8_array(this)?;
        // 3. If string is not a String, throw a TypeError exception.
        let string = self.base64_string_argument(argument(args, 0))?;
        // 4. Let taRecord be ? ValidateTypedArrayBounds(into, seq-cst). 5. Let byteLength be
        // TypedArrayLength(taRecord).
        let witness = self.validate_typed_array(Value::Object(into))?;
        // 6. Let result be FromHex(string, byteLength).
        let decoded = self.run_from_hex(string, witness.length())?;
        self.set_uint8_array_bytes_and_answer(&witness, decoded)
    }

    /// Steps 7 to 14 of `setFromBase64` and 7 to 14 of `setFromHex`: SetUint8ArrayBytes
    /// (`#sec-setuint8arraybytes`) of the bytes decoded, which are no more than the length of
    /// the array (no script ran since the witness, so the buffer is as it was), then the
    /// SyntaxError of `result.[[Error]]`, or the object `{ read, written }`. One step is
    /// charged for each 64 bytes written.
    fn set_uint8_array_bytes_and_answer(
        &mut self,
        witness: &TypedArrayWitness,
        decoded: Decoded,
    ) -> Completion<Value> {
        let written = decoded.bytes.len();
        self.charge_bytes_steps(written)?;
        if !self.write_bytes(
            witness.array.buffer,
            witness.array.byte_offset,
            &decoded.bytes,
        ) {
            return Err(self.fault());
        }
        if decoded.failed {
            return Err(self.throw_error(ErrorKind::SyntaxError, "the string is not valid"));
        }
        // Let resultObj be OrdinaryObjectCreate(%Object.prototype%). Perform !
        // CreateDataPropertyOrThrow(resultObj, "read", 𝔽(result.[[Read]])) and of "written".
        let prototype = self.current_intrinsic(Intrinsic::ObjectPrototype)?;
        let result = self.ordinary_object_create(Some(prototype), OrdinaryData::Plain)?;
        let mark = self.keep(Value::Object(result));
        let made = self.define_read_and_written(result, decoded.read, written);
        self.release(mark);
        made?;
        Ok(Value::Object(result))
    }

    /// The properties `read` and `written` of `result`, in that order.
    fn define_read_and_written(
        &mut self,
        result: ObjectRef,
        read: usize,
        written: usize,
    ) -> Completion<()> {
        for (name, count) in [("read", read), ("written", written)] {
            let key = self.name_key(name)?;
            // A count is below 2^53, so the conversion is exact.
            self.create_data_property_or_throw(result, key, Value::Number(count as f64))?;
        }
        Ok(())
    }

    /// `Uint8Array.prototype.toBase64 ( [ options ] )` (`#sec-uint8array.prototype.tobase64`).
    fn uint8_array_to_base64(&mut self, this: Value, args: &[Value]) -> Completion<Value> {
        // 1. Let obj be the this value. 2. Perform ? ValidateUint8Array(obj).
        let obj = self.validate_uint8_array(this)?;
        // 3. Let optionsObj be ? GetOptionsObject(options). 4. Let alphabet be ?
        // GetStringOption(optionsObj, "alphabet", reject, « "base64", "base64url" », "base64").
        // 5. Let omitPadding be ? GetBooleanOption(optionsObj, "omitPadding", coerce, false).
        let options = self.options_object(argument(args, 0))?;
        let alphabet = self.alphabet_option(options)?;
        let omit_padding = self.omit_padding_option(options)?;
        // 6. Let toEncode be ? GetUint8ArrayBytes(obj): ValidateTypedArrayBounds after the
        // options. The bytes are read from the buffer as they are encoded: nothing runs script
        // in between.
        let witness = self.validate_typed_array(Value::Object(obj))?;
        let length = witness.length();
        // 7. to 9. The base64 or base64url encoding, with padding unless omitPadding. The text
        // is charged before it is built.
        let full = length / 3;
        let rest = length % 3;
        let padded = if rest == 0 { 0 } else { 4 };
        let tail = if omit_padding {
            rest + usize::from(rest != 0)
        } else {
            padded
        };
        let Some(size) = full.checked_mul(4).and_then(|size| size.checked_add(tail)) else {
            return Err(self.fault());
        };
        self.check_string_length(size)?;
        let mut text = self.new_charged_vec::<u8>(size)?;
        let mut index = 0;
        while index < length {
            let take = (length - index).min(3);
            let mut chunk = [0_u8; 3];
            for offset in 0..take {
                self.charge_steps(1)?;
                let at = witness.array.byte_offset + index + offset;
                let byte = self
                    .read_bytes(witness.array.buffer, at, 1)
                    .and_then(|bytes| bytes.first().copied());
                let (Some(byte), Some(slot)) = (byte, chunk.get_mut(offset)) else {
                    return Err(self.fault());
                };
                *slot = byte;
            }
            let [first, second, third] = chunk;
            let sextets = [
                first >> 2,
                ((first & 0x03) << 4) | (second >> 4),
                ((second & 0x0F) << 2) | (third >> 6),
                third & 0x3F,
            ];
            // A chunk of 1 byte makes 2 characters and 2 padding characters, one of 2 bytes makes
            // 3 and 1.
            for (place, value) in sextets.into_iter().enumerate() {
                if place <= take {
                    text.push(base64_char(value, alphabet))
                        .map_err(|Full| self.fault())?;
                } else if !omit_padding {
                    text.push(b'=').map_err(|Full| self.fault())?;
                }
            }
            index += take;
        }
        self.new_ascii_string(&text)
    }

    /// `Uint8Array.prototype.toHex ( )` (`#sec-uint8array.prototype.tohex`).
    fn uint8_array_to_hex(&mut self, this: Value) -> Completion<Value> {
        // 1. Let obj be the this value. 2. Perform ? ValidateUint8Array(obj). 3. Let toEncode
        // be ? GetUint8ArrayBytes(obj).
        let obj = self.validate_uint8_array(this)?;
        let witness = self.validate_typed_array(Value::Object(obj))?;
        let length = witness.length();
        // 4. to 7. Each byte is two lowercase hexits; the text is charged before it is built.
        let Some(size) = length.checked_mul(2) else {
            return Err(self.fault());
        };
        self.check_string_length(size)?;
        let mut text = self.new_charged_vec::<u8>(size)?;
        for index in 0..length {
            self.charge_steps(1)?;
            let at = witness.array.byte_offset + index;
            let byte = self
                .read_bytes(witness.array.buffer, at, 1)
                .and_then(|bytes| bytes.first().copied());
            let Some(byte) = byte else {
                return Err(self.fault());
            };
            for digit in [byte >> 4, byte & 0x0F] {
                let character = if digit < 10 {
                    b'0' + digit
                } else {
                    b'a' + (digit - 10)
                };
                text.push(character).map_err(|Full| self.fault())?;
            }
        }
        self.new_ascii_string(&text)
    }

    /// A `RangeError` when a String of `size` code units is longer than `Limits.string_length`
    /// (the host-interface row for a String made at run time from other values); nothing is
    /// charged and no step is taken.
    fn check_string_length(&mut self, size: usize) -> Completion<()> {
        if u64::try_from(size).unwrap_or(u64::MAX) > self.limits.string_length {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "the string would be longer than string_length",
            ));
        }
        Ok(())
    }

    /// A String of the ASCII `text`; the heap charges the String itself, while `text` is still
    /// held, so the budget sees both.
    fn new_ascii_string(&mut self, text: &[u8]) -> Completion<Value> {
        let Ok(text) = core::str::from_utf8(text) else {
            return Err(self.fault());
        };
        Ok(Value::String(self.new_string_str(text)?))
    }

    /// ValidateUint8Array ( ta ) (`#sec-validateuint8array`): the object of a Uint8Array, or a
    /// `TypeError`. A detached or out-of-bounds one is accepted here.
    fn validate_uint8_array(&mut self, ta: Value) -> Completion<ObjectRef> {
        // 1. Perform ? RequireInternalSlot(ta, [[TypedArrayName]]). 2. If ta.[[TypedArrayName]]
        // is not "Uint8Array", throw a TypeError exception.
        if let Value::Object(object) = ta
            && let Some(array) = self.typed_array_record(object)
            && array.element == ElementType::Uint8
        {
            return Ok(object);
        }
        Err(self.throw_error(ErrorKind::TypeError, "the value is not a Uint8Array"))
    }

    /// "If string is not a String, throw a TypeError exception."
    fn base64_string_argument(&mut self, string: Value) -> Completion<StringRef> {
        match string {
            Value::String(string) => Ok(string),
            _ => Err(self.throw_error(ErrorKind::TypeError, "the argument is not a String")),
        }
    }

    /// GetOptionsObject ( options ) (`#sec-getoptionsobject`): `None` for `undefined`, which
    /// stands for the object with no prototype and no property; an Object is itself; any other
    /// value is a `TypeError`.
    fn options_object(&mut self, options: Value) -> Completion<Option<ObjectRef>> {
        match options {
            Value::Undefined => Ok(None),
            Value::Object(object) => Ok(Some(object)),
            _ => Err(self.throw_error(ErrorKind::TypeError, "the options are not an object")),
        }
    }

    /// `GetStringOption(options, "alphabet", reject, « "base64", "base64url" », "base64")`.
    fn alphabet_option(&mut self, options: Option<ObjectRef>) -> Completion<Alphabet> {
        Ok(
            match self.string_option(options, "alphabet", &["base64", "base64url"], 0)? {
                1 => Alphabet::Base64Url,
                _ => Alphabet::Base64,
            },
        )
    }

    /// `GetStringOption(options, "lastChunkHandling", reject, « "loose", "strict",
    /// "stop-before-partial" », "loose")`.
    fn last_chunk_option(&mut self, options: Option<ObjectRef>) -> Completion<LastChunk> {
        let allowed = ["loose", "strict", "stop-before-partial"];
        Ok(
            match self.string_option(options, "lastChunkHandling", &allowed, 0)? {
                1 => LastChunk::Strict,
                2 => LastChunk::StopBeforePartial,
                _ => LastChunk::Loose,
            },
        )
    }

    /// `GetBooleanOption(options, "omitPadding", coerce, false)` (`#sec-getbooleanoption`).
    fn omit_padding_option(&mut self, options: Option<ObjectRef>) -> Completion<bool> {
        let Some(options) = options else {
            return Ok(false);
        };
        let key = self.name_key("omitPadding")?;
        let value = self.get(options, key)?;
        if value == Value::Undefined {
            return Ok(false);
        }
        self.to_boolean(value)
    }

    /// GetStringOption ( options, propertyKey, reject, allowedValues, defaultValue )
    /// (`#sec-getstringoption`, `#sec-validatestringoption`): the place in `allowed` of the
    /// value, `default` for `undefined`; a value that is not a String, or not one of `allowed`,
    /// is a `TypeError`. The value is not converted: a String object is refused.
    fn string_option(
        &mut self,
        options: Option<ObjectRef>,
        name: &str,
        allowed: &[&str],
        default: usize,
    ) -> Completion<usize> {
        let Some(options) = options else {
            return Ok(default);
        };
        // 1. Let value be ? Get(options, propertyKey).
        let key = self.name_key(name)?;
        let value = self.get(options, key)?;
        match value {
            Value::Undefined => Ok(default),
            Value::String(string) => {
                let length = self.string_length(string)?;
                for (place, candidate) in allowed.iter().enumerate() {
                    if candidate.len() != length {
                        continue;
                    }
                    let mut same = true;
                    for (at, byte) in candidate.bytes().enumerate() {
                        if self.code_unit_at(string, at)? != Some(u16::from(byte)) {
                            same = false;
                            break;
                        }
                    }
                    if same {
                        return Ok(place);
                    }
                }
                Err(self.throw_error(ErrorKind::TypeError, "the option is not an allowed value"))
            }
            _ => Err(self.throw_error(ErrorKind::TypeError, "the option is not a String")),
        }
    }

    /// One step, then the code unit of `string` at `index`, which is inside it.
    fn base64_unit(&mut self, string: StringRef, index: usize) -> Completion<u16> {
        self.charge_steps(1)?;
        match self.code_unit_at(string, index)? {
            Some(unit) => Ok(unit),
            None => Err(self.fault()),
        }
    }

    /// SkipAsciiWhitespace ( string, index ) (`#sec-skipasciiwhitespace`), one step for each code
    /// unit it looks at.
    fn skip_ascii_whitespace(
        &mut self,
        string: StringRef,
        length: usize,
        mut index: usize,
    ) -> Completion<usize> {
        while index < length {
            let unit = self.base64_unit(string, index)?;
            if !is_ascii_whitespace(unit) {
                return Ok(index);
            }
            index += 1;
        }
        Ok(index)
    }

    /// DecodeFinalBase64Chunk ( chunk, throwOnExtraBits ) (`#sec-decodefinalbase64chunk`) of the
    /// first `chunk_length`, 2 or 3, sextets of `chunk`, appended to `bytes`; `false`, with
    /// nothing appended, for the SyntaxError of an extra bit that is set when `throw_on_extra`.
    fn push_final_chunk(
        &mut self,
        bytes: &mut ChargedVec<u8>,
        chunk: [u8; 4],
        chunk_length: usize,
        throw_on_extra: bool,
    ) -> Completion<bool> {
        let [first, second, third, _] = chunk;
        // The chunk is padded with "AA" or "A", which are sextets of 0, and decoded as a full
        // chunk: the first byte, then the second when the chunk had 3, and the bits of the last
        // sextet that no byte takes are the extra bits.
        let one = (first << 2) | (second >> 4);
        let two = ((second & 0x0F) << 4) | (third >> 2);
        let (extra, count) = if chunk_length == 2 {
            (second & 0x0F, 1)
        } else {
            (third & 0x03, 2)
        };
        if throw_on_extra && extra != 0 {
            return Ok(false);
        }
        self.push_byte(bytes, one)?;
        if count == 2 {
            self.push_byte(bytes, two)?;
        }
        Ok(true)
    }

    /// Append `byte` to `bytes`, in the room made for it.
    fn push_byte(&mut self, bytes: &mut ChargedVec<u8>, byte: u8) -> Completion<()> {
        bytes.push(byte).map_err(|Full| self.fault())
    }

    /// FromBase64 ( string, alphabet, lastChunkHandling [ , maxLength ] ) (`#sec-frombase64`).
    /// The order of validation and decoding is not observable (the NOTE of step 2): the String
    /// is decoded as it is validated, one code unit at a time. The list of bytes is charged
    /// before it is made, at the most the String can make and `max_length` allow.
    fn run_from_base64(
        &mut self,
        string: StringRef,
        alphabet: Alphabet,
        last_chunk: LastChunk,
        max_length: usize,
    ) -> Completion<Decoded> {
        let length = self.string_length(string)?;
        let most = (length / 4 * 3 + 3).min(max_length);
        let mut bytes = self.new_charged_vec::<u8>(most)?;
        let (read, failed) =
            self.decode_base64(string, length, alphabet, last_chunk, max_length, &mut bytes)?;
        Ok(Decoded {
            read,
            bytes,
            failed,
        })
    }

    /// The steps of FromBase64 after step 3: `(read, failed)`, the bytes appended to `bytes`.
    fn decode_base64(
        &mut self,
        string: StringRef,
        length: usize,
        alphabet: Alphabet,
        last_chunk: LastChunk,
        max_length: usize,
        bytes: &mut ChargedVec<u8>,
    ) -> Completion<(usize, bool)> {
        // 3. If maxLength = 0, then a. Return the Record { [[Read]]: 0, [[Bytes]]: « »,
        // [[Error]]: none }.
        if max_length == 0 {
            return Ok((0, false));
        }
        // 4. Let read be 0. 5. Let bytes be a new empty List. 6. Let chunk be the empty String.
        // 7. Let chunkLength be 0. 8. Let index be 0. 9. Let length be the length of string.
        let mut read = 0;
        let mut chunk = [0_u8; 4];
        let mut chunk_length = 0_usize;
        let mut index = 0;
        // 10. Repeat,
        loop {
            // b. Set index to SkipAsciiWhitespace(string, index).
            index = self.skip_ascii_whitespace(string, length, index)?;
            // c. If index = length, then
            if index == length {
                if chunk_length > 0 {
                    match last_chunk {
                        // i. If lastChunkHandling is "stop-before-partial", then 1. Return the
                        // Record { [[Read]]: read, [[Bytes]]: bytes, [[Error]]: none }.
                        LastChunk::StopBeforePartial => return Ok((read, false)),
                        // ii. If lastChunkHandling is "strict", then 1. Let error be a newly
                        // created SyntaxError object. 2. Return the Record { ... [[Error]]:
                        // error }.
                        LastChunk::Strict => return Ok((read, true)),
                        // iii. Assert: lastChunkHandling is "loose". iv. If chunkLength = 1,
                        // then 1. Let error ... v. Set bytes to the list-concatenation of bytes
                        // and ! DecodeFinalBase64Chunk(chunk, false).
                        LastChunk::Loose => {
                            if chunk_length == 1 {
                                return Ok((read, true));
                            }
                            self.push_final_chunk(bytes, chunk, chunk_length, false)?;
                        }
                    }
                }
                // d. Return the Record { [[Read]]: length, [[Bytes]]: bytes, [[Error]]: none }.
                return Ok((length, false));
            }
            // e. Let char be the substring of string from index to index + 1. f. Set index to
            // index + 1.
            let unit = self.base64_unit(string, index)?;
            index += 1;
            // g. If char is "=", then
            if unit == u16::from(b'=') {
                // i. If chunkLength < 2, then 1. Let error ... Return.
                if chunk_length < 2 {
                    return Ok((read, true));
                }
                // ii. Set index to SkipAsciiWhitespace(string, index).
                index = self.skip_ascii_whitespace(string, length, index)?;
                // iii. If chunkLength = 2, then
                if chunk_length == 2 {
                    // 1. If index = length, then a. If lastChunkHandling is
                    // "stop-before-partial", then i. Return the Record { [[Read]]: read, ...
                    // [[Error]]: none }. b. Let error ... Return.
                    if index == length {
                        return Ok((read, last_chunk != LastChunk::StopBeforePartial));
                    }
                    // 2. Set char to the substring of string from index to index + 1. 3. If char
                    // is "=", then a. Set index to SkipAsciiWhitespace(string, index + 1).
                    if self.base64_unit(string, index)? == u16::from(b'=') {
                        index = self.skip_ascii_whitespace(string, length, index + 1)?;
                    }
                }
                // iv. If index < length, then 1. Let error ... Return.
                if index < length {
                    return Ok((read, true));
                }
                // v. If lastChunkHandling is "strict", let throwOnExtraBits be true; else let
                // throwOnExtraBits be false. vi. Let decodeResult be
                // Completion(DecodeFinalBase64Chunk(chunk, throwOnExtraBits)). vii. If
                // decodeResult is an abrupt completion, then ... Return the Record with its
                // error. viii. Set bytes to the list-concatenation of bytes and ! decodeResult.
                let strict = last_chunk == LastChunk::Strict;
                if !self.push_final_chunk(bytes, chunk, chunk_length, strict)? {
                    return Ok((read, true));
                }
                // ix. Return the Record { [[Read]]: length, [[Bytes]]: bytes, [[Error]]: none }.
                return Ok((length, false));
            }
            // h. If alphabet is "base64url", then i. If char is either "+" or "/", then ... Else
            // if char is "-", then set char to "+"; else if char is "_", then set char to "/".
            // i. If the sole code unit of char is not an element of the standard base64 alphabet,
            // then 1. Let error ... Return.
            let Some(value) = sextet(unit, alphabet) else {
                return Ok((read, true));
            };
            // j. Let remaining be maxLength - the number of elements in bytes. k. If remaining =
            // 1 and chunkLength = 2, or if remaining = 2 and chunkLength = 3, then i. Return the
            // Record { [[Read]]: read, [[Bytes]]: bytes, [[Error]]: none }.
            let remaining = max_length - bytes.len();
            if (remaining == 1 && chunk_length == 2) || (remaining == 2 && chunk_length == 3) {
                return Ok((read, false));
            }
            // l. Set chunk to the string-concatenation of chunk and char. m. Set chunkLength to
            // the length of chunk.
            let Some(slot) = chunk.get_mut(chunk_length) else {
                return Err(self.fault());
            };
            *slot = value;
            chunk_length += 1;
            // n. If chunkLength = 4, then
            if chunk_length == 4 {
                // i. Set bytes to the list-concatenation of bytes and
                // DecodeFullLengthBase64Chunk(chunk).
                let [first, second, third, fourth] = chunk;
                self.push_byte(bytes, (first << 2) | (second >> 4))?;
                self.push_byte(bytes, ((second & 0x0F) << 4) | (third >> 2))?;
                self.push_byte(bytes, ((third & 0x03) << 6) | fourth)?;
                // ii. Set chunk to the empty String. iii. Set chunkLength to 0. iv. Set read to
                // index. v. If the number of elements in bytes = maxLength, then 1. Return the
                // Record { [[Read]]: read, [[Bytes]]: bytes, [[Error]]: none }.
                chunk_length = 0;
                read = index;
                if bytes.len() == max_length {
                    return Ok((read, false));
                }
            }
        }
    }

    /// FromHex ( string [ , maxLength ] ) (`#sec-fromhex`): the bytes are charged before they are
    /// made, at the most the String can make and `max_length` allow; one step is charged for each
    /// code unit read.
    fn run_from_hex(&mut self, string: StringRef, max_length: usize) -> Completion<Decoded> {
        // 2. Let length be the length of string.
        let length = self.string_length(string)?;
        let mut bytes = self.new_charged_vec::<u8>((length / 2).min(max_length))?;
        // 3. Let bytes be a new empty List. 4. Let read be 0.
        let mut read = 0;
        // 5. If length modulo 2 ≠ 0, then a. Let error be a newly created SyntaxError object. b.
        // Return the Record { [[Read]]: read, [[Bytes]]: bytes, [[Error]]: error }.
        if length % 2 != 0 {
            return Ok(Decoded {
                read,
                bytes,
                failed: true,
            });
        }
        // 6. Repeat, while read < length and the number of elements in bytes < maxLength,
        while read < length && bytes.len() < max_length {
            // a. Let hexits be the substring of string from read to read + 2.
            let high = self.base64_unit(string, read)?;
            let low = self.base64_unit(string, read + 1)?;
            // b. If hexits contains any code units which are not in "0123456789abcdefABCDEF",
            // then i. Let error ... Return.
            let (Some(high), Some(low)) = (hexit(high), hexit(low)) else {
                return Ok(Decoded {
                    read,
                    bytes,
                    failed: true,
                });
            };
            // c. Set read to read + 2. d. Let byte be the integer value represented by hexits in
            // base-16 notation. e. Append byte to bytes.
            read += 2;
            self.push_byte(&mut bytes, (high << 4) | low)?;
        }
        Ok(Decoded {
            read,
            bytes,
            failed: false,
        })
    }

    /// The part of steps 7 to 11 of `fromBase64` and 4 to 8 of `fromHex` after the decoding:
    /// AllocateTypedArray ("Uint8Array", %Uint8Array%, "%Uint8Array.prototype%", resultLength)
    /// with a buffer of the length of `bytes` that holds them. The buffer is a request the
    /// script made through its string, so the memory budget refuses it with a `RangeError`
    /// (`AllocateArrayBuffer`). One step is charged for each 64 bytes copied.
    fn new_uint8_array_of_bytes(&mut self, bytes: &[u8]) -> Completion<Value> {
        let length = bytes.len();
        let constructor = self.current_intrinsic(Intrinsic::ArrayBuffer)?;
        let wanted = u64::try_from(length).unwrap_or(u64::MAX);
        let buffer = self.allocate_array_buffer(constructor, wanted, None)?;
        let mark = self.keep(Value::Object(buffer));
        let made = self.finish_uint8_array(buffer, bytes);
        self.release(mark);
        Ok(Value::Object(made?))
    }

    /// The bytes copied into `buffer`, and the Uint8Array over it.
    fn finish_uint8_array(&mut self, buffer: ObjectRef, bytes: &[u8]) -> Completion<ObjectRef> {
        let length = bytes.len();
        self.charge_bytes_steps(length)?;
        if !self.write_bytes(buffer, 0, bytes) {
            return Err(self.fault());
        }
        let prototype = self.current_intrinsic(Intrinsic::TypedArrayConstructorPrototype(
            ElementType::Uint8,
        ))?;
        self.allocate_typed_array(
            prototype,
            TypedArray {
                buffer,
                element: ElementType::Uint8,
                byte_offset: 0,
                array_length: Some(length),
                byte_length: Some(length),
            },
        )
    }
}

/// Define the functions of this file on `Uint8Array` (`constructor`) and on
/// `Uint8Array.prototype` (`prototype`) of the realm being made: `fromBase64` and `fromHex`
/// (length 1 each), then `setFromBase64` (1), `setFromHex` (1), `toBase64` (0) and `toHex` (0).
pub(crate) fn install<H: Host>(
    agent: &mut Agent<H>,
    making: Making,
    constructor: ObjectRef,
    prototype: ObjectRef,
) -> Completion<()> {
    for (target, name, length, id) in [
        (constructor, "fromBase64", 1, Base64Builtin::FromBase64),
        (constructor, "fromHex", 1, Base64Builtin::FromHex),
        (prototype, "setFromBase64", 1, Base64Builtin::SetFromBase64),
        (prototype, "setFromHex", 1, Base64Builtin::SetFromHex),
        (prototype, "toBase64", 0, Base64Builtin::ToBase64),
        (prototype, "toHex", 0, Base64Builtin::ToHex),
    ] {
        agent.define_builtin_method(
            making,
            target,
            name,
            length,
            BuiltinId::TypedArray(TypedArrayBuiltin::Base64(id)),
        )?;
    }
    Ok(())
}
