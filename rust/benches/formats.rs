//! Small-input execution regressions; CLI performance acceptance is separate.
//! Each case of the format library runs its operation with its selector and
//! parameters, as the conformance runner's case loader reads them.
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use gecode_iris_conformance::case::{self, Case, Operation};
use gecode_iris_core::{InstanceKey, Params, ReadOptions, Selector, Spec};
use std::{fs, hint::black_box, path::Path};

fn params(case: &Case) -> Params {
    let mut params = Params::new();
    if let Some(text) = &case.params {
        let values: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(text).expect("case parameters");
        for (name, value) in values {
            params.set(name, value.as_str().expect("string parameter"));
        }
    }
    params
}

fn selector(case: &Case) -> Option<Selector> {
    case.selector.as_ref().map(|selector| match selector {
        case::Selector::Index(index) => Selector::Index(u64::try_from(*index).expect("index")),
        case::Selector::KeyInt(key) => Selector::Key(InstanceKey::Int(*key)),
        case::Selector::KeyString(key) => Selector::Key(InstanceKey::String(key.clone())),
    })
}

/// Runs the case's operation and tells whether it succeeded.
fn run(spec: &Spec, case: &Case, input: &[u8], params: &Params) -> bool {
    match (&case.operation, selector(case)) {
        (Operation::Catalog, _) => spec.catalog(input, "input.txt", params).is_ok(),
        (Operation::ReadAll, _) => spec.read_all(input, "input.txt", params).is_ok(),
        (_, Some(selector)) => spec
            .read_instance(
                input,
                "input.txt",
                params,
                &selector,
                &ReadOptions::default(),
            )
            .is_ok(),
        (_, None) => spec.read(input, "input.txt", params).is_ok(),
    }
}

fn formats(criterion: &mut Criterion) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../formats");
    let mut group = criterion.benchmark_group("formats");
    for path in case::discover_for_version(&[root], "1.0", None).expect("format cases") {
        let case = Case::load(&path, "1.0").expect("format case");
        let spec = Spec::parse(
            &fs::read(&case.spec).expect("reader spec"),
            case.spec.to_str().unwrap(),
        )
        .expect("valid reader spec");
        let bytes = fs::read(case.input.as_ref().expect("input")).expect("input");
        let params = params(&case);
        assert_eq!(
            run(&spec, &case, &bytes, &params),
            case.expected.error_code().is_none(),
            "{}",
            path.display()
        );
        let format = path.ancestors().nth(2).unwrap().file_name().unwrap();
        group.throughput(Throughput::Bytes(bytes.len() as u64));
        group.bench_with_input(
            BenchmarkId::new(
                format.to_str().unwrap(),
                path.file_name().unwrap().to_str().unwrap(),
            ),
            &bytes,
            |bencher, bytes| {
                bencher.iter(|| black_box(run(&spec, &case, black_box(bytes), black_box(&params))))
            },
        );
    }
    group.finish();
}
criterion_group!(benches, formats);
criterion_main!(benches);
