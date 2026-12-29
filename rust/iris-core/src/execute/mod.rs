//! Execute prepared readers into schema-backed columns.
mod choice;
mod copy;
mod cursor;
mod evaluate;
mod instances;
mod keyed;
mod matrix;
mod origins;
mod parameter;
mod pattern;
mod repeat;
mod scalar;
mod sections;

use crate::{
    ContextWitness, Error, Failure, InputSpan, Location, Params, ReadOptions,
    error::PathElement,
    record::{Column, RecordData},
};
use cursor::Cursor;
use gecode_iris_sema::{
    BigInt,
    prepare::{
        Count, Expression, Field, Member, Prepared, Reader, ReaderKind as R, Schema, Statement,
        Target,
    },
};
use gecode_iris_syntax::TextRange;
use origins::Origins;
use std::{collections::HashSet, ops::Range, rc::Rc, sync::Arc};

/// The bigint digits or string bytes that one unit of work pays for.
const BYTES_PER_UNIT: usize = 8;
/// The column and row of a stored value, which give its path and, through
/// its origin, its input, or a part of that value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ValueLocation {
    column: usize,
    row: usize,
    part: ValuePart,
}
/// The part of a stored value that a [`ValueLocation`] locates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValuePart {
    Whole,
    /// A row of a matrix, at the input of its first cell.
    MatrixRow(usize),
    /// A field that the selected arm of a variant lacks, which has a path
    /// and no input: an arm that has it, and its slot there.
    Missing {
        arm: u32,
        slot: u32,
    },
}
impl ValueLocation {
    fn new(column: usize, row: usize) -> Self {
        Self {
            column,
            row,
            part: ValuePart::Whole,
        }
    }
}
/// Where a stored value came from. Every column has one origin per row.
#[derive(Debug, Clone, PartialEq)]
enum Origin {
    /// A scalar read from these input bytes.
    Token(Range<usize>),
    /// A record, array or matrix that starts at this input offset: its
    /// first element's input, or the cursor on entry when it has none.
    Start(usize),
    /// A copy of the value at this location, whose path and input it keeps.
    Value(ValueLocation),
    /// A computed value of an unfinished record, which is located at its
    /// field and at the start of that record. Finishing the record replaces
    /// it by that start.
    Computed,
    /// No input of its own, as for a settled default or an optional value.
    None,
}
/// A record being read.
struct OpenRecord {
    /// The cursor where it was entered.
    entry: usize,
    column: usize,
    /// Its values with [`Origin::Computed`].
    computed: Vec<ValueLocation>,
}
#[derive(Debug, Clone)]
struct Selection {
    column: usize,
    row: usize,
    // A projection keeps the array's offsets and selects a different element
    // column. Only paths crossing a second array or a variant need deferred
    // accesses.
    projected_element: Option<usize>,
    nested_accesses: Vec<Access>,
}
/// A field access deferred to each element of a projected array.
#[derive(Debug, Clone)]
enum Access {
    /// The record field in this slot.
    Field(usize),
    /// The member of a variant, absent where the selected arm lacks it.
    Member(Arc<Member>),
}
impl Selection {
    fn new(column: usize, row: usize) -> Self {
        Self {
            column,
            row,
            projected_element: None,
            nested_accesses: Vec::new(),
        }
    }
}
/// What locates a failed condition: the selected value, the elements of
/// the expression binders around it, outermost first, and the input values
/// that computed dynamic subscripts on its path, in evaluation order.
#[derive(Debug, Clone)]
struct Witness {
    location: ValueLocation,
    binders: Vec<ValueLocation>,
    subscripts: Vec<ValueLocation>,
}
impl Witness {
    fn new(location: ValueLocation) -> Self {
        Self {
            location,
            binders: Vec::new(),
            subscripts: Vec::new(),
        }
    }
    /// The context of the witness: its binder elements, then its
    /// subscripts, without the witness itself or a repeated location.
    fn context(&self) -> Vec<ValueLocation> {
        let mut context: Vec<ValueLocation> = Vec::new();
        for location in self.binders.iter().chain(&self.subscripts) {
            if *location != self.location && !context.contains(location) {
                context.push(*location);
            }
        }
        context
    }
}
#[derive(Debug, Clone)]
enum Evaluated {
    /// A present stored value, or a projection through an array.
    Stored(Selection),
    Int(i64),
    /// The size of a collection, located at the collection when a check
    /// compares it.
    Size(i64, Option<ValueLocation>),
    /// A bigint, shared so that a binding copies no digits.
    BigInt(Rc<BigInt>),
    /// A finite computed float.
    Float(f64),
    /// A boolean and the witness that locates it when it fails a check.
    Bool(bool, Option<Witness>),
    /// A string, shared so that a binding copies no text.
    String(Rc<str>),
    /// A missing value.
    Absent(Absence),
    /// An array computed by `flatten`, whose elements keep their own
    /// paths and inputs, and the stored array that it flattens.
    Gathered(Rc<[Evaluated]>, Option<ValueLocation>),
    /// Row `index` of the matrix at `row` of the matrix column `column`, as
    /// an expression binder sees it: an array of that row's cells.
    MatrixRow {
        column: usize,
        row: usize,
        index: usize,
    },
}
/// Why a value is absent.
#[derive(Debug, Clone)]
enum Absence {
    /// An optional value at this location of its optional column.
    Optional(ValueLocation),
    /// A member that the selected arm of the variant at `variant` lacks.
    Member {
        variant: ValueLocation,
        member: Arc<Member>,
    },
}
impl Absence {
    /// What locates the absence: the optional place, or the member that the
    /// variant lacks.
    fn location(&self) -> ValueLocation {
        match self {
            Self::Optional(location) => *location,
            Self::Member { variant, member } => {
                let (arm, slot) = member.slots[0];
                ValueLocation {
                    part: ValuePart::Missing {
                        arm: arm as u32,
                        slot: slot as u32,
                    },
                    ..*variant
                }
            }
        }
    }
}
enum PathPart<'a> {
    Field(&'a str),
    Index(usize),
    /// A reader that writes a temporary column tree, which a discarded read
    /// drops and a keyed arm copies into place. Its values have the path
    /// before this part.
    Temporary(&'a Reader, usize),
}
impl PathPart<'_> {
    fn element(&self) -> Option<PathElement> {
        match self {
            Self::Field(name) => Some(PathElement::Field((*name).into())),
            Self::Index(index) => Some(PathElement::Index(*index)),
            Self::Temporary(..) => None,
        }
    }
}
struct Execution<'a> {
    schema: &'a Schema,
    source: &'a str,
    origin: &'a str,
    cursor: Cursor<'a>,
    columns: Vec<Column>,
    origins: Vec<Origins>,
    /// The start of each scope level's values in `bindings`.
    frames: Vec<usize>,
    bindings: Vec<Evaluated>,
    seen: HashSet<i64>,
    path: Vec<PathPart<'a>>,
    /// The scope levels of the expression binders being evaluated,
    /// innermost last.
    binders: Vec<usize>,
    /// The locations of the input values that computed the dynamic
    /// subscripts evaluated since the innermost pending witness began.
    subscripts: Vec<ValueLocation>,
    /// The zero-based index of the instance being read.
    instance: Option<u64>,
    /// The first failed check of the instance being read, which skips its
    /// later checks.
    rejection: Option<Error>,
    /// The caller's arguments, by parameter name.
    params: &'a Params,
    /// The records being read, innermost last.
    records: Vec<OpenRecord>,
}

pub(crate) use instances::{Collect, Outcome};

/// The bytes of an input file and the origin its errors name.
pub(crate) struct Input<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) origin: &'a str,
}

/// Read the whole file and collect the instances or record that `collect`
/// asks for, after validating all of it, with the work units it charged.
pub(crate) fn run(
    prepared: &Prepared,
    source: &str,
    origin: &str,
    input: Input<'_>,
    params: &Params,
    options: &ReadOptions,
    collect: Collect<'_>,
) -> Result<(Outcome, u64), Failure> {
    let mut columns = Vec::new();
    Column::allocate(&prepared.storage, &mut columns);
    let origins = vec![Origins::default(); columns.len()];
    let mut execution = Execution {
        schema: &prepared.storage,
        source,
        origin,
        cursor: Cursor::new(input.bytes, input.origin, &prepared.settings, options),
        columns,
        origins,
        frames: Vec::new(),
        bindings: Vec::new(),
        seen: HashSet::new(),
        path: Vec::new(),
        binders: Vec::new(),
        subscripts: Vec::new(),
        instance: None,
        rejection: None,
        params,
        records: Vec::new(),
    };
    match &prepared.instances {
        None => {
            execution.record(&prepared.body.statements, 0)?;
            execution.exhaust()?;
            let used = execution.cursor.work.used();
            let mut columns = execution.columns;
            Column::relink(&mut columns, &prepared.storage, &prepared.schema, 0);
            let record = RecordData {
                schema: prepared.schema.clone(),
                columns,
            };
            Ok((collect.single(record)?, used))
        }
        Some(instances) => {
            let mut sink = instances::Sink::new(collect, prepared);
            execution.instances(&prepared.body.statements, instances, &mut sink)?;
            execution.exhaust()?;
            Ok((sink.finish()?, execution.cursor.work.used()))
        }
    }
}
impl<'a> Execution<'a> {
    /// Fail unless only trailing separators, breaks and comment lines
    /// remain, and validate the rest of the file.
    fn exhaust(&mut self) -> Result<(), Failure> {
        self.instance = None;
        if let Some(token) = self.cursor.next_token()? {
            return Err(self.error(
                "E-TRAILING-INPUT",
                "input remains after the reader spec ends",
                None,
                Some(token),
                None,
            ));
        }
        self.cursor.validate_rest()
    }
    fn charge(&mut self) -> Result<(), Failure> {
        self.cursor.charge()
    }
    /// Charge the work of handling the digits of `value`.
    fn charge_digits(&mut self, value: &BigInt) -> Result<(), Failure> {
        self.charge_text(value.as_str())
    }
    /// Charge the work of handling `text`.
    fn charge_text(&mut self, text: &str) -> Result<(), Failure> {
        self.charge_bytes(text.len())
    }
    /// Charge the work of handling `bytes` bytes: one unit for every
    /// [`BYTES_PER_UNIT`] of them, so that a stop stays prompt however long
    /// the values are.
    fn charge_bytes(&mut self, bytes: usize) -> Result<(), Failure> {
        for _ in 0..bytes / BYTES_PER_UNIT {
            self.charge()?;
        }
        Ok(())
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
        self.located(code, message, span, input, location).into()
    }
    /// The error that [`error`](Self::error) fails with.
    fn located(
        &self,
        code: &'static str,
        message: &str,
        span: Option<TextRange>,
        input: Option<Range<usize>>,
        location: Option<&ValueLocation>,
    ) -> Error {
        let mut error = Error::new(code, message);
        error.details.instance = self.instance;
        error.details.spec_span = span;
        if let Some(span) = span {
            let prefix = &self.source[..usize::from(span.start())];
            error.details.spec_location = Some(Location {
                origin: Some(self.origin.into()),
                line: Some(prefix.bytes().filter(|b| *b == b'\n').count() + 1),
                column: Some(prefix.rsplit('\n').next().unwrap_or("").len() + 1),
            });
        }
        let input = location.and_then(|l| self.input(*l)).or(input);
        if let Some(bytes) = input {
            self.cursor.locate(&mut error, bytes);
        }
        error.details.path = Some(location.map_or_else(
            || self.path.iter().filter_map(PathPart::element).collect(),
            |location| self.value_path(location),
        ));
        error
    }
    /// The failure of a check at `span`, located by `witness` and carrying
    /// its context, or else at the start of the record being read.
    fn check_failure(&self, message: &str, span: TextRange, witness: Option<&Witness>) -> Error {
        let location = witness.map(|witness| witness.location);
        let record = match witness {
            Some(_) => None,
            None => self.records.last().map(|record| {
                let at = self.record_start(record);
                at..at
            }),
        };
        let mut error = self.located(
            "E-CHECK-FAILED",
            message,
            Some(span),
            record,
            location.as_ref(),
        );
        if let Some(witness) = witness {
            error.details.witnesses = witness
                .context()
                .iter()
                .map(|location| {
                    let input = self.input(*location);
                    ContextWitness {
                        path: self.value_path(location),
                        input_location: input
                            .as_ref()
                            .map(|bytes| self.cursor.location(bytes.start)),
                        input_span: input.map(|bytes| InputSpan { bytes }),
                    }
                })
                .collect();
        }
        error
    }
    /// The path of the value at `location`.
    fn value_path(&self, location: &ValueLocation) -> Vec<PathElement> {
        /// The schema of the column `target` in the tree of `column`, whose
        /// ancestors are added to `parents`.
        fn ancestors<'a>(
            schema: &'a Schema,
            columns: &[Column],
            column: usize,
            target: usize,
            parents: &mut Vec<(usize, Option<&'a str>)>,
        ) -> Option<&'a Schema> {
            if column == target {
                return Some(schema);
            }
            match (schema, &columns[column]) {
                (Schema::Record(fields), _) => {
                    return field_ancestors(fields, columns, column, target, parents);
                }
                (Schema::Variant(arms), Column::Variant { arms: records, .. }) => {
                    for (arm, record) in arms.iter().zip(records) {
                        parents.push((column, None));
                        if *record == target {
                            return Some(schema);
                        }
                        let found = field_ancestors(&arm.fields, columns, *record, target, parents);
                        if found.is_some() {
                            return found;
                        }
                        parents.pop();
                    }
                }
                (Schema::Array(schema), Column::Array { element, .. })
                | (Schema::Matrix(schema), Column::Matrix { element, .. })
                | (Schema::Optional(schema), Column::Optional { element, .. }) => {
                    parents.push((column, None));
                    let found = ancestors(schema, columns, *element, target, parents);
                    if found.is_some() {
                        return found;
                    }
                    parents.pop();
                }
                _ => {}
            }
            None
        }
        /// [`ancestors`] through the fields of the record `column`.
        fn field_ancestors<'a>(
            fields: &'a [Field],
            columns: &[Column],
            column: usize,
            target: usize,
            parents: &mut Vec<(usize, Option<&'a str>)>,
        ) -> Option<&'a Schema> {
            let Column::Record {
                fields: children, ..
            } = &columns[column]
            else {
                unreachable!("record column")
            };
            for (field, child) in fields.iter().zip(children) {
                parents.push((column, Some(&field.name)));
                let found = ancestors(&field.schema, columns, *child, target, parents);
                if found.is_some() {
                    return found;
                }
                parents.pop();
            }
            None
        }
        let mut parents = Vec::new();
        let (mut schema, mut root, mut prefix) = (self.schema, 0, 0);
        for (i, part) in self.path.iter().enumerate().rev() {
            if let PathPart::Temporary(reader, column) = part
                && *column <= location.column
            {
                (schema, root, prefix) = (&reader.schema, *column, i);
                break;
            }
        }
        let found = ancestors(schema, &self.columns, root, location.column, &mut parents);
        debug_assert!(found.is_some());
        let mut row = location.row;
        let mut below = location.column;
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
                    // A present value has the path of its optional place.
                    Column::Optional { offsets, .. } => {
                        row = offsets.partition_point(|offset| *offset <= row) - 1;
                    }
                    // The fields of an arm have the path of their variant.
                    Column::Variant { tags, rows, arms } => {
                        let arm = arms.iter().position(|arm| *arm == below);
                        row = (0..tags.len())
                            .find(|at| Some(tags[*at]) == arm && rows[*at] == row)
                            .expect("an arm row belongs to a variant");
                    }
                    _ => unreachable!("array, matrix, optional or variant ancestor"),
                }
            }
            below = column;
        }
        path.extend(
            self.path[..prefix]
                .iter()
                .rev()
                .filter_map(PathPart::element),
        );
        path.reverse();
        match (location.part, found) {
            (ValuePart::MatrixRow(index), _) => path.push(PathElement::Index(index)),
            (ValuePart::Missing { arm, slot }, Some(Schema::Variant(arms))) => {
                let field = &arms[arm as usize].fields[slot as usize];
                path.push(PathElement::Field(field.name.clone()));
            }
            _ => {}
        }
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
        body(self).inspect(|_| {
            self.bindings.truncate(start);
            self.frames.pop();
        })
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
        let entry = self.cursor.offset;
        self.entered(entry, column, |this| {
            this.frame(|this| this.statements(statements, column))
        })?;
        self.finish_record(column, entry);
        Ok(Selection::new(column, row))
    }
    /// Run `read` inside a record of `column` entered at `entry`.
    fn entered<T>(
        &mut self,
        entry: usize,
        column: usize,
        read: impl FnOnce(&mut Self) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        self.open_record(entry, column);
        let result = read(self);
        self.close_record();
        result
    }
    fn open_record(&mut self, entry: usize, column: usize) {
        self.records.push(OpenRecord {
            entry,
            column,
            computed: Vec::new(),
        });
    }
    /// Leave the innermost record, and locate its computed values at its
    /// start.
    fn close_record(&mut self) {
        let innermost = self.records.last().expect("an open record");
        if !innermost.computed.is_empty() {
            let start = self.record_start(innermost);
            let computed = &mut self.records.last_mut().expect("an open record").computed;
            for value in std::mem::take(computed) {
                self.origins[value.column].set(value.row, Origin::Start(start));
            }
        }
        self.records.pop();
    }
    /// Where `record` starts so far: at its first field's input, or where it
    /// was entered.
    fn record_start(&self, record: &OpenRecord) -> usize {
        let Column::Record { fields, .. } = &self.columns[record.column] else {
            return record.entry;
        };
        let row = self.origins[record.column].len();
        fields
            .iter()
            .find_map(|field| self.start(*field, row))
            .unwrap_or(record.entry)
    }
    /// Count the record whose fields were just written to `column`.
    fn finish_record(&mut self, column: usize, entry: usize) {
        let Column::Record { len, .. } = &mut self.columns[column] else {
            unreachable!("record column")
        };
        *len += 1;
        self.finish_collection(column, entry);
    }
    /// Record where the row just finished in the collection `column` starts:
    /// at its first element's input, or at `entry` when it has none.
    fn finish_collection(&mut self, column: usize, entry: usize) {
        let row = self.origins[column].len();
        let first = match &self.columns[column] {
            Column::Array { offsets, element }
            | Column::Matrix {
                offsets, element, ..
            } => (offsets[row + 1] > offsets[row])
                .then(|| self.start(*element, offsets[row]))
                .flatten(),
            Column::Record { fields, .. } => {
                fields.iter().find_map(|field| self.start(*field, row))
            }
            _ => unreachable!("collection column"),
        };
        self.origins[column].push(Origin::Start(first.unwrap_or(entry)));
    }
    /// Where the input of the value at `row` of `column` starts.
    fn start(&self, column: usize, row: usize) -> Option<usize> {
        match self.origins[column].get(row)? {
            Origin::Token(bytes) => Some(bytes.start),
            Origin::Start(at) => Some(at),
            Origin::Value(location) if location.part != ValuePart::Whole => {
                self.input(location).map(|bytes| bytes.start)
            }
            // An alias of a computed value has no start of its own. Its input
            // is the start of its record, which may be the one asking.
            Origin::Value(location) => self.start(location.column, location.row),
            Origin::Computed => None,
            // A present optional value starts where its element does.
            Origin::None => match &self.columns[column] {
                Column::Optional { offsets, element } if offsets[row + 1] > offsets[row] => {
                    self.start(*element, offsets[row])
                }
                _ => None,
            },
        }
    }
    /// The input that locates the value at `location`: its token, or a
    /// zero-width start for a collection.
    fn input(&self, location: ValueLocation) -> Option<Range<usize>> {
        if matches!(location.part, ValuePart::Missing { .. }) {
            return None;
        }
        if let ValuePart::MatrixRow(index) = location.part {
            let Column::Matrix {
                shapes,
                offsets,
                element,
            } = &self.columns[location.column]
            else {
                unreachable!("a matrix row's column")
            };
            let (_, columns) = shapes[location.row];
            let at = (columns > 0)
                .then(|| self.start(*element, offsets[location.row] + index * columns))
                .flatten()
                .or_else(|| self.start(location.column, location.row))?;
            return Some(at..at);
        }
        match self.origins[location.column].get(location.row)? {
            Origin::Token(bytes) => Some(bytes),
            Origin::Start(at) => Some(at..at),
            Origin::Value(source) => self.input(source),
            Origin::Computed => {
                let record = self
                    .records
                    .iter()
                    .rfind(|record| record.computed.contains(&location))?;
                let at = self.record_start(record);
                Some(at..at)
            }
            Origin::None => None,
        }
    }
    /// Run statements writing the fields of the record `column`.
    // Records nest through this function, `read_field` and `discard`, so the
    // other statements are run by `statement`.
    fn statements(&mut self, statements: &'a [Statement], column: usize) -> Result<(), Failure> {
        for statement in statements {
            self.charge()?;
            let done = match statement {
                Statement::Read {
                    reader,
                    target: Some(target),
                } => self.read_field(reader, target, column),
                Statement::Read {
                    reader,
                    target: None,
                } => self.discard(reader),
                _ => self.statement(statement, column),
            };
            done?;
        }
        Ok(())
    }
    /// Read the field `target` of the record `column` with `reader`.
    fn read_field(
        &mut self,
        reader: &'a Reader,
        target: &'a Target,
        column: usize,
    ) -> Result<(), Failure> {
        self.path.push(PathPart::Field(&target.name));
        let selected = self.reader(reader, self.record_field(column, target.field))?;
        self.path.pop();
        self.bindings.push(Evaluated::Stored(selected));
        Ok(())
    }
    /// Run a statement other than a read.
    #[inline(never)]
    fn statement(&mut self, statement: &'a Statement, column: usize) -> Result<(), Failure> {
        match statement {
            Statement::Read { .. } => unreachable!("a read is run by `statements`"),
            Statement::Compute {
                name,
                expression,
                field,
            } => {
                self.path.push(PathPart::Field(name));
                let value = self.compute(expression)?;
                self.path.pop();
                let value = match field {
                    Some(field) => {
                        let target = self.record_field(column, *field);
                        self.store_computed(target, &value, expression.span)?
                    }
                    None => value,
                };
                self.bindings.push(value);
            }
            Statement::Check {
                expression,
                at,
                message,
                span,
            } => {
                // A rejected instance skips its later checks, but goes on
                // reading and computing.
                if self.rejection.is_some() {
                    return Ok(());
                }
                let (passed, witness) = self.condition(expression)?;
                if !passed {
                    let witness = match at {
                        Some(path) => self.explicit_location(path)?.map(Witness::new),
                        None => witness,
                    };
                    let failure = self.check_failure(message, *span, witness.as_ref());
                    if self.instance.is_none() {
                        return Err(failure.into());
                    }
                    self.rejection = Some(failure);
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
            Statement::Sections(sections) => self.sections(sections, column)?,
            Statement::Param(parameter) => {
                let value = self.parameter(parameter)?;
                self.bindings.push(value);
            }
        }
        Ok(())
    }
    /// Read into a temporary column tree, keeping only failures.
    fn discard(&mut self, reader: &'a Reader) -> Result<(), Failure> {
        let temporary = self.temporary(&reader.schema);
        self.path.push(PathPart::Temporary(reader, temporary));
        self.reader(reader, temporary)?;
        self.path.pop();
        self.release(temporary);
        Ok(())
    }
    /// Allocate a temporary column tree for `schema` after every column.
    fn temporary(&mut self, schema: &Schema) -> usize {
        let temporary = Column::allocate(schema, &mut self.columns);
        self.origins
            .resize_with(self.columns.len(), Origins::default);
        temporary
    }
    /// Drop the temporary column tree at `temporary` and every column after.
    fn release(&mut self, temporary: usize) {
        self.columns.truncate(temporary);
        self.origins.truncate(temporary);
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
        let value = self.compute(path)?;
        Ok(self.location(&value).or(match value {
            Evaluated::Stored(selected) => Some(ValueLocation::new(selected.column, selected.row)),
            _ => None,
        }))
    }
    /// Store the value of a computed field in `target`, and return the
    /// stored value. A copied value keeps the path and input of the value it
    /// copies.
    fn store_computed(
        &mut self,
        target: usize,
        value: &Evaluated,
        range: TextRange,
    ) -> Result<Evaluated, Failure> {
        let row = self.columns[target].len();
        self.copy(value, target, copy::Mode::Alias, range)?;
        Ok(self.resolve(Selection::new(target, row)))
    }
    // Readers nest through this function, so it dispatches the readers that
    // contain others, and `selection` reads the rest.
    fn reader(&mut self, reader: &'a Reader, column: usize) -> Result<Selection, Failure> {
        self.charge()
            .and_then(|()| self.nested_reader(reader, column))
    }
    // Readers nest through this function, so it only dispatches: its frame,
    // and each one on the way back to it, bounds how deep a stack of a given
    // size lets readers nest.
    fn nested_reader(&mut self, reader: &'a Reader, column: usize) -> Result<Selection, Failure> {
        match &reader.kind {
            R::Conditional {
                condition,
                then,
                otherwise,
            } => self.conditional(condition, then, otherwise, column),
            R::Repeat {
                count,
                index,
                element,
            } => self.repeated(count, *index, element, column),
            R::Record(block) => self.record(&block.statements, column),
            R::Line { keyword, element } => self.line(*keyword, element, column),
            R::Named(inner) => self.reader(inner, column),
            _ => self.selection(reader, column),
        }
    }
    /// `if CONDITION then READER else READER`.
    fn conditional(
        &mut self,
        condition: &Expression,
        then: &'a Reader,
        otherwise: &'a Reader,
        column: usize,
    ) -> Result<Selection, Failure> {
        self.condition(condition)
            .and_then(|(holds, _)| self.reader(if holds { then } else { otherwise }, column))
    }
    /// `[COUNT] ELEMENT`, selected at the row it adds.
    fn repeated(
        &mut self,
        count: &'a Count,
        index: bool,
        element: &'a Reader,
        column: usize,
    ) -> Result<Selection, Failure> {
        let row = self.columns[column].len();
        self.repeat(count, index, element, column)
            .map(|()| Selection::new(column, row))
    }
    /// The elements of a bare `line READER`.
    fn line(
        &mut self,
        keyword: TextRange,
        element: &'a Reader,
        column: usize,
    ) -> Result<Selection, Failure> {
        self.begin_line(keyword)
            .and_then(|()| self.reader(element, column))
            .and_then(|selected| self.end_line(keyword).map(|()| selected))
    }
    /// Read with a reader that `reader` does not dispatch.
    #[inline(never)]
    fn selection(&mut self, reader: &'a Reader, column: usize) -> Result<Selection, Failure> {
        let row = self.columns[column].len();
        match &reader.kind {
            R::Int { .. }
            | R::BigInt { .. }
            | R::Float { .. }
            | R::Decimal { .. }
            | R::Word
            | R::OneOf { .. }
            | R::Layouts(_)
            | R::Rest
            | R::Raw => {
                self.scalar(reader, column)?;
            }
            R::Chars { alphabet, base } => {
                self.characters(reader.span, alphabet.as_ref(), *base, column)?;
            }
            R::Keyed(rows) => self.keyed_rows(rows, column)?,
            R::Matrix {
                rows,
                columns,
                element,
                boundary,
                layout,
            } => self.matrix(rows, columns, element, *boundary, layout.as_ref(), column)?,
            R::Pattern { keyword, pattern } => {
                let entry = self.cursor.offset;
                self.entered(entry, column, |this| {
                    this.frame(|this| this.pattern(*keyword, pattern, column))
                })?;
                self.finish_record(column, entry);
            }
            R::Choice(choice) => self.choice(choice, column)?,
            R::Conditional { .. }
            | R::Repeat { .. }
            | R::Record(_)
            | R::Line { .. }
            | R::Named(_) => unreachable!("`reader` dispatches readers that contain others"),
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

#[cfg(test)]
mod work {
    use crate::{Params, ReadOptions, Spec};

    /// The work units that reading `input` through `source` charges.
    fn units(source: &str, input: &str) -> u64 {
        let spec = Spec::parse(source.as_bytes(), "spec").unwrap();
        let options = ReadOptions::default();
        let collect = super::Collect::Select(None);
        let (_, units) = spec
            .run(input.as_bytes(), "input", &Params::new(), &options, collect)
            .unwrap();
        units
    }

    /// The extra units that `input(2 * bytes)` charges over `input(bytes)`.
    fn growth(source: &str, bytes: usize, input: impl Fn(usize) -> String) -> u64 {
        units(source, &input(2 * bytes)) - units(source, &input(bytes))
    }

    const ELEMENTS: usize = 100;
    const BYTES: usize = 800;

    /// The elements that each evaluate a check once.
    fn elements() -> String {
        "0 ".repeat(ELEMENTS)
    }

    #[test]
    fn string_comparisons_charge_the_bytes_they_compare() {
        let source = "s: word\nt: word\nxs: [] int\ncheck all(x in xs: s == t) \"eq\"";
        let growth = growth(source, BYTES, |bytes| {
            let word = "a".repeat(bytes);
            format!("{word}\n{word}\n{}", elements())
        });
        // Each of the comparisons examines BYTES more bytes.
        assert!(growth >= (ELEMENTS * BYTES / 8) as u64, "{growth}");
    }

    #[test]
    fn bigint_comparisons_charge_the_digits_they_compare() {
        let source = "b: bigint\nc: bigint\nxs: [] int\ncheck all(x in xs: b <= c) \"le\"";
        let growth = growth(source, BYTES, |bytes| {
            let digits = "9".repeat(bytes);
            format!("{digits}\n{digits}\n{}", elements())
        });
        assert!(growth >= (ELEMENTS * BYTES / 8) as u64, "{growth}");
    }

    #[test]
    fn computed_copies_charge_the_text_they_copy() {
        let source = "t: word\nxs: [] { v: int, s = t }";
        let growth = growth(source, BYTES, |bytes| {
            format!("{}\n{}", "a".repeat(bytes), elements())
        });
        assert!(growth >= (ELEMENTS * BYTES / 8) as u64, "{growth}");
    }

    #[test]
    fn choice_branches_charge_the_bytes_they_scan() {
        const BRANCHES: usize = 10;
        let branches: String = (0..BRANCHES)
            .map(|branch| format!("  \"{{a:word}}q{branch}{{b:word}}\" => q{branch} {{}}\n"))
            .collect();
        let source = format!("c: choice {{\n{branches}  otherwise => other {{ w: word }}\n}}");
        // Each branch scans the token for its `q` and finds none.
        let growth = growth(&source, BYTES * ELEMENTS, |bytes| "a".repeat(bytes));
        assert!(
            growth >= (BRANCHES * BYTES * ELEMENTS / 8) as u64,
            "{growth}"
        );
    }
}
