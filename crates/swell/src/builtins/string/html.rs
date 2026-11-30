//! The Annex B methods of `String.prototype` that make a String from the this value and one
//! more value (ECMA-262 B.2.2, `#sec-additional-properties-of-the-string.prototype-object`),
//! the group of `story:annexb-string-and-escape-functions`: `substr`
//! (`#sec-string.prototype.substr`) and the thirteen HTML methods, `anchor`, `big`, `blink`,
//! `bold`, `fixed`, `fontcolor`, `fontsize`, `italics`, `link`, `small`, `strike`, `sub` and
//! `sup` (`#sec-string.prototype.anchor` to `#sec-string.prototype.sup`), each by CreateHTML
//! (`#sec-createhtml`). The group defines nothing on `%String%`. `trimLeft` and `trimRight`
//! are not of this group: they are the function objects of `trimStart` and `trimEnd`
//! (`builtins/string/mod.rs`).
//!
//! Limits and steps: the length of the result of CreateHTML is known before a unit is copied,
//! from the lengths of the this String and of the attribute value and the number of `"` in the
//! value, and is asked of `string_length` and of the memory budget as a whole first
//! ([`Agent::exact_builder`]): past `string_length` a `RangeError`, past the memory budget
//! `Terminated(MemoryBudget)`, and no unit is copied before either. The attribute value is
//! read with a step per code unit charged before the read ([`Agent::charged_units`]); every
//! String of the result is appended by a step per code unit written, the this String read in
//! place. `substr` appends the range it takes by the same step per code unit.

use crate::builtins::Method;
use crate::builtins::object::argument;
use crate::builtins::string::StringBuilder;
use crate::host::agent::Agent;
use crate::host::outcome::Completion;
use crate::host::{ErrorKind, Host, Termination};
use crate::ops::conversion::clamp_index;
use crate::value::{ObjectRef, Value};

/// The builtins of this group, by their steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HtmlBuiltin {
    /// `String.prototype.anchor ( name )` (B.2.2.2).
    Anchor,
    /// `String.prototype.big ( )` (B.2.2.3).
    Big,
    /// `String.prototype.blink ( )` (B.2.2.4).
    Blink,
    /// `String.prototype.bold ( )` (B.2.2.5).
    Bold,
    /// `String.prototype.fixed ( )` (B.2.2.6).
    Fixed,
    /// `String.prototype.fontcolor ( colour )` (B.2.2.7).
    Fontcolor,
    /// `String.prototype.fontsize ( size )` (B.2.2.8).
    Fontsize,
    /// `String.prototype.italics ( )` (B.2.2.9).
    Italics,
    /// `String.prototype.link ( url )` (B.2.2.10).
    Link,
    /// `String.prototype.small ( )` (B.2.2.11).
    Small,
    /// `String.prototype.strike ( )` (B.2.2.12).
    Strike,
    /// `String.prototype.sub ( )` (B.2.2.13).
    Sub,
    /// `String.prototype.sup ( )` (B.2.2.14).
    Sup,
    /// `String.prototype.substr ( start, length )` (B.2.2.1).
    Substr,
}

/// The methods this group defines on `%String%`, in the order of their clauses: none.
pub(crate) const CONSTRUCTOR_METHODS: &[Method<HtmlBuiltin>] = &[];

/// The methods this group defines on `%String.prototype%`, in the order of their clauses, each
/// with the "length" its clause heading gives (the required parameters, clause 18).
pub(crate) const PROTOTYPE_METHODS: &[Method<HtmlBuiltin>] = &[
    ("substr", 2, HtmlBuiltin::Substr),
    ("anchor", 1, HtmlBuiltin::Anchor),
    ("big", 0, HtmlBuiltin::Big),
    ("blink", 0, HtmlBuiltin::Blink),
    ("bold", 0, HtmlBuiltin::Bold),
    ("fixed", 0, HtmlBuiltin::Fixed),
    ("fontcolor", 1, HtmlBuiltin::Fontcolor),
    ("fontsize", 1, HtmlBuiltin::Fontsize),
    ("italics", 0, HtmlBuiltin::Italics),
    ("link", 1, HtmlBuiltin::Link),
    ("small", 0, HtmlBuiltin::Small),
    ("strike", 0, HtmlBuiltin::Strike),
    ("sub", 0, HtmlBuiltin::Sub),
    ("sup", 0, HtmlBuiltin::Sup),
];

/// The arguments CreateHTML takes of an HTML method, besides the this value: its name in a
/// TypeError, the tag, and the attribute whose value is the method's argument, if it has one.
struct Html {
    method: &'static str,
    tag: &'static str,
    attribute: Option<&'static str>,
}

impl HtmlBuiltin {
    /// The CreateHTML call of the method (B.2.2.2 to B.2.2.14), or `None` for `substr`.
    fn html(self) -> Option<Html> {
        let (method, tag, attribute) = match self {
            HtmlBuiltin::Anchor => ("String.prototype.anchor", "a", Some("name")),
            HtmlBuiltin::Big => ("String.prototype.big", "big", None),
            HtmlBuiltin::Blink => ("String.prototype.blink", "blink", None),
            HtmlBuiltin::Bold => ("String.prototype.bold", "b", None),
            HtmlBuiltin::Fixed => ("String.prototype.fixed", "tt", None),
            HtmlBuiltin::Fontcolor => ("String.prototype.fontcolor", "font", Some("color")),
            HtmlBuiltin::Fontsize => ("String.prototype.fontsize", "font", Some("size")),
            HtmlBuiltin::Italics => ("String.prototype.italics", "i", None),
            HtmlBuiltin::Link => ("String.prototype.link", "a", Some("href")),
            HtmlBuiltin::Small => ("String.prototype.small", "small", None),
            HtmlBuiltin::Strike => ("String.prototype.strike", "strike", None),
            HtmlBuiltin::Sub => ("String.prototype.sub", "sub", None),
            HtmlBuiltin::Sup => ("String.prototype.sup", "sup", None),
            HtmlBuiltin::Substr => return None,
        };
        Some(Html {
            method,
            tag,
            attribute,
        })
    }
}

/// The code unit of `"` (U+0022 QUOTATION MARK).
const QUOTATION_MARK: u16 = 0x22;

impl<H: Host> Agent<H> {
    /// The steps of the builtins of this group; not inlined, so that the frame of
    /// `run_string_builtin` does not grow with its arms.
    #[inline(never)]
    pub(crate) fn run_string_html_builtin(
        &mut self,
        id: HtmlBuiltin,
        _function: ObjectRef,
        this: Value,
        args: &[Value],
        _new_target: Option<ObjectRef>,
    ) -> Completion<Value> {
        match id.html() {
            Some(html) => self.create_html(this, args, &html),
            None => self.string_substr(this, args),
        }
    }

    /// An empty builder with room for a result of exactly `length` code units, asked of both
    /// limits before a unit is copied: a length above `string_length` throws a `RangeError`;
    /// room for that length is charged to the memory budget before it is made
    /// ([`Agent::reserve_builder`]), and one the budget refuses ends the run in
    /// `Terminated(MemoryBudget)`.
    pub(crate) fn exact_builder(&mut self, length: u64) -> Completion<StringBuilder> {
        if length > self.limits.string_length {
            return Err(self.throw_error(
                ErrorKind::RangeError,
                "the string would be longer than string_length",
            ));
        }
        let mut builder = StringBuilder::new();
        let Ok(units) = usize::try_from(length) else {
            return Err(self.terminate(Termination::MemoryBudget));
        };
        self.reserve_builder(&mut builder, units)?;
        Ok(builder)
    }

    /// CreateHTML ( contents, tag, attribute, attributeValue ) (`#sec-createhtml`) for the
    /// this value `this` and the method `html`, whose argument, where it has an attribute,
    /// is the first of `args`.
    fn create_html(&mut self, this: Value, args: &[Value], html: &Html) -> Completion<Value> {
        // 1. Perform ? RequireObjectCoercible(string). 2. Let S be ? ToString(string).
        let string = self.this_string(this, html.method)?;
        // 3. Let p1 be the string-concatenation of "<" and tag. 4. If attribute is not the
        // empty String, then a. Let V be ? ToString(value): it may run code, S is kept. The
        // units of V are read with a step per unit charged before.
        let value = match html.attribute {
            None => None,
            Some(_) => {
                let keep = self.keep(Value::String(string));
                let value = self.to_string(argument(args, 0));
                self.release(keep);
                Some(self.charged_units(value?)?)
            }
        };
        // The length of the result: "<" tag ">" S "</" tag ">", and for an attribute " "
        // attribute "=" and a quotation mark, V with each `"` as `&quot;` (5 units more), and a
        // quotation mark. Known before a unit is copied.
        let tag_units = u64::try_from(html.tag.len()).unwrap_or(u64::MAX);
        let string_units = u64::try_from(self.string_length(string)?).unwrap_or(u64::MAX);
        let mut length = tag_units
            .saturating_mul(2)
            .saturating_add(string_units)
            .saturating_add(5);
        if let (Some(attribute), Some(value)) = (html.attribute, &value) {
            let quotes = value.iter().filter(|&&unit| unit == QUOTATION_MARK).count();
            length = length
                .saturating_add(u64::try_from(attribute.len()).unwrap_or(u64::MAX))
                .saturating_add(4)
                .saturating_add(u64::try_from(value.len()).unwrap_or(u64::MAX))
                .saturating_add(u64::try_from(quotes).unwrap_or(u64::MAX).saturating_mul(5));
        }
        let mut result = self.exact_builder(length)?;
        self.append_str(&mut result, "<")?;
        self.append_str(&mut result, html.tag)?;
        if let (Some(attribute), Some(value)) = (html.attribute, &value) {
            // 4. b. Let escapedV be the String value that is the same as V except that each
            // occurrence of the code unit 0x0022 (QUOTATION MARK) in V has been replaced with
            // the six code unit sequence "&quot;". c. Set p1 to the string-concatenation of p1,
            // the code unit 0x0020 (SPACE), attribute, "=", the code unit 0x0022, escapedV and
            // the code unit 0x0022.
            self.append_str(&mut result, " ")?;
            self.append_str(&mut result, attribute)?;
            self.append_str(&mut result, "=\"")?;
            let mut run = 0;
            for (k, &unit) in value.iter().enumerate() {
                if unit == QUOTATION_MARK {
                    self.append_units(&mut result, value.get(run..k).unwrap_or(&[]))?;
                    self.append_str(&mut result, "&quot;")?;
                    run = k + 1;
                }
            }
            self.append_units(&mut result, value.get(run..).unwrap_or(&[]))?;
            self.append_str(&mut result, "\"")?;
        }
        // 5. Let p2 be the string-concatenation of p1 and ">". 6. Let p3 be the
        // string-concatenation of p2 and S.
        self.append_str(&mut result, ">")?;
        self.append_string(&mut result, string)?;
        // 7. Let p4 be the string-concatenation of p3, "</", tag and ">". 8. Return p4.
        self.append_str(&mut result, "</")?;
        self.append_str(&mut result, html.tag)?;
        self.append_str(&mut result, ">")?;
        Ok(Value::String(self.finish_string(result)?))
    }

    /// `String.prototype.substr ( start, length )` (`#sec-string.prototype.substr`).
    #[inline(never)]
    fn string_substr(&mut self, this: Value, args: &[Value]) -> Completion<Value> {
        // 1. Let obj be the this value. 2. Perform ? RequireObjectCoercible(obj). 3. Let
        // string be ? ToString(obj). 4. Let size be the length of string.
        let string = self.this_string(this, "String.prototype.substr")?;
        let size = self.string_length(string)?;
        // 5 to 7. The arguments may run code; string is kept.
        let keep = self.keep(Value::String(string));
        let range = self.substr_range(args, size);
        self.release(keep);
        let (start, end) = range?;
        // 8. Return the substring of string from intStart to intEnd: the range appended by a
        // step per code unit, the String read in place. An empty range is the empty String.
        let mut result = StringBuilder::new();
        if start < end {
            self.append_string_range(&mut result, string, start, end)?;
        }
        Ok(Value::String(self.finish_string(result)?))
    }

    /// Steps 5 to 7 of `substr`: intStart and intEnd for a String of `size` code units.
    fn substr_range(&mut self, args: &[Value], size: usize) -> Completion<(usize, usize)> {
        // 5. Let intStart be ? ToClampedIndex(start, size) (`#sec-toclampedindex`): -∞ is 0, a
        // negative number counts from the end, the rest is clamped to size.
        let int_start = self.to_integer_or_infinity(argument(args, 0))?;
        let start = clamp_index(
            if int_start < 0.0 {
                size as f64 + int_start
            } else {
                int_start
            },
            size,
        );
        // 6. If length is undefined, let intLength be size; else let intLength be the result of
        // clamping ? ToIntegerOrInfinity(length) between 0 and size.
        let length = match argument(args, 1) {
            Value::Undefined => size,
            length => clamp_index(self.to_integer_or_infinity(length)?, size),
        };
        // 7. Let intEnd be min(intStart + intLength, size).
        Ok((start, start.saturating_add(length).min(size)))
    }
}
