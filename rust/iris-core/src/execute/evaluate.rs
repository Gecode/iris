//! Expression evaluation over bound values and stored columns.
//!
//! Optional values resolve to their element or to [`Evaluated::Absent`] when
//! they are selected. A use that needs a value demands it and fails at the
//! demanding expression when it is absent.
use super::{
    Absence, Access, Evaluated, Execution, Origin, Selection, ValueLocation, Witness,
    scalar::Scalar,
};
use crate::{Failure, error::PathElement, record::Column};
use gecode_iris_sema::{
    BigInt,
    prepare::{
        ArithmeticOperator, BinaryOperator, ComparisonOperator, Expression, ExpressionKind as E,
        Function, Layer, LogicalOperator, Member, Quantifier, Rounding, Schema, UnaryOperator,
    },
};
use gecode_iris_syntax::TextRange;
use std::{cmp::Ordering, collections::HashSet, sync::Arc};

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
                    Evaluated::Absent(Absence::Optional(ValueLocation::new(
                        selection.column,
                        selection.row,
                    )))
                }
            }
            Column::Bool(values) => Evaluated::Bool(
                values[selection.row],
                self.location_at(selection.column, selection.row)
                    .map(Witness::new),
            ),
            _ => Evaluated::Stored(selection),
        }
    }
    /// Field `slot` of a record, absent when the record is, or the
    /// projection of an array through that field.
    pub(super) fn field(&self, value: Evaluated, slot: usize) -> Evaluated {
        match value {
            Evaluated::Absent(absence) => Evaluated::Absent(absence),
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
                        Column::Record { fields, .. } if selected.nested_accesses.is_empty() => {
                            selected.projected_element = Some(fields[slot]);
                        }
                        _ => selected.nested_accesses.push(Access::Field(slot)),
                    }
                    Evaluated::Stored(selected)
                }
                _ => unreachable!("prepared field selection"),
            },
            _ => unreachable!("prepared record reference"),
        }
    }
    /// `member` of a variant, absent when the variant is or when its
    /// selected arm lacks the member, or the projection of an array
    /// through it.
    pub(super) fn member(&self, value: Evaluated, member: &Arc<Member>) -> Evaluated {
        match value {
            Evaluated::Absent(absence) => Evaluated::Absent(absence),
            Evaluated::Gathered(elements) => Evaluated::Gathered(
                elements
                    .iter()
                    .map(|element| self.member(element.clone(), member))
                    .collect(),
            ),
            Evaluated::Stored(mut selected) => match &self.columns[selected.column] {
                Column::Variant { tags, rows, arms } => {
                    let arm = tags[selected.row];
                    match member.slots[arm] {
                        Some(slot) => self.resolve(Selection::new(
                            self.record_field(arms[arm], slot),
                            rows[selected.row],
                        )),
                        None => Evaluated::Absent(Absence::Member {
                            variant: ValueLocation::new(selected.column, selected.row),
                            member: Arc::clone(member),
                        }),
                    }
                }
                // The arms of the elements differ, so the member is
                // selected element by element.
                Column::Array { .. } => {
                    selected
                        .nested_accesses
                        .push(Access::Member(Arc::clone(member)));
                    Evaluated::Stored(selected)
                }
                _ => unreachable!("prepared member selection"),
            },
            _ => unreachable!("prepared variant reference"),
        }
    }
    /// The arm of a present variant.
    fn selected_arm(&self, value: &Evaluated) -> usize {
        let Evaluated::Stored(selected) = value else {
            unreachable!("a stored variant")
        };
        let Column::Variant { tags, .. } = &self.columns[selected.column] else {
            unreachable!("prepared variant")
        };
        tags[selected.row]
    }
    /// The number of elements of a present array.
    pub(super) fn array_len(&self, array: &Evaluated) -> usize {
        match array {
            Evaluated::Stored(selected) => match &self.columns[selected.column] {
                Column::Array { offsets, .. } => offsets[selected.row + 1] - offsets[selected.row],
                Column::Matrix { shapes, .. } => shapes[selected.row].0,
                _ => unreachable!("resolved array"),
            },
            Evaluated::Gathered(elements) => elements.len(),
            Evaluated::MatrixRow { column, row, .. } => {
                let Column::Matrix { shapes, .. } = &self.columns[*column] else {
                    unreachable!("a matrix row's column")
                };
                shapes[*row].1
            }
            _ => unreachable!("prepared array"),
        }
    }
    /// Element `index` of a present array, which must have it, or row
    /// `index` of a present matrix.
    pub(super) fn element_of(&self, array: &Evaluated, index: usize) -> Evaluated {
        match array {
            Evaluated::Stored(selected)
                if matches!(self.columns[selected.column], Column::Matrix { .. }) =>
            {
                Evaluated::MatrixRow {
                    column: selected.column,
                    row: selected.row,
                    index,
                }
            }
            Evaluated::MatrixRow {
                column,
                row,
                index: at,
            } => {
                let Column::Matrix {
                    shapes,
                    offsets,
                    element,
                } = &self.columns[*column]
                else {
                    unreachable!("a matrix row's column")
                };
                let (_, columns) = shapes[*row];
                self.resolve(Selection::new(
                    *element,
                    offsets[*row] + at * columns + index,
                ))
            }
            Evaluated::Stored(selected) => {
                let Column::Array { offsets, element } = &self.columns[selected.column] else {
                    unreachable!("resolved array")
                };
                let row = offsets[selected.row] + index;
                let column = selected.projected_element.unwrap_or(*element);
                let mut value = self.resolve(Selection::new(column, row));
                for access in &selected.nested_accesses {
                    value = match access {
                        Access::Field(slot) => self.field(value, *slot),
                        Access::Member(member) => self.member(value, member),
                    };
                }
                value
            }
            Evaluated::Gathered(elements) => elements[index].clone(),
            _ => unreachable!("prepared array"),
        }
    }
    fn integer(&self, value: &Evaluated) -> i64 {
        match self.scalar_value(value) {
            Scalar::Int(value) => value,
            _ => unreachable!("prepared integer expression"),
        }
    }
    fn float(&self, value: &Evaluated) -> f64 {
        match self.scalar_value(value) {
            Scalar::Float(value) => value,
            _ => unreachable!("prepared float expression"),
        }
    }
    /// The scalar a present scalar `value` holds.
    pub(super) fn scalar_value(&self, value: &Evaluated) -> Scalar {
        match value {
            Evaluated::Int(value) | Evaluated::Size(value, _) => Scalar::Int(*value),
            Evaluated::BigInt(value) => Scalar::BigInt(value.clone()),
            Evaluated::Float(value) => Scalar::Float(*value),
            Evaluated::Bool(value, _) => Scalar::Bool(*value),
            Evaluated::String(text) => Scalar::String(text.clone()),
            Evaluated::Stored(selected) => match &self.columns[selected.column] {
                Column::Int(values) => Scalar::Int(values[selected.row]),
                Column::BigInt(values) => Scalar::BigInt(values[selected.row].clone()),
                Column::Float(values) => Scalar::Float(values[selected.row]),
                Column::String(values) => Scalar::String(values[selected.row].clone()),
                Column::Bool(values) => Scalar::Bool(values[selected.row]),
                _ => unreachable!("prepared scalar column"),
            },
            _ => unreachable!("prepared scalar value"),
        }
    }
    /// `value`, or a failure at `span` when it is absent.
    pub(super) fn demand(&self, value: Evaluated, span: TextRange) -> Result<Evaluated, Failure> {
        const ABSENT: &str = "E-EVAL-ABSENT";
        match value {
            Evaluated::Absent(Absence::Optional(location)) => Err(self.error(
                ABSENT,
                "the value is absent",
                Some(span),
                None,
                Some(&location),
            )),
            // A missing member has the path it would have, and no input.
            Evaluated::Absent(Absence::Member { variant, member }) => {
                let mut error = self.located(
                    ABSENT,
                    "the selected arm has no such field",
                    Some(span),
                    None,
                    None,
                );
                let mut path = self.value_path(&variant);
                path.push(PathElement::Field(member.name.clone()));
                error.details.path = Some(path);
                Err(error.into())
            }
            value => Ok(value),
        }
    }
    /// Evaluate `expression` and demand its value.
    fn value(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        let value = self.evaluate(expression)?;
        self.demand(value, expression.span)
    }
    /// Evaluate `expression` where no witness is pending, as for a
    /// computed field, forgetting the subscripts it evaluates.
    pub(super) fn compute(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        let mark = self.subscripts.len();
        let value = self.evaluate(expression);
        self.subscripts.truncate(mark);
        value
    }
    pub(super) fn eval_int(&mut self, expression: &Expression) -> Result<i64, Failure> {
        let value = self.compute(expression)?;
        let value = self.demand(value, expression.span)?;
        Ok(self.integer(&value))
    }
    pub(super) fn eval_scalar(&mut self, expression: &Expression) -> Result<Scalar, Failure> {
        let value = self.compute(expression)?;
        let value = self.demand(value, expression.span)?;
        Ok(self.scalar_value(&value))
    }
    /// Evaluate a boolean and the witness that locates it, with the
    /// subscripts on the witness's path.
    pub(super) fn condition(
        &mut self,
        expression: &Expression,
    ) -> Result<(bool, Option<Witness>), Failure> {
        let mark = self.subscripts.len();
        match self.value(expression)? {
            Evaluated::Bool(value, witness) => Ok((value, self.subscripted(witness, mark))),
            _ => unreachable!("prepared boolean"),
        }
    }
    /// `witness` with the subscripts evaluated since `mark` after those it
    /// has, forgetting every subscript since `mark`.
    fn subscripted(&mut self, witness: Option<Witness>, mark: usize) -> Option<Witness> {
        let witness = witness.map(|mut witness| {
            witness
                .subscripts
                .extend_from_slice(&self.subscripts[mark..]);
            witness
        });
        self.subscripts.truncate(mark);
        witness
    }
    fn location_at(&self, column: usize, row: usize) -> Option<ValueLocation> {
        match self.origins[column].get(row)? {
            Origin::Value(location) => Some(*location),
            Origin::None => None,
            Origin::Token(_) | Origin::Start(_) => Some(ValueLocation::new(column, row)),
        }
    }
    pub(super) fn location(&self, value: &Evaluated) -> Option<ValueLocation> {
        match value {
            Evaluated::Stored(selected) => self.location_at(selected.column, selected.row),
            Evaluated::MatrixRow { column, row, index } => {
                self.location_at(*column, *row)
                    .map(|location| ValueLocation {
                        matrix_row: Some(*index),
                        ..location
                    })
            }
            Evaluated::Bool(_, witness) => witness.as_ref().map(|witness| witness.location),
            Evaluated::Size(_, location) => *location,
            Evaluated::Absent(absence) => Some(absence.location()),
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
    /// Whether no two scalar elements of `array` are equal, located at the
    /// first repeated element. Float zeros are equal.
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
        let mut others = HashSet::new();
        for index in 0..len {
            self.charge()?;
            let value = self.demand(self.element_of(array, index), span)?;
            let fresh = match self.scalar_value(&value) {
                Scalar::Int(value) => self.seen.insert(value),
                Scalar::BigInt(value) => {
                    self.charge_digits(&value)?;
                    others.insert(Key::Text(value.as_str().to_owned()))
                }
                Scalar::String(text) => {
                    self.charge_text(&text)?;
                    others.insert(Key::Text(text))
                }
                Scalar::Float(value) => others.insert(Key::Float((value + 0.0).to_bits())),
                Scalar::Bool(value) => others.insert(Key::Bool(value)),
            };
            if !fresh {
                return Ok((false, self.location(&value)));
            }
        }
        Ok((true, None))
    }
    /// The sum of the numeric elements of `array` in order from zero of
    /// `schema`: checked on ints, rounded at each step and finite on floats.
    fn sum(
        &mut self,
        array: &Evaluated,
        schema: &Schema,
        span: TextRange,
        name: TextRange,
    ) -> Result<Evaluated, Failure> {
        let mut total = zero(schema);
        for index in 0..self.array_len(array) {
            self.charge()?;
            let value = self.demand(self.element_of(array, index), span)?;
            total = self.arithmetic(ArithmeticOperator::Add, &total, &value, name)?;
        }
        Ok(total)
    }
    /// The first least or greatest numeric element of `array`.
    fn extremum(
        &mut self,
        array: &Evaluated,
        greatest: bool,
        span: TextRange,
        name: TextRange,
    ) -> Result<Evaluated, Failure> {
        let mut best: Option<(Evaluated, Scalar)> = None;
        let wanted = if greatest {
            Ordering::Greater
        } else {
            Ordering::Less
        };
        for index in 0..self.array_len(array) {
            self.charge()?;
            let element = self.demand(self.element_of(array, index), span)?;
            let value = self.scalar_value(&element);
            let better = best
                .as_ref()
                .is_none_or(|(_, best)| value.order(best) == wanted);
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
    ) -> Result<(bool, Option<Witness>), Failure> {
        let start = self.subscripts.len();
        let array = self.value(source)?;
        // The subscripts of the collection come before those of an element.
        let collection = self.subscripts.len();
        let sourced = |this: &Self, witness: Option<Witness>| {
            witness.map(|mut witness| {
                witness
                    .subscripts
                    .splice(0..0, this.subscripts[start..collection].iter().copied());
                witness
            })
        };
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
            self.subscripts.truncate(collection);
            if let Some((holds, witness)) = outcome
                && holds != all
            {
                if !all {
                    return Ok((holds, None));
                }
                let witness = match witness {
                    Some(witness) => Some(self.enclosed(witness, &element)),
                    None => self.location(&element).map(Witness::new),
                };
                return Ok((holds, sourced(self, witness)));
            }
        }
        let witness = (!all)
            .then(|| self.location(&array))
            .flatten()
            .map(Witness::new);
        Ok((all, sourced(self, witness)))
    }
    /// `sum(x in source where filter: body)`, with the binder at `level`,
    /// in order from zero of `schema`.
    fn summation(
        &mut self,
        level: usize,
        source: &Expression,
        filter: Option<&Expression>,
        body: &Expression,
        schema: &Schema,
        name: TextRange,
    ) -> Result<Evaluated, Failure> {
        let array = self.value(source)?;
        let collection = self.subscripts.len();
        let mut total = zero(schema);
        for index in 0..self.array_len(&array) {
            self.charge()?;
            let element = self.element_of(&array, index);
            debug_assert_eq!(self.frames.len(), level);
            let term = self.frame(|this| {
                this.bindings.push(element);
                this.binders.push(level);
                let selected = match filter {
                    Some(filter) => this.condition(filter)?.0,
                    None => true,
                };
                let term = if selected {
                    Some(this.value(body)?)
                } else {
                    None
                };
                this.binders.pop();
                Ok(term)
            })?;
            self.subscripts.truncate(collection);
            if let Some(term) = term {
                total = self.arithmetic(ArithmeticOperator::Add, &total, &term, name)?;
            }
        }
        Ok(total)
    }
    /// `witness` with the binder element `element` before the binder
    /// elements it has, unless the element is absent.
    fn enclosed(&self, mut witness: Witness, element: &Evaluated) -> Witness {
        if matches!(element, Evaluated::Absent(_)) {
            return witness;
        }
        if let Some(location) = self.location(element) {
            witness.binders.insert(0, location);
        }
        witness
    }
    pub(super) fn evaluate(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        self.charge()?;
        match &expression.kind {
            E::Int(value) => Ok(Evaluated::Int(*value)),
            E::BigInt(value) => Ok(Evaluated::BigInt(value.clone())),
            E::Float(value) => Ok(Evaluated::Float(*value)),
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
            E::Member { base, member } => {
                let base = self.evaluate(base)?;
                Ok(self.member(base, member))
            }
            E::TagTest { operand, arm } => {
                let mark = self.subscripts.len();
                let value = self.value(operand)?;
                let witness = self.location(&value).filter(|_| self.witnesses(operand));
                Ok(Evaluated::Bool(
                    self.selected_arm(&value) == *arm,
                    self.subscripted(witness.map(Witness::new), mark),
                ))
            }
            E::Index {
                base,
                index,
                subscript,
            } => {
                let base = self.value(base)?;
                let index = self.value(index)?;
                // An input value that computes a subscript is context for a
                // witness on this path.
                if let Some(location) = self.location(&index) {
                    self.subscripts.push(location);
                }
                let index = self.integer(&index);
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
                let mark = self.subscripts.len();
                let array = self.value(argument)?;
                let span = argument.span;
                match function {
                    Function::Size => {
                        let location = self.location(&array).filter(|_| self.witnesses(argument));
                        self.subscripts.truncate(mark);
                        let size = self.size(&array, argument.schema.required())?;
                        Ok(Evaluated::Size(size as i64, location))
                    }
                    Function::Distinct => {
                        let (value, witness) = self.distinct(&array, span)?;
                        let witness = witness.filter(|_| self.witnesses(argument));
                        Ok(Evaluated::Bool(
                            value,
                            self.subscripted(witness.map(Witness::new), mark),
                        ))
                    }
                    Function::Sum => self.sum(&array, &expression.schema, span, *name_span),
                    Function::Min => self.extremum(&array, false, span, *name_span),
                    Function::Max => self.extremum(&array, true, span, *name_span),
                }
            }
            E::Present { argument, .. } => {
                let mark = self.subscripts.len();
                let value = self.evaluate(argument)?;
                let witness = self.location(&value).filter(|_| self.witnesses(argument));
                Ok(Evaluated::Bool(
                    !matches!(value, Evaluated::Absent(_)),
                    self.subscripted(witness.map(Witness::new), mark),
                ))
            }
            E::Round {
                rounding,
                name_span,
                argument,
            } => {
                let value = self.value(argument)?;
                round(*rounding, self.float(&value))
                    .map(Evaluated::Int)
                    .ok_or_else(|| {
                        self.evaluation_error(
                            "E-EVAL-OVERFLOW",
                            "the integer is outside the signed 64-bit range",
                            *name_span,
                        )
                    })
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
                let mark = self.subscripts.len();
                let (value, witness) =
                    self.quantify(*quantifier, *level, source, filter.as_deref(), body)?;
                // A failing `all` descends into its failing element; the
                // collection of a failing `any` locates only when it depends
                // on the current binder.
                let witness =
                    witness.filter(|_| *quantifier == Quantifier::All || self.witnesses(source));
                self.subscripts.truncate(mark);
                Ok(Evaluated::Bool(value, witness))
            }
            E::Summation {
                name_span,
                level,
                source,
                filter,
                body,
            } => self.summation(
                *level,
                source,
                filter.as_deref(),
                body,
                &expression.schema,
                *name_span,
            ),
            E::Unary {
                operator,
                operator_span,
                operand,
            } => {
                let value = self.value(operand)?;
                match operator {
                    // A negated direct path keeps its location, but no witness
                    // descends through a negation into a compound operand.
                    UnaryOperator::Not => {
                        let Evaluated::Bool(v, witness) = value else {
                            unreachable!("boolean operand")
                        };
                        Ok(Evaluated::Bool(
                            !v,
                            witness.filter(|_| direct_path(operand)),
                        ))
                    }
                    UnaryOperator::Negate if expression.schema == Schema::Float => {
                        Ok(Evaluated::Float(-self.float(&value)))
                    }
                    UnaryOperator::Negate if expression.schema == Schema::BigInt => {
                        let Scalar::BigInt(value) = self.scalar_value(&value) else {
                            unreachable!("prepared bigint operand")
                        };
                        self.charge_digits(&value)?;
                        Ok(Evaluated::BigInt(-value))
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
                let mark = self.subscripts.len();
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
                            // Only the deciding operand's subscripts locate.
                            self.subscripts.truncate(mark);
                            self.value(right)
                        }
                    }
                    BinaryOperator::Comparison(comparison) => {
                        let middle = self.subscripts.len();
                        let right_value = self.value(right)?;
                        let (a, b) = (
                            self.scalar_value(&left_value),
                            self.scalar_value(&right_value),
                        );
                        if let Scalar::BigInt(a) = &a {
                            self.charge_digits(a)?;
                        }
                        let holds = compare(comparison, a.order(&b));
                        let witness = self.compared(
                            [(left, &left_value), (right, &right_value)],
                            [mark, middle, self.subscripts.len()],
                        );
                        self.subscripts.truncate(mark);
                        Ok(Evaluated::Bool(holds, witness))
                    }
                    BinaryOperator::Arithmetic(arithmetic) => {
                        let right_value = self.value(right)?;
                        self.arithmetic(arithmetic, &left_value, &right_value, *operator_span)
                    }
                }
            }
        }
    }
    /// The size of `value` of `schema`: the elements of an array, the rows
    /// of a matrix or the Unicode scalar values of a string, whose bytes it
    /// charges.
    fn size(&mut self, value: &Evaluated, schema: &Schema) -> Result<usize, Failure> {
        match schema {
            Schema::String => {
                let Scalar::String(text) = self.scalar_value(value) else {
                    unreachable!("a prepared string")
                };
                self.charge_text(&text)?;
                Ok(text.chars().count())
            }
            _ => Ok(self.array_len(value)),
        }
    }
    /// The witness of a comparison of `operands`, whose subscripts lie
    /// between consecutive `bounds`, with the subscripts of that operand
    /// alone. Inside a binder it is the first direct path that depends on
    /// the binder. Outside one it is the first direct path with a location,
    /// and otherwise the first selected input value, never the witness of a
    /// computed boolean.
    fn compared(
        &self,
        operands: [(&Expression, &Evaluated); 2],
        bounds: [usize; 3],
    ) -> Option<Witness> {
        let inside = !self.binders.is_empty();
        let paths = operands
            .into_iter()
            .enumerate()
            .filter(|(_, (operand, _))| {
                direct_path(operand) && (!inside || self.witnesses(operand))
            });
        let others = operands
            .into_iter()
            .enumerate()
            .filter(|(_, (_, value))| !inside && !matches!(value, Evaluated::Bool(..)));
        paths.chain(others).find_map(|(at, (_, value))| {
            let mut witness = Witness::new(self.location(value)?);
            witness.subscripts = self.subscripts[bounds[at]..bounds[at + 1]].to_vec();
            Some(witness)
        })
    }
    /// `left operator right` on two numbers of one type, failing at `span`.
    /// Exact bigint arithmetic is charged by the digits it handles.
    fn arithmetic(
        &mut self,
        operator: ArithmeticOperator,
        left: &Evaluated,
        right: &Evaluated,
        span: TextRange,
    ) -> Result<Evaluated, Failure> {
        let result = match (self.scalar_value(left), self.scalar_value(right)) {
            (Scalar::Int(a), Scalar::Int(b)) => calculate(operator, a, b).map(Evaluated::Int),
            (Scalar::Float(a), Scalar::Float(b)) => {
                calculate_float(operator, a, b).map(Evaluated::Float)
            }
            (Scalar::BigInt(a), Scalar::BigInt(b)) => {
                self.charge_digits(if a.as_str().len() > b.as_str().len() {
                    &a
                } else {
                    &b
                })?;
                Ok(Evaluated::BigInt(match operator {
                    ArithmeticOperator::Add => &a + &b,
                    ArithmeticOperator::Subtract => &a - &b,
                    _ => unreachable!("bigints take addition and subtraction only"),
                }))
            }
            _ => unreachable!("prepared numeric operands of one type"),
        };
        result.map_err(|(code, message)| self.evaluation_error(code, message, span))
    }
}
/// A scalar other than an int, as `distinct` compares it: the digits of a
/// bigint or a string's text, the bits of a float with its zeros made
/// equal, or a boolean.
#[derive(Debug, PartialEq, Eq, Hash)]
enum Key {
    Text(String),
    Float(u64),
    Bool(bool),
}
/// The zero that a sum of `schema` starts from.
fn zero(schema: &Schema) -> Evaluated {
    match schema {
        Schema::Float => Evaluated::Float(0.0),
        Schema::BigInt => Evaluated::BigInt(BigInt::zero()),
        _ => Evaluated::Int(0),
    }
}
/// Whether `expression` is a path: a name followed by fields, members and
/// indices.
fn direct_path(expression: &Expression) -> bool {
    match &expression.kind {
        E::Binding { .. } => true,
        E::Field { base, .. } | E::Member { base, .. } | E::Index { base, .. } => direct_path(base),
        _ => false,
    }
}
/// Whether `expression` uses the expression binder at scope `level`,
/// including through a subscript.
fn mentions(expression: &Expression, level: usize) -> bool {
    match &expression.kind {
        E::Int(_) | E::BigInt(_) | E::Float(_) | E::Bool(_) | E::String(_) => false,
        E::Binding { level: bound, .. } => *bound == level,
        E::Field { base, .. } | E::Member { base, .. } => mentions(base, level),
        E::TagTest { operand, .. } => mentions(operand, level),
        E::Index { base, index, .. } => mentions(base, level) || mentions(index, level),
        E::Unary { operand, .. } => mentions(operand, level),
        E::Binary { left, right, .. } => mentions(left, level) || mentions(right, level),
        E::Call { argument, .. }
        | E::Round { argument, .. }
        | E::Present { argument, .. }
        | E::Flatten { argument, .. } => mentions(argument, level),
        E::Comprehension {
            source,
            filter,
            body,
            ..
        }
        | E::Summation {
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
/// Whether two scalars in `order` satisfy `operator`.
fn compare(operator: ComparisonOperator, order: Ordering) -> bool {
    match operator {
        ComparisonOperator::Equal => order.is_eq(),
        ComparisonOperator::NotEqual => order.is_ne(),
        ComparisonOperator::Less => order.is_lt(),
        ComparisonOperator::LessOrEqual => order.is_le(),
        ComparisonOperator::Greater => order.is_gt(),
        ComparisonOperator::GreaterOrEqual => order.is_ge(),
    }
}
/// Binary64 arithmetic rounded once, failing on a zero divisor or a
/// nonfinite result.
fn calculate_float(
    operator: ArithmeticOperator,
    a: f64,
    b: f64,
) -> Result<f64, (&'static str, &'static str)> {
    let result = match operator {
        ArithmeticOperator::Add => a + b,
        ArithmeticOperator::Subtract => a - b,
        ArithmeticOperator::Multiply => a * b,
        ArithmeticOperator::Divide if b == 0.0 => {
            return Err(("E-EVAL-DIVISION", "division by zero"));
        }
        ArithmeticOperator::Divide => a / b,
        ArithmeticOperator::Remainder => unreachable!("the remainder takes ints"),
    };
    if result.is_finite() {
        Ok(result)
    } else {
        Err(("E-EVAL-NONFINITE", "the result is not a finite float"))
    }
}
/// The int that `rounding` chooses for the finite `value`, if it is in the
/// signed 64-bit range.
fn round(rounding: Rounding, value: f64) -> Option<i64> {
    let rounded = match rounding {
        Rounding::Floor => value.floor(),
        Rounding::Ceil => value.ceil(),
        // Exact halves go away from zero.
        Rounding::Nearest => value.round(),
    };
    // Both ends are powers of two, so the comparison is exact.
    let limit = 2f64.powi(63);
    (-limit..limit).contains(&rounded).then_some(rounded as i64)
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
