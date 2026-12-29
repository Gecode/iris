//! Copy evaluated values into columns: computed fields and the payloads of
//! keyed section arms.
use super::{Evaluated, Execution, Origin, Selection, ValueLocation, ValuePart};
use crate::{Failure, record::Column};
use gecode_iris_syntax::TextRange;

/// How a copy keeps the inputs of the values it copies.
#[derive(Debug, Clone, Copy)]
pub(super) enum Mode {
    /// A computed field: each value keeps the path and input of the value
    /// it copies, or is located at its own field and the start of its record
    /// when it copies none.
    Alias,
    /// A value moved out of the temporary columns from `floor` on, which
    /// are then released: each value takes the input of the value it
    /// moves, with its new path.
    Move { floor: usize },
}
impl Execution<'_> {
    /// Append `value` to `target`, whose schema it has. An absent value
    /// fills only an optional place; elsewhere it fails at `range`.
    pub(super) fn copy(
        &mut self,
        value: &Evaluated,
        target: usize,
        mode: Mode,
        range: TextRange,
    ) -> Result<(), Failure> {
        self.charge()?;
        if let Column::Optional { element, .. } = &self.columns[target] {
            let element = *element;
            if !matches!(value, Evaluated::Absent(_)) {
                self.copy(value, element, mode, range)?;
            }
            let len = self.columns[element].len();
            let Column::Optional { offsets, .. } = &mut self.columns[target] else {
                unreachable!("optional column")
            };
            offsets.push(len);
            self.origins[target].push(Origin::None);
            return Ok(());
        }
        let value = self.demand(value.clone(), range)?;
        match &self.columns[target] {
            Column::Array { element, .. } => {
                let element = *element;
                let first = self.columns[element].len();
                for index in 0..self.array_len(&value) {
                    let item = self.element_of(&value, index);
                    self.copy(&item, element, mode, range)?;
                }
                let len = self.columns[element].len();
                let Column::Array { offsets, .. } = &mut self.columns[target] else {
                    unreachable!("array column")
                };
                offsets.push(len);
                let origin = match &value {
                    Evaluated::Stored(selected)
                        if selected.projected_element.is_none()
                            && selected.nested_accesses.is_empty() =>
                    {
                        self.copied(self.location(&value), target, mode)
                    }
                    // A row of a matrix is an input value like the matrix.
                    Evaluated::MatrixRow { .. } => self.copied(self.location(&value), target, mode),
                    _ => (len > first)
                        .then(|| self.start(element, first))
                        .flatten()
                        .map_or_else(|| self.computed(target, mode), Origin::Start),
                };
                self.origins[target].push(origin);
            }
            // The copy has the shape of the matrix and its cells in row order.
            Column::Matrix { element, .. } => {
                let element = *element;
                let Evaluated::Stored(selected) = &value else {
                    unreachable!("a stored matrix")
                };
                let Column::Matrix {
                    shapes,
                    offsets,
                    element: cells,
                } = &self.columns[selected.column]
                else {
                    unreachable!("a matrix column")
                };
                let shape = shapes[selected.row];
                let (cells, range_of_cells) =
                    (*cells, offsets[selected.row]..offsets[selected.row + 1]);
                for cell in range_of_cells {
                    let item = self.resolve(Selection::new(cells, cell));
                    self.copy(&item, element, mode, range)?;
                }
                let len = self.columns[element].len();
                let Column::Matrix {
                    shapes, offsets, ..
                } = &mut self.columns[target]
                else {
                    unreachable!("matrix column")
                };
                shapes.push(shape);
                offsets.push(len);
                let origin = self.copied(self.location(&value), target, mode);
                self.origins[target].push(origin);
            }
            // The copy has the arm of the value, with its fields copied
            // into that arm's record.
            Column::Variant { arms, .. } => {
                let Evaluated::Stored(selected) = &value else {
                    unreachable!("a stored variant")
                };
                let Column::Variant {
                    tags,
                    rows,
                    arms: records,
                } = &self.columns[selected.column]
                else {
                    unreachable!("a variant column")
                };
                let arm = tags[selected.row];
                let source = Selection::new(records[arm], rows[selected.row]);
                let record = arms[arm];
                let row = self.columns[record].len();
                self.copy(&Evaluated::Stored(source), record, mode, range)?;
                let Column::Variant { tags, rows, .. } = &mut self.columns[target] else {
                    unreachable!("variant column")
                };
                tags.push(arm);
                rows.push(row);
                let origin = self.copied(self.location(&value), target, mode);
                self.origins[target].push(origin);
            }
            Column::Record { fields, .. } => {
                let fields = fields.clone();
                for (slot, field) in fields.into_iter().enumerate() {
                    let item = self.field(value.clone(), slot);
                    self.copy(&item, field, mode, range)?;
                }
                let Column::Record { len, .. } = &mut self.columns[target] else {
                    unreachable!("record column")
                };
                *len += 1;
                let origin = self.copied(self.location(&value), target, mode);
                self.origins[target].push(origin);
            }
            _ => {
                let scalar = self.scalar_value(&value)?;
                let origin = self.copied(self.location(&value), target, mode);
                self.push_scalar(target, scalar, origin);
            }
        }
        Ok(())
    }
    /// The origin of the next value of `target`, which copies no single
    /// value.
    fn computed(&mut self, target: usize, mode: Mode) -> Origin {
        match mode {
            Mode::Alias => {
                let location = ValueLocation::new(target, self.origins[target].len());
                let record = self.records.last_mut().expect("an open record");
                record.computed.push(location);
                Origin::Computed
            }
            Mode::Move { .. } => Origin::None,
        }
    }
    /// The origin of the next value of `target`, a copy of the value at
    /// `location`.
    fn copied(&mut self, location: Option<ValueLocation>, target: usize, mode: Mode) -> Origin {
        let Some(location) = location else {
            return self.computed(target, mode);
        };
        match mode {
            // The temporary matrix of a row is dropped, so keep its start.
            Mode::Move { floor }
                if location.column >= floor && location.part != ValuePart::Whole =>
            {
                self.input(location)
                    .map_or(Origin::None, |bytes| Origin::Start(bytes.start))
            }
            Mode::Move { floor } if location.column >= floor => {
                let origin = self.origins[location.column].get(location.row);
                match origin.expect("a stored value has an origin") {
                    Origin::Value(source) => self.copied(Some(source), target, mode),
                    origin => origin,
                }
            }
            _ => Origin::Value(location),
        }
    }
}
