// Cost of dispatch in the body of the repository's generated DIMACS input.
// All three loops use the same conversions, bounds and output buffers.
use std::{hint::black_box, str::SplitAsciiWhitespace, time::Instant};

#[derive(Default, Debug, PartialEq)]
struct Output {
    values: Vec<i64>,
    offsets: Vec<usize>,
}

fn integer(token: &str) -> i64 {
    token.parse().unwrap()
}

fn clause(
    input: &mut SplitAsciiWhitespace,
    bound: i64,
    out: &mut Output,
    read: impl Fn(&str) -> i64,
) {
    loop {
        let v = read(input.next().unwrap());
        if v == 0 {
            break;
        }
        assert!((-bound..=bound).contains(&v));
        out.values.push(v);
    }
    out.offsets.push(out.values.len());
}

fn run(body: &str, bound: i64, count: usize, out: &mut Output, mode: usize) {
    let mut input = body.split_ascii_whitespace();
    out.values.clear();
    out.offsets.clear();
    out.offsets.push(0);
    let scalar = black_box(integer as fn(&str) -> i64);
    let row = black_box(
        (|i, b, o| clause(i, b, o, integer)) as fn(&mut SplitAsciiWhitespace, i64, &mut Output),
    );
    match mode {
        0 => {
            for _ in 0..count {
                clause(&mut input, bound, out, integer)
            }
        }
        1 => {
            for _ in 0..count {
                row(&mut input, bound, out)
            }
        }
        2 => {
            for _ in 0..count {
                clause(&mut input, bound, out, scalar)
            }
        }
        _ => unreachable!(),
    }
    assert!(input.next().is_none());
    black_box(out);
}

fn main() {
    let file = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let mut lines = file.splitn(3, '\n');
    assert!(lines.next().unwrap().starts_with("c "));
    let mut header = lines
        .next()
        .unwrap()
        .strip_prefix("p cnf ")
        .unwrap()
        .split_whitespace();
    let bound = integer(header.next().unwrap());
    let count = header.next().unwrap().parse().unwrap();
    let body = lines.next().unwrap();
    let mut out = Output::default();
    {
        let mut reference = Output::default();
        run(body, bound, count, &mut reference, 0);
        for mode in 0..3 {
            run(body, bound, count, &mut out, mode);
            assert!(reference == out);
        }
    }
    println!("{} clauses, {} literals", count, out.values.len());
    let mut times: [Vec<f64>; 3] = Default::default();
    for round in 0..12 {
        for j in 0..3 {
            let mode = (j + round) % 3;
            let start = Instant::now();
            run(black_box(body), bound, count, &mut out, mode);
            times[mode].push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for (name, mut t) in ["direct", "per clause", "per token"].iter().zip(times) {
        t.sort_by(f64::total_cmp);
        println!(
            "{name}: {:.1} ms (range {:.1}–{:.1})",
            (t[5] + t[6]) / 2.,
            t[0],
            t[11]
        );
    }
}
