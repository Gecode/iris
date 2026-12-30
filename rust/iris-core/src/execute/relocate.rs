//! Move values out of temporary columns into place: keyed rows and the
//! payloads of keyed section arms.
use super::{Absence, Evaluated, Execution, Origin, Selection, ValueLocation};
use crate::{Failure, record::Column};
use gecode_iris_syntax::TextRange;

/// Where the last value moved out of each temporary column went.
///
/// The values of one row or payload lie together in each column, before and
/// after the move and in the same order, so the last move from a column
/// tells where each of them went. A value aliases only values before it in
/// its own row or payload, or outside the temporary columns.
pub(super) struct Moves {
    /// The first temporary column.
    floor: usize,
    /// The old row, the new column and the new row, for each temporary
    /// column.
    last: Vec<Option<(usize, usize, usize)>>,
}
impl Moves {
    fn moved(&mut self, from: (usize, usize), to: (usize, usize)) {
        self.last[from.0 - self.floor] = Some((from.1, to.0, to.1));
    }
    /// The new location of the value at `location`, which an earlier move
    /// took along unless it lies outside the temporary columns.
    fn follow(&self, location: ValueLocation) -> ValueLocation {
        let Some((from, column, to)) = location
            .column
            .checked_sub(self.floor)
            .and_then(|index| *self.last.get(index)?)
        else {
            return location;
        };
        ValueLocation {
            column,
            row: to - (from - location.row),
            ..location
        }
    }
}
impl Execution<'_> {
    /// No moves yet out of the temporary columns from `floor` on.
    pub(super) fn moves(&self, floor: usize) -> Moves {
        Moves {
            floor,
            last: vec![None; self.columns.len() - floor],
        }
    }
    /// Append the value at row `row` of the temporary column `source` to
    /// `target`, whose schema it has. Each value takes its new path and the
    /// input it had, and an alias still names the value it copies. An absent
    /// value fills only an optional place; elsewhere it fails at `range`.
    pub(super) fn relocate(
        &mut self,
        (source, row): (usize, usize),
        target: usize,
        moves: &mut Moves,
        range: TextRange,
    ) -> Result<(), Failure> {
        self.charge()?;
        let place = match &self.columns[target] {
            Column::Optional { element, .. } => Some(*element),
            _ => None,
        };
        if let Column::Optional { offsets, element } = &self.columns[source] {
            let (value, present) = ((*element, offsets[row]), offsets[row + 1] > offsets[row]);
            if present {
                self.relocate(value, place.unwrap_or(target), moves, range)?;
            } else if place.is_none() {
                let absence = Absence::Optional(ValueLocation::new(source, row));
                self.demand(Evaluated::Absent(absence), range)?;
            }
            if let Some(element) = place {
                self.close_optional(target, element);
            }
            return Ok(());
        }
        if let Some(element) = place {
            self.relocate((source, row), element, moves, range)?;
            self.close_optional(target, element);
            return Ok(());
        }
        match (&self.columns[source], &self.columns[target]) {
            (
                Column::Array { offsets, element },
                Column::Array {
                    element: target_element,
                    ..
                },
            ) => {
                let (items, element, to) =
                    (offsets[row]..offsets[row + 1], *element, *target_element);
                for item in items {
                    self.relocate((element, item), to, moves, range)?;
                }
                let len = self.columns[to].len();
                let Column::Array { offsets, .. } = &mut self.columns[target] else {
                    unreachable!("array column")
                };
                offsets.push(len);
            }
            (
                Column::Matrix {
                    shapes,
                    offsets,
                    element,
                },
                Column::Matrix {
                    element: target_element,
                    ..
                },
            ) => {
                let shape = shapes[row];
                let (cells, element, to) =
                    (offsets[row]..offsets[row + 1], *element, *target_element);
                for cell in cells {
                    self.relocate((element, cell), to, moves, range)?;
                }
                let len = self.columns[to].len();
                let Column::Matrix {
                    shapes, offsets, ..
                } = &mut self.columns[target]
                else {
                    unreachable!("matrix column")
                };
                shapes.push(shape);
                offsets.push(len);
            }
            (
                Column::Variant { tags, rows, arms },
                Column::Variant {
                    arms: target_arms, ..
                },
            ) => {
                let arm = tags[row];
                let (record, to) = ((arms[arm], rows[row]), target_arms[arm]);
                let len = self.columns[to].len();
                self.relocate(record, to, moves, range)?;
                let Column::Variant { tags, rows, .. } = &mut self.columns[target] else {
                    unreachable!("variant column")
                };
                tags.push(arm);
                rows.push(len);
            }
            (Column::Record { fields, .. }, Column::Record { .. }) => {
                for slot in 0..fields.len() {
                    let from = (self.record_field(source, slot), row);
                    let to = self.record_field(target, slot);
                    self.relocate(from, to, moves, range)?;
                }
                let Column::Record { len, .. } = &mut self.columns[target] else {
                    unreachable!("record column")
                };
                *len += 1;
            }
            _ => {
                let scalar = self.scalar_value(&Evaluated::Stored(Selection::new(source, row)))?;
                let origin = self.relocated((source, row), target, moves);
                self.push_scalar(target, scalar, origin);
                return Ok(());
            }
        }
        let origin = self.relocated((source, row), target, moves);
        self.origins[target].push(origin);
        Ok(())
    }
    /// The origin of the next value of `target`, which `from` moves to.
    fn relocated(&self, from: (usize, usize), target: usize, moves: &mut Moves) -> Origin {
        moves.moved(from, (target, self.origins[target].len()));
        match self.origins[from.0].get(from.1) {
            Some(Origin::Value(copied)) => Origin::Value(moves.follow(copied)),
            origin => origin.expect("a stored value has an origin"),
        }
    }
    /// End the next place of the optional column `target`, whose value, if
    /// any, is the last one of `element`.
    fn close_optional(&mut self, target: usize, element: usize) {
        let len = self.columns[element].len();
        let Column::Optional { offsets, .. } = &mut self.columns[target] else {
            unreachable!("optional column")
        };
        offsets.push(len);
        self.origins[target].push(Origin::None);
    }
}
