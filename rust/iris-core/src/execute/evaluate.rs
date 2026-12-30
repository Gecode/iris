//! Expression evaluation over bound values and stored columns.
//!
//! Optional values resolve to their element or to [`Evaluated::Absent`] when
//! they are selected. A use that needs a value demands it and fails at the
//! demanding expression when it is absent.
use super::{
    Absence, Access, Evaluated, Execution, Origin, Selection, ValueLocation, ValuePart, Witness,
    scalar::{Scalar, ScalarRef},
};
use crate::{Failure, record::Column};
use gecode_iris_sema::{
    BigInt,
    prepare::{
        ArithmeticOperator, BinaryOperator, ComparisonOperator, Expression, ExpressionKind as E,
        Function, Layer, LogicalOperator, Member, Quantifier, Rounding, Schema, UnaryOperator,
    },
};
use gecode_iris_syntax::TextRange;
use std::{cmp::Ordering, collections::HashSet, rc::Rc, sync::Arc};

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
            Evaluated::Gathered(elements, source) => Evaluated::Gathered(
                elements
                    .iter()
                    .map(|element| self.field(element.clone(), slot))
                    .collect(),
                source,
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
            Evaluated::Gathered(elements, source) => Evaluated::Gathered(
                elements
                    .iter()
                    .map(|element| self.member(element.clone(), member))
                    .collect(),
                source,
            ),
            Evaluated::Stored(mut selected) => match &self.columns[selected.column] {
                Column::Variant { tags, rows, arms } => {
                    let arm = tags[selected.row];
                    match member.slot(arm) {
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
            Evaluated::Gathered(elements, _) => elements.len(),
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
            Evaluated::Gathered(elements, _) => elements[index].clone(),
            _ => unreachable!("prepared array"),
        }
    }
    pub(super) fn integer(&self, value: &Evaluated) -> i64 {
        match self.scalar_of(value) {
            ScalarRef::Int(value) => value,
            _ => unreachable!("prepared integer expression"),
        }
    }
    fn float(&self, value: &Evaluated) -> f64 {
        match self.scalar_of(value) {
            ScalarRef::Float(value) => value,
            _ => unreachable!("prepared float expression"),
        }
    }
    /// The scalar a present scalar `value` holds, borrowing its text.
    pub(super) fn scalar_of<'v>(&'v self, value: &'v Evaluated) -> ScalarRef<'v> {
        match value {
            Evaluated::Int(value) | Evaluated::Size(value, _) => ScalarRef::Int(*value),
            Evaluated::BigInt(value) => ScalarRef::BigInt(value),
            Evaluated::Float(value) => ScalarRef::Float(*value),
            Evaluated::Bool(value, _) => ScalarRef::Bool(*value),
            Evaluated::String(text) => ScalarRef::String(text),
            Evaluated::Stored(selected) => match &self.columns[selected.column] {
                Column::Int(values) => ScalarRef::Int(values[selected.row]),
                Column::BigInt(values) => ScalarRef::BigInt(&values[selected.row]),
                Column::Float(values) => ScalarRef::Float(values[selected.row]),
                Column::String(values) => ScalarRef::String(&values[selected.row]),
                Column::Bool(values) => ScalarRef::Bool(values[selected.row]),
                _ => unreachable!("prepared scalar column"),
            },
            _ => unreachable!("prepared scalar value"),
        }
    }
    /// A copy of the scalar a present scalar `value` holds, charged by the
    /// bytes of its text.
    pub(super) fn scalar_value(&mut self, value: &Evaluated) -> Result<Scalar, Failure> {
        let bytes = self.scalar_of(value).text_len();
        self.charge_bytes(bytes)?;
        Ok(self.scalar_of(value).to_scalar())
    }
    /// `value`, or a failure at `span` when it is absent.
    pub(super) fn demand(&self, value: Evaluated, span: TextRange) -> Result<Evaluated, Failure> {
        const ABSENT: &str = "E-EVAL-ABSENT";
        match value {
            Evaluated::Absent(absence) => {
                let message = match absence {
                    Absence::Optional(_) => "the value is absent",
                    Absence::Member { .. } => "the selected arm has no such field",
                };
                let location = absence.location();
                Err(self.error(ABSENT, message, Some(span), None, Some(&location)))
            }
            value => Ok(value),
        }
    }
    /// Evaluate `expression` and demand its value.
    fn value(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        self.evaluate(expression)
            .and_then(|value| self.demand(value, expression.span))
    }
    /// Evaluate `expression` where no witness is pending, as for a
    /// computed field, forgetting the subscripts it evaluates. A boolean
    /// keeps those on its witness's path, for a check of a local one.
    pub(super) fn compute(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        let mark = self.subscripts.len();
        let value = self.evaluate(expression);
        if let Ok(Evaluated::Bool(value, witness)) = value {
            return Ok(Evaluated::Bool(value, self.subscripted(witness, mark)));
        }
        self.subscripts.truncate(mark);
        value
    }
    /// The value of an int literal or bound int, or of its negation, charged
    /// as [`Self::evaluate`] charges it: a reader evaluates its bounds for
    /// every element, and most are of these forms. `None`, with nothing
    /// charged, for any other expression and for one that fails.
    fn plain_int(&mut self, expression: &Expression) -> Result<Option<i64>, Failure> {
        let (value, negated) = match &expression.kind {
            E::Unary {
                operator: UnaryOperator::Negate,
                operand,
                ..
            } => (
                self.known_int(operand)
                    .and_then(|value| value.checked_neg()),
                true,
            ),
            _ => (self.known_int(expression), false),
        };
        if value.is_some() {
            self.charge()?;
            if negated {
                self.charge()?;
            }
        }
        Ok(value)
    }
    /// The int that `expression`, a literal or a binding, stands for.
    fn known_int(&self, expression: &Expression) -> Option<i64> {
        match expression.kind {
            E::Int(value) => Some(value),
            E::Binding { level, slot } => match &self.bindings[self.frames[level] + slot] {
                Evaluated::Int(value) => Some(*value),
                Evaluated::Stored(selected) => match &self.columns[selected.column] {
                    Column::Int(values) => Some(values[selected.row]),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }
    pub(super) fn eval_int(&mut self, expression: &Expression) -> Result<i64, Failure> {
        if let Some(value) = self.plain_int(expression)? {
            return Ok(value);
        }
        let value = self.compute(expression)?;
        let value = self.demand(value, expression.span)?;
        Ok(self.integer(&value))
    }
    pub(super) fn eval_scalar(&mut self, expression: &Expression) -> Result<Scalar, Failure> {
        if let Some(value) = self.plain_int(expression)? {
            return Ok(Scalar::Int(value));
        }
        let value = self.compute(expression)?;
        let value = self.demand(value, expression.span)?;
        self.scalar_value(&value)
    }
    /// Evaluate a boolean and the witness that locates it, with the
    /// subscripts on the witness's path.
    pub(super) fn condition(
        &mut self,
        expression: &Expression,
    ) -> Result<(bool, Option<Witness>), Failure> {
        let mark = self.subscripts.len();
        self.value(expression).map(|value| match value {
            Evaluated::Bool(value, witness) => (value, self.subscripted(witness, mark)),
            _ => unreachable!("prepared boolean"),
        })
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
            Origin::Value(location) => Some(location),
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
                        part: ValuePart::MatrixRow(*index),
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
    /// The value of `path`, without its witness when that cannot locate a
    /// failure: an outer boolean does not, inside a binder, whether it is
    /// named directly or is a field or an element of an outer value.
    fn witnessed(&self, path: &Expression, value: Evaluated) -> Evaluated {
        match value {
            Evaluated::Bool(value, Some(_)) if !self.witnesses(path) => {
                Evaluated::Bool(value, None)
            }
            value => value,
        }
    }
    /// The ints of a present array that a column holds side by side, charged
    /// as reading each of them is, or `None` for any other array.
    fn stored_ints(&mut self, array: &Evaluated) -> Result<Option<&[i64]>, Failure> {
        let (column, rows) = match array {
            Evaluated::Stored(selected) if selected.nested_accesses.is_empty() => {
                let Column::Array { offsets, element } = &self.columns[selected.column] else {
                    return Ok(None);
                };
                let rows = offsets[selected.row]..offsets[selected.row + 1];
                (selected.projected_element.unwrap_or(*element), rows)
            }
            Evaluated::MatrixRow { column, row, index } => {
                let Column::Matrix {
                    shapes,
                    offsets,
                    element,
                } = &self.columns[*column]
                else {
                    unreachable!("a matrix row's column")
                };
                let (_, columns) = shapes[*row];
                let start = offsets[*row] + index * columns;
                (*element, start..start + columns)
            }
            _ => return Ok(None),
        };
        if !matches!(self.columns[column], Column::Int(_)) {
            return Ok(None);
        }
        self.cursor.work.charge_units(rows.len() as u64)?;
        let Column::Int(values) = &self.columns[column] else {
            unreachable!("an int column")
        };
        Ok(Some(&values[rows]))
    }
    /// Whether no two scalar elements of `array` are equal, located at the
    /// first repeated element. Float zeros are equal.
    fn distinct(
        &mut self,
        array: &Evaluated,
        span: TextRange,
    ) -> Result<(bool, Option<ValueLocation>), Failure> {
        let len = self.array_len(array);
        // Comparing the elements of a short array costs less than a set.
        if len <= 16
            && let Some(ints) = self.stored_ints(array)?
        {
            let repeated = (1..len).find(|at| ints[..*at].contains(&ints[*at]));
            return Ok(match repeated {
                Some(at) => (false, self.location(&self.element_of(array, at))),
                None => (true, None),
            });
        }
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
            let bytes = self.scalar_of(&value).text_len();
            self.charge_bytes(bytes)?;
            let fresh = match self.scalar_of(&value) {
                ScalarRef::Int(value) => self.seen.insert(value),
                ScalarRef::BigInt(value) => others.insert(Key::Text(value.as_str().to_owned())),
                ScalarRef::String(text) => others.insert(Key::Text(text.to_owned())),
                ScalarRef::Float(value) => others.insert(Key::Float((value + 0.0).to_bits())),
                ScalarRef::Bool(value) => others.insert(Key::Bool(value)),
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
        // An overflow fails below, where the elements are added again.
        if let Evaluated::Int(zero) = total
            && let Some(ints) = self.stored_ints(array)?
            && let Some(sum) = ints.iter().try_fold(zero, |sum, int| sum.checked_add(*int))
        {
            return Ok(Evaluated::Int(sum));
        }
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
        if let Some(ints) = self.stored_ints(array)? {
            let ints = ints.iter().enumerate();
            // Of equal elements, the first is wanted.
            let best = if greatest {
                ints.rev().max_by_key(|(_, int)| **int)
            } else {
                ints.min_by_key(|(_, int)| **int)
            };
            if let Some((index, _)) = best {
                return Ok(self.element_of(array, index));
            }
        }
        let mut best: Option<Evaluated> = None;
        let wanted = if greatest {
            Ordering::Greater
        } else {
            Ordering::Less
        };
        for index in 0..self.array_len(array) {
            self.charge()?;
            let element = self.demand(self.element_of(array, index), span)?;
            let better = match &best {
                Some(best) => self.order(&element, best)? == wanted,
                None => true,
            };
            if better {
                best = Some(element);
            }
        }
        match best {
            Some(element) => Ok(element),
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
        let source = match array {
            Evaluated::Gathered(_, source) => *source,
            _ => self.location(array),
        };
        Ok(Evaluated::Gathered(elements.into(), source))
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
        let binder = Binder {
            level,
            filter,
            body,
        };
        self.value(source)
            .and_then(|array| self.quantify_over(quantifier, &binder, start, &array))
    }
    /// [`Self::quantify`] over the evaluated `array`, whose subscripts
    /// start at `start`.
    fn quantify_over(
        &mut self,
        quantifier: Quantifier,
        binder: &Binder<'_>,
        start: usize,
        array: &Evaluated,
    ) -> Result<(bool, Option<Witness>), Failure> {
        // The subscripts of the collection come before those of an element.
        let collection = start..self.subscripts.len();
        let all = quantifier == Quantifier::All;
        for index in 0..self.array_len(array) {
            let outcome = self.quantified(binder, array, index)?;
            if let Some(decided) = self.decided(all, outcome, array, index, &collection) {
                return Ok(decided);
            }
        }
        Ok(self.undecided(all, array, collection))
    }
    /// The outcome of a quantifier, `all` or `any`, that no element of
    /// `array` decides, located with the subscripts of the collection.
    #[inline(never)]
    fn undecided(
        &self,
        all: bool,
        array: &Evaluated,
        collection: std::ops::Range<usize>,
    ) -> (bool, Option<Witness>) {
        let witness = (!all)
            .then(|| self.location(array))
            .flatten()
            .map(Witness::new);
        (all, self.sourced(witness, collection))
    }
    /// The filter and the body of a quantifier on element `index` of `array`:
    /// `None` when the filter drops it.
    fn quantified(
        &mut self,
        binder: &Binder<'_>,
        array: &Evaluated,
        index: usize,
    ) -> Result<Option<(bool, Option<Witness>)>, Failure> {
        self.bind_element(binder, array, index)?;
        self.selected(binder.filter)
            .and_then(|selected| selected.then(|| self.condition(binder.body)).transpose())
            .inspect(|_| self.unbind_element())
    }
    /// Bind element `index` of `array` in a new scope level, for the filter
    /// and the body of `binder`.
    #[inline(never)]
    fn bind_element(
        &mut self,
        binder: &Binder<'_>,
        array: &Evaluated,
        index: usize,
    ) -> Result<(), Failure> {
        self.charge()?;
        debug_assert_eq!(self.frames.len(), binder.level);
        let element = self.element_of(array, index);
        self.frames.push(self.bindings.len());
        self.bindings.push(element);
        self.binders.push(binder.level);
        Ok(())
    }
    /// End the scope level of [`Self::bind_element`].
    #[inline(never)]
    fn unbind_element(&mut self) {
        self.binders.pop();
        let start = self.frames.pop().expect("a scope level");
        self.bindings.truncate(start);
    }
    /// Whether `filter`, if any, holds.
    fn selected(&mut self, filter: Option<&Expression>) -> Result<bool, Failure> {
        filter.map_or(Ok(true), |filter| {
            self.condition(filter).map(|(holds, _)| holds)
        })
    }
    /// The outcome of a quantifier, `all` or `any`, that the `outcome` on
    /// element `index` of `array` decides, located with the subscripts of the
    /// collection.
    #[inline(never)]
    fn decided(
        &mut self,
        all: bool,
        outcome: Option<(bool, Option<Witness>)>,
        array: &Evaluated,
        index: usize,
        collection: &std::ops::Range<usize>,
    ) -> Option<(bool, Option<Witness>)> {
        self.subscripts.truncate(collection.end);
        let (holds, witness) = outcome.filter(|(holds, _)| *holds != all)?;
        if !all {
            return Some((holds, None));
        }
        let witness = self.failing(witness, &self.element_of(array, index));
        Some((holds, self.sourced(witness, collection.clone())))
    }
    /// The witness of an `all` that fails on `element`.
    #[inline(never)]
    fn failing(&self, witness: Option<Witness>, element: &Evaluated) -> Option<Witness> {
        match witness {
            Some(witness) => Some(self.enclosed(witness, element)),
            None => self.location(element).map(Witness::new),
        }
    }
    /// `witness` with the subscripts of the collection, at `collection`,
    /// before its own.
    #[inline(never)]
    fn sourced(
        &self,
        witness: Option<Witness>,
        collection: std::ops::Range<usize>,
    ) -> Option<Witness> {
        witness.map(|mut witness| {
            witness
                .subscripts
                .splice(0..0, self.subscripts[collection].iter().copied());
            witness
        })
    }
    /// `sum(x in source where filter: body)`, with the binder at `level`,
    /// in order from zero of `schema`.
    #[inline(never)]
    fn summation(
        &mut self,
        level: usize,
        source: &Expression,
        filter: Option<&Expression>,
        body: &Expression,
        schema: &Schema,
        name: TextRange,
    ) -> Result<Evaluated, Failure> {
        let binder = Binder {
            level,
            filter,
            body,
        };
        self.value(source)
            .and_then(|array| self.sum_over(&binder, &array, schema, name))
    }
    /// [`Self::summation`] over the evaluated `array`.
    fn sum_over(
        &mut self,
        binder: &Binder<'_>,
        array: &Evaluated,
        schema: &Schema,
        name: TextRange,
    ) -> Result<Evaluated, Failure> {
        self.contribute(array);
        let collection = self.subscripts.len();
        let mut total = zero(schema);
        for index in 0..self.array_len(array) {
            self.summand(binder, array, index)
                .and_then(|term| self.add_term(&mut total, term, collection, name))?;
        }
        Ok(total)
    }
    /// Add `term`, if any, to the `total` of a sum, and forget the subscripts
    /// after those of the collection.
    #[inline(never)]
    fn add_term(
        &mut self,
        total: &mut Evaluated,
        term: Option<Evaluated>,
        collection: usize,
        name: TextRange,
    ) -> Result<(), Failure> {
        self.subscripts.truncate(collection);
        if let Some(term) = term {
            *total = self.arithmetic(ArithmeticOperator::Add, total, &term, name)?;
        }
        Ok(())
    }
    /// The term of a sum on element `index` of `array`: `None` when the
    /// filter drops it.
    fn summand(
        &mut self,
        binder: &Binder<'_>,
        array: &Evaluated,
        index: usize,
    ) -> Result<Option<Evaluated>, Failure> {
        self.bind_element(binder, array, index)?;
        self.selected(binder.filter)
            .and_then(|selected| selected.then(|| self.value(binder.body)).transpose())
            .inspect(|_| self.unbind_element())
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
    /// The value of `expression`. Only a dispatch and the small function
    /// of each compound form sit on the recursion, and each form's own work
    /// is in a function of its own, so that deep nesting needs little stack.
    pub(super) fn evaluate(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        #[cfg(test)]
        tests::EVALUATED.with(|evaluated| evaluated.set(evaluated.get() + 1));
        self.charge().and_then(|()| self.dispatch(expression))
    }
    // The functions of the forms are not inlined here, or every level would
    // take the stack of the largest of them.
    fn dispatch(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        match &expression.kind {
            E::Field { base, slot } => self.field_value(expression, base, *slot),
            E::Member { base, member } => self.member_value(expression, base, member),
            E::TagTest { operand, arm } => self.tag_test(operand, *arm),
            E::Index {
                base,
                index,
                subscript,
            } => self.index(expression, base, index, *subscript),
            E::Call {
                function,
                name_span,
                argument,
            } => self.call(expression, *function, *name_span, argument),
            E::Present { argument, .. } => self.present(argument),
            E::Round {
                rounding,
                name_span,
                argument,
            } => self.rounded(*rounding, *name_span, argument),
            E::Flatten {
                argument, layer, ..
            } => self.flattened(argument, *layer),
            E::Comprehension {
                quantifier,
                level,
                source,
                filter,
                body,
                ..
            } => self.comprehension(*quantifier, *level, source, filter.as_deref(), body),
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
            } => self.unary(expression, *operator, *operator_span, operand),
            E::Binary {
                operator,
                operator_span,
                left,
                right,
            } => self.binary(*operator, *operator_span, left, right),
            _ => self.leaf(expression),
        }
    }
    /// A literal or a binding.
    #[inline(never)]
    fn leaf(&mut self, expression: &Expression) -> Result<Evaluated, Failure> {
        Ok(match &expression.kind {
            E::Int(value) => Evaluated::Int(*value),
            E::BigInt(value) => {
                self.charge_digits(value)?;
                Evaluated::BigInt(Rc::new(value.clone()))
            }
            E::Float(value) => Evaluated::Float(*value),
            E::Bool(value) => Evaluated::Bool(*value, None),
            E::String(text) => {
                self.charge_text(text)?;
                Evaluated::String(text.as_str().into())
            }
            E::Binding { level, slot } => {
                let value = self.bindings[self.frames[*level] + slot].clone();
                self.witnessed(expression, value)
            }
            _ => unreachable!("a compound expression"),
        })
    }
    #[inline(never)]
    fn tag_test(&mut self, operand: &Expression, arm: usize) -> Result<Evaluated, Failure> {
        let mark = self.subscripts.len();
        self.value(operand)
            .map(|value| self.tag_test_of(operand, arm, &value, mark))
    }
    #[inline(never)]
    fn tag_test_of(
        &mut self,
        operand: &Expression,
        arm: usize,
        value: &Evaluated,
        mark: usize,
    ) -> Evaluated {
        let witness = self.location(value).filter(|_| self.witnesses(operand));
        Evaluated::Bool(
            self.selected_arm(value) == arm,
            self.subscripted(witness.map(Witness::new), mark),
        )
    }
    #[inline(never)]
    fn index(
        &mut self,
        path: &Expression,
        base: &Expression,
        index: &Expression,
        subscript: TextRange,
    ) -> Result<Evaluated, Failure> {
        self.value(base)
            .and_then(|base| self.subscript(&base, index, subscript))
            .map(|element| self.witnessed(path, element))
    }
    fn subscript(
        &mut self,
        base: &Evaluated,
        index: &Expression,
        subscript: TextRange,
    ) -> Result<Evaluated, Failure> {
        self.value(index)
            .and_then(|index| self.element_at(base, &index, subscript))
    }
    /// Note that `value` is an operand of a subscript: the input it selects,
    /// or the array that `flatten` gathers, is context for a witness on the
    /// subscript's path. Its own subscripts are noted before it. Arithmetic
    /// and sums occur in the operand of a witness only inside a subscript,
    /// so what they note elsewhere is dropped with their subscripts.
    fn contribute(&mut self, value: &Evaluated) {
        let location = match value {
            Evaluated::Gathered(_, source) => *source,
            _ => self.location(value),
        };
        self.subscripts.extend(location);
    }
    /// The element of `base` at `index`.
    #[inline(never)]
    fn element_at(
        &mut self,
        base: &Evaluated,
        index: &Evaluated,
        subscript: TextRange,
    ) -> Result<Evaluated, Failure> {
        self.contribute(index);
        let index = self.integer(index);
        match usize::try_from(index) {
            Ok(index) if index < self.array_len(base) => Ok(self.element_of(base, index)),
            _ => Err(self.evaluation_error("E-EVAL-INDEX", "index out of range", subscript)),
        }
    }
    #[inline(never)]
    fn call(
        &mut self,
        expression: &Expression,
        function: Function,
        name_span: TextRange,
        argument: &Expression,
    ) -> Result<Evaluated, Failure> {
        let mark = self.subscripts.len();
        self.value(argument)
            .and_then(|array| self.call_of(expression, function, name_span, argument, &array, mark))
    }
    /// `function` on the value `array` of `argument`.
    #[inline(never)]
    fn call_of(
        &mut self,
        expression: &Expression,
        function: Function,
        name_span: TextRange,
        argument: &Expression,
        array: &Evaluated,
        mark: usize,
    ) -> Result<Evaluated, Failure> {
        let span = argument.span;
        match function {
            Function::Size => {
                // Its value locates a size, but the array that `flatten`
                // gathers only contributes to a subscript.
                let location = self.location(array);
                if location.is_none() {
                    self.contribute(array);
                }
                let size = self.size(array, argument.schema.required())?;
                Ok(Evaluated::Size(size as i64, location))
            }
            Function::Distinct => {
                let (value, witness) = self.distinct(array, span)?;
                let witness = witness.filter(|_| self.witnesses(argument));
                Ok(Evaluated::Bool(
                    value,
                    self.subscripted(witness.map(Witness::new), mark),
                ))
            }
            Function::Sum => {
                self.contribute(array);
                self.sum(array, &expression.schema, span, name_span)
            }
            Function::Min => self.extremum(array, false, span, name_span),
            Function::Max => self.extremum(array, true, span, name_span),
        }
    }
    #[inline(never)]
    fn present(&mut self, argument: &Expression) -> Result<Evaluated, Failure> {
        let mark = self.subscripts.len();
        self.evaluate(argument)
            .map(|value| self.present_of(argument, &value, mark))
    }
    #[inline(never)]
    fn present_of(&mut self, argument: &Expression, value: &Evaluated, mark: usize) -> Evaluated {
        let witness = self.location(value).filter(|_| self.witnesses(argument));
        Evaluated::Bool(
            !matches!(value, Evaluated::Absent(_)),
            self.subscripted(witness.map(Witness::new), mark),
        )
    }
    #[inline(never)]
    fn field_value(
        &mut self,
        path: &Expression,
        base: &Expression,
        slot: usize,
    ) -> Result<Evaluated, Failure> {
        self.evaluate(base)
            .map(|base| self.witnessed(path, self.field(base, slot)))
    }
    #[inline(never)]
    fn member_value(
        &mut self,
        path: &Expression,
        base: &Expression,
        member: &Arc<Member>,
    ) -> Result<Evaluated, Failure> {
        self.evaluate(base)
            .map(|base| self.witnessed(path, self.member(base, member)))
    }
    #[inline(never)]
    fn flattened(&mut self, argument: &Expression, layer: Layer) -> Result<Evaluated, Failure> {
        self.value(argument)
            .and_then(|array| self.flatten(&array, layer))
    }
    #[inline(never)]
    fn rounded(
        &mut self,
        rounding: Rounding,
        name_span: TextRange,
        argument: &Expression,
    ) -> Result<Evaluated, Failure> {
        self.value(argument)
            .and_then(|value| self.rounded_of(rounding, name_span, &value))
    }
    #[inline(never)]
    fn rounded_of(
        &mut self,
        rounding: Rounding,
        name_span: TextRange,
        value: &Evaluated,
    ) -> Result<Evaluated, Failure> {
        self.contribute(value);
        round(rounding, self.float(value))
            .map(Evaluated::Int)
            .ok_or_else(|| {
                self.evaluation_error(
                    "E-EVAL-OVERFLOW",
                    "the integer is outside the signed 64-bit range",
                    name_span,
                )
            })
    }
    #[inline(never)]
    fn comprehension(
        &mut self,
        quantifier: Quantifier,
        level: usize,
        source: &Expression,
        filter: Option<&Expression>,
        body: &Expression,
    ) -> Result<Evaluated, Failure> {
        let mark = self.subscripts.len();
        self.quantify(quantifier, level, source, filter, body)
            .map(|(value, witness)| {
                // A failing `all` descends into its failing element; the
                // collection of a failing `any` locates only when it
                // depends on the current binder.
                let witness =
                    witness.filter(|_| quantifier == Quantifier::All || self.witnesses(source));
                self.subscripts.truncate(mark);
                Evaluated::Bool(value, witness)
            })
    }
    #[inline(never)]
    fn unary(
        &mut self,
        expression: &Expression,
        operator: UnaryOperator,
        operator_span: TextRange,
        operand: &Expression,
    ) -> Result<Evaluated, Failure> {
        self.value(operand)
            .and_then(|value| self.unary_of(expression, operator, operator_span, operand, value))
    }
    #[inline(never)]
    fn unary_of(
        &mut self,
        expression: &Expression,
        operator: UnaryOperator,
        operator_span: TextRange,
        operand: &Expression,
        value: Evaluated,
    ) -> Result<Evaluated, Failure> {
        if operator == UnaryOperator::Negate {
            self.contribute(&value);
        }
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
            UnaryOperator::Negate if *expression.schema == Schema::Float => {
                Ok(Evaluated::Float(-self.float(&value)))
            }
            UnaryOperator::Negate if *expression.schema == Schema::BigInt => {
                let ScalarRef::BigInt(value) = self.scalar_of(&value) else {
                    unreachable!("prepared bigint operand")
                };
                let negated = -value;
                self.charge_digits(&negated)?;
                Ok(Evaluated::BigInt(Rc::new(negated)))
            }
            UnaryOperator::Negate => self
                .integer(&value)
                .checked_neg()
                .map(Evaluated::Int)
                .ok_or_else(|| {
                    self.evaluation_error("E-EVAL-OVERFLOW", "integer overflow", operator_span)
                }),
        }
    }
    #[inline(never)]
    fn binary(
        &mut self,
        operator: BinaryOperator,
        operator_span: TextRange,
        left: &Expression,
        right: &Expression,
    ) -> Result<Evaluated, Failure> {
        let mark = self.subscripts.len();
        self.value(left).and_then(|left_value| {
            self.right_operand(operator, operator_span, mark, [left, right], left_value)
        })
    }
    /// The operator of a binary expression on its evaluated left operand.
    fn right_operand(
        &mut self,
        operator: BinaryOperator,
        operator_span: TextRange,
        mark: usize,
        [left, right]: [&Expression; 2],
        left_value: Evaluated,
    ) -> Result<Evaluated, Failure> {
        match operator {
            BinaryOperator::Logical(logical) => {
                let decided = match (logical, &left_value) {
                    (LogicalOperator::And, Evaluated::Bool(value, _)) => !value,
                    (LogicalOperator::Or, Evaluated::Bool(value, _)) => *value,
                    _ => unreachable!("boolean operand"),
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
                self.value(right).and_then(|right_value| {
                    self.comparison(
                        comparison,
                        [(left, &left_value), (right, &right_value)],
                        [mark, middle],
                    )
                })
            }
            BinaryOperator::Arithmetic(arithmetic) => {
                self.contribute(&left_value);
                self.value(right).and_then(|right_value| {
                    self.contribute(&right_value);
                    self.arithmetic(arithmetic, &left_value, &right_value, operator_span)
                })
            }
        }
    }
    /// The comparison of the evaluated `operands`, whose subscripts start
    /// at `marks`.
    #[inline(never)]
    fn comparison(
        &mut self,
        comparison: ComparisonOperator,
        operands: [(&Expression, &Evaluated); 2],
        [mark, middle]: [usize; 2],
    ) -> Result<Evaluated, Failure> {
        let holds = compare(comparison, self.order(operands[0].1, operands[1].1)?);
        let witness = self.compared(operands, [mark, middle, self.subscripts.len()]);
        self.subscripts.truncate(mark);
        Ok(Evaluated::Bool(holds, witness))
    }
    /// The order of two present scalars of one type, charged by the bytes
    /// of text that comparing them can examine.
    fn order(&mut self, left: &Evaluated, right: &Evaluated) -> Result<Ordering, Failure> {
        let bytes = self.scalar_of(left).compared_len(self.scalar_of(right));
        self.charge_bytes(bytes)?;
        Ok(self.scalar_of(left).order(self.scalar_of(right)))
    }
    /// The size of `value` of `schema`: the elements of an array, the rows
    /// of a matrix or the Unicode scalar values of a string, whose bytes it
    /// charges.
    fn size(&mut self, value: &Evaluated, schema: &Schema) -> Result<usize, Failure> {
        match schema {
            Schema::String => {
                let bytes = self.scalar_of(value).text_len();
                self.charge_bytes(bytes)?;
                let ScalarRef::String(text) = self.scalar_of(value) else {
                    unreachable!("a prepared string")
                };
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
        let digits = self
            .scalar_of(left)
            .text_len()
            .max(self.scalar_of(right).text_len());
        self.charge_bytes(digits)?;
        let result = match (self.scalar_of(left), self.scalar_of(right)) {
            (ScalarRef::Int(a), ScalarRef::Int(b)) => calculate(operator, a, b).map(Evaluated::Int),
            (ScalarRef::Float(a), ScalarRef::Float(b)) => {
                calculate_float(operator, a, b).map(Evaluated::Float)
            }
            (ScalarRef::BigInt(a), ScalarRef::BigInt(b)) => {
                Ok(Evaluated::BigInt(Rc::new(match operator {
                    ArithmeticOperator::Add => a + b,
                    ArithmeticOperator::Subtract => a - b,
                    _ => unreachable!("bigints take addition and subtraction only"),
                })))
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
        Schema::BigInt => Evaluated::BigInt(Rc::new(BigInt::zero())),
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
/// The binder of a comprehension or a sum: its scope level, its filter and
/// its body.
struct Binder<'a> {
    level: usize,
    filter: Option<&'a Expression>,
    body: &'a Expression,
}
#[cfg(test)]
mod tests {
    use crate::{Failure, Params, Spec};
    use std::cell::Cell;

    thread_local! {
        /// The expressions evaluated through the general evaluator.
        pub(super) static EVALUATED: Cell<usize> = const { Cell::new(0) };
    }

    /// The bounds of a scalar element are evaluated once for all elements,
    /// and those of an element that names its index for each one. The common
    /// forms do without the general evaluator, at the same charge.
    #[test]
    fn evaluates_plain_bounds_directly() {
        let input = format!("9\n{}\n", "-5 ".repeat(1000));
        let read = |element: &str| {
            let source = format!("m: int\nxs: [1000] {element}\n");
            let spec = Spec::parse(source.as_bytes(), "reader").unwrap();
            EVALUATED.set(0);
            let data = spec
                .read(input.as_bytes(), "input", &Params::new())
                .unwrap();
            (EVALUATED.get(), data.work)
        };
        let (_, unbounded) = read("int");
        assert_eq!(read("-m..m"), (0, unbounded + 3));
        assert_eq!(read("-9..<9"), read("-9..9"));
        assert_eq!(read("-m..m + 0"), (3, unbounded + 5));
    }

    /// The first element of a repetition, or cell of a matrix, evaluates the
    /// bounds, so an empty one evaluates none.
    #[test]
    fn evaluates_the_bounds_of_elements_once() {
        let evaluated = |source: &str, input: &str| {
            let spec = Spec::parse(source.as_bytes(), "reader").unwrap();
            EVALUATED.set(0);
            spec.read(input.as_bytes(), "input", &Params::new())
                .unwrap();
            EVALUATED.get()
        };
        let empty = evaluated("m: int\nxs: [m] 0..m + 9\n", "0");
        for source in [
            "m: int\nxs: [m] 0..m + 9\n",
            "m: int\nxs: [] 0..m + 9\n",
            "m: int\nxs: [until -1] -1..m + 9\n",
            "m: int\nxs: matrix[2, 2] 0..m + 9 wrapped\n",
            "m: int\nxs: matrix[2, 2] 0..m + 9 strict\n",
        ] {
            let input = match source.contains("until") {
                true => "4\n1 2\n3 4 -1\n",
                false => "4\n1 2\n3 4\n",
            };
            assert_eq!(evaluated(source, input), empty + 3, "{source}");
        }
    }

    /// The aggregates of stored ints agree with those of the same ints
    /// gathered from their arrays, on values and on where failures are.
    #[test]
    fn aggregates_stored_ints_as_it_does_gathered_ones() {
        const MAX: &str = "9223372036854775807";
        let long = |last: &str| {
            format!(
                "{} {last}",
                (0..20).map(|i| format!("{i} ")).collect::<String>()
            )
        };
        for input in [
            "4 1 3 -2",
            "7",
            "",
            "5 6 5 6",
            "1 1",
            &format!("{MAX} 1 -1"),
            &format!("{MAX} -1 1"),
            &long("20"),
            &long("3"),
        ] {
            let read = |array: &str| {
                let of = |call: &str, input: &str| {
                    let source = format!("xss: [1] line [] int\n{}\n", call.replace("xs", array));
                    let spec = Spec::parse(source.as_bytes(), "reader").unwrap();
                    match spec.read(input.as_bytes(), "input", &Params::new()) {
                        Ok(data) => String::from_utf8(data.to_json().unwrap()).unwrap(),
                        Err(Failure::Language(error)) => {
                            format!("{} {:?}", error.code, error.details.input_span)
                        }
                        Err(other) => panic!("{other:?}"),
                    }
                };
                [
                    "r = sum(xs)",
                    "r = min(xs)",
                    "r = max(xs)",
                    "check distinct(xs) \"repeated\"",
                ]
                .map(|call| of(call, input))
            };
            assert_eq!(read("xss[0]"), read("flatten(xss)"), "{input}");
        }
    }

    /// An index in the bounds gives each element its own.
    #[test]
    fn evaluates_bounds_that_name_the_index_for_each_element() {
        let spec = Spec::parse(b"xs: [3 as i] 0..i\n", "reader").unwrap();
        assert!(spec.read(b"0 1 2", "input", &Params::new()).is_ok());
        assert!(spec.read(b"0 2 2", "input", &Params::new()).is_err());
    }

    #[test]
    fn fails_on_a_plain_bound_that_overflows() {
        let spec = Spec::parse(b"m: int\nx: -m..\n", "reader").unwrap();
        let input = format!("{}\n0\n", i64::MIN);
        let Err(Failure::Language(error)) = spec.read(input.as_bytes(), "input", &Params::new())
        else {
            panic!("the negation overflows");
        };
        assert_eq!(error.code.to_string(), "E-EVAL-OVERFLOW");
    }
}
