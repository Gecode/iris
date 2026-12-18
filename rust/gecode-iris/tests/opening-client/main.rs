mod generated;
use gecode_iris::{Failure, HostError, Params, ReadOptions, Spec};
fn main() {
    let source = include_bytes!("reader.iris");
    let spec = Spec::parse(source, "opening").unwrap();
    let first = spec
        .read(b"2\n2 0 4 1 3\n0\n", "first", &Params::new())
        .unwrap();
    let root = generated::root(&first);
    let durations: Vec<Vec<i64>> = root
        .jobs()
        .map(|job| job.steps().map(|step| step.duration()).collect())
        .collect();
    assert_eq!(durations, [vec![4, 3], vec![]]);
    let jobs = first.record().unwrap().root().field("jobs").unwrap();
    let projection = jobs.project(&["steps", "duration"]).unwrap();
    let mut borrowed = projection.int_rows().unwrap();
    assert_eq!(
        projection.to_json().unwrap(),
        serde_json::json!([[4, 3], []])
    );
    assert_eq!(
        projection
            .index(0)
            .unwrap()
            .index(1)
            .unwrap()
            .value()
            .unwrap()
            .as_int()
            .unwrap(),
        3
    );
    assert_eq!(
        jobs.index(0)
            .unwrap()
            .field("steps")
            .unwrap()
            .index(1)
            .unwrap()
            .field("duration")
            .unwrap()
            .as_int()
            .unwrap(),
        3
    );
    let middle = spec
        .read(b"3\n1 0 7\n0\n1 0 9\n", "middle", &Params::new())
        .unwrap();
    let rows: Vec<Vec<i64>> = generated::root(&middle)
        .jobs()
        .map(|job| job.steps().map(|step| step.duration()).collect())
        .collect();
    assert_eq!(rows, [vec![7], vec![], vec![9]]);
    let middle_column = middle
        .record()
        .unwrap()
        .root()
        .project(&["jobs", "steps", "duration"])
        .unwrap();
    assert!(
        middle_column
            .int_rows()
            .unwrap()
            .eq(rows.iter().map(Vec::as_slice))
    );
    let second = spec.read(b"1\n0\n", "second", &Params::new()).unwrap();
    assert_eq!(borrowed.next(), Some([4, 3].as_slice()));
    assert_eq!(borrowed.next(), Some([].as_slice()));
    assert_eq!(borrowed.next(), None);
    assert_eq!(
        second.record().unwrap().to_json(),
        serde_json::json!({"n":1,"jobs":[{"m":0,"steps":[]}]})
    );
    assert_eq!(
        root.jobs()
            .next()
            .unwrap()
            .steps()
            .nth(1)
            .unwrap()
            .duration(),
        3
    );
    assert_eq!(
        projection.to_json().unwrap(),
        serde_json::json!([[4, 3], []])
    );
    let limited = ReadOptions {
        max_work: Some(0),
        cancellation: None,
    };
    assert!(matches!(
        spec.read_with_options(b"1\n0\n", "limited", &Params::new(), &limited),
        Err(Failure::Host(HostError::ResourceLimit))
    ));
    assert!(
        Spec::parse(
            b"n: int\njobs: [n] { steps: [0] { machine: 0..<missing } }",
            "unbound"
        )
        .is_err()
    );
    let huge = Spec::parse(b"n: int\nxs: [n] int", "huge").unwrap();
    assert!(matches!(
        huge.read(b"9223372036854775807\n", "huge", &Params::new()),
        Err(Failure::Language(_))
    ));
    println!("borrowed records, projection, ownership, empty arrays and limits passed");
}
