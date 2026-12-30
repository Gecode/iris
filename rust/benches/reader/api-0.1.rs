//! The phases in terms of the saved library, which reads Iris 0.1.
//!
//! `scripts/reader-benchmark.py build` copies this over `api.rs` in an export
//! of the saved revision. Nothing in the live workspace compiles it.
use gecode_iris::build::{D1, D2, Field, Int, Str};
use gecode_iris::{Data, Failure, Params, Spec};

pub type Prepared = Spec;

const VARS: Field<Int> = Field::declared("vars");
const CLAUSE: Field<Int, D2> = Field::declared("clause");
const COUNT: Field<Int, D1> = Field::declared("count");
const MACHINE: Field<Int, D2> = Field::declared("machine");
const DURATION: Field<Int, D2> = Field::declared("duration");
const NAMES: Field<Str, D1> = Field::declared("name");
const NAME: Field<Str> = Field::declared("name");
const VALUES: Field<Int, D1> = Field::declared("values");

#[derive(Debug, Clone, Copy)]
pub enum Operation {
    Dimacs,
    Jobs,
    Catalog,
    /// The last instance, whose index the operand gives, counted from 0.
    Select(u64),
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
                other => Err(format!("unknown operation {other}")),
            },
        }
    }
}

pub struct Output {
    operation: Operation,
    data: Data,
}

pub fn prepare(source: &[u8]) -> Prepared {
    Spec::parse(source, "spec").expect("a valid spec")
}

pub fn read(spec: &Prepared, input: &[u8], operation: Operation) -> Result<Output, Vec<u8>> {
    let mut params = Params::new();
    let data = match operation {
        Operation::Dimacs | Operation::Jobs => spec.read(input, "input", &params),
        Operation::Catalog => spec.catalog(input, "input", &params),
        Operation::Select(index) => {
            // Iris 0.1 counts instances from 1.
            params.set("instance", (index + 1).to_string());
            spec.read(input, "input", &params)
        }
    };
    match data {
        Ok(data) => Ok(Output { operation, data }),
        Err(Failure::Language(error)) => Err(error.to_json().expect("an error document")),
        Err(other) => panic!("unexpected failure: {other}"),
    }
}

pub fn columns(output: &Output) -> i64 {
    let data = &output.data;
    match output.operation {
        Operation::Dimacs => data.get(VARS) + rows(data, CLAUSE),
        Operation::Jobs => {
            data.get(COUNT).iter().sum::<i64>() + rows(data, MACHINE) + rows(data, DURATION)
        }
        Operation::Catalog => data.get(NAMES).iter().map(|name| bytes(name)).sum(),
        Operation::Select(_) => bytes(data.get(NAME)) + data.get(VALUES).iter().sum::<i64>(),
    }
}

/// The handles of Iris 0.1 lead to slices, as [`columns`] uses them.
pub fn handles(output: &Output) -> i64 {
    columns(output)
}

fn rows(data: &Data, handle: Field<Int, D2>) -> i64 {
    data.get(handle)
        .rows()
        .map(|row| row.iter().sum::<i64>())
        .sum()
}

fn bytes(text: &str) -> i64 {
    text.bytes().map(i64::from).sum()
}

pub fn json(output: &Output) -> Vec<u8> {
    output.data.to_json().expect("a JSON document")
}

pub fn dzn(output: &Output) -> Vec<u8> {
    output.data.to_dzn().expect("a dzn document")
}
