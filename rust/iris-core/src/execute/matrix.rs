//! Matrices: dimensions evaluated once, then numeric cells row by row, with rows
//! bounded by the input lines as the row boundary says, or one triangle of
//! a square matrix in a packed layout's order. No dimension reserves
//! storage.
use super::{
    Execution, PathPart,
    scalar::{Limits, Scalar},
};
use crate::{Failure, HostError, record::Column};
use gecode_iris_sema::{
    BigInt,
    prepare::{CellOrder, Expression, MatrixLayout, Reader, RowBoundary, Traversal, Triangle},
};

impl<'a> Execution<'a> {
    /// Read a matrix of `element` cells into the matrix `column`.
    pub(super) fn matrix(
        &mut self,
        rows: &Expression,
        columns: &Expression,
        element: &'a Reader,
        boundary: RowBoundary,
        layout: Option<&MatrixLayout>,
        column: usize,
    ) -> Result<(), Failure> {
        let Column::Matrix { element: cells, .. } = self.columns[column] else {
            unreachable!("matrix column")
        };
        let entry = self.cursor.offset;
        let rows = self.dimension(rows)?;
        let columns = self.dimension(columns)?;
        let element = element.base();
        let order = match layout {
            Some(layout) => self.cell_order(layout, rows, columns)?,
            None => CellOrder::Full,
        };
        match order {
            CellOrder::Full => {
                let mut limits = None;
                for row in 0..rows {
                    // Charging each row bounds a matrix with many empty rows.
                    self.charge()?;
                    self.path.push(PathPart::Index(row));
                    self.matrix_row(columns, element, &mut limits, boundary, cells)?;
                    self.path.pop();
                }
            }
            CellOrder::Packed {
                triangle,
                diagonal,
                traversal,
            } => self.packed(rows, triangle, diagonal, traversal, element, cells)?,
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
    /// The cell order the layout field names, which must be full unless the
    /// matrix is square.
    fn cell_order(
        &mut self,
        layout: &MatrixLayout,
        rows: usize,
        columns: usize,
    ) -> Result<CellOrder, Failure> {
        let Scalar::String(word) = self.eval_scalar(&layout.selector)? else {
            unreachable!("a layout word")
        };
        let order = layout
            .table
            .order(&word)
            .expect("a layouts reader reads only its words");
        if order != CellOrder::Full && rows != columns {
            return Err(self.evaluation_error(
                "E-EVAL-LAYOUT",
                "a packed layout needs a square matrix",
                layout.keyword,
            ));
        }
        Ok(order)
    }
    /// Read one triangle of an `n` by `n` matrix in its traversal order,
    /// then store every cell in row order: a read cell, its mirror across
    /// the diagonal, or positive zero for an omitted diagonal.
    fn packed(
        &mut self,
        n: usize,
        triangle: Triangle,
        diagonal: bool,
        traversal: Traversal,
        element: &'a Reader,
        cells: usize,
    ) -> Result<(), Failure> {
        // Only the kept cells are enumerated, so a matrix of any size costs no
        // more than the cells that the input holds.
        let before = (triangle == Triangle::Lower) == (traversal == Traversal::Rows);
        let pairs = move || {
            (0..n).flat_map(move |outer| {
                let kept = if before {
                    0..outer + usize::from(diagonal)
                } else {
                    outer + usize::from(!diagonal)..n
                };
                kept.map(move |inner| match traversal {
                    Traversal::Rows => (outer, inner),
                    Traversal::Columns => (inner, outer),
                })
            })
        };
        let start = self.columns[cells].len();
        let mut limits = None;
        for (i, j) in pairs() {
            self.path.push(PathPart::Index(i));
            self.path.push(PathPart::Index(j));
            let read = self.repeated_scalar(element, &mut limits, cells);
            self.path.pop();
            self.path.pop();
            read?;
        }
        // The read cells bound the matrix, so the expansion is allocated only
        // after its input exists. Each cell in row order then names the read
        // cell it copies, directly or as its mirror.
        let mut sources = vec![None; n * n];
        for (index, (i, j)) in pairs().enumerate() {
            sources[i * n + j] = Some(index);
        }
        for row in 0..n {
            for column in 0..n {
                self.charge()?;
                if sources[row * n + column].is_none() {
                    sources[row * n + column] = sources[column * n + row];
                }
            }
        }
        // The Specification fills an omitted diagonal with positive zero of
        // the cell type, without bounds or adjustments.
        match &mut self.columns[cells] {
            Column::Int(values) => arrange(values, start, &sources, 0),
            Column::Float(values) => arrange(values, start, &sources, 0.0),
            Column::BigInt(values) => arrange(values, start, &sources, BigInt::zero()),
            _ => unreachable!("numeric cells"),
        }
        let (origins, none) = self.origins[cells].packed();
        arrange(origins, start, &sources, none);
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
        limits: &mut Option<Limits>,
        boundary: RowBoundary,
        cells: usize,
    ) -> Result<(), Failure> {
        match boundary {
            RowBoundary::Free => self.cells(columns, element, limits, cells),
            RowBoundary::Strict { keyword } => {
                self.begin_line(keyword)?;
                self.cells(columns, element, limits, cells)?;
                self.end_line(keyword)
            }
            RowBoundary::Wrapped { keyword } => {
                if columns == 0 {
                    return Ok(());
                }
                // Tokens are read across lines, skipping blank ones, so a row
                // starts on a fresh nonblank line once the last one is done.
                self.finish_line(keyword)?;
                self.cells(columns, element, limits, cells)?;
                self.finish_line(keyword)
            }
        }
    }
    /// Read `columns` cells within the `limits` of the matrix.
    fn cells(
        &mut self,
        columns: usize,
        element: &'a Reader,
        limits: &mut Option<Limits>,
        cells: usize,
    ) -> Result<(), Failure> {
        for at in 0..columns {
            self.path.push(PathPart::Index(at));
            self.repeated_scalar(element, limits, cells)?;
            self.path.pop();
        }
        Ok(())
    }
}
/// Replace the values from `start` by one value for each source: the value
/// at that index from `start`, or `fill` for none.
fn arrange<T: Clone>(values: &mut Vec<T>, start: usize, sources: &[Option<usize>], fill: T) {
    let read: Vec<T> = values.drain(start..).collect();
    values.extend(sources.iter().map(|source| match source {
        Some(index) => read[*index].clone(),
        None => fill.clone(),
    }));
}
