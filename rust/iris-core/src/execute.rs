//! Execute reusable, resolved reader operations into schema-backed columns.
use crate::{
    Error, ErrorCode, Failure, InputSpan, Location, ReadOptions, UnsupportedFeature,
    error::PathElement,
    input::Input,
    record::{Column, RecordData},
};
use gecode_iris_sema::prepare::{
    ArithmeticOperator, BinaryOperator, Block, ComparisonOperator, Expression, ExpressionKind as E,
    Function, LogicalOperator, Prepared, Reader, ReaderKind as R, Statement, UnaryOperator,
};
use gecode_iris_syntax::{TextRange, TextSize};
use std::{collections::HashSet, ops::Range};

#[derive(Debug, Clone, Copy)]
struct TokenLocation {
    column: usize,
    row: usize,
}

// Each column is either read directly or computed. A read needs only the
// span at its row. A computed value can point back to a different column.
#[derive(Default, Clone)]
struct ColumnLocations {
    tokens: Vec<Range<usize>>,
    computed: Vec<Option<TokenLocation>>,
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
    Bool(bool, Option<TokenLocation>),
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
    schema: &'a gecode_iris_sema::prepare::Schema,
    source: &'a str,
    origin: &'a str,
    input: Input<'a>,
    bound: Option<usize>,
    columns: Vec<Column>,
    locations: Vec<ColumnLocations>,
    scopes: Vec<usize>,
    bindings: Vec<Evaluated>,
    seen: HashSet<i64>,
    path: Vec<PathPart<'a>>,
    remaining: Option<u64>,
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
        input: Input::new(bytes, input_origin),
        bound: None,
        columns,
        locations,
        scopes: Vec::new(),
        bindings: Vec::new(),
        seen: HashSet::new(),
        path: Vec::new(),
        remaining: options.max_work,
    };
    execution.input.control = crate::cancellation::Control::new(options);
    execution.block(&prepared.body, 0)?;
    execution.skip_space()?;
    if execution.input.position().offset < bytes.len() {
        let token = execution.token_range()?;
        return Err(execution.error(
            "E-TRAILING-INPUT",
            "input remains after the reader spec ends",
            None,
            Some(token),
            None,
        ));
    }
    Ok(RecordData {
        schema: prepared.schema.clone(),
        columns: execution.columns,
    })
}
impl<'a> Execution<'a> {
    fn charge(&mut self) -> Result<(), Failure> {
        self.input.control.check()?;
        if let Some(remaining) = &mut self.remaining {
            if *remaining == 0 {
                return Err(crate::HostError::ResourceLimit.into());
            }
            *remaining -= 1;
        }
        Ok(())
    }
    /// A failure of the token at `bytes` read by the reader at `span`.
    fn input_error(
        &self,
        code: &'static str,
        message: &str,
        span: TextRange,
        bytes: Range<usize>,
    ) -> Failure {
        self.error(code, message, Some(span), Some(bytes), None)
    }
    /// A failure to evaluate the expression at `span`.
    fn evaluation_error(&self, code: &'static str, message: &str, span: TextRange) -> Failure {
        self.error(code, message, Some(span), None, None)
    }
    /// A failure at the reader spec's `span`. The input selection is the
    /// token behind `location` when there is one, and otherwise `input`. The
    /// path is that token's path, or else the path being read.
    fn error(
        &self,
        code: &'static str,
        message: &str,
        span: Option<TextRange>,
        input: Option<Range<usize>>,
        location: Option<&TokenLocation>,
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
            .map(|l| self.locations[l.column].tokens[l.row].clone())
            .or(input);
        if let Some(bytes) = input {
            let prefix = &self.input.bytes[..bytes.start];
            error.details.input_location = Some(Location {
                origin: Some(self.input.origin.into()),
                line: Some(prefix.iter().filter(|b| **b == b'\n').count() + 1),
                column: Some(
                    prefix
                        .iter()
                        .rposition(|b| *b == b'\n')
                        .map_or(bytes.start + 1, |lf| bytes.start - lf),
                ),
            });
            let line_start = prefix
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |lf| lf + 1);
            error.details.excerpt = Some(gecode_iris_syntax::Excerpt::new(
                &self.input.bytes[line_start..],
                bytes.start - line_start,
            ));
            error.details.input_span = Some(InputSpan { bytes });
        }
        error.details.path = Some(location.map_or_else(
            || self.path.iter().filter_map(PathPart::element).collect(),
            |location| self.token_path(location),
        ));
        error.into()
    }
    fn token_path(&self, location: &TokenLocation) -> Vec<PathElement> {
        use gecode_iris_sema::prepare::Schema;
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
                (Schema::Array(schema), Column::Array { element, .. }) => {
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
                let Column::Array { offsets, .. } = &self.columns[column] else {
                    unreachable!("array ancestor")
                };
                let parent = offsets.partition_point(|offset| *offset <= row) - 1;
                path.push(PathElement::Index(row - offsets[parent]));
                row = parent;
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
    fn block(&mut self, block: &'a Block, column: usize) -> Result<Selection, Failure> {
        self.charge()?;
        let row = self.columns[column].len();
        let start = self.bindings.len();
        self.scopes.push(start);
        for statement in &block.statements {
            let value = match statement {
                Statement::Read { reader, field } => {
                    if let Some(field) = field {
                        self.path.push(PathPart::Field(&block.fields[*field].name));
                        let selected = self.reader(reader, self.record_field(column, *field))?;
                        self.path.pop();
                        Evaluated::Stored(selected)
                    } else {
                        let temporary = Column::allocate(&reader.schema, &mut self.columns);
                        self.locations
                            .resize_with(self.columns.len(), ColumnLocations::default);
                        self.path.push(PathPart::Discard(reader, temporary));
                        self.reader(reader, temporary)?;
                        self.path.pop();
                        self.columns.truncate(temporary);
                        self.locations.truncate(temporary);
                        continue;
                    }
                }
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
                    value
                }
                Statement::Check {
                    expression,
                    message,
                    span,
                } => {
                    let value = self.evaluate(expression)?;
                    let Evaluated::Bool(passed, location) = value else {
                        unreachable!("prepared check condition")
                    };
                    if !passed {
                        return Err(self.error(
                            "E-CHECK-FAILED",
                            message,
                            Some(*span),
                            None,
                            location.as_ref(),
                        ));
                    }
                    continue;
                }
            };
            self.bindings.push(value);
        }
        self.bindings.truncate(start);
        self.scopes.pop();
        let Column::Record { len, .. } = &mut self.columns[column] else {
            unreachable!("record column")
        };
        *len += 1;
        Ok(Selection::new(column, row))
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
            Evaluated::Stored(selected) => {
                // A binding can only name a field declared before this one.
                let (prior, output) = self.columns.split_at_mut(target);
                let row = selected.row;
                match (&prior[selected.column], &mut output[0]) {
                    (Column::Int(src), Column::Int(dst)) => dst.push(src[row]),
                    (Column::String(src), Column::String(dst)) => dst.push(src[row].clone()),
                    (Column::Array { .. } | Column::Record { .. }, _) => {
                        return Err(Failure::Unsupported(UnsupportedFeature {
                            feature: "computing an array or record field",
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
            R::Int {
                lower,
                upper,
                exclusive,
            } => {
                let lower = lower.as_ref().map(|e| self.eval_int(e)).transpose()?;
                let upper = upper.as_ref().map(|e| self.eval_int(e)).transpose()?;
                self.skip_space()?;
                let bytes = self.token_range()?;
                if bytes.is_empty() {
                    return Err(self.input_error(
                        "E-INPUT-MISSING",
                        "expected an integer",
                        reader.span,
                        bytes,
                    ));
                }
                let token = &self.input.bytes[bytes.clone()];
                let invalid =
                    |code, message| self.input_error(code, message, reader.span, bytes.clone());
                let text = std::str::from_utf8(token)
                    .map_err(|_| invalid("E-INPUT-UTF8", "invalid UTF-8 in the input"))?;
                let value = text.parse::<i64>().map_err(|_| {
                    // A long prefix may overflow before the parser reaches a non-digit.
                    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
                    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
                        invalid(
                            "E-INPUT-OVERFLOW",
                            "integer outside the signed 64-bit range",
                        )
                    } else {
                        invalid("E-INPUT-TOKEN", "expected an integer")
                    }
                })?;
                if lower.is_some_and(|lower| value < lower)
                    || upper.is_some_and(|upper| {
                        if *exclusive {
                            value >= upper
                        } else {
                            value > upper
                        }
                    })
                {
                    return Err(self.input_error(
                        "E-INPUT-BOUNDS",
                        "integer outside the declared range",
                        reader.span,
                        bytes,
                    ));
                }
                self.input.advance_to(bytes.end)?;
                let Column::Int(values) = &mut self.columns[column] else {
                    unreachable!("int column")
                };
                values.push(value);
                self.locations[column].tokens.push(bytes);
            }
            R::Word => {
                self.skip_space()?;
                let bytes = self.token_range()?;
                if bytes.is_empty() {
                    return Err(self.input_error(
                        "E-INPUT-MISSING",
                        "expected a word",
                        reader.span,
                        bytes,
                    ));
                }
                let text = std::str::from_utf8(&self.input.bytes[bytes.clone()])
                    .map_err(|_| {
                        self.input_error(
                            "E-INPUT-UTF8",
                            "invalid UTF-8 in the input",
                            reader.span,
                            bytes.clone(),
                        )
                    })?
                    .to_owned();
                self.input.advance_to(bytes.end)?;
                let Column::String(values) = &mut self.columns[column] else {
                    unreachable!("string column")
                };
                values.push(text);
                self.locations[column].tokens.push(bytes);
            }
            R::Array { count, element } => {
                let count_value = self.eval_int(count)?;
                let count_value = usize::try_from(count_value).map_err(|_| {
                    self.evaluation_error("E-EVAL-COUNT", "count is negative", count.span)
                })?;
                let Column::Array { element: child, .. } = self.columns[column] else {
                    unreachable!("array column")
                };
                for index in 0..count_value {
                    self.charge()?;
                    self.path.push(PathPart::Index(index));
                    self.reader(element, child)?;
                    self.path.pop();
                }
                let end = self.columns[child].len();
                let Column::Array { offsets, .. } = &mut self.columns[column] else {
                    unreachable!("array column")
                };
                offsets.push(end);
            }
            R::Record(block) => return self.block(block, column),
            R::Line(element) => {
                let focus =
                    TextRange::new(reader.span.start(), reader.span.start() + TextSize::new(4));
                if self.input.position().column > 1 {
                    self.finish_line(focus)?;
                }
                let start = self.input.position().offset;
                if start == self.input.bytes.len() {
                    return Err(self.input_error(
                        "E-INPUT-MISSING",
                        "expected a line",
                        focus,
                        start..start,
                    ));
                }
                let end = self.line_end(start);
                self.bound = Some(end);
                self.reader(element, column)?;
                self.finish_line(focus)?;
                self.bound = None;
            }
        }
        Ok(Selection::new(column, row))
    }
    fn line_end(&self, start: usize) -> usize {
        let end = self.input.bytes[start..]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(self.input.bytes.len(), |lf| start + lf);
        if end > start && self.input.bytes[end - 1] == b'\r' {
            end - 1
        } else {
            end
        }
    }
    fn finish_line(&mut self, span: TextRange) -> Result<(), Failure> {
        let end = self.line_end(self.input.position().offset);
        let outer = self.bound.replace(end);
        self.skip_space()?;
        if self.input.position().offset < end {
            let token = self.token_range()?;
            return Err(self.input_error(
                "E-INPUT-LINE-EXTRA",
                "unexpected input at the end of the line",
                span,
                token,
            ));
        }
        let mut next = end;
        if self.input.bytes.get(next) == Some(&b'\r') {
            next += 1;
        }
        if self.input.bytes.get(next) == Some(&b'\n') {
            next += 1;
        }
        self.input.advance_to(next)?;
        self.bound = outer;
        Ok(())
    }
    fn skip_space(&mut self) -> Result<(), Failure> {
        let mut end = self.input.position().offset;
        let limit = self.bound.unwrap_or(self.input.bytes.len());
        while end < limit && matches!(self.input.bytes[end], b' ' | b'\t' | b'\n' | b'\r') {
            self.charge()?;
            end += 1;
        }
        self.input.advance_to(end)?;
        Ok(())
    }
    fn token_range(&mut self) -> Result<Range<usize>, Failure> {
        let start = self.input.position().offset;
        let mut end = start;
        let limit = self.bound.unwrap_or(self.input.bytes.len());
        while end < limit && !matches!(self.input.bytes[end], b' ' | b'\t' | b'\n' | b'\r') {
            self.charge()?;
            end += 1;
        }
        Ok(start..end)
    }
    fn select_field(&self, mut selected: Selection, field: usize) -> Selection {
        match &self.columns[selected.column] {
            Column::Record { fields, .. } => selected.column = fields[field],
            Column::Array { element, .. } => {
                let column = selected.projected_element.unwrap_or(*element);
                if let Column::Record { fields, .. } = &self.columns[column] {
                    selected.projected_element = Some(fields[field]);
                } else {
                    selected.nested_fields.push(field);
                }
            }
            _ => unreachable!("prepared field selection"),
        }
        selected
    }
    fn index(&self, selection: Selection, index: usize) -> Option<Selection> {
        let Column::Array { offsets, element } = &self.columns[selection.column] else {
            return None;
        };
        let start = offsets[selection.row];
        let end = offsets[selection.row + 1];
        if index >= end - start {
            return None;
        }
        let mut selected = Selection::new(
            selection.projected_element.unwrap_or(*element),
            start + index,
        );
        for field in selection.nested_fields {
            selected = self.select_field(selected, field);
        }
        Some(selected)
    }
    fn integer(&self, value: &Evaluated) -> i64 {
        match value {
            Evaluated::Int(value) => *value,
            Evaluated::Stored(selected) => match &self.columns[selected.column] {
                Column::Int(values) => values[selected.row],
                _ => unreachable!("prepared integer column"),
            },
            _ => unreachable!("prepared integer expression"),
        }
    }
    fn eval_int(&mut self, expression: &Expression) -> Result<i64, Failure> {
        let value = self.evaluate(expression)?;
        Ok(self.integer(&value))
    }
    fn location_at(&self, column: usize, row: usize) -> Option<TokenLocation> {
        let locations = &self.locations[column];
        if row < locations.tokens.len() {
            Some(TokenLocation { column, row })
        } else {
            locations.computed.get(row).copied().flatten()
        }
    }

    fn location(&self, value: &Evaluated) -> Option<TokenLocation> {
        match value {
            Evaluated::Stored(selected) => self.location_at(selected.column, selected.row),
            Evaluated::Bool(_, location) => *location,
            _ => None,
        }
    }
    fn selected(&self, selection: Selection) -> Evaluated {
        match &self.columns[selection.column] {
            Column::Bool(values) => Evaluated::Bool(
                values[selection.row],
                self.locations[selection.column].computed[selection.row],
            ),
            _ => Evaluated::Stored(selection),
        }
    }
    fn distinct(&mut self, column: usize, rows: Range<usize>) -> Result<Evaluated, Failure> {
        // Clearing a set can cost its capacity. Release an oversized table
        // after a wide row so subsequent short rows stay cheap.
        if self.seen.capacity() > rows.len().saturating_mul(4) {
            self.seen = HashSet::new();
        } else {
            self.seen.clear();
        }
        for row in rows {
            self.charge()?;
            let Column::Int(values) = &self.columns[column] else {
                unreachable!("distinct requires an integer column")
            };
            if !self.seen.insert(values[row]) {
                return Ok(Evaluated::Bool(false, self.location_at(column, row)));
            }
        }
        Ok(Evaluated::Bool(true, None))
    }

    fn evaluate(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        self.charge()?;
        match &expression.kind {
            E::Int(value) => Ok(Evaluated::Int(*value)),
            E::Bool(value) => Ok(Evaluated::Bool(*value, None)),
            E::Binding { depth, slot } => {
                let start = self.scopes[self.scopes.len() - depth - 1];
                Ok(self.bindings[start + slot].clone())
            }
            E::Field { base, slot } => {
                let Evaluated::Stored(base) = self.evaluate(base)? else {
                    unreachable!("resolved record reference")
                };
                Ok(self.selected(self.select_field(base, *slot)))
            }
            E::Index {
                base,
                index,
                subscript,
            } => {
                let Evaluated::Stored(base) = self.evaluate(base)? else {
                    unreachable!("resolved array reference")
                };
                let index = self.eval_int(index)?;
                let selected = usize::try_from(index)
                    .ok()
                    .and_then(|i| self.index(base, i))
                    .ok_or_else(|| {
                        self.evaluation_error("E-EVAL-INDEX", "index out of range", *subscript)
                    })?;
                Ok(self.selected(selected))
            }
            E::Call { function, argument } => {
                let Evaluated::Stored(array) = self.evaluate(argument)? else {
                    unreachable!("array argument")
                };
                let Column::Array { offsets, element } = &self.columns[array.column] else {
                    unreachable!("resolved array")
                };
                let rows = offsets[array.row]..offsets[array.row + 1];
                match function {
                    Function::Size => Ok(Evaluated::Int(rows.len() as i64)),
                    Function::Distinct => {
                        self.distinct(array.projected_element.unwrap_or(*element), rows)
                    }
                }
            }
            E::Unary {
                operator,
                operator_span,
                operand,
            } => {
                let value = self.evaluate(operand)?;
                match operator {
                    UnaryOperator::Not => {
                        let Evaluated::Bool(v, location) = value else {
                            unreachable!("boolean operand")
                        };
                        Ok(Evaluated::Bool(!v, location))
                    }
                    UnaryOperator::Negate => self
                        .integer(&value)
                        .checked_neg()
                        .map(Evaluated::Int)
                        .ok_or_else(|| {
                            self.evaluation_error(
                                "E-EVAL-OVERFLOW",
                                "integer overflow",
                                *operator_span,
                            )
                        }),
                }
            }
            E::Binary {
                operator,
                operator_span,
                left,
                right,
            } => {
                let left_value = self.evaluate(left)?;
                match *operator {
                    BinaryOperator::Logical(logical) => {
                        let Evaluated::Bool(value, _) = left_value else {
                            unreachable!("boolean operand")
                        };
                        let decided = match logical {
                            LogicalOperator::And => !value,
                            LogicalOperator::Or => value,
                        };
                        if decided {
                            Ok(left_value)
                        } else {
                            self.evaluate(right)
                        }
                    }
                    BinaryOperator::Comparison(comparison) => {
                        let right_value = self.evaluate(right)?;
                        let holds = compare(
                            comparison,
                            self.integer(&left_value),
                            self.integer(&right_value),
                        );
                        let location = self
                            .location(&left_value)
                            .or_else(|| self.location(&right_value));
                        Ok(Evaluated::Bool(holds, location))
                    }
                    BinaryOperator::Arithmetic(arithmetic) => {
                        let right_value = self.evaluate(right)?;
                        calculate(
                            arithmetic,
                            self.integer(&left_value),
                            self.integer(&right_value),
                        )
                        .map(Evaluated::Int)
                        .map_err(|(code, message)| {
                            self.evaluation_error(code, message, *operator_span)
                        })
                    }
                }
            }
        }
    }
}
fn compare(operator: ComparisonOperator, a: i64, b: i64) -> bool {
    match operator {
        ComparisonOperator::Equal => a == b,
        ComparisonOperator::NotEqual => a != b,
        ComparisonOperator::Less => a < b,
        ComparisonOperator::LessOrEqual => a <= b,
        ComparisonOperator::Greater => a > b,
        ComparisonOperator::GreaterOrEqual => a >= b,
    }
}
/// Checked int arithmetic, failing with an error code and message.
fn calculate(
    operator: ArithmeticOperator,
    a: i64,
    b: i64,
) -> Result<i64, (&'static str, &'static str)> {
    let divides = matches!(
        operator,
        ArithmeticOperator::Divide | ArithmeticOperator::Remainder
    );
    if divides && b == 0 {
        return Err(("E-EVAL-DIVISION", "division by zero"));
    }
    match operator {
        ArithmeticOperator::Add => a.checked_add(b),
        ArithmeticOperator::Subtract => a.checked_sub(b),
        ArithmeticOperator::Multiply => a.checked_mul(b),
        ArithmeticOperator::Divide => a.checked_div(b),
        ArithmeticOperator::Remainder => a.checked_rem(b),
    }
    .ok_or(("E-EVAL-OVERFLOW", "integer overflow"))
}
