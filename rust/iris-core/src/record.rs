//! Schema-backed columns. Record and projection views borrow the same storage.
use crate::{
    AccessError,
    render::{Document, Encoding, Order, Rendered},
};
use gecode_iris_sema::BigInt;
pub use gecode_iris_sema::prepare::{Field, Schema, VariantArm};
use serde_json::{Value as Json, json};

#[derive(Debug, Clone)]
pub struct RecordData {
    pub(crate) schema: Schema,
    pub(crate) columns: Vec<Column>,
}
#[derive(Debug, Clone)]
pub(crate) enum Column {
    /// Ints, and decimals in their stored units.
    Int(Vec<i64>),
    BigInt(Vec<BigInt>),
    Float(Vec<f64>),
    Bool(Vec<bool>),
    String(Vec<String>),
    Record {
        fields: Vec<usize>,
        len: usize,
    },
    /// Value `i` has arm `tags[i]`, and its fields are row `rows[i]` of
    /// that arm's record column `arms[tags[i]]`.
    Variant {
        tags: Vec<usize>,
        rows: Vec<usize>,
        arms: Vec<usize>,
    },
    Array {
        offsets: Vec<usize>,
        element: usize,
    },
    /// Matrix `i` has `shapes[i]` (rows, columns) and its cells, in row
    /// order, at `offsets[i]..offsets[i + 1]` of the int or float column
    /// `element`.
    Matrix {
        shapes: Vec<(usize, usize)>,
        offsets: Vec<usize>,
        element: usize,
    },
    /// Value `i` is present when `offsets[i + 1] > offsets[i]`, and then it
    /// is row `offsets[i]` of `element`.
    Optional {
        offsets: Vec<usize>,
        element: usize,
    },
}
impl Column {
    pub(crate) fn allocate(schema: &Schema, columns: &mut Vec<Column>) -> usize {
        let id = columns.len();
        columns.push(Self::Int(Vec::new()));
        let column = match schema {
            Schema::Int | Schema::Decimal { .. } => Self::Int(Vec::new()),
            Schema::BigInt => Self::BigInt(Vec::new()),
            Schema::Float => Self::Float(Vec::new()),
            Schema::Bool => Self::Bool(Vec::new()),
            Schema::String => Self::String(Vec::new()),
            Schema::Record(fields) => Self::allocate_fields(fields, columns),
            Schema::Variant(arms) => Self::Variant {
                tags: Vec::new(),
                rows: Vec::new(),
                arms: arms
                    .iter()
                    .map(|arm| {
                        let id = columns.len();
                        columns.push(Self::Int(Vec::new()));
                        columns[id] = Self::allocate_fields(&arm.fields, columns);
                        id
                    })
                    .collect(),
            },
            Schema::Array(element) => Self::Array {
                offsets: vec![0],
                element: Self::allocate(element, columns),
            },
            Schema::Matrix(element) => Self::Matrix {
                shapes: Vec::new(),
                offsets: vec![0],
                element: Self::allocate(element, columns),
            },
            Schema::Optional(element) => Self::Optional {
                offsets: vec![0],
                element: Self::allocate(element, columns),
            },
            _ => unreachable!("a schema that this crate does not know"),
        };
        columns[id] = column;
        id
    }
    /// A record column with a column for each of `fields` after it.
    fn allocate_fields(fields: &[Field], columns: &mut Vec<Column>) -> Self {
        Self::Record {
            fields: fields
                .iter()
                .map(|f| Self::allocate(&f.schema, columns))
                .collect(),
            len: 0,
        }
    }
    /// Remove every value, leaving the column as allocated.
    pub(crate) fn clear(&mut self) {
        match self {
            Self::Int(v) => v.clear(),
            Self::BigInt(v) => v.clear(),
            Self::Float(v) => v.clear(),
            Self::Bool(v) => v.clear(),
            Self::String(v) => v.clear(),
            Self::Record { len, .. } => *len = 0,
            Self::Variant { tags, rows, .. } => {
                tags.clear();
                rows.clear();
            }
            Self::Array { offsets, .. } | Self::Optional { offsets, .. } => offsets.truncate(1),
            Self::Matrix {
                shapes, offsets, ..
            } => {
                shapes.clear();
                offsets.truncate(1);
            }
        }
    }
    /// Set aside room for `rows` more values of this column, without the
    /// columns of their elements and fields.
    pub(crate) fn reserve(&mut self, rows: usize) {
        match self {
            Self::Int(v) => v.reserve(rows),
            Self::BigInt(v) => v.reserve(rows),
            Self::Float(v) => v.reserve(rows),
            Self::Bool(v) => v.reserve(rows),
            Self::String(v) => v.reserve(rows),
            Self::Record { .. } => {}
            Self::Variant { tags, rows: at, .. } => {
                tags.reserve(rows);
                at.reserve(rows);
            }
            Self::Array { offsets, .. } | Self::Optional { offsets, .. } => offsets.reserve(rows),
            Self::Matrix {
                shapes, offsets, ..
            } => {
                shapes.reserve(rows);
                offsets.reserve(rows);
            }
        }
    }
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Int(v) => v.len(),
            Self::BigInt(v) => v.len(),
            Self::Float(v) => v.len(),
            Self::Bool(v) => v.len(),
            Self::String(v) => v.len(),
            Self::Record { len, .. } => *len,
            Self::Variant { tags, .. } => tags.len(),
            Self::Array { offsets, .. } | Self::Optional { offsets, .. } => offsets.len() - 1,
            Self::Matrix { shapes, .. } => shapes.len(),
        }
    }
    /// Replace each optional layer of the `storage` schema that `public`
    /// makes required by its element column, below the column `id` that
    /// holds `storage`. Returns the column that then holds `public`. Every
    /// value of a replaced layer must be present.
    pub(crate) fn relink(
        columns: &mut [Column],
        storage: &Schema,
        public: &Schema,
        id: usize,
    ) -> usize {
        match (storage, public) {
            (Schema::Optional(storage), Schema::Optional(public)) => {
                let Column::Optional { element, .. } = columns[id] else {
                    unreachable!("optional column")
                };
                let element = Self::relink(columns, storage, public, element);
                if let Column::Optional { element: old, .. } = &mut columns[id] {
                    *old = element;
                }
                id
            }
            (Schema::Optional(storage), public) => {
                let Column::Optional {
                    element,
                    ref offsets,
                } = columns[id]
                else {
                    unreachable!("optional column")
                };
                debug_assert!(offsets.windows(2).all(|ends| ends[1] == ends[0] + 1));
                Self::relink(columns, storage, public, element)
            }
            (Schema::Array(storage), Schema::Array(public)) => {
                let Column::Array { element, .. } = columns[id] else {
                    unreachable!("array column")
                };
                let element = Self::relink(columns, storage, public, element);
                if let Column::Array { element: old, .. } = &mut columns[id] {
                    *old = element;
                }
                id
            }
            (Schema::Record(storage), Schema::Record(public)) => {
                Self::relink_fields(columns, storage, public, id);
                id
            }
            // A public variant keeps the arms that a check left possible,
            // in their order, and every value has one of them.
            (Schema::Variant(storage), Schema::Variant(public)) => {
                let Column::Variant { ref arms, .. } = columns[id] else {
                    unreachable!("variant column")
                };
                let mut kept = Vec::with_capacity(public.len());
                let mut renumbered = vec![usize::MAX; storage.len()];
                let mut tags = storage.iter();
                let mut arm = usize::MAX;
                for (at, public) in public.iter().enumerate() {
                    let skipped = tags
                        .position(|arm| arm.tag == public.tag)
                        .expect("a public arm is a storage arm");
                    arm = arm.wrapping_add(skipped + 1);
                    renumbered[arm] = at;
                    kept.push((arm, arms[arm]));
                }
                for (arm, column) in &kept {
                    Self::relink_fields(
                        columns,
                        &storage[*arm].fields,
                        &public[renumbered[*arm]].fields,
                        *column,
                    );
                }
                if let Column::Variant { tags, arms, .. } = &mut columns[id] {
                    for tag in tags.iter_mut() {
                        debug_assert_ne!(renumbered[*tag], usize::MAX);
                        *tag = renumbered[*tag];
                    }
                    *arms = kept.into_iter().map(|(_, column)| column).collect();
                }
                id
            }
            _ => id,
        }
    }
    /// [`relink`](Self::relink) each field of the record column `id`.
    fn relink_fields(columns: &mut [Column], storage: &[Field], public: &[Field], id: usize) {
        let Column::Record { ref fields, .. } = columns[id] else {
            unreachable!("record column")
        };
        let mut fields = fields.clone();
        for ((field, storage), public) in fields.iter_mut().zip(storage).zip(public) {
            *field = Self::relink(columns, &storage.schema, &public.schema, *field);
        }
        if let Column::Record { fields: old, .. } = &mut columns[id] {
            *old = fields;
        }
    }
}
/// A borrowed value of a read result: a record, a variant, an array, an
/// optional value, a matrix or a scalar, as its [`schema`](Self::schema)
/// says. Its `Debug` form is its plain JSON.
#[derive(Clone, Copy)]
pub struct RecordRef<'a> {
    schema: &'a Schema,
    columns: &'a [Column],
    column: usize,
    row: usize,
}
impl std::fmt::Debug for RecordRef<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RecordRef({})", self.to_json())
    }
}
impl RecordData {
    pub fn schema(&self) -> &Schema {
        &self.schema
    }
    pub fn root(&self) -> RecordRef<'_> {
        RecordRef {
            schema: &self.schema,
            columns: &self.columns,
            column: 0,
            row: 0,
        }
    }
    pub fn to_json(&self) -> Json {
        self.root().to_json()
    }
    pub fn canonical(&self) -> Json {
        let order = Order::new(&self.schema);
        serde_json::to_value(self.document(&order)).expect("JSON of read data")
    }
    /// The canonical document of this data, with `order` that of its schema.
    pub(crate) fn document<'a>(&'a self, order: &'a Order) -> Document<Rendered<'a>> {
        Document {
            data: self.rendered(order),
            iris: "1.0",
            schema: schema_json(&self.schema),
        }
    }
    /// The canonical JSON of the root record alone, without the envelope.
    pub(crate) fn rendered<'a>(&'a self, order: &'a Order) -> Rendered<'a> {
        Rendered {
            value: self.root(),
            order,
            encoding: Encoding::Canonical,
        }
    }
}
impl<'a> RecordRef<'a> {
    /// The declared shape of this value, which decides its valid accessors.
    pub fn schema(self) -> &'a Schema {
        self.schema
    }
    /// Borrow each field and its value in declaration order. The fields of
    /// a variant are those of its selected arm.
    pub fn fields(self) -> Result<impl ExactSizeIterator<Item = (&'a Field, Self)>, AccessError> {
        let (schema, fields, row) = self.members()?;
        Ok(schema
            .iter()
            .zip(fields)
            .map(move |(field, &column)| (field, self.at(&field.schema, column, row))))
    }
    /// The fields of a record or of a variant's selected arm, the column of
    /// each and its row in them.
    pub(crate) fn members(self) -> Result<(&'a [Field], &'a [usize], usize), AccessError> {
        let (schema, column, row) = match (self.schema, &self.columns[self.column]) {
            (Schema::Record(schema), Column::Record { .. }) => (schema, self.column, self.row),
            (Schema::Variant(schema), Column::Variant { tags, rows, arms }) => {
                let arm = tags[self.row];
                (&schema[arm].fields, arms[arm], rows[self.row])
            }
            _ => return Err(AccessError::ExpectedRecord),
        };
        let Column::Record { fields, .. } = &self.columns[column] else {
            unreachable!("a record column")
        };
        Ok((schema, fields, row))
    }
    /// The value at `row` of `column`, which has `schema`.
    pub(crate) fn at(self, schema: &'a Schema, column: usize, row: usize) -> Self {
        Self {
            schema,
            column,
            row,
            ..self
        }
    }
    pub(crate) fn column(self) -> &'a Column {
        &self.columns[self.column]
    }
    pub(crate) fn row(self) -> usize {
        self.row
    }
    /// This value, that of a present optional, or `None` for an absent one.
    pub(crate) fn present(self) -> Option<Self> {
        self.optional().unwrap_or(Some(self))
    }
    /// The field `name` of a record, or of the selected arm of a variant.
    /// A field that only other arms declare is
    /// [`AccessError::UnselectedArm`].
    pub fn field(self, name: &str) -> Result<Self, AccessError> {
        if let Some((_, value)) = self.fields()?.find(|(field, _)| field.name == name) {
            return Ok(value);
        }
        Err(match self.schema {
            Schema::Variant(arms)
                if arms
                    .iter()
                    .any(|arm| arm.fields.iter().any(|field| field.name == name)) =>
            {
                AccessError::UnselectedArm(name.into())
            }
            _ => AccessError::UnknownEntry(name.into()),
        })
    }
    /// The selected arm of a variant: its tag and the schema of its fields.
    pub fn arm(self) -> Result<&'a VariantArm, AccessError> {
        match (self.schema, &self.columns[self.column]) {
            (Schema::Variant(arms), Column::Variant { tags, .. }) => Ok(&arms[tags[self.row]]),
            _ => Err(AccessError::ExpectedVariant),
        }
    }
    /// The field at `position` of a record, in declaration order, without
    /// a search by name.
    pub(crate) fn field_at(self, position: usize) -> Option<Self> {
        let (Schema::Record(schema), Column::Record { fields, .. }) =
            (self.schema, &self.columns[self.column])
        else {
            return None;
        };
        Some(Self {
            schema: &schema.get(position)?.schema,
            column: *fields.get(position)?,
            ..self
        })
    }
    /// The selected arm of a variant and its position among the variant's
    /// arms.
    pub(crate) fn selected_arm(self) -> Result<(&'a VariantArm, usize), AccessError> {
        match (self.schema, &self.columns[self.column]) {
            (Schema::Variant(arms), Column::Variant { tags, .. }) => {
                Ok((&arms[tags[self.row]], tags[self.row]))
            }
            _ => Err(AccessError::ExpectedVariant),
        }
    }
    pub fn index(self, index: usize) -> Result<Self, AccessError> {
        let (Schema::Array(schema), Column::Array { offsets, element }) =
            (self.schema, &self.columns[self.column])
        else {
            return Err(AccessError::ExpectedArray);
        };
        let start = offsets[self.row];
        let end = offsets[self.row + 1];
        if index >= end - start {
            return Err(AccessError::IndexOutOfBounds);
        }
        Ok(Self {
            schema,
            columns: self.columns,
            column: *element,
            row: start + index,
        })
    }
    pub fn len(self) -> Result<usize, AccessError> {
        match &self.columns[self.column] {
            Column::Array { offsets, .. } => Ok(offsets[self.row + 1] - offsets[self.row]),
            _ => Err(AccessError::ExpectedArray),
        }
    }
    pub fn is_empty(self) -> Result<bool, AccessError> {
        Ok(self.len()? == 0)
    }
    pub fn as_int(self) -> Result<i64, AccessError> {
        match &self.columns[self.column] {
            Column::Int(v) => Ok(v[self.row]),
            _ => Err(AccessError::ExpectedInt),
        }
    }
    /// An exact big integer.
    pub fn as_bigint(self) -> Result<&'a BigInt, AccessError> {
        match &self.columns[self.column] {
            Column::BigInt(v) => Ok(&v[self.row]),
            _ => Err(AccessError::ExpectedBigInt),
        }
    }
    /// A finite float. A decimal is an int in its stored units.
    pub fn as_float(self) -> Result<f64, AccessError> {
        match &self.columns[self.column] {
            Column::Float(v) => Ok(v[self.row]),
            _ => Err(AccessError::ExpectedFloat),
        }
    }
    pub fn as_bool(self) -> Result<bool, AccessError> {
        match &self.columns[self.column] {
            Column::Bool(v) => Ok(v[self.row]),
            _ => Err(AccessError::ExpectedBool),
        }
    }
    pub fn as_str(self) -> Result<&'a str, AccessError> {
        match &self.columns[self.column] {
            Column::String(v) => Ok(&v[self.row]),
            _ => Err(AccessError::ExpectedString),
        }
    }
    /// The value of an optional field or element, or `None` when it is
    /// absent.
    pub fn optional(self) -> Result<Option<Self>, AccessError> {
        let (Schema::Optional(schema), Column::Optional { offsets, element }) =
            (self.schema, &self.columns[self.column])
        else {
            return Err(AccessError::ExpectedOptional);
        };
        let start = offsets[self.row];
        Ok((offsets[self.row + 1] > start).then_some(Self {
            schema,
            columns: self.columns,
            column: *element,
            row: start,
        }))
    }
    pub fn as_int_matrix(self) -> Result<IntMatrix<'a>, AccessError> {
        let Column::Int(values) = self.matrix_element()? else {
            return Err(AccessError::ExpectedInt);
        };
        Ok(self.matrix_over(values))
    }
    pub fn as_float_matrix(self) -> Result<FloatMatrix<'a>, AccessError> {
        let Column::Float(values) = self.matrix_element()? else {
            return Err(AccessError::ExpectedFloat);
        };
        Ok(self.matrix_over(values))
    }
    pub fn as_bigint_matrix(self) -> Result<BigIntMatrix<'a>, AccessError> {
        let Column::BigInt(values) = self.matrix_element()? else {
            return Err(AccessError::ExpectedBigInt);
        };
        Ok(self.matrix_over(values))
    }
    /// The column that holds the cells of this matrix.
    fn matrix_element(self) -> Result<&'a Column, AccessError> {
        match &self.columns[self.column] {
            Column::Matrix { element, .. } => Ok(&self.columns[*element]),
            _ => Err(AccessError::ExpectedMatrix),
        }
    }
    /// This matrix, with its cells in `values`, the values of its element
    /// column.
    fn matrix_over<T>(self, values: &'a [T]) -> Matrix<'a, T> {
        let Column::Matrix {
            shapes, offsets, ..
        } = &self.columns[self.column]
        else {
            unreachable!("a matrix column")
        };
        let (rows, columns) = shapes[self.row];
        Matrix {
            rows,
            columns,
            cells: &values[offsets[self.row]..offsets[self.row + 1]],
        }
    }
    /// The column that holds this array's elements and their rows in it.
    pub(crate) fn elements(self) -> Option<(&'a Column, std::ops::Range<usize>)> {
        let Column::Array { offsets, element } = &self.columns[self.column] else {
            return None;
        };
        Some((
            &self.columns[*element],
            offsets[self.row]..offsets[self.row + 1],
        ))
    }
    pub fn iter(self) -> Result<impl ExactSizeIterator<Item = Self>, AccessError> {
        Ok((0..self.len()?)
            .map(move |i| self.index(i).expect("index comes from this array's length")))
    }
    /// Validate a field path against the schema, including beneath empty arrays.
    pub fn project(self, path: &'a [&'a str]) -> Result<Projection<'a>, AccessError> {
        let projection = Projection { value: self, path };
        projection.column(&mut [])?;
        Ok(projection)
    }
    /// The plain JSON of this value, with matrices as their rows.
    pub fn to_json(self) -> Json {
        let rendered = Rendered {
            value: self,
            order: &Order::new(self.schema),
            encoding: Encoding::Plain,
        };
        serde_json::to_value(rendered).expect("JSON of read data")
    }
}
/// Consecutive values of one column: a value, or all the elements of
/// consecutive arrays.
#[derive(Clone, Copy)]
pub(crate) struct Rows<'a> {
    /// The first value, whose row is past the column when there is none.
    first: RecordRef<'a>,
    len: usize,
}
impl<'a> Rows<'a> {
    /// `value` alone.
    pub(crate) fn one(value: RecordRef<'a>) -> Self {
        Self {
            first: value,
            len: 1,
        }
    }
    pub(crate) fn len(self) -> usize {
        self.len
    }
    /// The first value, of at least one.
    pub(crate) fn first(self) -> RecordRef<'a> {
        self.first
    }
    /// The field at `position` of each of these records.
    pub(crate) fn field_at(self, position: usize) -> Option<Self> {
        Some(Self {
            first: self.first.field_at(position)?,
            len: self.len,
        })
    }
    /// The elements of all these arrays.
    pub(crate) fn elements(self) -> Option<Self> {
        let Schema::Array(schema) = self.first.schema else {
            return None;
        };
        let Column::Array { offsets, element } = self.first.column() else {
            return None;
        };
        let start = offsets[self.first.row];
        Some(Self {
            first: self.first.at(schema, *element, start),
            len: offsets[self.first.row + self.len] - start,
        })
    }
    pub(crate) fn iter(self) -> impl ExactSizeIterator<Item = RecordRef<'a>> {
        let Self { first, len } = self;
        (0..len).map(move |i| first.at(first.schema, first.column, first.row + i))
    }
    /// These values when they are ints or decimals that are never absent.
    pub(crate) fn ints(self) -> Option<&'a [i64]> {
        match self.first.column() {
            Column::Int(values) => Some(&values[self.first.row..][..self.len]),
            _ => None,
        }
    }
}
/// A borrowed matrix: its shape and its cells in row order.
#[derive(Debug, PartialEq, Eq)]
pub struct Matrix<'a, T> {
    rows: usize,
    columns: usize,
    cells: &'a [T],
}
/// A matrix of int cells, or of decimal cells in their stored units.
pub type IntMatrix<'a> = Matrix<'a, i64>;
/// A matrix of finite float cells.
pub type FloatMatrix<'a> = Matrix<'a, f64>;
/// A matrix of exact big integer cells.
pub type BigIntMatrix<'a> = Matrix<'a, BigInt>;
// A borrowed view copies whatever its cells are; a derive would require
// `T: Copy`.
impl<T> Clone for Matrix<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Matrix<'_, T> {}
impl<'a, T> Matrix<'a, T> {
    /// The number of rows and columns, retained when there are no rows.
    pub fn shape(self) -> (usize, usize) {
        (self.rows, self.columns)
    }
    /// Every cell in row order.
    pub fn cells(self) -> &'a [T] {
        self.cells
    }
    pub fn row(self, index: usize) -> Option<&'a [T]> {
        (index < self.rows).then(|| &self.cells[index * self.columns..][..self.columns])
    }
    /// Each row in order, including the empty rows of a matrix with no
    /// columns.
    pub fn rows(self) -> impl ExactSizeIterator<Item = &'a [T]> {
        (0..self.rows).map(move |index| &self.cells[index * self.columns..][..self.columns])
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Projection<'a> {
    value: RecordRef<'a>,
    path: &'a [&'a str],
}
impl<'a> Projection<'a> {
    // The column links determine which offsets apply, even when there are no rows.
    fn column(self, levels: &mut [&'a [usize]]) -> Result<(&'a Column, usize), AccessError> {
        let RecordRef {
            mut schema,
            columns,
            mut column,
            ..
        } = self.value;
        let mut path = self.path.iter();
        let mut rank = 0;
        loop {
            if let (Schema::Array(child), Column::Array { offsets, element }) =
                (schema, &columns[column])
            {
                if let Some(level) = levels.get_mut(rank) {
                    *level = offsets;
                }
                rank += 1;
                schema = child;
                column = *element;
                continue;
            }
            let Some(name) = path.next() else {
                return Ok((&columns[column], rank));
            };
            // A variant of one arm stores its values in order in that
            // arm's record. Other variants select their arms row by row.
            let record = match (schema, &columns[column]) {
                (Schema::Record(fields), _) => Some((fields, column)),
                (Schema::Variant(arms), Column::Variant { arms: records, .. }) => match &arms[..] {
                    [arm] => Some((&arm.fields, records[0])),
                    _ => return Err(AccessError::VariantProjection((*name).into())),
                },
                _ => None,
            };
            let Some((
                fields,
                Column::Record {
                    fields: children, ..
                },
            )) = record.map(|(fields, column)| (fields, &columns[column]))
            else {
                return Err(AccessError::UnknownEntry((*name).into()));
            };
            let slot = fields
                .iter()
                .position(|f| f.name == *name)
                .ok_or_else(|| AccessError::UnknownEntry((*name).into()))?;
            schema = &fields[slot].schema;
            column = children[slot];
        }
    }

    /// Borrow each row of a two-dimensional integer projection in order.
    pub fn int_rows(self) -> Result<impl ExactSizeIterator<Item = &'a [i64]>, AccessError> {
        let mut levels: [&[usize]; 2] = [&[]; 2];
        let (column, rank) = self.column(&mut levels)?;
        if rank != 2 {
            return Err(AccessError::ExpectedRows);
        }
        let Column::Int(values) = column else {
            return Err(AccessError::ExpectedInt);
        };
        let [outer, inner] = levels;
        let row = self.value.row;
        let ranges = &inner[outer[row]..=outer[row + 1]];
        Ok(ranges.windows(2).map(|ends| &values[ends[0]..ends[1]]))
    }

    fn before_array(mut self) -> Result<Self, AccessError> {
        while !matches!(self.value.schema, Schema::Array(_)) {
            let Some((name, tail)) = self.path.split_first() else {
                break;
            };
            self.value = self.value.field(name)?;
            self.path = tail;
        }
        Ok(self)
    }
    pub fn index(self, index: usize) -> Result<Self, AccessError> {
        let selected = self.before_array()?;
        Ok(Self {
            value: selected.value.index(index)?,
            path: selected.path,
        })
    }
    pub fn len(self) -> Result<usize, AccessError> {
        self.before_array()?.value.len()
    }
    pub fn is_empty(self) -> Result<bool, AccessError> {
        Ok(self.len()? == 0)
    }
    pub fn value(self) -> Result<RecordRef<'a>, AccessError> {
        let mut value = self.value;
        for name in self.path {
            value = value.field(name)?;
        }
        Ok(value)
    }
    pub fn to_json(self) -> Result<Json, AccessError> {
        if matches!(self.value.schema, Schema::Array(_)) {
            self.value
                .iter()?
                .map(|value| {
                    Self {
                        value,
                        path: self.path,
                    }
                    .to_json()
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Json::Array)
        } else if let Some((name, tail)) = self.path.split_first() {
            Self {
                value: self.value.field(name)?,
                path: tail,
            }
            .to_json()
        } else {
            Ok(self.value.to_json())
        }
    }
}
pub fn schema_json(schema: &Schema) -> Json {
    match schema {
        Schema::Int => json!("int"),
        Schema::BigInt => json!("bigint"),
        Schema::Float => json!("float"),
        Schema::Decimal { places } => json!({"type": "int", "places": places}),
        Schema::Bool => json!("bool"),
        Schema::String => json!("string"),
        Schema::Array(element) => json!({ "array": schema_json(element) }),
        Schema::Matrix(element) => json!({ "matrix": schema_json(element) }),
        Schema::Optional(element) => json!({ "optional": schema_json(element) }),
        Schema::Record(fields) => record_schema_json(fields),
        Schema::Variant(arms) => {
            let arms: Vec<Json> = arms
                .iter()
                .map(|arm| json!([arm.tag, record_schema_json(&arm.fields)]))
                .collect();
            json!({ "variant": arms })
        }
        _ => unreachable!("a schema that this crate does not know"),
    }
}
/// The schema JSON of a record of `fields`.
fn record_schema_json(fields: &[Field]) -> Json {
    let fields: Vec<Json> = fields
        .iter()
        .map(|Field { name, schema }| json!([name, schema_json(schema)]))
        .collect();
    json!({ "record": fields })
}
