//! The origins of the values of one column, packed so that the origin of a
//! token takes no more memory than an int.
use super::{Origin, ValueLocation, ValuePart};

/// The origin of each value of a column.
#[derive(Debug, Clone, Default)]
pub(super) struct Origins {
    /// A tag in the lowest bits of each and its fields above them.
    packed: Vec<u64>,
    /// The origins with a field too large to pack.
    spilled: Vec<Origin>,
}
const TAG_BITS: u32 = 3;
const NONE: u64 = 0;
const COMPUTED: u64 = 1;
/// The offset in the bits above the tag.
const START: u64 = 2;
/// The length in the 16 bits above the tag and the start above it.
const TOKEN: u64 = 3;
/// A whole value: its column in the 20 bits above the tag and its row
/// above it.
const VALUE: u64 = 4;
/// The index in `spilled`.
const SPILLED: u64 = 5;
const LENGTH_BITS: u32 = 16;
const COLUMN_BITS: u32 = 20;

/// `high` above the `bits` bits of `low`, above `tag`, if they fit.
fn pack(tag: u64, high: usize, low: usize, bits: u32) -> Option<u64> {
    let (high, low) = (high as u64, low as u64);
    (low >> bits == 0 && high >> (u64::BITS - bits - TAG_BITS) == 0)
        .then_some((high << bits | low) << TAG_BITS | tag)
}
/// The two fields that `pack` packed.
fn unpack(packed: u64, bits: u32) -> (usize, usize) {
    let fields = packed >> TAG_BITS;
    (
        (fields >> bits) as usize,
        (fields & ((1 << bits) - 1)) as usize,
    )
}
impl Origins {
    pub(super) fn len(&self) -> usize {
        self.packed.len()
    }
    #[inline]
    pub(super) fn push(&mut self, origin: Origin) {
        let packed = self.pack(origin);
        self.packed.push(packed);
    }
    #[inline]
    pub(super) fn get(&self, row: usize) -> Option<Origin> {
        let packed = *self.packed.get(row)?;
        Some(match packed & ((1 << TAG_BITS) - 1) {
            NONE => Origin::None,
            COMPUTED => Origin::Computed,
            START => Origin::Start((packed >> TAG_BITS) as usize),
            TOKEN => {
                let (start, len) = unpack(packed, LENGTH_BITS);
                Origin::Token(start..start + len)
            }
            VALUE => {
                let (row, column) = unpack(packed, COLUMN_BITS);
                Origin::Value(ValueLocation::new(column, row))
            }
            _ => self.spilled[(packed >> TAG_BITS) as usize].clone(),
        })
    }
    /// Replace the origin of the value at `row`.
    pub(super) fn set(&mut self, row: usize, origin: Origin) {
        self.packed[row] = self.pack(origin);
    }
    pub(super) fn pop(&mut self) {
        self.packed.pop();
    }
    pub(super) fn clear(&mut self) {
        self.packed.clear();
        self.spilled.clear();
    }
    /// The packed origins, and the one of a value without an origin.
    pub(super) fn packed(&mut self) -> (&mut Vec<u64>, u64) {
        (&mut self.packed, NONE)
    }
    #[inline]
    fn pack(&mut self, origin: Origin) -> u64 {
        let packed = match &origin {
            Origin::None => Some(NONE),
            Origin::Computed => Some(COMPUTED),
            Origin::Start(at) => pack(START, *at, 0, 0),
            Origin::Token(bytes) => pack(TOKEN, bytes.start, bytes.len(), LENGTH_BITS),
            Origin::Value(location) if location.part == ValuePart::Whole => {
                pack(VALUE, location.row, location.column, COLUMN_BITS)
            }
            Origin::Value(_) => None,
        };
        packed.unwrap_or_else(|| {
            self.spilled.push(origin);
            ((self.spilled.len() - 1) as u64) << TAG_BITS | SPILLED
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Origin, Origins, ValueLocation, ValuePart};

    #[test]
    fn keeps_every_origin() {
        let row = |part| {
            Origin::Value(ValueLocation {
                part,
                ..ValueLocation::new(3, 4)
            })
        };
        let kept = [
            Origin::None,
            Origin::Computed,
            Origin::Start(0),
            Origin::Start(usize::MAX >> 4),
            Origin::Token(7..7),
            Origin::Token(7..7 + 0xffff),
            Origin::Value(ValueLocation::new(0xf_ffff, 9)),
        ];
        let spilled = [
            Origin::Start(usize::MAX),
            Origin::Token(7..7 + 0x1_0000),
            Origin::Token(usize::MAX - 1..usize::MAX),
            Origin::Value(ValueLocation::new(0x10_0000, 9)),
            row(ValuePart::MatrixRow(5)),
            row(ValuePart::Missing { arm: 1, slot: 2 }),
        ];
        let mut origins = Origins::default();
        for origin in kept.iter().chain(&spilled) {
            origins.push(origin.clone());
        }
        // Offsets of a 32-bit host all fit.
        if usize::BITS == 64 {
            assert_eq!(origins.spilled.len(), spilled.len());
        }
        for (row, origin) in kept.iter().chain(&spilled).enumerate() {
            assert_eq!(origins.get(row).as_ref(), Some(origin));
        }
        assert_eq!(origins.get(origins.len()), None);
        origins.set(1, Origin::Start(8));
        assert_eq!(origins.get(1), Some(Origin::Start(8)));
    }
}
