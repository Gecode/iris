mod cnf;
mod col;
mod cvrplib;
mod generated;
mod nonogram;
mod psplib;
mod qaplib;
mod sparse;
mod tsplib;
mod tsptw;
mod wcnf;
use gecode_iris::{Failure, HostError, Params, PathElement, ReadOptions, Spec};

// DIMACS CNF and PSPLIB through generated views and borrowed projections.
fn formats() {
    let cnf = Spec::parse(include_bytes!("cnf.iris"), "cnf").unwrap();
    let data = cnf
        .read(include_bytes!("cnf.txt"), "cnf.txt", &Params::new())
        .unwrap();
    let clauses: Vec<Vec<i64>> = cnf::root(&data).clauses().map(Iterator::collect).collect();
    assert_eq!(clauses, [vec![1, -3, 2], vec![], vec![3]]);
    let root = data.record().unwrap().root();
    let projection = root.project(&["clauses"]).unwrap();
    assert!(
        projection
            .int_rows()
            .unwrap()
            .eq(clauses.iter().map(Vec::as_slice))
    );

    let psplib = Spec::parse(include_bytes!("psplib.iris"), "psplib").unwrap();
    let data = psplib
        .read(include_bytes!("psplib.txt"), "psplib.txt", &Params::new())
        .unwrap();
    let successors: Vec<Vec<i64>> = psplib::root(&data)
        .precedence()
        .map(|job| job.successors().collect())
        .collect();
    assert_eq!(
        successors,
        [vec![2, 3], vec![4], vec![4, 5], vec![6], vec![6], vec![]]
    );
    let root = data.record().unwrap().root();
    let projection = root.project(&["precedence", "successors"]).unwrap();
    assert!(
        projection
            .int_rows()
            .unwrap()
            .eq(successors.iter().map(Vec::as_slice))
    );
    assert!(root.field("resources").is_err());
    assert!(root.to_json().get("resources").is_none());

    let Err(Failure::Language(error)) = psplib.read(
        include_bytes!("psplib-short.txt"),
        "psplib-short.txt",
        &Params::new(),
    ) else {
        panic!("a short successor list is an input error");
    };
    assert_eq!(error.code.as_str(), "E-INPUT-MISSING");
    assert_eq!(error.input_span().unwrap().bytes, 905..905);
    assert_eq!(
        error.path().unwrap(),
        [
            PathElement::Field("precedence".into()),
            PathElement::Index(2),
            PathElement::Field("successors".into()),
            PathElement::Index(1),
        ]
    );
}

// QAPLIB and TSP with time windows through generated views and borrowed
// matrices, which keep their shape when they have no rows.
fn matrices() {
    let qaplib = Spec::parse(include_bytes!("qaplib.iris"), "qaplib").unwrap();
    let data = qaplib
        .read(include_bytes!("qaplib.txt"), "qaplib.txt", &Params::new())
        .unwrap();
    let root = qaplib::root(&data);
    let (flows, distances) = (root.a(), root.b());
    assert_eq!((flows.shape(), distances.shape()), ((5, 5), (5, 5)));
    assert_eq!(flows.row(4), Some([8, 6, 4, 2, 0].as_slice()));
    assert_eq!(flows.row(5), None);
    assert_eq!(&distances.cells()[..6], [0, 5, 1, 0, 3, 5]);
    assert!(flows.rows().enumerate().all(|(i, row)| row[i] == 0));

    let tsptw = Spec::parse(include_bytes!("tsptw.iris"), "tsptw").unwrap();
    let data = tsptw
        .read(include_bytes!("tsptw.txt"), "tsptw.txt", &Params::new())
        .unwrap();
    let root = tsptw::root(&data);
    let distances: Vec<&[i64]> = root.dist().rows().collect();
    assert_eq!(distances, [[0, 2, 4], [3, 0, 2], [4, 3, 0]]);
    let windows: Vec<(i64, i64)> = root
        .nodes()
        .map(|node| (node.ready(), node.due()))
        .collect();
    assert_eq!(windows, [(0, 20), (2, 8), (5, 12)]);

    let Err(Failure::Language(error)) = tsptw.read(
        include_bytes!("tsptw-window.txt"),
        "tsptw-window.txt",
        &Params::new(),
    ) else {
        panic!("a window that closes before it opens fails its check");
    };
    assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(error.input_span().unwrap().bytes, 27..28);
    assert_eq!(
        error.path().unwrap(),
        [
            PathElement::Field("nodes".into()),
            PathElement::Index(1),
            PathElement::Field("due".into()),
        ]
    );

    let empty = Spec::parse(b"x: matrix[0,3] int strict", "empty").unwrap();
    let data = empty.read(b"", "empty", &Params::new()).unwrap();
    let record = data.record().unwrap();
    let matrix = record.root().field("x").unwrap().as_int_matrix().unwrap();
    assert_eq!((matrix.shape(), matrix.rows().len()), ((0, 3), 0));
    assert_eq!(
        record.canonical()["data"],
        serde_json::json!({"x": {"shape": [0, 3], "rows": []}})
    );
    assert_eq!(record.to_json(), serde_json::json!({"x": []}));
}

// Nonogram and DIMACS colouring through generated views of sections:
// aliases, `after` arms, sparse keyed arms with and without a default, and
// the optional slots `flatten` drops.
fn sections() {
    let nonogram = Spec::parse(include_bytes!("nonogram.iris"), "nonogram").unwrap();
    let data = nonogram
        .read(
            include_bytes!("nonogram.txt"),
            "nonogram.txt",
            &Params::new(),
        )
        .unwrap();
    let root = nonogram::root(&data);
    assert_eq!((root.width(), root.height()), (5, 5));
    let rows: Vec<Vec<i64>> = root.rows().map(Iterator::collect).collect();
    assert_eq!(
        rows,
        [vec![1, 1], vec![1, 1], vec![1], vec![1, 1], vec![1, 1]]
    );
    assert_eq!(root.cols().len(), 5);

    let col = Spec::parse(include_bytes!("col.iris"), "col").unwrap();
    let data = col
        .read(include_bytes!("col.txt"), "col.txt", &Params::new())
        .unwrap();
    let root = col::root(&data);
    assert_eq!(root.weights().collect::<Vec<_>>(), [2, 3, 1, 2]);
    let edges: Vec<(i64, i64)> = root.edges().map(|edge| (edge.u(), edge.v())).collect();
    assert_eq!(edges.len(), 8);
    assert_eq!(edges[6], (3, 4));

    // Without a default the slot no line supplies is absent, not 1.
    let sparse = Spec::parse(include_bytes!("sparse.iris"), "sparse").unwrap();
    let data = sparse
        .read(include_bytes!("sparse.txt"), "sparse.txt", &Params::new())
        .unwrap();
    let root = sparse::root(&data);
    assert_eq!(
        root.weights().collect::<Vec<_>>(),
        [Some(2), Some(3), None, Some(2)]
    );
    assert_eq!(root.known().collect::<Vec<_>>(), [2, 3, 2]);
    assert_eq!(
        data.record().unwrap().to_json(),
        serde_json::json!({"weights": [2, 3, null, 2], "known": [2, 3, 2]})
    );

    // A repeated key fails at the key, before its malformed payload.
    let Err(Failure::Language(error)) =
        col.read(b"p edge 4 0\nn 2 3\nn 2 bad\n", "repeated", &Params::new())
    else {
        panic!("a repeated key is a structure error");
    };
    assert_eq!(error.code.as_str(), "E-STRUCTURE-KEY");
    assert_eq!(error.input_span().unwrap().bytes, 19..20);
    assert_eq!(
        error.path().unwrap(),
        [PathElement::Field("weights".into())]
    );
}

// TSPLIB and CVRPLIB through generated views: float coordinates in a dense
// keyed section, a packed matrix whose layout an earlier field selects, the
// arm that metric requires, and a failed demand located through its depot.
fn routing() {
    let tsplib = Spec::parse(include_bytes!("tsplib.iris"), "tsplib").unwrap();
    let data = tsplib
        .read(include_bytes!("tsplib.txt"), "tsplib.txt", &Params::new())
        .unwrap();
    let root = tsplib::root(&data);
    assert_eq!((root.n(), root.metric()), (5, "EUC_2D"));
    let nodes: Vec<(i64, f64, f64)> = root
        .nodes()
        .unwrap()
        .map(|node| (node.id(), node.x(), node.y()))
        .collect();
    assert_eq!(nodes[4], (5, 1.5, 2.0));
    assert!(root.weights().is_none());

    // Upper triangles by columns visit (0,0), (0,1), (1,1), (0,2), ...
    let explicit = b"DIMENSION : 3\nEDGE_WEIGHT_FORMAT : UPPER_DIAG_COL\n\
        EDGE_WEIGHT_SECTION\n0 1 0 2 3 0\nEOF\n";
    let data = tsplib.read(explicit, "explicit", &Params::new()).unwrap();
    let root = tsplib::root(&data);
    let weights: Vec<&[i64]> = root.weights().unwrap().rows().collect();
    assert_eq!(weights, [[0, 1, 2], [1, 0, 3], [2, 3, 0]]);
    assert!(root.nodes().is_none());

    let Err(Failure::Language(error)) = tsplib.read(
        include_bytes!("tsplib-missing.txt"),
        "tsplib-missing.txt",
        &Params::new(),
    ) else {
        panic!("explicit weights are required");
    };
    assert_eq!(error.code.as_str(), "E-STRUCTURE-MISSING");
    assert_eq!(
        error.path().unwrap(),
        [PathElement::Field("weights".into())]
    );

    let cvrplib = Spec::parse(include_bytes!("cvrplib.iris"), "cvrplib").unwrap();
    let data = cvrplib
        .read(include_bytes!("cvrplib.txt"), "cvrplib.txt", &Params::new())
        .unwrap();
    let root = cvrplib::root(&data);
    let weights = root.weights().unwrap();
    assert_eq!(weights.row(3), Some([20, 14, 11, 0].as_slice()));
    let demands: Vec<(i64, i64)> = root
        .demands()
        .map(|demand| (demand.id(), demand.amount()))
        .collect();
    assert_eq!(demands, [(1, 0), (2, 60), (3, 30), (4, 50)]);
    assert_eq!(root.depots().collect::<Vec<_>>(), [1]);

    // Demands land in key order whatever order the lines give them.
    let shuffled = b"TYPE : CVRP\nDIMENSION : 2\nCAPACITY : 9\n\
        EDGE_WEIGHT_TYPE : EUC_2D\nNODE_COORD_SECTION\n2 3 4\n1 0 0\n\
        DEMAND_SECTION\n2 5\n1 0\nDEPOT_SECTION\n1\n-1\nEOF\n";
    let data = cvrplib.read(shuffled, "shuffled", &Params::new()).unwrap();
    let root = cvrplib::root(&data);
    let amounts: Vec<i64> = root.demands().map(|demand| demand.amount()).collect();
    assert_eq!(amounts, [0, 5]);
    let x: Vec<f64> = root.nodes().unwrap().map(|node| node.x()).collect();
    assert_eq!(x, [0.0, 3.0]);

    let Err(Failure::Language(error)) = cvrplib.read(
        include_bytes!("cvrplib-depot.txt"),
        "cvrplib-depot.txt",
        &Params::new(),
    ) else {
        panic!("a depot with a demand fails its check");
    };
    assert_eq!(error.code.as_str(), "E-CHECK-FAILED");
    assert_eq!(error.input_span().unwrap().bytes, 276..277);
    let [depot] = error.context_witnesses() else {
        panic!("the depot is the only context");
    };
    assert_eq!(
        depot.path,
        [PathElement::Field("depots".into()), PathElement::Index(0)]
    );
    assert_eq!(depot.input_span.as_ref().unwrap().bytes, 309..310);
}

// WCNF through generated views: a legacy header selected by its first
// token, exact weights beyond the int range, and the soft fallback of the
// current form.
fn choices() {
    let wcnf = Spec::parse(include_bytes!("wcnf.iris"), "wcnf").unwrap();
    let data = wcnf
        .read(include_bytes!("wcnf.txt"), "wcnf.txt", &Params::new())
        .unwrap();
    let wcnf::RootFormula::Legacy(legacy) = wcnf::root(&data).formula() else {
        panic!("a legacy header");
    };
    assert_eq!(wcnf::root(&data).formula().tag(), "legacy");
    assert_eq!(legacy.top().as_str(), "18446744073709551615");
    let weights: Vec<i64> = legacy
        .clauses()
        .map(|clause| i64::try_from(clause.weight()).unwrap())
        .collect();
    assert_eq!(weights, [i64::MAX, i64::MAX]);
    assert!(i64::try_from(legacy.top()).is_err());

    let data = wcnf
        .read(b"7 1 0 h 2 0", "current", &Params::new())
        .unwrap();
    let wcnf::RootFormula::Current(current) = wcnf::root(&data).formula() else {
        panic!("the current form");
    };
    let costs: Vec<Option<String>> = current
        .clauses()
        .map(|clause| match clause.cost() {
            wcnf::RootFormulaCurrentClausesCost::Soft(soft) => Some(soft.weight().to_string()),
            wcnf::RootFormulaCurrentClausesCost::Hard(_) => None,
        })
        .collect();
    assert_eq!(costs, [Some("7".to_owned()), None]);
    assert_eq!(
        data.record().unwrap().to_json()["formula"]["clauses"][1]["cost"],
        serde_json::json!({"$tag": "hard"})
    );
}

fn main() {
    formats();
    matrices();
    sections();
    routing();
    choices();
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
    println!(
        "borrowed records, projection, ownership, empty arrays, limits, DIMACS CNF, PSPLIB, QAPLIB, TSPTW, Nonogram, DIMACS colouring, TSPLIB, CVRPLIB and WCNF passed"
    );
}
