use gecode_iris_syntax::shown_text;
use std::fmt;

/// Owned typed leaves with cumulative row offsets, outermost level first.
#[derive(Debug, Clone)]
pub struct Value {
    pub(crate) leaves: LeafStorage,
    pub(crate) levels: Vec<ArrayLevel>,
}
#[derive(Debug, Clone)]
pub(crate) enum LeafStorage {
    Int(Vec<i64>),
    Float(Vec<f64>),
    String(Vec<String>),
}
#[derive(Debug, Clone)]
pub(crate) struct ArrayLevel {
    pub offsets: Vec<usize>,
}
#[derive(Debug, Clone, Copy)]
pub struct ValueRef<'a> {
    pub(crate) value: &'a Value,
    pub(crate) level: usize,
    pub(crate) row: usize,
}
#[derive(Debug, Clone)]
pub struct Entry {
    pub(crate) name: String,
    pub(crate) value: Value,
}
#[derive(Debug, Default, Clone)]
pub struct Data {
    pub(crate) record: Option<crate::record::RecordData>,
    pub(crate) entries: Vec<Entry>,
    /// The work units the read of this data charged, from which rendering
    /// for the same operation continues; 0 for other data.
    pub(crate) work: u64,
}
/// An invalid entry lookup, path, or requested value type in successfully read data.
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
    Unsupported(&'static str),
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
            Self::Unsupported(feature) => write!(f, "{feature} is not supported for Iris 1.0 data"),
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

/// A value's leaves, borrowed in storage order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Leaves<'a> {
    Int(&'a [i64]),
    Float(&'a [f64]),
    String(&'a [String]),
}

/// Columns that do not form a valid value, or entries that do not form valid data.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ColumnError {
    /// The outermost level does not have exactly two offsets.
    RootLevel,
    /// A level's first offset is not 0.
    LevelStart { level: usize },
    /// A level's offsets decrease.
    DecreasingOffsets { level: usize },
    /// A level does not have one more offset than the rows of the level above.
    LevelLength {
        level: usize,
        expected: usize,
        actual: usize,
    },
    /// The leaf count differs from the innermost level's last offset, or from 1 for a scalar.
    LeafCount { expected: usize, actual: usize },
    /// A float leaf is infinite or NaN.
    NonFiniteFloat,
    /// Two entries have the same name.
    DuplicateEntry(String),
}
impl fmt::Display for ColumnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RootLevel => f.write_str("level 0 must have exactly two offsets"),
            Self::LevelStart { level } => write!(f, "level {level} does not start at 0"),
            Self::DecreasingOffsets { level } => write!(f, "level {level} has decreasing offsets"),
            Self::LevelLength {
                level,
                expected,
                actual,
            } => write!(
                f,
                "level {level} has {actual} offsets, but the level above requires {expected}"
            ),
            Self::LeafCount { expected, actual } => {
                write!(f, "expected {expected} leaves, but there are {actual}")
            }
            Self::NonFiniteFloat => f.write_str("float leaves must be finite"),
            Self::DuplicateEntry(name) => write!(f, "duplicate entry '{}'", shown_text(name)),
        }
    }
}
impl std::error::Error for ColumnError {}

impl Data {
    pub(crate) fn from_record(record: crate::record::RecordData) -> Self {
        Self {
            record: Some(record),
            entries: Vec::new(),
            work: 0,
        }
    }
    pub fn record(&self) -> Option<&crate::record::RecordData> {
        self.record.as_ref()
    }
    /// Data from entries in definition order; names must be unique.
    pub fn from_entries(entries: Vec<Entry>) -> Result<Self, ColumnError> {
        let mut names = std::collections::HashSet::with_capacity(entries.len());
        for entry in &entries {
            if !names.insert(entry.name.as_str()) {
                return Err(ColumnError::DuplicateEntry(entry.name.clone()));
            }
        }
        Ok(Self {
            entries,
            record: None,
            work: 0,
        })
    }
    /// Only data constructed with [`Self::from_entries`] has flat columns.
    /// For a read result, iterate the root record's fields instead.
    pub fn flat_entries(&self) -> Option<&[Entry]> {
        self.record.is_none().then_some(&self.entries)
    }
    pub fn value(&self, name: &str, path: &[usize]) -> Result<ValueRef<'_>, AccessError> {
        self.flat_entries()
            .ok_or(AccessError::Unsupported("flat value access"))?
            .iter()
            .find(|e| e.name == name)
            .ok_or_else(|| AccessError::UnknownEntry(name.into()))?
            .value
            .select(path)
    }
    pub fn int(&self, name: &str) -> Result<i64, AccessError> {
        if let Some(record) = &self.record {
            return record.root().field(name)?.as_int();
        }
        self.value(name, &[])?.as_int()
    }
    pub fn ints(&self, name: &str, path: &[usize]) -> Result<&[i64], AccessError> {
        self.value(name, path)?.as_ints()
    }
}
impl Entry {
    pub fn new(name: impl Into<String>, value: Value) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn value(&self) -> &Value {
        &self.value
    }
}
/// Column constructors and views. A value has one level of cumulative offsets
/// per array level, outermost first. Level 0 is `[0, n]` for `n` rows; each
/// later level has one more offset than the rows of the level above, which is
/// that level's last offset. The innermost last offset counts the leaves; a
/// scalar has no levels and one leaf.
impl Value {
    pub fn from_ints(leaves: Vec<i64>, levels: Vec<Vec<usize>>) -> Result<Self, ColumnError> {
        Self::from_columns(LeafStorage::Int(leaves), levels)
    }
    /// Float leaves must be finite, as every read value is.
    pub fn from_floats(leaves: Vec<f64>, levels: Vec<Vec<usize>>) -> Result<Self, ColumnError> {
        if !leaves.iter().all(|leaf| leaf.is_finite()) {
            return Err(ColumnError::NonFiniteFloat);
        }
        Self::from_columns(LeafStorage::Float(leaves), levels)
    }
    pub fn from_strings(leaves: Vec<String>, levels: Vec<Vec<usize>>) -> Result<Self, ColumnError> {
        Self::from_columns(LeafStorage::String(leaves), levels)
    }
    fn from_columns(leaves: LeafStorage, levels: Vec<Vec<usize>>) -> Result<Self, ColumnError> {
        let mut rows = None;
        for (level, offsets) in levels.iter().enumerate() {
            let expected = rows.map_or(2, |rows: usize| rows.saturating_add(1));
            if offsets.len() != expected {
                return Err(if level == 0 {
                    ColumnError::RootLevel
                } else {
                    ColumnError::LevelLength {
                        level,
                        expected,
                        actual: offsets.len(),
                    }
                });
            }
            if offsets[0] != 0 {
                return Err(ColumnError::LevelStart { level });
            }
            if offsets.windows(2).any(|pair| pair[0] > pair[1]) {
                return Err(ColumnError::DecreasingOffsets { level });
            }
            rows = offsets.last().copied();
        }
        let value = Self {
            leaves,
            levels: levels
                .into_iter()
                .map(|offsets| ArrayLevel { offsets })
                .collect(),
        };
        let expected = rows.unwrap_or(1);
        if value.leaf_count() != expected {
            return Err(ColumnError::LeafCount {
                expected,
                actual: value.leaf_count(),
            });
        }
        Ok(value)
    }
    pub fn leaves(&self) -> Leaves<'_> {
        match &self.leaves {
            LeafStorage::Int(v) => Leaves::Int(v),
            LeafStorage::Float(v) => Leaves::Float(v),
            LeafStorage::String(v) => Leaves::String(v),
        }
    }
    /// Each level's cumulative offsets, outermost first.
    pub fn levels(&self) -> impl ExactSizeIterator<Item = &[usize]> {
        self.levels.iter().map(|level| level.offsets.as_slice())
    }
}
impl Value {
    pub(crate) fn leaf_count(&self) -> usize {
        match &self.leaves {
            LeafStorage::Int(v) => v.len(),
            LeafStorage::Float(v) => v.len(),
            LeafStorage::String(v) => v.len(),
        }
    }
    pub fn depth(&self) -> usize {
        self.levels.len()
    }
    pub fn value_type(&self) -> &'static str {
        match self.leaves {
            LeafStorage::Int(_) => "int",
            LeafStorage::Float(_) => "float",
            LeafStorage::String(_) => "string",
        }
    }
    pub fn select(&self, path: &[usize]) -> Result<ValueRef<'_>, AccessError> {
        let mut selected = ValueRef {
            value: self,
            level: 0,
            row: 0,
        };
        for &index in path {
            let range = selected.children()?;
            if index >= range.len() {
                return Err(AccessError::IndexOutOfBounds);
            }
            selected.row = range.start + index;
            selected.level += 1;
        }
        Ok(selected)
    }
}
impl<'a> ValueRef<'a> {
    pub fn depth(self) -> usize {
        self.value.depth() - self.level
    }
    pub fn value_type(self) -> &'static str {
        self.value.value_type()
    }
    /// The type of this value as a message names it: `int`, `array of float`
    /// or `2-dimensional array of string`.
    pub fn size(self) -> Result<usize, AccessError> {
        Ok(self.children()?.len())
    }
    pub fn as_int(self) -> Result<i64, AccessError> {
        self.require_scalar()?;
        match &self.value.leaves {
            LeafStorage::Int(v) => Ok(v[self.row]),
            _ => Err(AccessError::ExpectedInt),
        }
    }
    pub fn as_float(self) -> Result<f64, AccessError> {
        self.require_scalar()?;
        match &self.value.leaves {
            LeafStorage::Float(v) => Ok(v[self.row]),
            _ => Err(AccessError::ExpectedFloat),
        }
    }
    pub fn as_str(self) -> Result<&'a str, AccessError> {
        self.require_scalar()?;
        match &self.value.leaves {
            LeafStorage::String(v) => Ok(&v[self.row]),
            _ => Err(AccessError::ExpectedString),
        }
    }
    pub fn as_ints(self) -> Result<&'a [i64], AccessError> {
        if self.depth() != 1 {
            return Err(AccessError::ExpectedArray);
        }
        let range = self.children()?;
        match &self.value.leaves {
            LeafStorage::Int(v) => Ok(&v[range]),
            _ => Err(AccessError::ExpectedInt),
        }
    }
    pub fn as_floats(self) -> Result<&'a [f64], AccessError> {
        if self.depth() != 1 {
            return Err(AccessError::ExpectedArray);
        }
        let range = self.children()?;
        match &self.value.leaves {
            LeafStorage::Float(v) => Ok(&v[range]),
            _ => Err(AccessError::ExpectedFloat),
        }
    }
    pub fn as_strs(self) -> Result<&'a [String], AccessError> {
        if self.depth() != 1 {
            return Err(AccessError::ExpectedArray);
        }
        let range = self.children()?;
        match &self.value.leaves {
            LeafStorage::String(v) => Ok(&v[range]),
            _ => Err(AccessError::ExpectedString),
        }
    }
    /// The number of rows of an array, or 0 for a scalar.
    pub fn len(self) -> usize {
        self.children().map_or(0, |range| range.len())
    }
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
    /// The row at `index`, or `None` when this is a scalar or `index` is out of
    /// bounds. Arrays of any depth are walked one level at a time.
    pub fn get(self, index: usize) -> Option<Self> {
        let range = self.children().ok()?;
        (index < range.len()).then_some(Self {
            value: self.value,
            level: self.level + 1,
            row: range.start + index,
        })
    }
    /// The row at `index`, panicking like slice indexing when there is none.
    pub fn row(self, index: usize) -> Self {
        self.get(index).unwrap_or_else(|| {
            panic!(
                "row index {index} is out of bounds for a value of {} rows",
                self.len()
            )
        })
    }
    pub fn rows(self) -> impl ExactSizeIterator<Item = Self> {
        (0..self.len()).map(move |index| self.row(index))
    }
    pub(crate) fn children(self) -> Result<std::ops::Range<usize>, AccessError> {
        let level = self
            .value
            .levels
            .get(self.level)
            .ok_or(AccessError::ExpectedArray)?;
        Ok(level.offsets[self.row]..level.offsets[self.row + 1])
    }
    fn require_scalar(self) -> Result<(), AccessError> {
        if self.depth() == 0 {
            Ok(())
        } else {
            Err(AccessError::ExpectedScalar)
        }
    }
}
#[cfg(test)]
impl Value {
    pub(crate) fn empty(_: &str) -> Self {
        Self::from_ints(vec![], vec![vec![0, 0]]).unwrap()
    }
    pub(crate) fn int(value: i64) -> Self {
        Self::from_ints(vec![value], vec![]).unwrap()
    }
    pub(crate) fn string(value: String) -> Self {
        Self::from_strings(vec![value], vec![]).unwrap()
    }
    pub(crate) fn set_dimensions(&mut self, dimensions: &[usize]) {
        let mut rows = 1;
        self.levels = dimensions
            .iter()
            .map(|width| {
                let offsets = (0..=rows).map(|i| i * width).collect();
                rows *= width;
                ArrayLevel { offsets }
            })
            .collect();
    }
}
