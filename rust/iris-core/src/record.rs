//! Schema-backed columns. Record and projection views borrow the same storage.
use crate::AccessError;
pub use gecode_iris_sema::prepare::{Field, Schema};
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
    Float(Vec<f64>),
    Bool(Vec<bool>),
    String(Vec<String>),
    Record {
        fields: Vec<usize>,
        len: usize,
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
            Schema::Float => Self::Float(Vec::new()),
            Schema::Bool => Self::Bool(Vec::new()),
            Schema::String => Self::String(Vec::new()),
            Schema::Record(fields) => Self::Record {
                fields: fields
                    .iter()
                    .map(|f| Self::allocate(&f.schema, columns))
                    .collect(),
                len: 0,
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
        };
        columns[id] = column;
        id
    }
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Int(v) => v.len(),
            Self::Float(v) => v.len(),
            Self::Bool(v) => v.len(),
            Self::String(v) => v.len(),
            Self::Record { len, .. } => *len,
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
                id
            }
            _ => id,
        }
    }
}
/// How a JSON document writes values whose plain and canonical forms
/// differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding {
    /// Matrices as their rows.
    Plain,
    /// Matrices with their shape, which survives zero rows.
    Canonical,
}
#[derive(Debug, Clone, Copy)]
pub struct RecordRef<'a> {
    schema: &'a Schema,
    columns: &'a [Column],
    column: usize,
    row: usize,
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
        let data = self.root().render(Encoding::Canonical);
        json!({"iris":"1.0", "schema": schema_json(&self.schema), "data": data})
    }
}
impl<'a> RecordRef<'a> {
    /// The declared shape of this value, which decides its valid accessors.
    pub fn schema(self) -> &'a Schema {
        self.schema
    }
    /// Borrow each field and its value in declaration order.
    pub fn fields(self) -> Result<impl ExactSizeIterator<Item = (&'a Field, Self)>, AccessError> {
        let (Schema::Record(schema), Column::Record { fields, .. }) =
            (self.schema, &self.columns[self.column])
        else {
            return Err(AccessError::ExpectedRecord);
        };
        Ok(schema.iter().zip(fields).map(move |(field, &column)| {
            (
                field,
                Self {
                    schema: &field.schema,
                    column,
                    ..self
                },
            )
        }))
    }
    pub fn field(self, name: &str) -> Result<Self, AccessError> {
        self.fields()?
            .find(|(field, _)| field.name == name)
            .map(|(_, value)| value)
            .ok_or_else(|| AccessError::UnknownEntry(name.into()))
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
        self.render(Encoding::Plain)
    }
    fn render(self, encoding: Encoding) -> Json {
        match (self.schema, &self.columns[self.column]) {
            (Schema::Int | Schema::Decimal { .. }, Column::Int(v)) => json!(v[self.row]),
            (Schema::Float, Column::Float(v)) => json!(v[self.row]),
            (Schema::Bool, Column::Bool(v)) => json!(v[self.row]),
            (Schema::String, Column::String(v)) => json!(v[self.row]),
            // An absent field has no member.
            (Schema::Record(_), Column::Record { .. }) => Json::Object(
                self.fields()
                    .expect("record schema")
                    .filter_map(|(field, value)| {
                        let value = value.render(encoding);
                        (!value.is_null()).then(|| (field.name.clone(), value))
                    })
                    .collect(),
            ),
            (Schema::Optional(_), Column::Optional { .. }) => {
                match self.optional().expect("optional schema") {
                    Some(value) => value.render(encoding),
                    None => Json::Null,
                }
            }
            (Schema::Array(_), Column::Array { .. }) => Json::Array(
                self.iter()
                    .expect("array schema")
                    .map(|element| element.render(encoding))
                    .collect(),
            ),
            (Schema::Matrix(element), Column::Matrix { .. }) => match **element {
                Schema::Float => {
                    matrix_json(self.as_float_matrix().expect("float matrix"), encoding)
                }
                _ => matrix_json(self.as_int_matrix().expect("int matrix"), encoding),
            },
            _ => unreachable!("column storage is constructed from its schema"),
        }
    }
}
/// The JSON of `matrix`: its rows, after its shape in canonical JSON.
fn matrix_json<T: serde::Serialize>(matrix: Matrix<'_, T>, encoding: Encoding) -> Json {
    let rows: Vec<_> = matrix.rows().collect();
    match encoding {
        Encoding::Plain => json!(rows),
        Encoding::Canonical => json!({"shape": matrix.shape(), "rows": rows}),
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
            let (
                Schema::Record(fields),
                Column::Record {
                    fields: children, ..
                },
            ) = (schema, &columns[column])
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
        Schema::Float => json!("float"),
        Schema::Decimal { places } => json!({"type": "int", "places": places}),
        Schema::Bool => json!("bool"),
        Schema::String => json!("string"),
        Schema::Array(element) => json!({ "array": schema_json(element) }),
        Schema::Matrix(element) => json!({ "matrix": schema_json(element) }),
        Schema::Optional(element) => json!({ "optional": schema_json(element) }),
        Schema::Record(fields) => {
            let fields: Vec<Json> = fields
                .iter()
                .map(|Field { name, schema }| json!([name, schema_json(schema)]))
                .collect();
            json!({ "record": fields })
        }
    }
}
