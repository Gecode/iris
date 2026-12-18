//! Matrices: dimensions evaluated once, then int cells row by row, with rows
//! bounded by the input lines as the row boundary says. No dimension
//! reserves storage.
use super::{Execution, PathPart};
use crate::{Failure, HostError, record::Column};
use gecode_iris_sema::prepare::{Expression, Reader, RowBoundary};

impl<'a> Execution<'a> {
    /// Read a matrix of `element` cells into the matrix `column`.
    pub(super) fn matrix(
        &mut self,
        rows: &Expression,
        columns: &Expression,
        element: &'a Reader,
        boundary: RowBoundary,
        column: usize,
    ) -> Result<(), Failure> {
        let Column::Matrix { element: cells, .. } = self.columns[column] else {
            unreachable!("matrix column")
        };
        let entry = self.cursor.offset;
        let rows = self.dimension(rows)?;
        let columns = self.dimension(columns)?;
        let element = element.base();
        for row in 0..rows {
            // Charging each row bounds a matrix with many empty rows.
            self.charge()?;
            self.path.push(PathPart::Index(row));
            self.matrix_row(columns, element, boundary, cells)?;
            self.path.pop();
        }
        let end = self.columns[cells].len();
        let Column::Matrix {
            shapes, offsets, ..
        } = &mut self.columns[column]
        else {
            unreachable!("matrix column")
        };
        shapes.push((rows, columns));
        offsets.push(end);
        self.finish_collection(column, entry);
        Ok(())
    }
    /// Evaluate a matrix dimension, which must not be negative.
    fn dimension(&mut self, expression: &Expression) -> Result<usize, Failure> {
        let size = self.eval_int(expression)?;
        if size < 0 {
            return Err(self.evaluation_error(
                "E-EVAL-COUNT",
                "a matrix dimension is negative",
                expression.span,
            ));
        }
        // Only a host with a narrower address space cannot count this far.
        usize::try_from(size).map_err(|_| HostError::ResourceLimit.into())
    }
    /// Read one row of `columns` cells within its row boundary.
    fn matrix_row(
        &mut self,
        columns: usize,
        element: &'a Reader,
        boundary: RowBoundary,
        cells: usize,
    ) -> Result<(), Failure> {
        match boundary {
            RowBoundary::Free => self.cells(columns, element, cells),
            RowBoundary::Strict { keyword } => {
                self.begin_line(keyword)?;
                self.cells(columns, element, cells)?;
                self.end_line(keyword)
            }
            RowBoundary::Wrapped { keyword } => {
                if columns == 0 {
                    return Ok(());
                }
                // Tokens are read across lines, skipping blank ones, so a row
                // starts on a fresh nonblank line once the last one is done.
                self.finish_line(keyword)?;
                self.cells(columns, element, cells)?;
                self.finish_line(keyword)
            }
        }
    }
    fn cells(&mut self, columns: usize, element: &'a Reader, cells: usize) -> Result<(), Failure> {
        for at in 0..columns {
            self.path.push(PathPart::Index(at));
            self.scalar(element, cells)?;
            self.path.pop();
        }
        Ok(())
    }
}
