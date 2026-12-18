//! Expression evaluation over bound values and stored columns.
use super::{Evaluated, Execution, Selection, TokenLocation};
use crate::{Failure, record::Column};
use gecode_iris_sema::prepare::{
    ArithmeticOperator, BinaryOperator, ComparisonOperator, Expression, ExpressionKind as E,
    Function, LogicalOperator, UnaryOperator,
};
use std::{collections::HashSet, ops::Range};

impl Execution<'_> {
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
    pub(super) fn eval_int(&mut self, expression: &Expression) -> Result<i64, Failure> {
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
    pub(super) fn location(&self, value: &Evaluated) -> Option<TokenLocation> {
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
    /// The checked sum of the int `rows` of `column`.
    fn sum(
        &mut self,
        column: usize,
        rows: Range<usize>,
        name: gecode_iris_syntax::TextRange,
    ) -> Result<Evaluated, Failure> {
        let mut total = 0i64;
        for row in rows {
            self.charge()?;
            let Column::Int(values) = &self.columns[column] else {
                unreachable!("sum requires an integer column")
            };
            total = total.checked_add(values[row]).ok_or_else(|| {
                self.evaluation_error("E-EVAL-OVERFLOW", "integer overflow", name)
            })?;
        }
        Ok(Evaluated::Int(total))
    }
    /// The first least or greatest of the int `rows` of `column`.
    fn extremum(
        &mut self,
        column: usize,
        rows: Range<usize>,
        greatest: bool,
        name: gecode_iris_syntax::TextRange,
    ) -> Result<Evaluated, Failure> {
        let mut best: Option<(usize, i64)> = None;
        for row in rows {
            self.charge()?;
            let Column::Int(values) = &self.columns[column] else {
                unreachable!("min and max require an integer column")
            };
            let value = values[row];
            let better = best.is_none_or(
                |(_, best)| {
                    if greatest { value > best } else { value < best }
                },
            );
            if better {
                best = Some((row, value));
            }
        }
        match best {
            Some((row, _)) => Ok(Evaluated::Stored(Selection::new(column, row))),
            None => Err(self.evaluation_error("E-EVAL-EMPTY", "the array has no elements", name)),
        }
    }
    pub(super) fn evaluate(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        self.charge()?;
        match &expression.kind {
            E::Int(value) => Ok(Evaluated::Int(*value)),
            E::Bool(value) => Ok(Evaluated::Bool(*value, None)),
            E::String(text) => Ok(Evaluated::String(text.clone())),
            E::Binding { level, slot } => Ok(self.bindings[self.frames[*level] + slot].clone()),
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
            E::Call {
                function,
                name_span,
                argument,
            } => {
                let Evaluated::Stored(array) = self.evaluate(argument)? else {
                    unreachable!("array argument")
                };
                let Column::Array { offsets, element } = &self.columns[array.column] else {
                    unreachable!("resolved array")
                };
                let rows = offsets[array.row]..offsets[array.row + 1];
                let column = array.projected_element.unwrap_or(*element);
                match function {
                    Function::Size => Ok(Evaluated::Int(rows.len() as i64)),
                    Function::Distinct => self.distinct(column, rows),
                    Function::Sum => self.sum(column, rows, *name_span),
                    Function::Min => self.extremum(column, rows, false, *name_span),
                    Function::Max => self.extremum(column, rows, true, *name_span),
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
