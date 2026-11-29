//! BigInt records and the key BigInts of `Map` and `Set` (ECMA-262 6.1.6.2,
//! `#sec-ecmascript-language-types-bigint-type`; `docs/design/engine.md`, decision 4, "Heap": an
//! arena per kind of thing, `BigInt` digits among them, and "Memory budget": `BigInt` limbs
//! charged). Written by `story:bigint-values-and-literals`.
//!
//! A BigInt is a primitive: its record is made once and never changed. It holds the value as
//! `swell-num` computes it ([`BigInt`]: a sign and limbs of 64 bits, least significant first)
//! and owns the room of its limbs, 8 bytes a limb ([`owned_bytes`]), charged with the record's
//! slot before it is stored ([`Heap::new_bigint_record`]) and credited by the sweep that frees
//! it.
//!
//! `Map` and `Set` compare their keys by SameValueZero (`#sec-samevaluezero`), under which two
//! BigInts of one value are one key (`object/keyed_entries.rs`). As the atom table does for
//! Strings (`heap/string.rs`), the heap keeps one key BigInt per value ([`BigIntKeys`]): the
//! first BigInt of that value a table took as a key. An entry owns a copy of the value's sign
//! and limbs, through which a lookup hashes and compares in place, and the handle of the key
//! BigInt, which it holds weakly: the sweep that frees the key BigInt drops the entry and
//! credits its copy. A table's trace lists each of its keys, so the key BigInt, and with it the
//! entry, lives while a table holds the key.
//!
//! Kind site of the collector: [`BigIntRecord::trace`] reports nothing, since a BigInt holds no
//! handle.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::borrow::Borrow;
use core::hash::{Hash, Hasher};

use swell_num::bigint::BigInt;

use super::accounting::{Accounting, OverBudget};
use super::arena::{Access, Arena, Handle};
use super::collect::Mark;
use super::map::KeyedMap;
use super::{Heap, store};
use crate::value::BigIntRef;

/// The record of a BigInt: its value, which nothing changes.
pub(crate) struct BigIntRecord {
    pub(crate) value: BigInt,
}

impl BigIntRecord {
    /// Kind site of the collector: a BigInt holds no handle.
    pub(crate) fn trace(&self, mark: &mut Mark) {
        mark.count("heap/bigint.rs BigIntRecord::trace");
    }

    /// The record of 0n, for the tests of the collector.
    #[cfg(test)]
    pub(crate) fn for_test() -> BigIntRecord {
        BigIntRecord {
            value: BigInt::zero(),
        }
    }
}

/// The bytes a record of `value` owns beside its slot: the room of its limbs, 8 bytes each.
pub(crate) fn owned_bytes(value: &BigInt) -> u64 {
    value.room().saturating_mul(8)
}

impl Heap {
    /// Store a record of `value`: the room of its limbs, with the arena's growth when it has no
    /// room, charged before the record is stored ([`store`]); over the budget nothing is stored
    /// and the value is dropped.
    pub(crate) fn new_bigint_record(&mut self, value: BigInt) -> Result<BigIntRef, OverBudget> {
        let bytes = owned_bytes(&value);
        let record = BigIntRecord { value };
        let handle = store(&mut self.accounting, &mut self.bigints, record, bytes)?;
        Ok(BigIntRef { handle })
    }

    /// The value of the BigInt `value`; `Err` for a stale handle.
    pub(crate) fn bigint(&self, value: BigIntRef) -> Result<&BigInt, Access> {
        self.bigints.get(value.handle).map(|record| &record.value)
    }

    /// The key BigInt of the value of `value` if the table of keys has one, or `None`: hashed
    /// and compared in place. Makes nothing, charges nothing and allocates nothing. `Err` for a
    /// stale handle.
    pub(crate) fn bigint_key_of(&self, value: BigIntRef) -> Result<Option<BigIntRef>, Access> {
        let found = self.bigint_keys.find(self.bigint(value)?);
        Ok(found
            .filter(|&handle| self.bigints.get(handle).is_ok())
            .map(|handle| BigIntRef { handle }))
    }

    /// The key BigInt of the value of `value`: found ([`Heap::bigint_key_of`]), or `value`
    /// itself, made the key of its value by a new entry. A new entry charges first the growth of
    /// the table when it has no room, which stays charged, then the copy of the value's limbs,
    /// which the sweep that frees the key credits. Over the budget nothing is entered. `Err`
    /// for a stale handle.
    pub(crate) fn intern_bigint(
        &mut self,
        value: BigIntRef,
    ) -> Result<Result<BigIntRef, OverBudget>, Access> {
        if let Some(key) = self.bigint_key_of(value)? {
            return Ok(Ok(key));
        }
        // The record is read through its field, so the accounting and the table of keys can be
        // borrowed beside it.
        let number = &self.bigints.get(value.handle)?.value;
        let key = match new_key(&mut self.accounting, &mut self.bigint_keys, number) {
            Ok(key) => key,
            Err(over) => return Ok(Err(over)),
        };
        let entry_bytes = key.bytes();
        // The table has room for the entry, so the insertion allocates nothing; an entry whose
        // BigInt is gone is replaced, and what it was charged given back.
        match self
            .bigint_keys
            .map
            .insert(key, (value.handle, entry_bytes))
        {
            Ok(replaced) => {
                if let Some((_, old_bytes)) = replaced {
                    self.accounting.credit(old_bytes);
                }
                Ok(Ok(value))
            }
            Err(over) => {
                self.accounting.credit(entry_bytes);
                Ok(Err(over))
            }
        }
    }
}

/// The key of a new entry of the table of keys for `value`: when the table has no room its
/// growth is charged first and stays charged, then the key's limbs are charged and copied into
/// it. Over the budget nothing more is charged.
fn new_key(
    accounting: &mut Accounting,
    keys: &mut BigIntKeys,
    value: &BigInt,
) -> Result<KeyValue, OverBudget> {
    let limbs = value.limbs();
    let entry_bytes = u64::try_from(limbs.len())
        .unwrap_or(u64::MAX)
        .saturating_mul(8);
    let growth = keys.growth();
    let growth_bytes = growth.map_or(0, |to| keys.growth_bytes(to));
    accounting.charge(growth_bytes.saturating_add(entry_bytes))?;
    if let Some(to) = growth
        && keys.grow(to).is_err()
    {
        accounting.credit(growth_bytes.saturating_add(entry_bytes));
        return Err(OverBudget);
    }
    let mut copy: Vec<u64> = Vec::new();
    #[expect(
        clippy::disallowed_methods,
        reason = "the key's copy of the limbs, charged as `entry_bytes` before it is reserved"
    )]
    if copy.try_reserve_exact(limbs.len()).is_err() {
        accounting.credit(entry_bytes);
        return Err(OverBudget);
    }
    copy.extend_from_slice(limbs);
    Ok(KeyValue {
        negative: value.is_negative(),
        limbs: copy.into_boxed_slice(),
    })
}

/// The key of an entry of the table of keys: a copy of the value's sign and limbs, which the
/// entry owns.
struct KeyValue {
    negative: bool,
    limbs: Box<[u64]>,
}

impl KeyValue {
    /// The bytes the key owns: its limbs, 8 bytes each.
    fn bytes(&self) -> u64 {
        u64::try_from(self.limbs.len())
            .unwrap_or(u64::MAX)
            .saturating_mul(8)
    }
}

/// A value the table of keys hashes and compares: the key of an entry, and the value of a
/// BigInt a lookup asks for, read in place.
trait KeyText {
    fn parts(&self) -> (bool, &[u64]);
}

impl KeyText for KeyValue {
    fn parts(&self) -> (bool, &[u64]) {
        (self.negative, &self.limbs)
    }
}

impl KeyText for BigInt {
    fn parts(&self) -> (bool, &[u64]) {
        (self.is_negative(), self.limbs())
    }
}

/// Feed `state` the sign, the number of limbs and each limb: the same words for a key and for
/// the value it is a copy of.
fn hash_parts<H: Hasher>((negative, limbs): (bool, &[u64]), state: &mut H) {
    state.write_u8(u8::from(negative));
    state.write_usize(limbs.len());
    for &limb in limbs {
        state.write_u64(limb);
    }
}

impl Hash for dyn KeyText + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_parts(self.parts(), state);
    }
}

impl PartialEq for dyn KeyText + '_ {
    fn eq(&self, other: &Self) -> bool {
        self.parts() == other.parts()
    }
}

impl Eq for dyn KeyText + '_ {}

impl Hash for KeyValue {
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_parts(self.parts(), state);
    }
}

impl PartialEq for KeyValue {
    fn eq(&self, other: &Self) -> bool {
        self.parts() == other.parts()
    }
}

impl Eq for KeyValue {}

impl<'a> Borrow<dyn KeyText + 'a> for KeyValue {
    fn borrow(&self) -> &(dyn KeyText + 'a) {
        self
    }
}

/// The fewest entries the table of keys grows to.
const MIN_KEYS: usize = 16;

/// The map of the table of keys.
type Table = KeyedMap<KeyValue, (Handle, u64)>;

/// The table of keys: a value to the BigInt that is its key, with the bytes the entry's copy
/// owns. Charged by capacity as the atom table is (`heap/string.rs`, `Atoms`): before it grows
/// its room doubles and the table's growth is charged ([`KeyedMap::table_bytes_for`]); those
/// bytes stay charged while the agent lives. It is not shrunk on sweep: shrinking a `KeyedMap`
/// would move it to a new table, an allocation inside a collection.
pub(crate) struct BigIntKeys {
    map: Table,
    /// The entries the table was charged room for.
    room: usize,
}

impl BigIntKeys {
    /// An empty table keyed by `hash_key`.
    pub(crate) fn new(hash_key: &[u8; 16]) -> BigIntKeys {
        BigIntKeys {
            map: KeyedMap::new(hash_key),
            room: 0,
        }
    }

    /// The room the table grows to before it takes another entry, or `None` while it has room.
    fn growth(&self) -> Option<usize> {
        if self.map.len() < self.room && !self.rehash_grows() {
            return None;
        }
        Some(self.room.saturating_mul(2).max(MIN_KEYS))
    }

    /// Whether the next insertion would move the table to a larger one by itself: a sweep
    /// leaves buckets marked deleted, which the map counts against its room
    /// ([`KeyedMap::spare`]); with no spare room it rehashes in place while its entries and the
    /// new one fill at most half of what the table holds, and otherwise grows, to the table of
    /// twice the room, which is then charged first (as `Atoms::rehash_grows`).
    fn rehash_grows(&self) -> bool {
        self.map.spare() == 0 && self.map.len() >= Table::full_capacity_for(self.room) / 2
    }

    /// The bytes of the table with room for `to` entries less those of the table now.
    fn growth_bytes(&self, to: usize) -> u64 {
        Table::table_bytes_for(to).saturating_sub(Table::table_bytes_for(self.room))
    }

    /// Reserve room for `to` entries (its bytes charged before, [`BigIntKeys::growth_bytes`]).
    fn grow(&mut self, to: usize) -> Result<(), OverBudget> {
        self.map.reserve(to.saturating_sub(self.map.len()))?;
        self.room = to;
        Ok(())
    }

    /// The counting build: the bytes the table's room was charged.
    #[cfg(test)]
    pub(crate) fn room_charge(&self) -> u64 {
        Table::table_bytes_for(self.room)
    }

    /// The bytes of the table's buckets that hold no entry, which the live reading leaves out:
    /// the table charged less a bucket, its entry and its control byte, per entry.
    pub(crate) fn room_bytes(&self) -> u64 {
        type Entry = (KeyValue, (Handle, u64));
        let table = Table::table_bytes_for(self.room);
        let entry = u64::try_from(size_of::<Entry>().saturating_add(1)).unwrap_or(u64::MAX);
        let entries = u64::try_from(self.map.len()).unwrap_or(u64::MAX);
        table.saturating_sub(entries.saturating_mul(entry))
    }

    /// The entry of `value`: the handle of its key BigInt, found in place.
    fn find(&self, value: &BigInt) -> Option<Handle> {
        let text: &dyn KeyText = value;
        self.map.get(text).map(|&(handle, _)| handle)
    }

    /// Drop every entry whose key BigInt the sweep freed, and answer the bytes their copies
    /// owned; the table keeps its room. Pushes nothing and allocates nothing.
    pub(crate) fn sweep(&mut self, bigints: &Arena<BigIntRecord>) -> u64 {
        let mut credited: u64 = 0;
        self.map.retain(|_, &mut (handle, bytes)| {
            let alive = bigints.get(handle).is_ok();
            if !alive {
                credited = credited.saturating_add(bytes);
            }
            alive
        });
        credited
    }
}
