//! Expression evaluation over bound values and stored columns.
//!
//! Optional values resolve to their element or to [`Evaluated::Absent`] when
//! they are selected. A use that needs a value demands it and fails at the
//! demanding expression when it is absent.
use super::{Evaluated, Execution, Origin, Selection, ValueLocation};
use crate::{Failure, record::Column};
use gecode_iris_sema::prepare::{
    ArithmeticOperator, BinaryOperator, ComparisonOperator, Expression, ExpressionKind as E,
    Function, Layer, LogicalOperator, Quantifier, UnaryOperator,
};
use gecode_iris_syntax::TextRange;
use std::collections::HashSet;

impl Execution<'_> {
    /// The value at `selection`: an optional value resolved to its element
    /// or to absence, a boolean with its witness, or the stored value.
    pub(super) fn resolve(&self, selection: Selection) -> Evaluated {
        match &self.columns[selection.column] {
            Column::Optional { offsets, element } => {
                let start = offsets[selection.row];
                if offsets[selection.row + 1] > start {
                    self.resolve(Selection::new(*element, start))
                } else {
                    Evaluated::Absent(ValueLocation {
                        column: selection.column,
                        row: selection.row,
                    })
                }
            }
            Column::Bool(values) => Evaluated::Bool(
                values[selection.row],
                self.location_at(selection.column, selection.row),
            ),
            _ => Evaluated::Stored(selection),
        }
    }
    /// Field `slot` of a record, absent when the record is, or the
    /// projection of an array through that field.
    pub(super) fn field(&self, value: Evaluated, slot: usize) -> Evaluated {
        match value {
            Evaluated::Absent(location) => Evaluated::Absent(location),
            Evaluated::Gathered(elements) => Evaluated::Gathered(
                elements
                    .iter()
                    .map(|element| self.field(element.clone(), slot))
                    .collect(),
            ),
            Evaluated::Stored(mut selected) => match &self.columns[selected.column] {
                Column::Record { fields, .. } => {
                    self.resolve(Selection::new(fields[slot], selected.row))
                }
                Column::Array { element, .. } => {
                    let column = selected.projected_element.unwrap_or(*element);
                    match &self.columns[column] {
                        Column::Record { fields, .. } if selected.nested_fields.is_empty() => {
                            selected.projected_element = Some(fields[slot]);
                        }
                        _ => selected.nested_fields.push(slot),
                    }
                    Evaluated::Stored(selected)
                }
                _ => unreachable!("prepared field selection"),
            },
            _ => unreachable!("prepared record reference"),
        }
    }
    /// The number of elements of a present array.
    pub(super) fn array_len(&self, array: &Evaluated) -> usize {
        match array {
            Evaluated::Stored(selected) => {
                let Column::Array { offsets, .. } = &self.columns[selected.column] else {
                    unreachable!("resolved array")
                };
                offsets[selected.row + 1] - offsets[selected.row]
            }
            Evaluated::Gathered(elements) => elements.len(),
            _ => unreachable!("prepared array"),
        }
    }
    /// Element `index` of a present array, which must have it.
    pub(super) fn element_of(&self, array: &Evaluated, index: usize) -> Evaluated {
        match array {
            Evaluated::Stored(selected) => {
                let Column::Array { offsets, element } = &self.columns[selected.column] else {
                    unreachable!("resolved array")
                };
                let row = offsets[selected.row] + index;
                let column = selected.projected_element.unwrap_or(*element);
                let mut value = self.resolve(Selection::new(column, row));
                for field in &selected.nested_fields {
                    value = self.field(value, *field);
                }
                value
            }
            Evaluated::Gathered(elements) => elements[index].clone(),
            _ => unreachable!("prepared array"),
        }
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
    /// `value`, or a failure at `span` when it is absent.
    pub(super) fn demand(&self, value: Evaluated, span: TextRange) -> Result<Evaluated, Failure> {
        match value {
            Evaluated::Absent(location) => Err(self.error(
                "E-EVAL-ABSENT",
                "the value is absent",
                Some(span),
                None,
                Some(&location),
            )),
            value => Ok(value),
        }
    }
    /// Evaluate `expression` and demand its value.
    fn value(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        let value = self.evaluate(expression)?;
        self.demand(value, expression.span)
    }
    pub(super) fn eval_int(&mut self, expression: &Expression) -> Result<i64, Failure> {
        let value = self.value(expression)?;
        Ok(self.integer(&value))
    }
    /// Evaluate a boolean and the witness that locates it.
    pub(super) fn condition(
        &mut self,
        expression: &Expression,
    ) -> Result<(bool, Option<ValueLocation>), Failure> {
        match self.value(expression)? {
            Evaluated::Bool(value, witness) => Ok((value, witness)),
            _ => unreachable!("prepared boolean"),
        }
    }
    fn location_at(&self, column: usize, row: usize) -> Option<ValueLocation> {
        match self.origins[column].get(row)? {
            Origin::Value(location) => Some(*location),
            Origin::None => None,
            Origin::Token(_) | Origin::Start(_) => Some(ValueLocation { column, row }),
        }
    }
    pub(super) fn location(&self, value: &Evaluated) -> Option<ValueLocation> {
        match value {
            Evaluated::Stored(selected) => self.location_at(selected.column, selected.row),
            Evaluated::Bool(_, location) => *location,
            Evaluated::Absent(location) => Some(*location),
            _ => None,
        }
    }
    /// Whether a witness found in `expression` can locate a failure: outside
    /// an expression binder always, inside one only when `expression`
    /// depends on the innermost binder.
    fn witnesses(&self, expression: &Expression) -> bool {
        self.binders
            .last()
            .is_none_or(|level| mentions(expression, *level))
    }
    /// Whether no two int elements of `array` are equal, located at the
    /// first repeated element.
    fn distinct(
        &mut self,
        array: &Evaluated,
        span: TextRange,
    ) -> Result<(bool, Option<ValueLocation>), Failure> {
        let len = self.array_len(array);
        // Clearing a set can cost its capacity. Release an oversized table
        // after a wide row so subsequent short rows stay cheap.
        if self.seen.capacity() > len.saturating_mul(4) {
            self.seen = HashSet::new();
        } else {
            self.seen.clear();
        }
        for index in 0..len {
            self.charge()?;
            let value = self.demand(self.element_of(array, index), span)?;
            if !self.seen.insert(self.integer(&value)) {
                return Ok((false, self.location(&value)));
            }
        }
        Ok((true, None))
    }
    /// The checked sum of the int elements of `array`.
    fn sum(&mut self, array: &Evaluated, span: TextRange, name: TextRange) -> Result<i64, Failure> {
        let mut total = 0i64;
        for index in 0..self.array_len(array) {
            self.charge()?;
            let value = self.demand(self.element_of(array, index), span)?;
            total = total.checked_add(self.integer(&value)).ok_or_else(|| {
                self.evaluation_error("E-EVAL-OVERFLOW", "integer overflow", name)
            })?;
        }
        Ok(total)
    }
    /// The first least or greatest int element of `array`.
    fn extremum(
        &mut self,
        array: &Evaluated,
        greatest: bool,
        span: TextRange,
        name: TextRange,
    ) -> Result<Evaluated, Failure> {
        let mut best: Option<(Evaluated, i64)> = None;
        for index in 0..self.array_len(array) {
            self.charge()?;
            let element = self.demand(self.element_of(array, index), span)?;
            let value = self.integer(&element);
            let better = best.as_ref().is_none_or(|(_, best)| {
                if greatest {
                    value > *best
                } else {
                    value < *best
                }
            });
            if better {
                best = Some((element, value));
            }
        }
        match best {
            Some((element, _)) => Ok(element),
            None => Err(self.evaluation_error("E-EVAL-EMPTY", "the array has no elements", name)),
        }
    }
    /// The present elements of an array of optional values, or the
    /// concatenated elements of an array of arrays.
    fn flatten(&mut self, array: &Evaluated, layer: Layer) -> Result<Evaluated, Failure> {
        let mut elements = Vec::new();
        for index in 0..self.array_len(array) {
            self.charge()?;
            let element = self.element_of(array, index);
            match layer {
                Layer::Optional => {
                    if !matches!(element, Evaluated::Absent(_)) {
                        elements.push(element);
                    }
                }
                Layer::Array => {
                    for inner in 0..self.array_len(&element) {
                        self.charge()?;
                        elements.push(self.element_of(&element, inner));
                    }
                }
            }
        }
        Ok(Evaluated::Gathered(elements.into()))
    }
    /// `all` or `any` over the elements of `source`, each bound at `level`.
    /// A failing `all` is located by its body's witness, or else by the
    /// failing element; a failing `any` by the collection.
    fn quantify(
        &mut self,
        quantifier: Quantifier,
        level: usize,
        source: &Expression,
        filter: Option<&Expression>,
        body: &Expression,
    ) -> Result<(bool, Option<ValueLocation>), Failure> {
        let array = self.value(source)?;
        let all = quantifier == Quantifier::All;
        for index in 0..self.array_len(&array) {
            self.charge()?;
            let element = self.element_of(&array, index);
            debug_assert_eq!(self.frames.len(), level);
            let outcome = self.frame(|this| {
                this.bindings.push(element.clone());
                this.binders.push(level);
                let selected = match filter {
                    Some(filter) => this.condition(filter)?.0,
                    None => true,
                };
                let outcome = if selected {
                    Some(this.condition(body)?)
                } else {
                    None
                };
                this.binders.pop();
                Ok(outcome)
            })?;
            if let Some((holds, witness)) = outcome
                && holds != all
            {
                let witness = all.then(|| witness.or_else(|| self.location(&element)));
                return Ok((holds, witness.flatten()));
            }
        }
        Ok((all, (!all).then(|| self.location(&array)).flatten()))
    }
    pub(super) fn evaluate(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        self.charge()?;
        match &expression.kind {
            E::Int(value) => Ok(Evaluated::Int(*value)),
            E::Bool(value) => Ok(Evaluated::Bool(*value, None)),
            E::String(text) => Ok(Evaluated::String(text.clone())),
            E::Binding { level, slot } => {
                let value = self.bindings[self.frames[*level] + slot].clone();
                Ok(match value {
                    // An outer boolean cannot locate a failure inside a binder.
                    Evaluated::Bool(value, _) if !self.witnesses(expression) => {
                        Evaluated::Bool(value, None)
                    }
                    value => value,
                })
            }
            E::Field { base, slot } => {
                let base = self.evaluate(base)?;
                Ok(self.field(base, *slot))
            }
            E::Index {
                base,
                index,
                subscript,
            } => {
                let base = self.value(base)?;
                let index = self.eval_int(index)?;
                match usize::try_from(index) {
                    Ok(index) if index < self.array_len(&base) => Ok(self.element_of(&base, index)),
                    _ => {
                        Err(self.evaluation_error("E-EVAL-INDEX", "index out of range", *subscript))
                    }
                }
            }
            E::Call {
                function,
                name_span,
                argument,
            } => {
                let array = self.value(argument)?;
                let span = argument.span;
                match function {
                    Function::Size => Ok(Evaluated::Int(self.array_len(&array) as i64)),
                    Function::Distinct => {
                        let (value, witness) = self.distinct(&array, span)?;
                        let witness = witness.filter(|_| self.witnesses(argument));
                        Ok(Evaluated::Bool(value, witness))
                    }
                    Function::Sum => self.sum(&array, span, *name_span).map(Evaluated::Int),
                    Function::Min => self.extremum(&array, false, span, *name_span),
                    Function::Max => self.extremum(&array, true, span, *name_span),
                }
            }
            E::Present { argument, .. } => {
                let value = self.evaluate(argument)?;
                let witness = self.location(&value).filter(|_| self.witnesses(argument));
                Ok(Evaluated::Bool(
                    !matches!(value, Evaluated::Absent(_)),
                    witness,
                ))
            }
            E::Flatten {
                argument, layer, ..
            } => {
                let array = self.value(argument)?;
                self.flatten(&array, *layer)
            }
            E::Comprehension {
                quantifier,
                level,
                source,
                filter,
                body,
                ..
            } => {
                let (value, witness) =
                    self.quantify(*quantifier, *level, source, filter.as_deref(), body)?;
                let witness = witness.filter(|_| self.witnesses(source));
                Ok(Evaluated::Bool(value, witness))
            }
            E::Unary {
                operator,
                operator_span,
                operand,
            } => {
                let value = self.value(operand)?;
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
                let left_value = self.value(left)?;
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
                            self.value(right)
                        }
                    }
                    BinaryOperator::Comparison(comparison) => {
                        let right_value = self.value(right)?;
                        let holds = compare(
                            comparison,
                            self.integer(&left_value),
                            self.integer(&right_value),
                        );
                        let location = if self.binders.is_empty() {
                            self.location(&left_value)
                                .or_else(|| self.location(&right_value))
                        } else {
                            // Inside a binder only a direct path that
                            // depends on it locates the failure.
                            [(left, &left_value), (right, &right_value)]
                                .into_iter()
                                .filter(|(operand, _)| {
                                    direct_path(operand) && self.witnesses(operand)
                                })
                                .find_map(|(_, value)| self.location(value))
                        };
                        Ok(Evaluated::Bool(holds, location))
                    }
                    BinaryOperator::Arithmetic(arithmetic) => {
                        let right_value = self.value(right)?;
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
/// Whether `expression` is a path: a name followed by fields and indices.
fn direct_path(expression: &Expression) -> bool {
    match &expression.kind {
        E::Binding { .. } => true,
        E::Field { base, .. } | E::Index { base, .. } => direct_path(base),
        _ => false,
    }
}
/// Whether `expression` uses the expression binder at scope `level`,
/// including through a subscript.
fn mentions(expression: &Expression, level: usize) -> bool {
    match &expression.kind {
        E::Int(_) | E::Bool(_) | E::String(_) => false,
        E::Binding { level: bound, .. } => *bound == level,
        E::Field { base, .. } => mentions(base, level),
        E::Index { base, index, .. } => mentions(base, level) || mentions(index, level),
        E::Unary { operand, .. } => mentions(operand, level),
        E::Binary { left, right, .. } => mentions(left, level) || mentions(right, level),
        E::Call { argument, .. } | E::Present { argument, .. } | E::Flatten { argument, .. } => {
            mentions(argument, level)
        }
        E::Comprehension {
            source,
            filter,
            body,
            ..
        } => {
            mentions(source, level)
                || filter
                    .as_ref()
                    .is_some_and(|filter| mentions(filter, level))
                || mentions(body, level)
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
/// Checked int arithmetic, failing with an error code and message. The
/// remainder of the least int by -1 is 0.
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
        ArithmeticOperator::Remainder => Some(a.wrapping_rem(b)),
    }
    .ok_or(("E-EVAL-OVERFLOW", "integer overflow"))
}
