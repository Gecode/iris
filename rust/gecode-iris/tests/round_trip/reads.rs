//! The reads of the round trip's program: each case read through the
//! original spec and through both forms of `iris!`, and each successful read
//! described through the record views, the view handles and the builder's
//! handles, every one compared with untyped access.
use gecode_iris::record::{Field, Schema};
use gecode_iris_cli::protocol::parse_params;
use gecode_iris_conformance::case::{Case, Operation, Selector};
use gecode_iris_gen::view::HandleSpec;
use std::fmt::Write as _;

/// The module of the program that describes views and data alike, and
/// reads a case.
pub const DESCRIBE: &str = r#"//! Descriptions of typed views and of untyped access, which must agree.
use gecode_iris::build::{Leaf, Values};
use gecode_iris::record::{Matrix, RecordRef, Schema};
use gecode_iris::{AccessError, BigInt, Data, Failure, InstanceKey, Params, ReadOptions};
use gecode_iris::{Selector, Spec};
use std::sync::atomic::{AtomicUsize, Ordering};

pub static OUTCOMES: AtomicUsize = AtomicUsize::new(0);
pub static ROOTS: AtomicUsize = AtomicUsize::new(0);
pub static ENTRIES: AtomicUsize = AtomicUsize::new(0);

pub trait Describe {
    fn describe(&self) -> String;
}

pub struct Rendered(String);

impl Describe for Rendered {
    fn describe(&self) -> String {
        self.0.clone()
    }
}

macro_rules! debug {
    ($($type:ty),*) => {$(
        impl Describe for $type {
            fn describe(&self) -> String {
                format!("{self:?}")
            }
        }
    )*};
}
debug!(i64, f64, bool, &str, &BigInt);

impl<T: std::fmt::Debug> Describe for Matrix<'_, T> {
    fn describe(&self) -> String {
        format!("{:?}{:?}", self.shape(), self.cells())
    }
}

impl Describe for RecordRef<'_> {
    fn describe(&self) -> String {
        untyped(*self, &[])
    }
}

impl<T: Describe> Describe for Option<T> {
    fn describe(&self) -> String {
        self.as_ref().map_or_else(|| "absent".to_owned(), T::describe)
    }
}

pub fn many<T: Describe>(items: impl Iterator<Item = T>) -> Rendered {
    let items: Vec<String> = items.map(|item| item.describe()).collect();
    Rendered(format!("[{}]", items.join(", ")))
}

pub fn values<'a, V: Leaf>(values: &Values<'a, V>) -> Rendered
where
    V::View<'a>: Describe,
{
    match values.len() {
        Some(len) => many((0..len).map(|index| values_of(values.get(index).unwrap()))),
        None => Rendered(values.value().describe()),
    }
}

fn values_of<'a, V: Leaf>(values: Values<'a, V>) -> Rendered
where
    V::View<'a>: Describe,
{
    self::values(&values)
}

/// The value at `path` below `value`, each array on the way a list, as
/// untyped access gives it: a field that the selected arm lacks is absent.
pub fn untyped(value: RecordRef<'_>, path: &[&str]) -> String {
    walk(value, path, false)
}

fn walk(value: RecordRef<'_>, path: &[&str], in_arm: bool) -> String {
    match value.schema() {
        Schema::Optional(_) => match value.optional().unwrap() {
            Some(value) => walk(value, path, in_arm),
            None => "absent".to_owned(),
        },
        Schema::Array(_) => {
            let items: Vec<String> = value
                .iter()
                .unwrap()
                .map(|item| walk(item, path, in_arm))
                .collect();
            format!("[{}]", items.join(", "))
        }
        schema => match path.split_first() {
            Some((name, rest)) => {
                let in_arm = in_arm || matches!(schema, Schema::Variant(_));
                match value.field(name) {
                    Ok(field) => walk(field, rest, in_arm),
                    Err(AccessError::UnselectedArm(_)) => "absent".to_owned(),
                    Err(AccessError::UnknownEntry(_)) if in_arm => "absent".to_owned(),
                    Err(error) => panic!("{name}: {error}"),
                }
            }
            None => leaf(value),
        },
    }
}

fn leaf(value: RecordRef<'_>) -> String {
    match value.schema() {
        Schema::Int | Schema::Decimal { .. } => value.as_int().unwrap().describe(),
        Schema::BigInt => value.as_bigint().unwrap().describe(),
        Schema::Float => value.as_float().unwrap().describe(),
        Schema::Bool => value.as_bool().unwrap().describe(),
        Schema::String => value.as_str().unwrap().describe(),
        Schema::Matrix(cell) => match **cell {
            Schema::Float => value.as_float_matrix().unwrap().describe(),
            Schema::BigInt => value.as_bigint_matrix().unwrap().describe(),
            _ => value.as_int_matrix().unwrap().describe(),
        },
        _ => {
            let fields: Vec<String> = value
                .fields()
                .unwrap()
                .map(|(_, field)| walk(field, &[], false))
                .collect();
            format!("{{{}}}", fields.join(", "))
        }
    }
}

/// Compare a handle's description with untyped access to its path.
pub fn entry(data: &Data, path: &[&str], typed: &impl Describe) {
    let root = data.record().expect("record data").root();
    assert_eq!(typed.describe(), untyped(root, path), "{}", path.join("."));
    ENTRIES.fetch_add(1, Ordering::Relaxed);
}

/// Compare the record views' description of the root with untyped access.
pub fn root(data: &Data, typed: &impl Describe) {
    let root = data.record().expect("record data").root();
    assert_eq!(typed.describe(), untyped(root, &[]), "the root record");
    ROOTS.fetch_add(1, Ordering::Relaxed);
}

pub enum Choice {
    Index(u64),
    Int(i64),
    Text(&'static str),
}

pub struct Read {
    pub input: &'static str,
    pub params: &'static [(&'static str, &'static str)],
    pub selector: Option<Choice>,
    pub operation: &'static str,
}

/// What `spec` gives for `read`: its JSON, or the failure, and the data of
/// each successful read.
pub fn outcome(spec: &Spec, read: &Read) -> (String, Vec<Data>) {
    let bytes = std::fs::read(read.input).unwrap();
    let mut params = Params::new();
    for (name, value) in read.params {
        params.set(*name, *value);
    }
    let options = ReadOptions {
        max_work: Some(10_000_000),
        cancellation: None,
    };
    let origin = read.input;
    let mut reads = Vec::new();
    let document = match read.operation {
        "catalog" => spec
            .catalog_with_options(&bytes, origin, &params, &options)
            .map(|catalog| catalog.to_json().unwrap()),
        "read_all" => spec
            .read_all_with_options(&bytes, origin, &params, &options)
            .map(|instances| {
                let json = instances.to_json().unwrap();
                reads.extend(instances.into_vec());
                json
            }),
        _ => {
            let data = match &read.selector {
                Some(choice) => {
                    let selector = match choice {
                        Choice::Index(index) => Selector::Index(*index),
                        Choice::Int(key) => Selector::Key(InstanceKey::Int(*key)),
                        Choice::Text(key) => Selector::Key(InstanceKey::String((*key).into())),
                    };
                    spec.read_instance(&bytes, origin, &params, &selector, &options)
                }
                None => spec.read_with_options(&bytes, origin, &params, &options),
            };
            data.map(|data| {
                let json = data.to_json().unwrap();
                reads.push(data);
                json
            })
        }
    };
    let text = match document {
        Ok(json) => String::from_utf8(json).unwrap(),
        Err(Failure::Language(error)) => String::from_utf8(error.to_json().unwrap()).unwrap(),
        Err(other) => format!("{other:?}"),
    };
    (text, reads)
}

/// Read `read` through `expanded` and `reference`, which must agree.
pub fn same_outcome(expanded: &Spec, reference: &Spec, read: &Read) {
    assert_eq!(
        outcome(expanded, read).0,
        outcome(reference, read).0,
        "{}",
        read.input
    );
    OUTCOMES.fetch_add(1, Ordering::Relaxed);
}
"#;

/// The cases of a spec that read an input, as a `const` of the program, or
/// `None` when no case reads one.
pub fn reads_constant(name: &str, cases: &[Case]) -> Option<String> {
    let mut text = format!("const {name}: &[describe::Read] = &[\n");
    let mut any = false;
    for case in cases {
        let Some(input) = &case.input else {
            continue;
        };
        any = true;
        let params = parse_params(case.params.as_deref().unwrap_or("{}")).unwrap();
        let params: Vec<String> = params
            .pairs()
            .iter()
            .map(|(name, value)| format!("({name:?}, {value:?})"))
            .collect();
        let selector = match &case.selector {
            None => "None".to_owned(),
            Some(Selector::Index(index)) => format!("Some(describe::Choice::Index({index}))"),
            Some(Selector::KeyInt(key)) => format!("Some(describe::Choice::Int({key}))"),
            Some(Selector::KeyString(key)) => format!("Some(describe::Choice::Text({key:?}))"),
        };
        let operation = match case.operation {
            Operation::Catalog => "catalog",
            Operation::ReadAll => "read_all",
            _ => "read",
        };
        writeln!(
            text,
            "    describe::Read {{\n        input: {:?},\n        params: &[{}],\n        \
             selector: {selector},\n        operation: {operation:?},\n    }},",
            input.display().to_string(),
            params.join(", ")
        )
        .unwrap();
    }
    text.push_str("];\n");
    any.then_some(text)
}

/// The description of `data.get(handle)` for a handle of `spec`'s depth
/// and presence.
pub fn handle_description(spec: &HandleSpec, handle: &str) -> String {
    let get = format!("data.get({handle})");
    match spec.depth {
        None => format!("describe::values(&{get})"),
        Some(0) => get,
        Some(depth) => wrapped(depth, spec.maybe, &get),
    }
}

/// The description of a view of `depth` arrays, `Option` around it when
/// `maybe`.
fn wrapped(depth: usize, maybe: bool, view: &str) -> String {
    if maybe {
        let inner = arrays(depth, maybe, &format!("x{depth}"));
        format!("{view}.map(|x{depth}| {inner})")
    } else {
        arrays(depth, maybe, view)
    }
}

fn arrays(depth: usize, maybe: bool, view: &str) -> String {
    if depth == 1 {
        format!("describe::many({view}.iter())")
    } else {
        let row = wrapped(depth - 1, maybe, &format!("r{depth}"));
        format!("describe::many({view}.iter().map(|r{depth}| {row}))")
    }
}

/// The record or variant of each declaration of a record view, in the order
/// the generator declares them: every record after what its fields declare,
/// every variant after its arms.
enum Declared<'a> {
    Record(&'a [Field]),
    Variant,
}

fn declarations<'a>(schema: &'a Schema, order: &mut Vec<Declared<'a>>) {
    match schema {
        Schema::Array(element) | Schema::Optional(element) => declarations(element, order),
        Schema::Record(fields) => record(fields, order),
        Schema::Variant(arms) => {
            for arm in arms {
                record(&arm.fields, order);
            }
            order.push(Declared::Variant);
        }
        _ => {}
    }
}

fn record<'a>(fields: &'a [Field], order: &mut Vec<Declared<'a>>) {
    for field in fields {
        declarations(&field.schema, order);
    }
    order.push(Declared::Record(fields));
}

/// A record view's declaration as its text names it: a struct with its
/// methods, or an enum with its variants.
enum Parsed {
    Struct(String, Vec<String>),
    Enum(String, Vec<String>),
}

/// The structs and enums of a generated view, in order.
fn parse_view(source: &str) -> Vec<Parsed> {
    let mut parsed: Vec<Parsed> = Vec::new();
    let mut in_enum = false;
    for line in source.lines() {
        if let Some(rest) = line.strip_prefix("pub struct ") {
            let name = rest.split('<').next().unwrap().to_owned();
            parsed.push(Parsed::Struct(name, Vec::new()));
        } else if let Some(rest) = line.strip_prefix("pub enum ") {
            let name = rest.split('<').next().unwrap().to_owned();
            parsed.push(Parsed::Enum(name, Vec::new()));
            in_enum = true;
        } else if line == "}" {
            in_enum = false;
        } else if let Some(rest) = line.strip_prefix("    pub fn ") {
            if let Some(Parsed::Struct(_, methods)) = parsed.last_mut() {
                methods.push(rest.split('(').next().unwrap().to_owned());
            }
        } else if in_enum
            && let Some(rest) = line.strip_prefix("    ")
            && rest.starts_with(|c: char| c.is_ascii_alphabetic())
            && let Some(Parsed::Enum(_, variants)) = parsed.last_mut()
        {
            variants.push(rest.split('(').next().unwrap().to_owned());
        }
    }
    parsed
}

/// The description of a record view's value of `schema`.
fn field_description(schema: &Schema, value: &str, depth: usize) -> String {
    match schema {
        Schema::Array(element) => {
            format!("describe::many({})", mapped(element, value, depth))
        }
        Schema::Optional(element) => mapped(element, value, depth),
        _ => value.to_owned(),
    }
}

/// `value`, an iterator or `Option` of `element` values, mapped to their
/// descriptions: without a closure where a value describes itself or is
/// only listed.
fn mapped(element: &Schema, value: &str, depth: usize) -> String {
    let item = format!("x{depth}");
    let inner = field_description(element, &item, depth + 1);
    if inner == item {
        value.to_owned()
    } else if inner == format!("describe::many({item})") {
        format!("{value}.map(describe::many)")
    } else {
        format!("{value}.map(|{item}| {inner})")
    }
}

/// `Describe` for every struct and enum of a generated view in `module`,
/// whose text is `source` and whose result has `schema`.
pub fn describe_impls(module: &str, source: &str, schema: &Schema) -> String {
    let mut order = Vec::new();
    declarations(schema, &mut order);
    let parsed = parse_view(source);
    assert_eq!(parsed.len(), order.len(), "the declarations of {module}");
    let mut text = String::new();
    for (parsed, declared) in parsed.iter().zip(&order) {
        match (parsed, declared) {
            (Parsed::Struct(name, methods), Declared::Record(fields)) => {
                assert_eq!(
                    methods.len(),
                    fields.len(),
                    "the methods of {module}::{name}"
                );
                let body = if fields.is_empty() {
                    "\"{}\".to_owned()".to_owned()
                } else {
                    let parts: Vec<String> = methods
                        .iter()
                        .zip(fields.iter())
                        .map(|(method, field)| {
                            let value = format!("self.{method}()");
                            let description = field_description(&field.schema, &value, 0);
                            format!("describe::Describe::describe(&{description})")
                        })
                        .collect();
                    format!(
                        "format!(\"{{{{{{}}}}}}\", [{}].join(\", \"))",
                        parts.join(", ")
                    )
                };
                writeln!(
                    text,
                    "impl describe::Describe for {module}::{name}<'_> {{\n    \
                     fn describe(&self) -> String {{\n        {body}\n    }}\n}}"
                )
                .unwrap();
            }
            (Parsed::Enum(name, variants), Declared::Variant) => {
                let arms: String = variants
                    .iter()
                    .map(|variant| {
                        format!(
                            "            {module}::{name}::{variant}(payload) => \
                             describe::Describe::describe(payload),\n"
                        )
                    })
                    .collect();
                writeln!(
                    text,
                    "impl describe::Describe for {module}::{name}<'_> {{\n    \
                     fn describe(&self) -> String {{\n        match self {{\n{arms}        }}\n    \
                     }}\n}}"
                )
                .unwrap();
            }
            _ => panic!("the declarations of {module} are not those of its schema"),
        }
    }
    text
}
