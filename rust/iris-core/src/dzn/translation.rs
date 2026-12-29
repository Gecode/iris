//! dzn for read data (Specification, data.md §dzn): a translation chosen
//! once from the result schema and validated whole, then rendered.
//!
//! Each top-level field gets its own assignments. Scalars, records of
//! scalars, simple choices and arrays of those keep their native form, and
//! a scalar matrix becomes `array2d`. Any other array is a repeated level:
//! its records split into one column per field, with the names joined by
//! underscores, and each repeated level below the first gets one `_offsets`
//! array that all its columns share. Every other value, a top-level record
//! that is not a record of scalars and an empty record included, is outside
//! the export subset.
//!
//! Rendering charges one unit of the operation's work for every value it
//! reaches and every value it writes, so a budget or a cancellation stops
//! it promptly.
use super::{KEYWORDS, float, push, push_quoted};
use crate::{
    Error, Failure, PathElement,
    cancellation::Work,
    record::{Field, RecordData, RecordRef, Schema, VariantArm},
};
use std::collections::{HashMap, HashSet};

/// One step from a value to the values below it.
#[derive(Debug, Clone, Copy)]
enum Step<'s> {
    /// The field of this name at this position of its record.
    Field(&'s str, usize),
    /// Every element of an array, in order.
    Each,
}
/// How one value is written in native form, planned once from its schema.
enum Element<'s> {
    /// A scalar, or `<>` for an absent optional scalar.
    Scalar(&'s Schema),
    /// A record literal of scalars and optional scalars.
    Record,
    /// A simple choice's record literal: `tag`, then its fields.
    Choice(Choice<'s>),
}
/// The record literal of a simple choice, planned once for all its values.
struct Choice<'s> {
    /// The fields after `tag`, in first declaration order across arms.
    names: Vec<&'s str>,
    /// For each arm, the position in `names` of each of its fields, so that
    /// writing a value walks its selected arm's fields once.
    slots: Vec<Vec<usize>>,
}
/// How one assignment finds and writes its values.
enum Source<'s> {
    /// The value at a path of fields.
    Value(Element<'s>),
    /// The array at a path of fields, element by element.
    Array(Element<'s>),
    /// The scalar matrix at a path of fields, as `array2d`.
    Matrix,
    /// For every array the path reaches, in order, the number of elements
    /// before it, then the total.
    Offsets,
    /// Every element value the path reaches, in order.
    Column(Element<'s>),
}
struct Assignment<'s> {
    name: String,
    steps: Vec<Step<'s>>,
    source: Source<'s>,
}

/// The dzn document of `record`, failing with its first export error, or
/// when `work` stops. An error of the schema comes before one of a value.
pub(super) fn render(record: &RecordData, work: &mut Work) -> Result<String, Failure> {
    let Schema::Record(fields) = record.schema() else {
        unreachable!("read data has a root record")
    };
    let mut plan = Plan::default();
    for (position, field) in fields.iter().enumerate() {
        plan.top(
            &field.schema,
            field.name.clone(),
            &[Step::Field(&field.name, position)],
        )?;
    }
    match write_document(&plan, record.root(), work) {
        // Columns are not in result order, so look for the first string.
        Err(Failure::Language(mut error)) => {
            let mut path = Vec::new();
            if find_nul(record.root(), &mut path, work)? {
                error.details.path = Some(path);
            }
            Err(error.into())
        }
        written => written,
    }
}

/// The text of the planned assignments. A string with NUL fails without a
/// path.
fn write_document(
    plan: &Plan<'_>,
    root: RecordRef<'_>,
    work: &mut Work,
) -> Result<String, Failure> {
    let mut out = String::new();
    for assignment in &plan.assignments {
        out.push_str(&assignment.name);
        out.push_str(" = ");
        let steps = &assignment.steps;
        match &assignment.source {
            Source::Value(element) => visit(root, steps, work, &mut |value, work| {
                write_element(&mut out, element, value, work)
            })?,
            Source::Array(element) => visit(root, steps, work, &mut |array, work| {
                let items = array.iter().expect("a planned array");
                write_list(&mut out, items, |out, item| {
                    write_element(out, element, item, work)
                })
            })?,
            Source::Matrix => visit(root, steps, work, &mut |matrix, work| {
                write_matrix(&mut out, matrix, work)
            })?,
            Source::Offsets => {
                let mut total = 0;
                work.charge()?;
                out.push_str("[0");
                visit(root, steps, work, &mut |array, work| {
                    work.charge()?;
                    total += array.len().expect("a planned array");
                    push(&mut out, format_args!(", {total}"));
                    Ok(())
                })?;
                out.push(']');
            }
            Source::Column(element) => {
                let mut separator = "[";
                visit(root, steps, work, &mut |value, work| {
                    out.push_str(std::mem::replace(&mut separator, ", "));
                    write_element(&mut out, element, value, work)
                })?;
                out.push_str(if separator == "[" { "[]" } else { "]" });
            }
        }
        out.push_str(";\n");
    }
    Ok(out)
}

/// The assignments of a document and the names they use.
#[derive(Default)]
struct Plan<'s> {
    assignments: Vec<Assignment<'s>>,
    names: HashSet<String>,
}
impl<'s> Plan<'s> {
    /// Plan the top-level value of `schema` at `steps`, a path of fields,
    /// as `name`.
    fn top(&mut self, schema: &'s Schema, name: String, steps: &[Step<'s>]) -> Result<(), Error> {
        match schema {
            Schema::Matrix(cell) if is_scalar(cell) => self.assign(name, steps, Source::Matrix),
            Schema::Array(item) => {
                let each = extended(steps, Step::Each);
                match native_element(item, &each)? {
                    Some(element) => self.assign(name, steps, Source::Array(element)),
                    None => {
                        let name = match &**item {
                            Schema::Record(_) | Schema::Array(_) => name,
                            _ => joined(&name, "values"),
                        };
                        self.level(item, name, &each)
                    }
                }
            }
            _ => match native_element(schema, steps)? {
                Some(element) => self.assign(name, steps, Source::Value(element)),
                None => Err(export_error(
                    "E-EXPORT-SCHEMA",
                    "dzn has no form for this value",
                    steps,
                )),
            },
        }
    }
    /// Plan the values of `schema` that `steps` reach inside a repeated
    /// level as columns named after `name`.
    fn level(&mut self, schema: &'s Schema, name: String, steps: &[Step<'s>]) -> Result<(), Error> {
        match schema {
            Schema::Record(fields) if fields.is_empty() => Err(empty_record(steps)),
            Schema::Record(fields) => {
                for (position, field) in fields.iter().enumerate() {
                    self.level(
                        &field.schema,
                        joined(&name, &field.name),
                        &extended(steps, Step::Field(&field.name, position)),
                    )?;
                }
                Ok(())
            }
            Schema::Array(item) => {
                self.assign(joined(&name, "offsets"), steps, Source::Offsets)?;
                let name = match &**item {
                    Schema::Record(_) => name,
                    _ => joined(&name, "values"),
                };
                self.level(item, name, &extended(steps, Step::Each))
            }
            _ => match native_element(schema, steps)? {
                Some(element) => self.assign(name, steps, Source::Column(element)),
                None => Err(export_error(
                    "E-EXPORT-SCHEMA",
                    "dzn has no form for this value inside a repeated record",
                    steps,
                )),
            },
        }
    }
    /// Add the assignment `name`, which must be a nonreserved MiniZinc
    /// identifier that no earlier assignment uses.
    fn assign(
        &mut self,
        name: String,
        steps: &[Step<'s>],
        source: Source<'s>,
    ) -> Result<(), Error> {
        if !is_identifier(&name) {
            return Err(export_error(
                "E-EXPORT-NAME",
                &format!("'{name}' is not a nonreserved MiniZinc identifier"),
                steps,
            ));
        }
        if !self.names.insert(name.clone()) {
            return Err(export_error(
                "E-EXPORT-NAME",
                &format!("the name '{name}' is already exported"),
                steps,
            ));
        }
        self.assignments.push(Assignment {
            name,
            steps: steps.to_vec(),
            source,
        });
        Ok(())
    }
}

/// How values of `schema` at `steps` are written in native form: a scalar,
/// an optional scalar, a nonempty record of those or a simple choice; `None`
/// for any other value. Fails for an empty record, a choice that is not
/// simple and a record field that a record literal cannot name.
fn native_element<'s>(
    schema: &'s Schema,
    steps: &[Step<'s>],
) -> Result<Option<Element<'s>>, Error> {
    match schema {
        Schema::Record(fields) if fields.is_empty() => Err(empty_record(steps)),
        Schema::Record(fields) => {
            if !fields.iter().all(|field| is_optional_scalar(&field.schema)) {
                return Ok(None);
            }
            for (position, field) in fields.iter().enumerate() {
                let path = extended(steps, Step::Field(&field.name, position));
                check_member_name(&field.name, &path)?;
            }
            Ok(Some(Element::Record))
        }
        Schema::Variant(arms) => Ok(Some(Element::Choice(plan_choice(arms, steps)?))),
        schema if is_optional_scalar(schema) => Ok(Some(Element::Scalar(schema))),
        _ => Ok(None),
    }
}

/// The record literal that exports a simple choice. Fails for a field named
/// `tag`, a field name that a record literal cannot use, a payload that is
/// not a scalar or optional scalar, and a field with different types in two
/// arms.
fn plan_choice<'s>(arms: &'s [VariantArm], steps: &[Step<'s>]) -> Result<Choice<'s>, Error> {
    let mut known: HashMap<&str, (usize, &Schema)> = HashMap::new();
    let mut names = Vec::new();
    let mut slots = Vec::with_capacity(arms.len());
    for arm in arms {
        let mut arm_slots = Vec::with_capacity(arm.fields.len());
        for (position, field) in arm.fields.iter().enumerate() {
            let path = extended(steps, Step::Field(&field.name, position));
            arm_slots.push(choice_slot(field, &path, &mut known, &mut names)?);
        }
        slots.push(arm_slots);
    }
    Ok(Choice { names, slots })
}

/// The position of `field`, at `path`, among a choice's `names`, adding it
/// when it is the first field of that name.
fn choice_slot<'s>(
    field: &'s Field,
    path: &[Step<'s>],
    known: &mut HashMap<&'s str, (usize, &'s Schema)>,
    names: &mut Vec<&'s str>,
) -> Result<usize, Error> {
    // The choice itself, where its type errors are reported.
    let choice = &path[..path.len() - 1];
    if field.name == "tag" {
        return Err(export_error(
            "E-EXPORT-NAME",
            "a choice's field cannot be named 'tag'",
            path,
        ));
    }
    check_member_name(&field.name, path)?;
    if !is_optional_scalar(&field.schema) {
        return Err(export_error(
            "E-EXPORT-SCHEMA",
            "a choice exports only scalar fields",
            choice,
        ));
    }
    let kind = field.schema.operand();
    match known.get(field.name.as_str()) {
        Some((_, earlier)) if *earlier != kind => Err(export_error(
            "E-EXPORT-SCHEMA",
            "a choice's field has different types in two arms",
            choice,
        )),
        Some((slot, _)) => Ok(*slot),
        None => {
            known.insert(&field.name, (names.len(), kind));
            names.push(&field.name);
            Ok(names.len() - 1)
        }
    }
}

/// Fail unless `name` can name a field of a record literal.
fn check_member_name(name: &str, steps: &[Step<'_>]) -> Result<(), Error> {
    if is_identifier(name) {
        Ok(())
    } else {
        Err(export_error(
            "E-EXPORT-NAME",
            &format!("'{name}' is not a nonreserved MiniZinc identifier"),
            steps,
        ))
    }
}

/// Whether `name` is a MiniZinc identifier that is not reserved.
fn is_identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && !KEYWORDS.contains(&name)
}

fn is_scalar(schema: &Schema) -> bool {
    matches!(
        schema,
        Schema::Int
            | Schema::BigInt
            | Schema::Bool
            | Schema::String
            | Schema::Float
            | Schema::Decimal { .. }
    )
}

/// Whether `schema` is a scalar or an optional scalar.
fn is_optional_scalar(schema: &Schema) -> bool {
    is_scalar(schema.required())
}

fn joined(name: &str, part: &str) -> String {
    format!("{name}_{part}")
}

fn extended<'s>(steps: &[Step<'s>], step: Step<'s>) -> Vec<Step<'s>> {
    let mut steps = steps.to_vec();
    steps.push(step);
    steps
}

/// The failure for an empty record, which no MiniZinc record type has.
fn empty_record(steps: &[Step<'_>]) -> Error {
    export_error(
        "E-EXPORT-SCHEMA",
        "dzn has no form for an empty record",
        steps,
    )
}

/// An export failure at the schema path of `steps`.
fn export_error(code: &'static str, message: &str, steps: &[Step<'_>]) -> Error {
    let mut error = Error::new(code, message);
    error.details.path = Some(
        steps
            .iter()
            .filter_map(|step| match step {
                Step::Field(name, _) => Some(PathElement::Field((*name).into())),
                Step::Each => None,
            })
            .collect(),
    );
    error
}

/// Give `write` each value that `steps` reach from `value`, in order.
fn visit<'a>(
    mut value: RecordRef<'a>,
    steps: &[Step<'_>],
    work: &mut Work,
    write: &mut dyn FnMut(RecordRef<'a>, &mut Work) -> Result<(), Failure>,
) -> Result<(), Failure> {
    for (at, step) in steps.iter().enumerate() {
        match step {
            Step::Field(_, position) => {
                value = value.field_at(*position).expect("a planned field");
            }
            Step::Each => {
                for element in value.iter().expect("a planned array") {
                    work.charge()?;
                    visit(element, &steps[at + 1..], work, write)?;
                }
                return Ok(());
            }
        }
    }
    write(value, work)
}

/// Whether `value` holds a string with NUL, extending `path` to the first
/// one in result order.
fn find_nul(
    value: RecordRef<'_>,
    path: &mut Vec<PathElement>,
    work: &mut Work,
) -> Result<bool, Failure> {
    work.charge()?;
    if let Ok(text) = value.as_str() {
        return Ok(text.contains('\0'));
    }
    if let Ok(present) = value.optional() {
        return present.map_or(Ok(false), |value| find_nul(value, path, work));
    }
    if let Ok(fields) = value.fields() {
        for (field, member) in fields {
            path.push(PathElement::Field(field.name.clone()));
            if find_nul(member, path, work)? {
                return Ok(true);
            }
            path.pop();
        }
    } else if let Ok(elements) = value.iter() {
        for (index, element) in elements.enumerate() {
            path.push(PathElement::Index(index));
            if find_nul(element, path, work)? {
                return Ok(true);
            }
            path.pop();
        }
    }
    Ok(false)
}

/// `[a, b, ...]`.
fn write_list<T>(
    out: &mut String,
    items: impl IntoIterator<Item = T>,
    mut write_item: impl FnMut(&mut String, T) -> Result<(), Failure>,
) -> Result<(), Failure> {
    out.push('[');
    for (at, value) in items.into_iter().enumerate() {
        if at > 0 {
            out.push_str(", ");
        }
        write_item(out, value)?;
    }
    out.push(']');
    Ok(())
}

/// `array2d(1..r, 1..c, [...])` with the cells in row order.
fn write_matrix(out: &mut String, value: RecordRef<'_>, work: &mut Work) -> Result<(), Failure> {
    if let Ok(matrix) = value.as_int_matrix() {
        write_array2d(out, matrix.shape(), matrix.cells(), work, |out, cell| {
            push(out, cell);
        })
    } else if let Ok(matrix) = value.as_float_matrix() {
        write_array2d(out, matrix.shape(), matrix.cells(), work, |out, cell| {
            write_float(out, *cell);
        })
    } else {
        let matrix = value.as_bigint_matrix().expect("a planned matrix");
        write_array2d(out, matrix.shape(), matrix.cells(), work, |out, cell| {
            push_quoted(out, cell.as_str());
        })
    }
}

/// `array2d(1..rows, 1..columns, [...])` of `cells`, each charged.
fn write_array2d<T>(
    out: &mut String,
    (rows, columns): (usize, usize),
    cells: &[T],
    work: &mut Work,
    mut write_cell: impl FnMut(&mut String, &T),
) -> Result<(), Failure> {
    push(out, format_args!("array2d(1..{rows}, 1..{columns}, "));
    write_list(out, cells, |out, cell| {
        work.charge()?;
        write_cell(out, cell);
        Ok(())
    })?;
    out.push(')');
    Ok(())
}

/// Write a choice's record literal, with `<>` for each field that its
/// selected arm does not declare.
fn write_choice(
    out: &mut String,
    choice: &Choice<'_>,
    value: RecordRef<'_>,
    work: &mut Work,
) -> Result<(), Failure> {
    work.charge()?;
    let (arm, index) = value.selected_arm().expect("a planned choice");
    let mut members = vec![None; choice.names.len()];
    let fields = value.fields().expect("a planned choice");
    for (&slot, (_, member)) in choice.slots[index].iter().zip(fields) {
        members[slot] = Some(member);
    }
    out.push_str("(tag: ");
    push_quoted(out, &arm.tag);
    for (name, member) in choice.names.iter().zip(members) {
        out.push_str(", ");
        out.push_str(name);
        out.push_str(": ");
        match member {
            Some(member) => write_scalar(out, member.schema(), member, work)?,
            None => {
                work.charge()?;
                out.push_str("<>");
            }
        }
    }
    out.push(')');
    Ok(())
}

/// One value as `element` plans it.
fn write_element(
    out: &mut String,
    element: &Element<'_>,
    value: RecordRef<'_>,
    work: &mut Work,
) -> Result<(), Failure> {
    match element {
        Element::Scalar(schema) => write_scalar(out, schema, value, work),
        Element::Record => {
            out.push('(');
            let members = value.fields().expect("a planned record");
            for (at, (field, member)) in members.enumerate() {
                if at > 0 {
                    out.push_str(", ");
                }
                out.push_str(&field.name);
                out.push_str(": ");
                write_scalar(out, &field.schema, member, work)?;
            }
            out.push(')');
            Ok(())
        }
        Element::Choice(choice) => write_choice(out, choice, value, work),
    }
}

/// A scalar, or `<>` for an absent optional scalar.
fn write_scalar(
    out: &mut String,
    schema: &Schema,
    value: RecordRef<'_>,
    work: &mut Work,
) -> Result<(), Failure> {
    work.charge()?;
    match schema {
        Schema::Optional(inner) => match value.optional().expect("a planned optional") {
            Some(value) => write_scalar(out, inner, value, work)?,
            None => out.push_str("<>"),
        },
        Schema::Int | Schema::Decimal { .. } => {
            push(out, value.as_int().expect("an int"));
        }
        Schema::BigInt => push_quoted(out, value.as_bigint().expect("a bigint").as_str()),
        Schema::Float => write_float(out, value.as_float().expect("a float")),
        Schema::Bool => out.push_str(if value.as_bool().expect("a bool") {
            "true"
        } else {
            "false"
        }),
        Schema::String => {
            let text = value.as_str().expect("a string");
            if text.contains('\0') {
                return Err(
                    Error::new("E-EXPORT-VALUE", "a MiniZinc string cannot hold NUL").into(),
                );
            }
            push_quoted(out, text);
        }
        _ => unreachable!("a planned scalar"),
    }
    Ok(())
}

/// A float as the shortest round-trip decimal, which the Specification
/// requires to have a decimal point and a fractional digit: `1e+300`
/// becomes `1.0e+300`.
fn write_float(out: &mut String, value: f64) {
    let text = float::format(value);
    match text.find('e') {
        Some(exponent) if !text[..exponent].contains('.') => {
            out.push_str(&text[..exponent]);
            out.push_str(".0");
            out.push_str(&text[exponent..]);
        }
        _ => out.push_str(&text),
    }
}

#[cfg(test)]
mod tests {
    use super::write_float;

    #[test]
    fn floats_always_have_a_fractional_digit() {
        for (value, expected) in [
            (1e300, "1.0e+300"),
            (1e17, "1.0e+17"),
            (-1e-5, "-1.0e-05"),
            (f64::from_bits(1), "5.0e-324"),
            (1.5e300, "1.5e+300"),
            (f64::MAX, "1.7976931348623157e+308"),
            (2.0, "2.0"),
            (-0.0, "-0.0"),
            (0.0001, "0.0001"),
        ] {
            let mut out = String::new();
            write_float(&mut out, value);
            assert_eq!(out, expected);
        }
    }
}
