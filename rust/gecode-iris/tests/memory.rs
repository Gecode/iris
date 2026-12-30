//! What reading holds, as the allocations of this thread:
//! `allocation-counter` replaces the global allocator of this test binary.
use allocation_counter::{AllocationInfo, measure};
use gecode_iris::handle::{D1, D2, Field, Int};
use gecode_iris::{Data, Params, ReadOptions, Selector, Spec};

fn spec(source: &str) -> Spec {
    Spec::parse(source.as_bytes(), "reader").expect("a valid spec")
}

fn read(source: &str, input: &str) -> (Data, AllocationInfo) {
    let spec = spec(source);
    let mut data = None;
    let used = measure(|| {
        data = Some(
            spec.read(input.as_bytes(), "input", &Params::new())
                .unwrap(),
        );
    });
    (data.unwrap(), used)
}

/// While a column of ints grows, the reader holds at most the old and new
/// buffers of its values and of their origins, of eight bytes each.
#[test]
fn an_int_holds_its_value_and_a_packed_origin() {
    const COUNT: usize = 1 << 16;
    let input = "7 ".repeat(COUNT);
    let (_, used) = read("xs: [] int\n", &input);
    let most = (16 + 8) * COUNT as u64 + 4096;
    assert!(used.bytes_max <= most, "{used:?}, at most {most}");
}

/// A count sets aside the room of its values, of records too, so that no
/// buffer is copied as it grows.
#[test]
fn a_count_sets_aside_room() {
    const COUNT: usize = 1 << 16;
    let input = "7 ".repeat(COUNT);
    let (_, used) = read(&format!("xs: [{COUNT}] int\n"), &input);
    let most = 16 * COUNT as u64 + 4096;
    assert!(used.bytes_max <= most, "{used:?}, at most {most}");
    let records = format!("xs: [{}] {{ a: int, b: int }}\n", COUNT / 2);
    let (_, used) = read(&records, &input);
    // A record keeps an origin of its own.
    let most = 20 * COUNT as u64 + 4096;
    assert!(used.bytes_max <= most, "{used:?}, at most {most}");
}

/// A count allocates nothing before its values arrive.
#[test]
fn claimed_counts_allocate_nothing() {
    for (source, input) in [
        ("n: int\nxs: [n] int\n", "10000000000 1 2"),
        (
            "n: int\nxs: [n] { a: int, b: [n] int }\n",
            "10000000000 1 2",
        ),
        ("n: int\nm: matrix[n, n] int\n", "3000000000 1 2"),
        (
            "n: int\np: layouts { \"L\" => lower by rows }\nm: matrix[n, n] int layout p\n",
            "3000000000 L 1 2",
        ),
        (
            "n: int\nxs: keyed n by id from 1 line { id: int, x: int }\n",
            "10000000000\n2 1\n",
        ),
        ("n: int\ninstances n { a: int }\n", "10000000000 1 2"),
    ] {
        let spec = spec(source);
        let used = measure(|| {
            spec.catalog(input.as_bytes(), "input", &Params::new())
                .map(drop)
                .or_else(|_| {
                    spec.read(input.as_bytes(), "input", &Params::new())
                        .map(drop)
                })
                .expect_err("the input ends early");
        });
        assert!(used.bytes_max < 16_384, "{source}: {used:?}");
    }
}

/// Instances that a selection passes over leave nothing behind.
#[test]
fn passed_instances_hold_no_memory() {
    let spec = spec("instances { name: word, xs: [8] int, check sum(xs) > 0 \"empty\" }");
    let peak = |count: u64| {
        let input = "name 1 2 3 4 5 6 7 8\n".repeat(count as usize);
        let used = measure(|| {
            spec.read_instance(
                input.as_bytes(),
                "input",
                &Params::new(),
                &Selector::Index(count - 1),
                &ReadOptions::default(),
            )
            .unwrap();
        });
        used.bytes_max
    };
    assert_eq!(peak(10_000), peak(10));
}

/// Columns borrow their values from the data.
#[test]
fn columns_borrow_their_values() {
    const ROWS: usize = 1000;
    let input = "3 1 2 3\n".repeat(ROWS);
    let source = "rows: [1000] { n: int, xs: [n] int }\n";
    let (data, _) = read(source, &input);
    let count: Field<Int, D1> = Field::declared(&["rows", "n"]);
    let values: Field<Int, D2> = Field::declared(&["rows", "xs"]);
    let used = measure(|| {
        let total: i64 = data.get(count).iter().sum();
        assert_eq!(total, 3 * ROWS as i64);
        let total: i64 = data.get(values).iter().flat_map(|row| row.iter()).sum();
        assert_eq!(total, 6 * ROWS as i64);
        let projection = data.record().root().project(&["rows", "xs"]).unwrap();
        let rows = projection.int_rows().unwrap();
        assert_eq!(rows.map(<[i64]>::len).sum::<usize>(), 3 * ROWS);
    });
    assert!(used.bytes_total < 1024, "{used:?}");
}

/// `rows` records with an array, a big integer and a word.
fn records(rows: usize) -> Data {
    let row = "3 1 2 3 12345678901234567890 name\n";
    let source = "k: int\nrows: [k] { n: int, xs: [n] int, b: bigint, w: word }\n";
    read(source, &format!("{rows}\n{}", row.repeat(rows))).0
}

/// JSON is written from the columns: the number of allocations does not
/// depend on the size of the data.
#[test]
fn json_is_written_without_a_tree() {
    let used = |rows| {
        let data = records(rows);
        measure(|| data.write_json(&mut std::io::sink()).unwrap())
    };
    let (small, large) = (used(10), used(10_000));
    assert_eq!(small.count_total, large.count_total);
    assert_eq!(small.bytes_max, large.bytes_max);
}

/// So is the catalog, but for the rejections, which hold owned errors.
#[test]
fn catalog_json_is_written_without_a_tree() {
    let spec = spec("instances key name { name: word, x: int }");
    let used = |count: usize| {
        let input: String = (0..count).map(|at| format!("n{at} 1\n")).collect();
        let catalog = spec
            .catalog(input.as_bytes(), "input", &Params::new())
            .unwrap();
        measure(|| catalog.write_json(&mut std::io::sink()).unwrap())
    };
    let (small, large) = (used(10), used(10_000));
    assert_eq!(small.count_total, large.count_total, "{small:?} {large:?}");
}

/// dzn is written from the columns into one text.
#[test]
fn dzn_is_written_without_a_list_of_values() {
    let used = |rows| {
        let data = records(rows);
        let mut text = Vec::new();
        data.write_dzn(&mut text).unwrap();
        let used = measure(|| data.write_dzn(&mut std::io::sink()).unwrap());
        (used, text.len() as u64)
    };
    let ((small, _), (large, text)) = (used(10), used(10_000));
    // The text doubles as it grows, and the old and new buffers coexist.
    assert!(large.bytes_max < 3 * text + 16_384, "{large:?}, {text}");
    // Each doubling is one allocation.
    assert!(
        large.count_total <= small.count_total + 16,
        "{small:?} {large:?}"
    );
}
