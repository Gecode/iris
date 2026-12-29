use crate::record::RecordData;
use gecode_iris_syntax::shown_text;
use std::fmt;

/// The result of a read: one record, which [`record`](Self::record) borrows
/// and typed handles read with [`get`](Self::get).
#[derive(Debug, Clone)]
pub struct Data {
    pub(crate) record: RecordData,
    /// The work units the read of this data charged, from which rendering
    /// for the same operation continues; 0 for data of `read_all`.
    pub(crate) work: u64,
}
impl Data {
    /// `record` as data, from which rendering starts a budget of its own.
    pub(crate) fn from_record(record: RecordData) -> Self {
        Self { record, work: 0 }
    }
    /// The record that this data holds.
    pub fn record(&self) -> &RecordData {
        &self.record
    }
}
/// A field, index or value type that successfully read data does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AccessError {
    UnknownEntry(String),
    IndexOutOfBounds,
    ExpectedArray,
    ExpectedRows,
    ExpectedMatrix,
    ExpectedRecord,
    ExpectedOptional,
    ExpectedBool,
    ExpectedInt,
    ExpectedBigInt,
    ExpectedFloat,
    ExpectedString,
    ExpectedScalar,
    ExpectedVariant,
    /// A field that only arms other than the selected one declare.
    UnselectedArm(String),
    /// A projection to this field through a variant of several arms, whose
    /// values select their arms one by one.
    VariantProjection(String),
    /// A required field with no value.
    Absent,
    /// A handle whose value type differs from the field's.
    ValueType,
    /// A handle whose depth differs from the number of arrays its path
    /// crosses.
    Depth,
}
impl fmt::Display for AccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absent => f.write_str("the field has no value"),
            Self::ValueType => f.write_str("the handle's value type differs from the field's"),
            Self::Depth => f.write_str("the handle's depth differs from the field's"),
            Self::UnknownEntry(name) => write!(f, "unknown entry '{}'", shown_text(name)),
            Self::IndexOutOfBounds => f.write_str("path index out of bounds"),
            Self::ExpectedArray => f.write_str("expected an array"),
            Self::ExpectedRows => f.write_str("expected a two-dimensional array"),
            Self::ExpectedMatrix => f.write_str("expected a matrix"),
            Self::ExpectedRecord => f.write_str("expected a record"),
            Self::ExpectedOptional => f.write_str("expected an optional value"),
            Self::ExpectedBool => f.write_str("expected a boolean"),
            Self::ExpectedInt => f.write_str("expected integer leaves"),
            Self::ExpectedBigInt => f.write_str("expected a big integer"),
            Self::ExpectedFloat => f.write_str("expected float leaves"),
            Self::ExpectedString => f.write_str("expected string leaves"),
            Self::ExpectedScalar => f.write_str("expected a scalar"),
            Self::ExpectedVariant => f.write_str("expected a variant"),
            Self::VariantProjection(name) => write!(
                f,
                "a projection to '{}' cannot pass through a variant of several arms",
                shown_text(name)
            ),
            Self::UnselectedArm(name) => write!(
                f,
                "field '{}' belongs to an arm that is not selected",
                shown_text(name)
            ),
        }
    }
}
impl std::error::Error for AccessError {}
