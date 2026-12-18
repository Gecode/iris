//! Execute prepared readers into schema-backed columns.
mod cursor;
mod evaluate;
mod matrix;
mod pattern;
mod repeat;
mod scalar;

use crate::{
    Error, ErrorCode, Failure, Location, ReadOptions, UnsupportedFeature,
    error::PathElement,
    record::{Column, RecordData},
};
use cursor::Cursor;
use gecode_iris_sema::prepare::{Expression, Prepared, Reader, ReaderKind as R, Schema, Statement};
use gecode_iris_syntax::TextRange;
use std::{collections::HashSet, ops::Range};

/// The column and row of a stored value, which locate its token when the
/// value was read directly.
#[derive(Debug, Clone, Copy)]
struct ValueLocation {
    column: usize,
    row: usize,
}

// Each column is either read directly or computed. A read needs only the
// span at its row. A computed value can point back to a different column.
#[derive(Default, Clone)]
struct ColumnLocations {
    tokens: Vec<Range<usize>>,
    computed: Vec<Option<ValueLocation>>,
}
#[derive(Debug, Clone)]
struct Selection {
    column: usize,
    row: usize,
    // A projection keeps the array's offsets and selects a different element
    // column. Only paths crossing a second array need deferred field slots.
    projected_element: Option<usize>,
    nested_fields: Vec<usize>,
}
impl Selection {
    fn new(column: usize, row: usize) -> Self {
        Self {
            column,
            row,
            projected_element: None,
            nested_fields: Vec::new(),
        }
    }
}
#[derive(Debug, Clone)]
enum Evaluated {
    Stored(Selection),
    Int(i64),
    Bool(bool, Option<ValueLocation>),
    String(String),
}
enum PathPart<'a> {
    Field(&'a str),
    Index(usize),
    // A discarded reader starts a temporary column tree without naming a field.
    Discard(&'a Reader, usize),
}
impl PathPart<'_> {
    fn element(&self) -> Option<PathElement> {
        match self {
            Self::Field(name) => Some(PathElement::Field((*name).into())),
            Self::Index(index) => Some(PathElement::Index(*index)),
            Self::Discard(..) => None,
        }
    }
}
struct Execution<'a> {
    schema: &'a Schema,
    source: &'a str,
    origin: &'a str,
    cursor: Cursor<'a>,
    columns: Vec<Column>,
    locations: Vec<ColumnLocations>,
    /// The start of each scope level's values in `bindings`.
    frames: Vec<usize>,
    bindings: Vec<Evaluated>,
    seen: HashSet<i64>,
    path: Vec<PathPart<'a>>,
}

pub(crate) fn read(
    prepared: &Prepared,
    source: &str,
    origin: &str,
    bytes: &[u8],
    input_origin: &str,
    options: &ReadOptions,
) -> Result<RecordData, Failure> {
    let mut columns = Vec::new();
    Column::allocate(&prepared.schema, &mut columns);
    let locations = vec![ColumnLocations::default(); columns.len()];
    let mut execution = Execution {
        schema: &prepared.schema,
        source,
        origin,
        cursor: Cursor::new(bytes, input_origin, &prepared.settings, options),
        columns,
        locations,
        frames: Vec::new(),
        bindings: Vec::new(),
        seen: HashSet::new(),
        path: Vec::new(),
    };
    execution.record(&prepared.body.statements, 0)?;
    if let Some(token) = execution.cursor.next_token()? {
        return Err(execution.error(
            "E-TRAILING-INPUT",
            "input remains after the reader spec ends",
            None,
            Some(token),
            None,
        ));
    }
    execution.cursor.validate_rest()?;
    Ok(RecordData {
        schema: prepared.schema.clone(),
        columns: execution.columns,
    })
}
impl<'a> Execution<'a> {
    fn charge(&mut self) -> Result<(), Failure> {
        self.cursor.charge()
    }
    /// A failure of the input at `bytes` read by the reader at `span`.
    fn input_error(
        &self,
        code: &'static str,
        message: &str,
        span: TextRange,
        bytes: Range<usize>,
    ) -> Failure {
        self.error(code, message, Some(span), Some(bytes), None)
    }
    /// A failure at the zero-width cursor, caused by the reader spec's `span`.
    fn cursor_error(&self, code: &'static str, message: &str, span: TextRange) -> Failure {
        let at = self.cursor.offset;
        self.input_error(code, message, span, at..at)
    }
    /// A failure to evaluate the expression at `span`.
    fn evaluation_error(&self, code: &'static str, message: &str, span: TextRange) -> Failure {
        self.error(code, message, Some(span), None, None)
    }
    /// A failure at the reader spec's `span`. The input selection is the
    /// token behind `location` when there is one, and otherwise `input`. The
    /// path is the path of the value at `location`, or else the path being
    /// read.
    fn error(
        &self,
        code: &'static str,
        message: &str,
        span: Option<TextRange>,
        input: Option<Range<usize>>,
        location: Option<&ValueLocation>,
    ) -> Failure {
        let mut error = Error::new(ErrorCode::Registered(code), message);
        error.details.spec_span = span;
        if let Some(span) = span {
            let prefix = &self.source[..usize::from(span.start())];
            error.details.spec_location = Some(Location {
                origin: Some(self.origin.into()),
                line: Some(prefix.bytes().filter(|b| *b == b'\n').count() + 1),
                column: Some(prefix.rsplit('\n').next().unwrap_or("").len() + 1),
            });
        }
        let input = location
            .and_then(|l| self.locations[l.column].tokens.get(l.row).cloned())
            .or(input);
        if let Some(bytes) = input {
            self.cursor.locate(&mut error, bytes);
        }
        error.details.path = Some(location.map_or_else(
            || self.path.iter().filter_map(PathPart::element).collect(),
            |location| self.value_path(location),
        ));
        error.into()
    }
    fn value_path(&self, location: &ValueLocation) -> Vec<PathElement> {
        fn ancestors<'a>(
            schema: &'a Schema,
            columns: &[Column],
            column: usize,
            target: usize,
            parents: &mut Vec<(usize, Option<&'a str>)>,
        ) -> bool {
            if column == target {
                return true;
            }
            match (schema, &columns[column]) {
                (Schema::Record(schema), Column::Record { fields, .. }) => {
                    for (field, child) in schema.iter().zip(fields) {
                        parents.push((column, Some(&field.name)));
                        if ancestors(&field.schema, columns, *child, target, parents) {
                            return true;
                        }
                        parents.pop();
                    }
                }
                (Schema::Array(schema), Column::Array { element, .. })
                | (Schema::Matrix(schema), Column::Matrix { element, .. }) => {
                    parents.push((column, None));
                    if ancestors(schema, columns, *element, target, parents) {
                        return true;
                    }
                    parents.pop();
                }
                _ => {}
            }
            false
        }
        let mut parents = Vec::new();
        let (mut schema, mut root, mut prefix) = (self.schema, 0, 0);
        for (i, part) in self.path.iter().enumerate().rev() {
            if let PathPart::Discard(reader, column) = part
                && *column <= location.column
            {
                (schema, root, prefix) = (&reader.schema, *column, i);
                break;
            }
        }
        let found = ancestors(schema, &self.columns, root, location.column, &mut parents);
        debug_assert!(found);
        let mut row = location.row;
        let mut path = Vec::new();
        for (column, field) in parents.into_iter().rev() {
            if let Some(name) = field {
                path.push(PathElement::Field(name.into()));
            } else {
                match &self.columns[column] {
                    Column::Array { offsets, .. } => {
                        let parent = offsets.partition_point(|offset| *offset <= row) - 1;
                        path.push(PathElement::Index(row - offsets[parent]));
                        row = parent;
                    }
                    Column::Matrix {
                        shapes, offsets, ..
                    } => {
                        // The path is reversed below, so the column comes first.
                        let parent = offsets.partition_point(|offset| *offset <= row) - 1;
                        let cell = row - offsets[parent];
                        let (_, columns) = shapes[parent];
                        path.push(PathElement::Index(cell % columns));
                        path.push(PathElement::Index(cell / columns));
                        row = parent;
                    }
                    _ => unreachable!("array or matrix ancestor"),
                }
            }
        }
        path.extend(
            self.path[..prefix]
                .iter()
                .rev()
                .filter_map(PathPart::element),
        );
        path.reverse();
        path
    }
    fn record_field(&self, column: usize, slot: usize) -> usize {
        let Column::Record { fields, .. } = &self.columns[column] else {
            unreachable!("prepared record")
        };
        fields[slot]
    }
    /// Run `body` in a new scope level.
    fn frame<T>(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let start = self.bindings.len();
        self.frames.push(start);
        let result = body(self)?;
        self.bindings.truncate(start);
        self.frames.pop();
        Ok(result)
    }
    /// The values in `slots` of the innermost scope level.
    fn exported(&self, slots: &[usize]) -> Vec<Evaluated> {
        let start = *self.frames.last().expect("a scope level");
        slots
            .iter()
            .map(|slot| self.bindings[start + slot].clone())
            .collect()
    }
    /// Read one record into the record `column` in a new scope level.
    fn record(&mut self, statements: &'a [Statement], column: usize) -> Result<Selection, Failure> {
        let row = self.columns[column].len();
        self.frame(|this| this.statements(statements, column))?;
        let Column::Record { len, .. } = &mut self.columns[column] else {
            unreachable!("record column")
        };
        *len += 1;
        Ok(Selection::new(column, row))
    }
    /// Run statements writing the fields of the record `column`.
    fn statements(&mut self, statements: &'a [Statement], column: usize) -> Result<(), Failure> {
        for statement in statements {
            self.charge()?;
            match statement {
                Statement::Read {
                    reader,
                    target: Some(target),
                } => {
                    self.path.push(PathPart::Field(&target.name));
                    let selected = self.reader(reader, self.record_field(column, target.field))?;
                    self.path.pop();
                    self.bindings.push(Evaluated::Stored(selected));
                }
                Statement::Read {
                    reader,
                    target: None,
                } => self.discard(reader)?,
                Statement::Compute {
                    name,
                    expression,
                    field,
                } => {
                    self.path.push(PathPart::Field(name));
                    let value = self.evaluate(expression)?;
                    self.path.pop();
                    if let Some(field) = field {
                        let target = self.record_field(column, *field);
                        self.store_computed(target, &value, expression.span)?;
                    }
                    self.bindings.push(value);
                }
                Statement::Check {
                    expression,
                    at,
                    message,
                    span,
                } => {
                    let value = self.evaluate(expression)?;
                    let Evaluated::Bool(passed, witness) = value else {
                        unreachable!("prepared check condition")
                    };
                    if !passed {
                        let location = match at {
                            Some(path) => self.explicit_location(path)?,
                            None => witness,
                        };
                        return Err(self.error(
                            "E-CHECK-FAILED",
                            message,
                            Some(*span),
                            None,
                            location.as_ref(),
                        ));
                    }
                }
                Statement::Expect { text, span } => self.expect(text, *span)?,
                Statement::LineOf {
                    keyword,
                    symbol,
                    span,
                } => self.line_of(*keyword, *symbol, *span)?,
                Statement::SkipBlankLines { keyword } => {
                    self.finish_line(*keyword)?;
                    self.cursor.skip_blank_lines()?;
                }
                Statement::Inline { reader, exports } => {
                    let values = self.inline(reader, column, exports)?;
                    self.bindings.extend(values);
                }
            }
        }
        Ok(())
    }
    /// Read into a temporary column tree, keeping only failures.
    fn discard(&mut self, reader: &'a Reader) -> Result<(), Failure> {
        let temporary = Column::allocate(&reader.schema, &mut self.columns);
        self.locations
            .resize_with(self.columns.len(), ColumnLocations::default);
        self.path.push(PathPart::Discard(reader, temporary));
        self.reader(reader, temporary)?;
        self.path.pop();
        self.columns.truncate(temporary);
        self.locations.truncate(temporary);
        Ok(())
    }
    /// Read a bare `line { ... }` or line pattern into the fields of the
    /// record `column` and return the values to bind in its scope.
    fn inline(
        &mut self,
        reader: &'a Reader,
        column: usize,
        exports: &[usize],
    ) -> Result<Vec<Evaluated>, Failure> {
        match &reader.kind {
            R::Line { keyword, element } => {
                let R::Record(block) = &element.kind else {
                    unreachable!("an inline line reads a block")
                };
                self.begin_line(*keyword)?;
                let values = self.frame(|this| {
                    this.statements(&block.statements, column)?;
                    Ok(this.exported(exports))
                })?;
                self.end_line(*keyword)?;
                Ok(values)
            }
            R::Pattern { keyword, pattern } => self.frame(|this| {
                this.pattern(*keyword, pattern, column)?;
                Ok(this.exported(exports))
            }),
            _ => unreachable!("an inline reader is a line block or pattern"),
        }
    }
    /// The location of a failed check's `at` path: the effective source of
    /// its value, or else the stored value itself.
    fn explicit_location(&mut self, path: &Expression) -> Result<Option<ValueLocation>, Failure> {
        let value = self.evaluate(path)?;
        Ok(self.location(&value).or(match value {
            Evaluated::Stored(selected) => Some(ValueLocation {
                column: selected.column,
                row: selected.row,
            }),
            _ => None,
        }))
    }
    fn store_computed(
        &mut self,
        target: usize,
        value: &Evaluated,
        range: TextRange,
    ) -> Result<(), Failure> {
        let location = self.location(value);
        match value {
            Evaluated::Int(n) => {
                let Column::Int(values) = &mut self.columns[target] else {
                    unreachable!("prepared integer field")
                };
                values.push(*n);
            }
            Evaluated::Bool(b, _) => {
                let Column::Bool(values) = &mut self.columns[target] else {
                    unreachable!("prepared boolean field")
                };
                values.push(*b);
            }
            Evaluated::String(text) => {
                let Column::String(values) = &mut self.columns[target] else {
                    unreachable!("prepared string field")
                };
                values.push(text.clone());
            }
            Evaluated::Stored(selected) => {
                // A binding can only name a field declared before this one.
                let (prior, output) = self.columns.split_at_mut(target);
                let row = selected.row;
                match (&prior[selected.column], &mut output[0]) {
                    (Column::Int(src), Column::Int(dst)) => dst.push(src[row]),
                    (Column::String(src), Column::String(dst)) => dst.push(src[row].clone()),
                    (Column::Array { .. } | Column::Matrix { .. } | Column::Record { .. }, _) => {
                        return Err(Failure::Unsupported(UnsupportedFeature {
                            feature: "computing an array, matrix or record field",
                            task: "v1-027",
                            range,
                        }));
                    }
                    _ => unreachable!("prepared field matches the expression schema"),
                }
            }
        }
        self.locations[target].computed.push(location);
        Ok(())
    }
    fn reader(&mut self, reader: &'a Reader, column: usize) -> Result<Selection, Failure> {
        self.charge()?;
        let row = self.columns[column].len();
        match &reader.kind {
            R::Int { .. } | R::Word | R::Rest | R::Raw => self.scalar(reader, column)?,
            R::Repeat {
                count,
                index,
                element,
            } => self.repeat(count, *index, element, column)?,
            R::Matrix {
                rows,
                columns,
                element,
                boundary,
            } => self.matrix(rows, columns, element, *boundary, column)?,
            R::Record(block) => return self.record(&block.statements, column),
            R::Line { keyword, element } => {
                self.begin_line(*keyword)?;
                let selected = self.reader(element, column)?;
                self.end_line(*keyword)?;
                return Ok(selected);
            }
            R::Pattern { keyword, pattern } => {
                self.frame(|this| this.pattern(*keyword, pattern, column))?;
                let Column::Record { len, .. } = &mut self.columns[column] else {
                    unreachable!("pattern record column")
                };
                *len += 1;
            }
            R::Named(inner) => return self.reader(inner, column),
        }
        Ok(Selection::new(column, row))
    }
    /// Finish a partly used line before an operation at a line start; extra
    /// content fails at `keyword`.
    fn finish_line(&mut self, keyword: TextRange) -> Result<(), Failure> {
        if let Some(extra) = self.cursor.finish_line()? {
            return Err(self.input_error(
                "E-INPUT-LINE-EXTRA",
                "unexpected input at the end of the line",
                keyword,
                extra,
            ));
        }
        Ok(())
    }
    /// Start the bounded line that `keyword` requires.
    fn begin_line(&mut self, keyword: TextRange) -> Result<(), Failure> {
        self.finish_line(keyword)?;
        if !self.cursor.enter_line()? {
            return Err(self.cursor_error("E-INPUT-MISSING", "expected a line", keyword));
        }
        Ok(())
    }
    /// End the bounded line that `keyword` started.
    fn end_line(&mut self, keyword: TextRange) -> Result<(), Failure> {
        if let Some(extra) = self.cursor.leave_line()? {
            return Err(self.input_error(
                "E-INPUT-LINE-EXTRA",
                "unexpected input at the end of the line",
                keyword,
                extra,
            ));
        }
        Ok(())
    }
}
