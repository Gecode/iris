//! Reading finds the header of a section and the branch of a choice without
//! a test of every label or pattern, and charges the bytes that it compares.
use gecode_iris_core::{Data, Failure, HostError, Params, ReadOptions, Spec};

fn spec(source: &str) -> Spec {
    Spec::parse(source.as_bytes(), "reader").unwrap()
}
fn read(spec: &Spec, input: &str) -> Data {
    spec.read(input.as_bytes(), "input", &Params::new())
        .unwrap()
}
/// The least maximum of work with which `spec` reads `input`.
fn work(spec: &Spec, input: &str) -> u64 {
    let reads = |limit| {
        let options = ReadOptions::default().max_work(limit);
        match spec.read_with_options(input.as_bytes(), "input", &Params::new(), &options) {
            Ok(_) => true,
            Err(Failure::Host(HostError::ResourceLimit)) => false,
            Err(failure) => panic!("{failure}"),
        }
    };
    let mut high = 1;
    while !reads(high) {
        high *= 2;
    }
    let mut low = high / 2;
    while low + 1 < high {
        let middle = low.midpoint(high);
        *(if reads(middle) { &mut high } else { &mut low }) = middle;
    }
    high
}
/// `count` pieces, one on each line.
fn lines(count: usize, piece: impl Fn(usize) -> String) -> String {
    (0..count).map(|i| piece(i) + "\n").collect()
}

/// A reader spec and an input that grow with the argument.
type Family = (&'static str, fn(usize) -> (String, String));

#[test]
fn the_work_of_headers_and_branches_scales_linearly() {
    let families: [Family; 5] = [
        ("arms", |n| {
            let arms = lines(n, |i| format!("a{i}: \"L{i}\" int"));
            let input = lines(n, |i| format!("L{i} {i}"));
            (format!("sections until eof {{\n{arms}}}"), input)
        }),
        ("labels", |n| {
            let labels: Vec<_> = (0..n).map(|i| format!("\"L{i}:\"")).collect();
            let labels = labels.join(" | ");
            let input = lines(n, |i| format!("L{i} : {i}"));
            (
                format!("sections until eof {{ many a: {labels} int }}"),
                input,
            )
        }),
        ("skipped lines", |n| {
            let arms = lines(n, |i| format!("many a{i}: \"L{i}\" int"));
            let input = lines(n, |i| format!("other {i}"));
            (format!("sections until eof skip other {{\n{arms}}}"), input)
        }),
        ("token branches", |n| {
            let branches = lines(n, |i| format!("\"q{i}\" => t{i} {{ v: int }}"));
            let input = lines(n, |i| format!("q{i} {i}"));
            (format!("xs: [] choice {{\n{branches}}}"), input)
        }),
        ("line branches with a capture and a fallback", |n| {
            let branches = lines(n, |i| format!("line \"q{i} {{x:int}}\" => t{i} {{}}"));
            let input = lines(n, |i| format!("q{i} {i}\nother"));
            let source =
                format!("xs: [] choice {{\n{branches}otherwise => other {{ x: line raw }}\n}}");
            (source, input)
        }),
    ];
    for (name, family) in families {
        let [small, large] = [250, 1_000].map(|n| {
            let (source, input) = family(n);
            work(&spec(&source), &input)
        });
        println!("{name}: N=250 {small} units; N=1000 {large} units");
        // Four times the input allows five times the work, where a test of
        // every label or branch takes 16 times.
        assert!(large <= small * 5, "{name}: {small} -> {large}");
    }
}

#[test]
fn a_choice_charges_the_bytes_that_it_compares() {
    const LENGTH: usize = 2_000;
    const ROWS: usize = 20;
    let long = "a".repeat(LENGTH);
    // The branches of a few or many patterns that share all but their end,
    // which each item tests to its last byte.
    let choice = |scope: &str, count: usize, capture: &str| {
        let branches = lines(count, |i| {
            format!("{scope}\"{capture}{long}{i}\" => t{i} {{}}")
        });
        format!("xs: [{ROWS}] choice {{\n{branches}}}")
    };
    // A unit stands for at most eight bytes.
    let bytes = |tests: usize| (ROWS * tests * LENGTH / 8) as u64;
    for scope in ["", "line "] {
        let last = |capture: &str, i: usize| lines(ROWS, |_| format!("{capture}{long}{i}"));
        let few = spec(&choice(scope, 2, ""));
        assert!(work(&few, &last("", 1)) >= bytes(2), "{scope}");
        // The index compares the shared bytes once, and the match again.
        let many = spec(&choice(scope, 20, ""));
        assert!(work(&many, &last("", 19)) >= bytes(2), "{scope}");
        // Patterns that begin with a capture have no leading text.
        let captures = spec(&choice(scope, 20, "{_:int}:"));
        assert!(
            work(&captures, &last("7:", 19)) >= bytes(20),
            "{scope}captures"
        );
    }
}

#[test]
fn the_first_of_many_branches_that_matches_is_chosen() {
    let tags = |source: &str, input: &str| -> Vec<String> {
        let data = read(&spec(source), input);
        let items = data.record().root().field("xs").unwrap();
        (0..items.len().unwrap())
            .map(|i| items.index(i).unwrap().arm().unwrap().tag.clone())
            .collect()
    };
    let fill = lines(10, |i| format!("line \"fill{i}\" => fill{i} {{}}"));
    let source = format!(
        "xs: [] choice {{
{fill}line \"a b {{x:int}}\" => number {{}}
line \"a b {{_:rest}}\" => rest {{}}
line \"a\" => a {{}}
line \"a: {{x:word}}\" => colon {{}}
line \"{{x:int}} b\" => leading {{}}
line \"a c\" => c {{}}
otherwise => other {{ text: line raw }}
}}"
    );
    let input = "a b 1\na \t b x\na b\na\na: x\na :x\n7 b\na  c\nfill9\nfill\nab\n";
    let expected = [
        "number", "rest", "rest", "a", "colon", "other", "leading", "c", "fill9", "other", "other",
    ];
    assert_eq!(tags(&source, input), expected);
    // Branches with equal leading text keep their order.
    let fill = lines(10, |i| format!("\"fill{i}\" => fill{i} {{}}"));
    let source = format!(
        "xs: [] choice {{\n{fill}\"p{{_:one of \\\"a\\\" | \\\"b\\\"}}\" => label {{}}\n\"p{{_:int}}\" => int {{}}\n\"{{_:word}}\" => word {{}}\n\"p\" => p {{}}\n}}"
    );
    assert_eq!(
        tags(&source, "pa p x p-1 fill3"),
        ["label", "word", "word", "int", "fill3"]
    );
}

#[test]
fn the_label_of_a_header_can_end_at_a_colon_or_a_separator() {
    let read = |source: &str, input: &str| {
        let source = format!("separators \",\"\nsections until eof {{\n{source}\n}}");
        read(&spec(&source), input)
            .record()
            .root()
            .to_json()
            .to_string()
    };
    // An `after` label is the whole line, and then wins.
    assert_eq!(
        read(
            "many a: \"A\" int\nmany b: after \"A\" int\nmany c: \"C:\" int\nmany d: \"AB C\" int",
            "A 1\nA\n2\nC : 3\nC:4\nAB  \t C 5\nA,6\n",
        ),
        r#"{"a":[1,6],"b":[2],"c":[3,4],"d":[5]}"#
    );
    // Of two labels that a line starts with, the first of the reader spec.
    let (long, short) = ("many a: \"A,B\" word", "many b: \"A\" word");
    assert_eq!(
        read(&format!("{long}\n{short}"), "A,B x\nA,C\n"),
        r#"{"a":["x"],"b":["C"]}"#
    );
    assert_eq!(
        read(&format!("{short}\n{long}"), "A,B\nA,C\n"),
        r#"{"a":[],"b":["B","C"]}"#
    );
}
