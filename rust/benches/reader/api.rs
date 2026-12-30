//! The phases in terms of the live library, which reads Iris 1.0.
use gecode_iris::handle::{D1, D2, Field, Int, Str};
use gecode_iris::{
    Catalog, Data, Failure, InstanceKey, Instances, Params, ReadOptions, Selector, Spec,
};

pub type Prepared = Spec;

const VARS: Field<Int> = Field::declared(&["vars"]);
const CLAUSES: Field<Int, D2> = Field::declared(&["clauses"]);
const COUNT: Field<Int, D1> = Field::declared(&["jobs", "count"]);
const MACHINE: Field<Int, D2> = Field::declared(&["jobs", "steps", "machine"]);
const DURATION: Field<Int, D2> = Field::declared(&["jobs", "steps", "duration"]);
const NAME: Field<Str> = Field::declared(&["name"]);
const VALUES: Field<Int, D1> = Field::declared(&["values"]);

/// What a program reads, with the workload whose columns it visits.
#[derive(Debug, Clone, Copy)]
pub enum Operation {
    Dimacs,
    Jobs,
    Catalog,
    /// The last instance, whose index the operand gives.
    Select(u64),
    ReadAll,
}

impl Operation {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.split_once(':') {
            Some(("select", index)) => index
                .parse()
                .map(Self::Select)
                .map_err(|error| format!("the index of {text}: {error}")),
            _ => match text {
                "dimacs" => Ok(Self::Dimacs),
                "jobs" => Ok(Self::Jobs),
                "catalog" => Ok(Self::Catalog),
                "read_all" => Ok(Self::ReadAll),
                other => Err(format!("unknown operation {other}")),
            },
        }
    }
}

pub enum Output {
    Dimacs(Data),
    Jobs(Data),
    Instance(Data),
    Catalog(Catalog),
    Instances(Instances),
}

pub fn prepare(source: &[u8]) -> Prepared {
    Spec::parse(source, "spec").expect("a valid spec")
}

pub fn read(spec: &Prepared, input: &[u8], operation: Operation) -> Result<Output, Vec<u8>> {
    let params = Params::new();
    let output = match operation {
        Operation::Dimacs => spec.read(input, "input", &params).map(Output::Dimacs),
        Operation::Jobs => spec.read(input, "input", &params).map(Output::Jobs),
        Operation::Catalog => spec.catalog(input, "input", &params).map(Output::Catalog),
        Operation::Select(index) => spec
            .read_instance(
                input,
                "input",
                &params,
                &Selector::Index(index),
                &ReadOptions::default(),
            )
            .map(Output::Instance),
        Operation::ReadAll => spec
            .read_all(input, "input", &params)
            .map(Output::Instances),
    };
    output.map_err(|failure| match failure {
        Failure::Language(error) => error.to_json().expect("an error document"),
        other => panic!("unexpected failure: {other}"),
    })
}

/// The sum of every integer and byte of the result, with each integer array
/// borrowed as a slice.
pub fn columns(output: &Output) -> i64 {
    match output {
        Output::Dimacs(data) => data.get(VARS) + rows(data, &["clauses"]),
        Output::Jobs(data) => {
            data.get(COUNT).iter().sum::<i64>()
                + rows(data, &["jobs", "steps", "machine"])
                + rows(data, &["jobs", "steps", "duration"])
        }
        Output::Instance(data) => instance(data),
        Output::Instances(instances) => instances.iter().map(instance).sum(),
        Output::Catalog(catalog) => catalog
            .entries()
            .iter()
            .map(|entry| match entry.key() {
                Some(InstanceKey::String(key)) => bytes(key),
                _ => panic!("the instances have string keys"),
            })
            .sum(),
    }
}

/// The sum of [`columns`] through typed handles, one value at a time.
pub fn handles(output: &Output) -> i64 {
    match output {
        Output::Dimacs(data) => data.get(VARS) + values(data, CLAUSES),
        Output::Jobs(data) => {
            data.get(COUNT).iter().sum::<i64>() + values(data, MACHINE) + values(data, DURATION)
        }
        _ => panic!("the workload has no array of rows"),
    }
}

fn instance(data: &Data) -> i64 {
    let values = data.get(VALUES).as_slice().expect("contiguous integers");
    bytes(data.get(NAME)) + values.iter().sum::<i64>()
}

fn rows(data: &Data, path: &[&str]) -> i64 {
    let projection = data.record().root().project(path).expect("a column");
    let rows = projection.int_rows().expect("rows of integers");
    rows.map(|row| row.iter().sum::<i64>()).sum()
}

fn values(data: &Data, handle: Field<Int, D2>) -> i64 {
    data.get(handle)
        .iter()
        .map(|row| row.iter().sum::<i64>())
        .sum()
}

fn bytes(text: &str) -> i64 {
    text.bytes().map(i64::from).sum()
}

pub fn json(output: &Output) -> Vec<u8> {
    match output {
        Output::Dimacs(data) | Output::Jobs(data) | Output::Instance(data) => data.to_json(),
        Output::Catalog(catalog) => catalog.to_json(),
        Output::Instances(instances) => instances.to_json(),
    }
    .expect("a JSON document")
}

pub fn dzn(output: &Output) -> Vec<u8> {
    match output {
        Output::Dimacs(data) | Output::Jobs(data) | Output::Instance(data) => {
            data.to_dzn().expect("a dzn document").into_bytes()
        }
        Output::Catalog(_) | Output::Instances(_) => panic!("only one record has a dzn document"),
    }
}
