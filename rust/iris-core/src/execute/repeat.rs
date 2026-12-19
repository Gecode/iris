//! Repetition: evaluated and read counts, open repetition, blank-line
//! delimiters and sentinels. Elements are appended as they are read; no
//! count reserves storage.
use super::{Evaluated, Execution, PathPart, scalar::Scalar};
use crate::{Failure, record::Column};
use gecode_iris_sema::prepare::{Constant, Count, InputStart, Reader, ReaderKind as R};
use gecode_iris_syntax::TextRange;

impl<'a> Execution<'a> {
    /// Read the elements of the array `column`.
    pub(super) fn repeat(
        &mut self,
        count: &'a Count,
        index: bool,
        element: &'a Reader,
        column: usize,
    ) -> Result<(), Failure> {
        let Column::Array { element: child, .. } = self.columns[column] else {
            unreachable!("array column")
        };
        let entry = self.cursor.offset;
        match count {
            Count::Evaluated(expression) => {
                let count = self.eval_int(expression)?;
                let count = u64::try_from(count).map_err(|_| {
                    self.evaluation_error("E-EVAL-COUNT", "count is negative", expression.span)
                })?;
                for at in 0..count {
                    self.element(at as usize, index, element, child)?;
                }
            }
            Count::Read(reader) => {
                for at in 0..self.read_count(reader)? {
                    self.element(at, index, element, child)?;
                }
            }
            Count::Open { start, brackets } => {
                let mut at = 0;
                while self.has_next(*start)? {
                    let entry = self.cursor.offset;
                    self.element(at, index, element, child)?;
                    if self.cursor.offset == entry {
                        self.path.push(PathPart::Index(at));
                        return Err(self.cursor_error(
                            "E-NO-PROGRESS",
                            "an element of an open repetition read no input",
                            *brackets,
                        ));
                    }
                    at += 1;
                }
            }
            Count::UntilBlank { or_eof, keyword } => {
                let mut at = 0;
                while !self.blank_delimiter(*or_eof, *keyword)? {
                    self.element(at, index, element, child)?;
                    at += 1;
                }
            }
            Count::Sentinel { value, keyword } => {
                let mut at = 0;
                while !self.sentinel(at, value, *keyword, element, child)? {
                    at += 1;
                }
            }
        }
        let end = self.columns[child].len();
        let Column::Array { offsets, .. } = &mut self.columns[column] else {
            unreachable!("array column")
        };
        offsets.push(end);
        self.finish_collection(column, entry);
        Ok(())
    }
    /// Read element `at` into `column`, binding the index when `index`.
    fn element(
        &mut self,
        at: usize,
        index: bool,
        element: &'a Reader,
        column: usize,
    ) -> Result<(), Failure> {
        self.charge()?;
        self.path.push(PathPart::Index(at));
        if index {
            self.frame(|this| {
                this.bindings.push(Evaluated::Int(at as i64));
                this.reader(element, column)
            })?;
        } else {
            self.reader(element, column)?;
        }
        self.path.pop();
        Ok(())
    }
    /// Whether the input has a next item for an element starting at `start`.
    pub(super) fn has_next(&mut self, start: InputStart) -> Result<bool, Failure> {
        self.charge()?;
        match start {
            InputStart::Token => Ok(self.cursor.next_token()?.is_some()),
            InputStart::Line { keyword } => {
                self.finish_line(keyword)?;
                self.cursor.settle()?;
                Ok(!self.cursor.at_end())
            }
        }
    }
    /// At a line boundary, consume a blank line and return true, or return
    /// whether the logical end ends the repetition.
    fn blank_delimiter(&mut self, or_eof: bool, keyword: TextRange) -> Result<bool, Failure> {
        self.charge()?;
        self.finish_line(keyword)?;
        self.cursor.settle()?;
        if self.cursor.at_end() {
            if or_eof {
                return Ok(true);
            }
            return Err(self.cursor_error(
                "E-STRUCTURE-TERMINATOR",
                "expected a blank line",
                keyword,
            ));
        }
        if self.cursor.blank_line()? {
            self.cursor.skip_line()?;
            return Ok(true);
        }
        Ok(false)
    }
    /// Read element `at` of a sentinel list, or consume the sentinel and
    /// return true.
    fn sentinel(
        &mut self,
        at: usize,
        sentinel: &Constant,
        keyword: TextRange,
        element: &'a Reader,
        column: usize,
    ) -> Result<bool, Failure> {
        self.charge()?;
        let Some(bytes) = self.cursor.next_token()? else {
            return Err(self.cursor_error(
                "E-INPUT-SENTINEL",
                "input ended before the sentinel",
                keyword,
            ));
        };
        let reader = element.base();
        self.path.push(PathPart::Index(at));
        let limits = self.limits(reader)?;
        let ended = match (&reader.kind, sentinel) {
            (R::Int { .. }, Constant::Int(sentinel)) => {
                let value = self.parse_int(reader.span, bytes.clone())?;
                if value == *sentinel {
                    true
                } else {
                    let value = self.check_int(&limits, value, reader.span, bytes.clone())?;
                    self.store(column, Scalar::Int(value), bytes.clone());
                    false
                }
            }
            // The sentinel is compared before the bounds, which it may lie
            // outside.
            (R::BigInt { .. }, Constant::BigInt(sentinel)) => {
                let value = self.parse_bigint(reader.span, bytes.clone())?;
                if value == *sentinel {
                    true
                } else {
                    let value = Scalar::BigInt(value);
                    self.check_bounds(&limits, &value, reader.span, bytes.clone())?;
                    self.store(column, value, bytes.clone());
                    false
                }
            }
            (R::Word, Constant::String(sentinel)) => {
                let text = super::scalar::text(&self.cursor, bytes.clone());
                if text == *sentinel {
                    true
                } else {
                    self.store(column, Scalar::String(text), bytes.clone());
                    false
                }
            }
            _ => unreachable!("prepared sentinel matches its element"),
        };
        self.path.pop();
        self.cursor.offset = bytes.end;
        Ok(ended)
    }
}
