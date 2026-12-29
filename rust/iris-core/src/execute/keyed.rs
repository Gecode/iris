//! Dense keyed rows: `keyed n by id from b line { id: ..., ... }` reads n
//! lines and places each record at its key minus b.
//!
//! Each row is read into a temporary record column in input order. Its key
//! is checked before the rest of the row, and the rows are then moved into
//! place in key order, keeping their original inputs.
use super::{
    Evaluated, Execution, PathPart, Selection, ValueLocation, copy::Mode, scalar::ScalarRef,
};
use crate::{Failure, record::Column};
use gecode_iris_sema::prepare::{KeyedRows, ReaderKind as R, Statement};
use std::collections::HashMap;

impl<'a> Execution<'a> {
    /// Read the rows of `keyed` into the array `column`.
    pub(super) fn keyed_rows(
        &mut self,
        keyed: &'a KeyedRows,
        column: usize,
    ) -> Result<(), Failure> {
        let Column::Array { element, .. } = self.columns[column] else {
            unreachable!("keyed array column")
        };
        let entry = self.cursor.offset;
        let count = self.eval_int(&keyed.count)?;
        let count = usize::try_from(count).map_err(|_| {
            self.evaluation_error("E-EVAL-COUNT", "a row count is negative", keyed.count.span)
        })?;
        let R::Record(block) = &keyed.row.kind else {
            unreachable!("a keyed row is a record")
        };
        let (key_statement, rest) = block.statements.split_first().expect("a key field");
        let Statement::Read {
            reader: key_reader,
            target: Some(_),
        } = key_statement
        else {
            unreachable!("a keyed row reads its key first")
        };
        let temporary = self.temporary(&keyed.row.schema);
        let key_column = self.record_field(temporary, 0);
        // The temporary row of each slot.
        let mut rows: HashMap<usize, usize> = HashMap::new();
        for _ in 0..count {
            self.charge()?;
            self.begin_line(keyed.line)?;
            let row = self.columns[temporary].len();
            let row_entry = self.cursor.offset;
            self.entered(row_entry, temporary, |this| {
                this.frame(|this| {
                    // A bad key has the path of the whole array.
                    this.path.push(PathPart::Temporary(&keyed.row, temporary));
                    let key = this.reader(key_reader, key_column);
                    this.path.pop();
                    let key = key?;
                    this.bindings.push(Evaluated::Stored(key.clone()));
                    let slot = this.key_slot(keyed, count, &rows, key)?;
                    rows.insert(slot, row);
                    this.path.push(PathPart::Index(slot));
                    this.path.push(PathPart::Temporary(&keyed.row, temporary));
                    let read = this.statements(rest, temporary);
                    this.path.pop();
                    this.path.pop();
                    read
                })
            })?;
            self.finish_record(temporary, row_entry);
            self.end_line(keyed.line)?;
        }
        // Exactly `count` distinct keys in range fill every slot.
        self.move_in_key_order(keyed, temporary, &rows, element)?;
        let len = self.columns[element].len();
        let Column::Array { offsets, .. } = &mut self.columns[column] else {
            unreachable!("keyed array column")
        };
        offsets.push(len);
        self.finish_collection(column, entry);
        self.release(temporary);
        Ok(())
    }
    /// The slot of the row whose stored key is `key`, failing at the key
    /// when it lies outside the `count` slots or a row already holds it.
    fn key_slot(
        &self,
        keyed: &KeyedRows,
        count: usize,
        rows: &HashMap<usize, usize>,
        key: Selection,
    ) -> Result<usize, Failure> {
        let token = self.input(ValueLocation::new(key.column, key.row));
        let ScalarRef::Int(value) = self.scalar_of(&Evaluated::Stored(key)) else {
            unreachable!("an int key")
        };
        let slot = usize::try_from(i128::from(value) - i128::from(keyed.base))
            .ok()
            .filter(|slot| *slot < count);
        match slot {
            Some(slot) if !rows.contains_key(&slot) => Ok(slot),
            _ => Err(self.input_error(
                "E-STRUCTURE-KEY",
                if slot.is_some() {
                    "the key occurs again"
                } else {
                    "the key is outside the keyed rows"
                },
                keyed.keyword,
                token.expect("a key token"),
            )),
        }
    }
    /// Move the temporary row of each slot, in slot order, to `element`.
    fn move_in_key_order(
        &mut self,
        keyed: &KeyedRows,
        temporary: usize,
        rows: &HashMap<usize, usize>,
        element: usize,
    ) -> Result<(), Failure> {
        let mode = Mode::Move { floor: temporary };
        for slot in 0..rows.len() {
            self.charge()?;
            let value = self.resolve(Selection::new(temporary, rows[&slot]));
            self.copy(&value, element, mode, keyed.keyword)?;
        }
        Ok(())
    }
}
