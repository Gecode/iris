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
    Int(Vec<i64>),
    Bool(Vec<bool>),
    String(Vec<String>),
    Record { fields: Vec<usize>, len: usize },
    Array { offsets: Vec<usize>, element: usize },
}
impl Column {
    pub(crate) fn allocate(schema: &Schema, columns: &mut Vec<Column>) -> usize {
        let id = columns.len();
        columns.push(Self::Int(Vec::new()));
        let column = match schema {
            Schema::Int => Self::Int(Vec::new()),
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
        };
        columns[id] = column;
        id
    }
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Int(v) => v.len(),
            Self::Bool(v) => v.len(),
            Self::String(v) => v.len(),
            Self::Record { len, .. } => *len,
            Self::Array { offsets, .. } => offsets.len() - 1,
        }
    }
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
        json!({"iris":"1.0", "schema": schema_json(&self.schema), "data": self.to_json()})
    }
}
impl<'a> RecordRef<'a> {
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
    pub fn to_json(self) -> Json {
        match (self.schema, &self.columns[self.column]) {
            (Schema::Int, Column::Int(v)) => json!(v[self.row]),
            (Schema::Bool, Column::Bool(v)) => json!(v[self.row]),
            (Schema::String, Column::String(v)) => json!(v[self.row]),
            (Schema::Record(_), Column::Record { .. }) => Json::Object(
                self.fields()
                    .expect("record schema")
                    .map(|(field, value)| (field.name.clone(), value.to_json()))
                    .collect(),
            ),
            (Schema::Array(_), Column::Array { .. }) => Json::Array(
                self.iter()
                    .expect("array schema")
                    .map(Self::to_json)
                    .collect(),
            ),
            _ => unreachable!("column storage is constructed from its schema"),
        }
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
        Schema::Bool => json!("bool"),
        Schema::String => json!("string"),
        Schema::Array(element) => json!({ "array": schema_json(element) }),
        Schema::Record(fields) => {
            let fields: Vec<Json> = fields
                .iter()
                .map(|Field { name, schema }| json!([name, schema_json(schema)]))
                .collect();
            json!({ "record": fields })
        }
    }
}
