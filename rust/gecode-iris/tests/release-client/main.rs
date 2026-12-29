//! The release check of the Rust API: a client written by hand against the
//! stable reading, data, error and generated interfaces of `gecode-iris`.
//!
//! Every generated name, type, nesting and presence it uses is written out
//! here rather than taken from the generator, so that a breaking rename or
//! retyping fails to compile. `view` and `suite` are generated fresh by
//! `iris gen --lang rust --library gecode.iris-library` from the fixed
//! reader specs beside this file; `iris!` reads two format readers. Until
//! publication, update this client with each intentional change.
mod suite;
mod view;

use gecode_iris::handle::{
    BigInt, Column, D0, D1, D2, Field, Int, Matrix, Maybe, Record, Required, Rows,
};
use gecode_iris::record::IntMatrix;
use gecode_iris::{
    Catalog, Data, Error, Failure, HostError, InstanceKey, Instances, Library, LibraryValue,
    NarrowingError, Params, PathElement, ReadOptions, Selector, Spec, iris,
};

// The handles of the job shop reader, with their exact types.
const N: Field<Int> = view::n;
const JOBS: Field<Record, D1> = view::jobs;
const JOBS_M: Field<Int, D1> = view::jobs_m;
const JOBS_STEPS: Field<Record, D2> = view::jobs_steps;
const JOBS_STEPS_MACHINE: Field<Int, D2> = view::jobs_steps_machine;
const JOBS_STEPS_DURATION: Field<Int, D2, Required> = view::jobs_steps_duration;

// The handles of the keyed suite, whose prefix field `count` every
// instance repeats.
const SUITE_COUNT: Field<Int, D0> = suite::count;
const SUITE_NAME: Field<gecode_iris::handle::Str> = suite::name;
const SUITE_DURATIONS: Field<Int, D2> = suite::jobs_steps_duration;

const JOBS_TXT: &[u8] = include_bytes!("jobs.txt");
const WIDE_TXT: &[u8] = include_bytes!("wide.txt");
const SUITE_TXT: &[u8] = include_bytes!("suite.txt");

fn gecode() -> Library {
    Library::parse(include_bytes!("gecode.iris-library"), "gecode.iris-library")
        .expect("the declaration is valid")
}

fn reader(libraries: &[Library]) -> Result<Spec, Failure> {
    Spec::parse_with_libraries(include_bytes!("reader.iris"), "reader.iris", libraries)
}

fn path(text: &[PathElement]) -> String {
    let mut shown = String::new();
    for element in text {
        if matches!(element, PathElement::Field(_)) && !shown.is_empty() {
            shown.push('.');
        }
        shown.push_str(&element.to_string());
    }
    shown
}

fn language(failure: Failure) -> Error {
    match failure {
        Failure::Language(error) => error,
        other => panic!("expected a language failure, got {other}"),
    }
}

/// The (machine, duration) pairs of one job, through the record views.
fn pairs(job: view::RootJobs<'_>) -> Vec<(i64, i64)> {
    job.steps()
        .map(|step: view::RootJobsSteps<'_>| (step.machine(), step.duration()))
        .collect()
}

/// The jobs through the root record view.
fn jobs(root: view::Root<'_>) -> Vec<Vec<(i64, i64)>> {
    root.jobs().map(pairs).collect()
}

/// A view's iterator outlives the view it came from: it borrows the data.
fn durations_of(data: &Data, job: usize) -> impl Iterator<Item = i64> + '_ {
    data.get(JOBS_STEPS_DURATION).row(job).iter()
}

// Preparation with the library declaration, and with an equal typed table.
fn preparation() -> Spec {
    let declared = reader(&[gecode()]).unwrap();
    let table = Library::new(
        "Gecode",
        [
            ("max_int", LibraryValue::Int(2_147_483_646)),
            ("min_int", LibraryValue::Int(-2_147_483_646)),
        ],
    )
    .unwrap();
    let typed = reader(&[table]).unwrap();
    let params = Params::new();
    assert_eq!(
        declared
            .read(JOBS_TXT, "jobs.txt", &params)
            .unwrap()
            .to_json()
            .unwrap(),
        typed
            .read(JOBS_TXT, "jobs.txt", &params)
            .unwrap()
            .to_json()
            .unwrap()
    );

    // Without the library, its namespace is unknown: the span is in the
    // reader spec.
    let missing = language(reader(&[]).unwrap_err());
    assert_eq!(missing.code.as_str(), "E-SOURCE-LIBRARY");
    let location = missing.spec_location().unwrap();
    assert_eq!(location.origin.as_deref(), Some("reader.iris"));
    assert_eq!((location.line, location.column), (Some(1), Some(7)));

    // A library without the member: the span is the member's name.
    let partial = Library::new("Gecode", [("min_int", LibraryValue::Int(-1))]).unwrap();
    let unknown = language(reader(&[partial]).unwrap_err());
    assert_eq!(unknown.code.as_str(), "E-SOURCE-LIBRARY");
    let span = unknown.spec_span().unwrap();
    let source = include_str!("reader.iris");
    assert_eq!(
        &source[usize::from(span.start())..usize::from(span.end())],
        "max_int"
    );

    // A malformed declaration converts into the stable error with `?`,
    // keeping the declaration's origin and line.
    let malformed = || -> Result<Library, Error> {
        Ok(Library::parse(
            b"library Gecode\nlet max_int = \n",
            "broken.iris-library",
        )?)
    };
    let error = malformed().unwrap_err();
    assert_eq!(error.code.as_str(), "E-LIBRARY-SYNTAX");
    let location = error.spec_location().unwrap();
    assert_eq!(location.origin.as_deref(), Some("broken.iris-library"));
    assert_eq!(location.line, Some(3));
    declared
}

// The same input through the generated view, typed handles and dynamic
// records and projections.
fn typed_and_dynamic(spec: &Spec) {
    let data = spec.read(JOBS_TXT, "jobs.txt", &Params::new()).unwrap();
    let n: i64 = data.get(N);
    let jobs_view: Column<'_, Record, Required> = data.get(JOBS);
    let m: Column<'_, Int, Required> = data.get(JOBS_M);
    let steps: Rows<'_, Record, D1, Required> = data.get(JOBS_STEPS);
    let machines: Rows<'_, Int, D1, Required> = data.get(JOBS_STEPS_MACHINE);
    let durations: Rows<'_, Int, D1, Required> = data.get(JOBS_STEPS_DURATION);
    assert_eq!(n, 3);
    assert_eq!(jobs_view.len(), 3);
    assert_eq!(m.iter().collect::<Vec<i64>>(), [2, 0, 1]);
    // `m` sits in records, so its values are not one slice.
    assert_eq!(m.as_slice(), None);
    assert_eq!(steps.row(1).len(), 0);

    // The record views.
    let root = view::root(&data);
    assert_eq!(root.n(), n);
    let expected = vec![vec![(0, 4), (1, 3)], vec![], vec![(0, 5)]];
    assert_eq!(jobs(root), expected);

    // The handles, row by row.
    let by_handle: Vec<Vec<(i64, i64)>> = machines
        .iter()
        .zip(durations.iter())
        .map(|(machine, duration)| machine.iter().zip(duration.iter()).collect())
        .collect();
    assert_eq!(by_handle, expected);

    // Dynamic records and a projection.
    let record = data.record().unwrap().root();
    let dynamic: Vec<Vec<(i64, i64)>> = record
        .field("jobs")
        .unwrap()
        .iter()
        .unwrap()
        .map(|job| {
            let steps = job.field("steps").unwrap().iter().unwrap();
            steps
                .map(|step| {
                    let machine = step.field("machine").unwrap().as_int().unwrap();
                    (machine, step.field("duration").unwrap().as_int().unwrap())
                })
                .collect()
        })
        .collect();
    assert_eq!(dynamic, expected);
    let projected: Vec<&[i64]> = record
        .project(&["jobs", "steps", "duration"])
        .unwrap()
        .int_rows()
        .unwrap()
        .collect();
    assert_eq!(projected, [&[4, 3][..], &[], &[5]]);
    assert_eq!(record.field("n").unwrap().as_int().unwrap(), n);

    // Checked narrowing, in bulk and of a scalar.
    let narrowed: Vec<Vec<i32>> = data.narrow(JOBS_STEPS_DURATION).unwrap();
    assert_eq!(narrowed, [vec![4, 3], vec![], vec![5]]);
    let jobs_count: u16 = data.narrow(N).unwrap();
    assert_eq!(jobs_count, 3);
    let job_sizes: Vec<usize> = data.narrow(JOBS_M).unwrap();
    assert_eq!(job_sizes, [2, 0, 1]);

    // A view's iterator outlives the view.
    assert_eq!(durations_of(&data, 0).collect::<Vec<_>>(), [4, 3]);
}

// A later read leaves earlier results intact; a value beyond i32 is an i64
// and fails to narrow at its path, leaving the read valid.
fn retained_and_narrowed(spec: &Spec) {
    let first = spec.read(JOBS_TXT, "jobs.txt", &Params::new()).unwrap();
    let durations = first.get(JOBS_STEPS_DURATION);
    let wide = spec.read(WIDE_TXT, "wide.txt", &Params::new()).unwrap();
    assert_eq!(durations.row(0).iter().collect::<Vec<_>>(), [4, 3]);
    assert_eq!(view::root(&first).n(), 3);

    let error: NarrowingError = wide.narrow::<i32, _>(JOBS_STEPS_DURATION).unwrap_err();
    assert_eq!(path(error.path()), "jobs[1].steps[0].duration");
    assert_eq!(error.value().as_str(), "3000000000");
    assert_eq!(
        (error.target(), error.min(), error.max()),
        ("i32", -2_147_483_648, 2_147_483_647)
    );
    assert_eq!(
        error.to_string(),
        "jobs[1].steps[0].duration: 3000000000 does not fit i32 (-2147483648 to 2147483647)"
    );
    let exact: Vec<Vec<i64>> = wide.narrow(JOBS_STEPS_DURATION).unwrap();
    assert_eq!(exact[1], [3_000_000_000, 5]);
    assert_eq!(
        wide.get(JOBS_STEPS_DURATION).row(1).get(0),
        Some(3_000_000_000)
    );
}

// Whole files: a selected instance by key or index, every instance, and
// the catalog, from paths; the rejection keeps its spans and path.
fn whole_files(spec: &Spec, directory: &std::path::Path) {
    let suite = Spec::parse_with_libraries(include_bytes!("suite.iris"), "suite.iris", &[gecode()])
        .unwrap();
    let file = directory.join("suite.txt");
    std::fs::write(&file, SUITE_TXT).unwrap();
    let params = Params::new();
    let options = ReadOptions::default();

    let by_key = suite
        .read_instance_path(&file, &params, &Selector::key("ft03"), &options)
        .unwrap();
    let by_index = suite
        .read_instance_path(&file, &params, &Selector::Index(2), &options)
        .unwrap();
    assert_eq!(by_key.get(SUITE_NAME), "ft03");
    assert_eq!(by_key.to_json().unwrap(), by_index.to_json().unwrap());
    assert_eq!(by_key.get(SUITE_COUNT), 3);
    // A string key never selects by position: no instance has the key "2".
    let numeral = language(
        suite
            .read_instance_path(&file, &params, &Selector::key("2"), &options)
            .unwrap_err(),
    );
    assert_eq!(numeral.code.as_str(), "E-CALL-SELECTION");
    // An int key does not fit a string key path.
    let typed = language(
        suite
            .read_instance(SUITE_TXT, "suite.txt", &params, &Selector::key(2), &options)
            .unwrap_err(),
    );
    assert_eq!(typed.code.as_str(), "E-CALL-SELECTOR");

    let rejected = language(
        suite
            .read_instance_path(&file, &params, &Selector::key("ft02"), &options)
            .unwrap_err(),
    );
    assert_eq!(rejected.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(rejected.instance(), Some(1));
    assert_eq!(path(rejected.path().unwrap()), "jobs[0].steps[1].machine");
    assert_eq!(rejected.input_span().unwrap().bytes, 34..35);
    let input = rejected.input_location().unwrap();
    assert_eq!(
        input.origin.as_deref(),
        Some(file.to_string_lossy().as_ref())
    );
    assert_eq!((input.line, input.column), (Some(6), Some(7)));
    assert_eq!(rejected.spec_location().unwrap().line, Some(11));

    // Read-all stops at the rejection; the catalog lists it.
    let all: Result<Instances, Failure> = suite.read_all_path(&file, &params);
    assert_eq!(language(all.unwrap_err()).code.as_str(), "E-CHECK-FAILED");
    let catalog: Catalog = suite.catalog_path(&file, &params).unwrap();
    let keys: Vec<String> = catalog
        .entries()
        .iter()
        .map(|entry| entry.key().map(InstanceKey::to_string).unwrap_or_default())
        .collect();
    assert_eq!(keys, ["ft01", "ft02", "ft03"]);
    let rejection = catalog.entries()[1].rejection().unwrap();
    assert_eq!(rejection.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(path(rejection.path().unwrap()), "jobs[0].steps[1].machine");
    assert_eq!(catalog.entries()[1].key(), Some(&InstanceKey::from("ft02")));
    assert!(catalog.entries()[0].rejection().is_none());

    // A file without `instances` is one instance at index 0.
    let jobs = directory.join("jobs.txt");
    std::fs::write(&jobs, JOBS_TXT).unwrap();
    let all = spec.read_all_path(&jobs, &params).unwrap();
    assert_eq!(all.len(), 1);
    let only: &Data = all.get(0).unwrap();
    assert_eq!(only.get(JOBS_M).len(), 3);
    let durations: Vec<Vec<i64>> = only.narrow(JOBS_STEPS_DURATION).unwrap();
    assert_eq!(durations, [vec![4, 3], vec![], vec![5]]);
    let first = spec
        .read_instance_path(&jobs, &params, &Selector::Index(0), &options)
        .unwrap();
    assert_eq!(first.get(N), 3);
    let durations: Vec<Vec<i64>> = suite
        .read_instance_path(&file, &params, &Selector::key("ft01"), &options)
        .unwrap()
        .narrow(SUITE_DURATIONS)
        .unwrap();
    assert_eq!(durations, [vec![4, 3], vec![]]);

    // A missing file is a host failure that names it.
    let absent = directory.join("absent.txt");
    match spec.read_path(&absent, &params) {
        Err(Failure::Host(HostError::File { path, .. })) => assert_eq!(path, absent),
        other => panic!("expected a file failure, got {other:?}"),
    }
}

// Limits are opt-in host stops.
fn limits(spec: &Spec) {
    let params = Params::new();
    let options = ReadOptions {
        max_work: Some(1),
        ..ReadOptions::default()
    };
    assert!(matches!(
        spec.read_with_options(JOBS_TXT, "jobs.txt", &params, &options),
        Err(Failure::Host(HostError::ResourceLimit))
    ));
    assert!(spec.read(JOBS_TXT, "jobs.txt", &params).is_ok());
}

// One spec serves reads on many threads; results cross threads.
fn threads(spec: &Spec) {
    fn shared<T: Send + Sync>(_: &T) {}
    shared(spec);
    let results: Vec<Data> = std::thread::scope(|scope| {
        let readers: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| spec.read(JOBS_TXT, "jobs.txt", &Params::new()).unwrap()))
            .collect();
        readers
            .into_iter()
            .map(|reader| reader.join().unwrap())
            .collect()
    });
    for data in &results {
        shared(data);
        assert_eq!(jobs(view::root(data))[2], [(0, 5)]);
    }
}

// `iris!` on the WCNF reader: exact bigints, absent fields and the
// variant enums of the record views.
fn wcnf() {
    let wcnf = iris!(file = "wcnf.iris");
    let formula: Field<Record> = wcnf.formula;
    let top: Field<BigInt, D0, Maybe> = wcnf.formula_top;
    let vars: Field<Int, D0, Maybe> = wcnf.formula_vars;
    let clauses: Field<Record, D1> = wcnf.formula_clauses;
    let weights: Field<BigInt, D1, Maybe> = wcnf.formula_clauses_weight;
    let literals: Field<Int, D2> = wcnf.formula_clauses_literals;
    let costs: Field<BigInt, D1, Maybe> = wcnf.formula_clauses_cost_weight;
    let input = b"p wcnf 2 2 18446744073709551615\n\
                  9223372036854775807 -1 0\n9223372036854775807 -2 0\n";
    let data = wcnf.spec.read(input, "top.wcnf", &Params::new()).unwrap();
    let exact: Option<&gecode_iris::BigInt> = data.get(top);
    assert_eq!(
        exact.map(gecode_iris::BigInt::as_str),
        Some("18446744073709551615")
    );
    assert_eq!(data.get(vars), Some(2));
    assert_eq!(data.get(formula).arm().unwrap().tag, "legacy");
    assert_eq!(data.get(clauses).iter().count(), 2);
    // A handle reads through both arms, and a field that only the other arm
    // has is absent.
    let exact: Vec<Option<&str>> = data
        .get(weights)
        .unwrap()
        .iter()
        .map(|weight| weight.map(gecode_iris::BigInt::as_str))
        .collect();
    assert_eq!(exact, [Some("9223372036854775807"); 2]);
    assert!(data.get(costs).unwrap().iter().all(|cost| cost.is_none()));
    let rows: Vec<Vec<i64>> = data
        .get(literals)
        .iter()
        .map(|row| row.iter().collect())
        .collect();
    assert_eq!(rows, [[-1], [-2]]);
    let narrowed: Option<u64> = data.narrow(top).unwrap();
    assert_eq!(narrowed, Some(u64::MAX));
    let error = data.narrow::<i64, _>(top).unwrap_err();
    assert_eq!(path(error.path()), "formula.top");
    assert_eq!(error.value().as_str(), "18446744073709551615");
    // The variant enums of the record views are declared in the expansion,
    // so a caller outside it tells their arms apart by tag.
    let root = wcnf.root(&data);
    assert_eq!(root.formula().tag(), "legacy");
    let legacy = data.record().unwrap().root().field("formula").unwrap();
    let first = legacy.field("clauses").unwrap().index(0).unwrap();
    let weight = first.field("weight").unwrap().as_bigint().unwrap();
    assert_eq!(weight.as_str(), "9223372036854775807");

    let current = wcnf
        .spec
        .read(b"h 1 2 0\n5 -1 0\n", "current.wcnf", &Params::new())
        .unwrap();
    assert_eq!(current.get(top), None);
    assert_eq!(current.narrow::<u64, _>(top).unwrap(), None);
    assert_eq!(wcnf.root(&current).formula().tag(), "current");
    let soft: Vec<Option<&str>> = current
        .get(costs)
        .unwrap()
        .iter()
        .map(|weight| weight.map(gecode_iris::BigInt::as_str))
        .collect();
    assert_eq!(soft, [None, Some("5")]);
    let clauses = current.record().unwrap().root().field("formula").unwrap();
    let soft = clauses.field("clauses").unwrap().index(1).unwrap();
    let weight = soft.field("cost").unwrap().field("weight").unwrap();
    assert_eq!(weight.as_bigint().unwrap().as_str(), "5");
}

// `iris!` on the QAPLIB reader: a matrix keeps its shape.
fn matrices() {
    let qaplib = iris!(file = "qaplib.iris");
    let flows: Field<Matrix<Int>> = qaplib.a;
    let data = qaplib
        .spec
        .read(b"2\n0 3\n3 0\n0 1\n1 0\n", "two.dat", &Params::new())
        .unwrap();
    let matrix: IntMatrix<'_> = data.get(flows);
    assert_eq!(matrix.shape(), (2, 2));
    assert_eq!(matrix.row(1), Some([3, 0].as_slice()));
    assert_eq!(qaplib.root(&data).b().cells(), [0, 1, 1, 0]);
    let dynamic = data
        .record()
        .unwrap()
        .root()
        .field("a")
        .unwrap()
        .as_int_matrix()
        .unwrap();
    assert_eq!(dynamic, matrix);
}

fn main() {
    let directory =
        std::env::temp_dir().join(format!("iris-release-client-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let spec = preparation();
    typed_and_dynamic(&spec);
    retained_and_narrowed(&spec);
    whole_files(&spec, &directory);
    limits(&spec);
    threads(&spec);
    wcnf();
    matrices();
    std::fs::remove_dir_all(&directory).unwrap();
    println!("The release client passed.");
}
