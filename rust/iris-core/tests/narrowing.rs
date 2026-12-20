//! Checked narrowing of integer fields: the bounds of each target, the
//! first value that does not fit with its path, and absent positions.
use gecode_iris_core::handle::{
    self, BigInt, D0, D1, D2, FixedDepth, Handle, Int, Integer, Maybe, Narrow, NarrowHandle,
    Presence, Required,
};
use gecode_iris_core::{AccessError, Data, Failure, NarrowingError, Params, PathElement, Spec};
use std::marker::PhantomData;

/// The value type, depth and presence a handle carries without storing them.
type Markers<V, D, O> = PhantomData<fn() -> (V, D, O)>;

/// A handle written out by its path, as a generated view's is.
struct At<V, D, O>(&'static [&'static str], Markers<V, D, O>);

impl<V, D, O> Clone for At<V, D, O> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<V, D, O> Copy for At<V, D, O> {}

const fn at<V, D, O>(path: &'static [&'static str]) -> At<V, D, O> {
    At(path, PhantomData)
}

impl<V: Integer, D: FixedDepth, O: Presence> Handle for At<V, D, O> {
    type View<'a> = D::View<'a, V, O>;
    fn path(self) -> &'static [&'static str] {
        self.0
    }
    fn view(self, data: &Data) -> Result<Self::View<'_>, AccessError> {
        handle::view::<V, D, O>(data, self.0)
    }
}

impl<V: Integer, D: FixedDepth, O: Presence> NarrowHandle for At<V, D, O> {
    type Owned<T> = D::Owned<T, O>;
    fn narrow<T: Narrow>(
        self,
        data: &Data,
    ) -> Result<Result<Self::Owned<T>, NarrowingError>, AccessError> {
        handle::narrow::<V, D, O, T>(data, self.0)
    }
}

const JOBSHOP: &[u8] = b"n: 1..\njobs: [n] line {\n  m: 0..\n  \
    steps: [m] { machine: 0..<m, duration: 0.. }\n}\n";
const DURATIONS: At<Int, D2, Required> = at(&["jobs", "steps", "duration"]);

fn read(spec: &[u8], input: &[u8]) -> Data {
    Spec::parse(spec, "reader.iris")
        .unwrap()
        .read(input, "input.txt", &Params::new())
        .unwrap()
}

/// A path as text, with a `.` before each field but the first.
fn fields(path: &[PathElement]) -> String {
    let mut text = String::new();
    for element in path {
        if matches!(element, PathElement::Field(_)) && !text.is_empty() {
            text.push('.');
        }
        text.push_str(&element.to_string());
    }
    text
}

#[test]
fn every_target_takes_its_bounds_and_refuses_one_beyond() {
    fn bounds<T: Narrow + PartialEq + std::fmt::Debug + TryFrom<i128>>() {
        let spec = b"x: bigint";
        let handle: At<BigInt, D0, Required> = at(&["x"]);
        for edge in [T::MIN, T::MAX] {
            let data = read(spec, edge.to_string().as_bytes());
            let expected = T::try_from(edge).ok().unwrap();
            assert_eq!(data.narrow::<T, _>(handle).unwrap(), expected);
        }
        for beyond in [T::MIN - 1, T::MAX + 1] {
            let data = read(spec, beyond.to_string().as_bytes());
            let error = data.narrow::<T, _>(handle).unwrap_err();
            assert_eq!(error.value().as_str(), beyond.to_string());
            assert_eq!((error.min(), error.max()), (T::MIN, T::MAX));
            assert_eq!(error.target(), T::NAME);
            assert_eq!(
                error.to_string(),
                format!(
                    "x: {beyond} does not fit {} ({} to {})",
                    T::NAME,
                    T::MIN,
                    T::MAX
                )
            );
        }
    }
    bounds::<i8>();
    bounds::<i16>();
    bounds::<i32>();
    bounds::<i64>();
    bounds::<isize>();
    bounds::<u8>();
    bounds::<u16>();
    bounds::<u32>();
    bounds::<u64>();
    bounds::<usize>();
}

#[test]
fn ints_narrow_at_their_bounds() {
    let handle: At<Int, D1, Required> = at(&["xs"]);
    let data = read(b"xs: [4] int", b"-128 127 0 -1");
    assert_eq!(data.narrow::<i8, _>(handle).unwrap(), [-128, 127, 0, -1]);
    let error = data.narrow::<u8, _>(handle).unwrap_err();
    assert_eq!(fields(error.path()), "xs[0]");
    assert_eq!(error.value().as_str(), "-128");
    let data = read(b"xs: [2] int", b"9223372036854775807 -9223372036854775808");
    assert_eq!(data.narrow::<i64, _>(handle).unwrap(), [i64::MAX, i64::MIN]);
    assert_eq!(
        fields(data.narrow::<u64, _>(handle).unwrap_err().path()),
        "xs[1]"
    );
}

#[test]
fn bulk_narrowing_keeps_the_nesting_and_an_empty_job() {
    let data = read(JOBSHOP, b"3\n2 0 4 1 3\n0\n1 0 5\n");
    let durations: Vec<Vec<i32>> = data.narrow(DURATIONS).unwrap();
    assert_eq!(durations, [vec![4, 3], vec![], vec![5]]);
    let machines: Vec<Vec<u8>> = data
        .narrow(at::<Int, D2, Required>(&["jobs", "steps", "machine"]))
        .unwrap();
    assert_eq!(machines, [vec![0, 1], vec![], vec![0]]);
    let n: u16 = data.narrow(at::<Int, D0, Required>(&["n"])).unwrap();
    assert_eq!(n, 3);
}

#[test]
fn the_first_misfit_in_document_order_names_its_path_and_the_read_stays_valid() {
    let input = b"3\n1 0 4\n2 0 3000000000 1 5000000000\n1 0 9000000000\n";
    let data = read(JOBSHOP, input);
    let error = data.narrow::<i32, _>(DURATIONS).unwrap_err();
    assert_eq!(
        error.path(),
        [
            PathElement::Field("jobs".into()),
            PathElement::Index(1),
            PathElement::Field("steps".into()),
            PathElement::Index(0),
            PathElement::Field("duration".into()),
        ]
    );
    assert_eq!(error.value().as_str(), "3000000000");
    assert_eq!(
        error.to_string(),
        "jobs[1].steps[0].duration: 3000000000 does not fit i32 \
         (-2147483648 to 2147483647)"
    );
    // The read is still whole: a wider target takes every value.
    let durations: Vec<Vec<i64>> = data.narrow(DURATIONS).unwrap();
    assert_eq!(
        durations,
        [
            vec![4],
            vec![3_000_000_000, 5_000_000_000],
            vec![9_000_000_000]
        ]
    );
    assert_eq!(data.get(DURATIONS).row(2).get(0), Some(9_000_000_000));
}

#[test]
fn the_narrowing_path_is_the_path_a_failed_check_reports() {
    let input = b"3\n1 0 4\n2 0 3000000000 1 5\n1 0 9\n";
    let narrowed = read(JOBSHOP, input)
        .narrow::<i32, _>(DURATIONS)
        .unwrap_err();
    let bounded = b"n: 1..\njobs: [n] line {\n  m: 0..\n  \
        steps: [m] { machine: 0..<m, duration: 0..2147483647 }\n}\n";
    let Err(Failure::Language(error)) =
        Spec::parse(bounded, "reader.iris")
            .unwrap()
            .read(input, "input.txt", &Params::new())
    else {
        panic!("a duration beyond the bound fails the read");
    };
    assert_eq!(error.path(), Some(narrowed.path()));
}

#[test]
fn absent_positions_narrow_to_none() {
    let spec = b"n: int\nitems: [n] line choice {\n  \"w\" => weighted { weight: int }\n  \
        otherwise => plain { tag: word }\n}\nlimit: choice {\n  \
        \"limit\" => set { value: int }\n  otherwise => unset { text: word }\n}\n";
    let data = read(spec, b"3\nw 7\nx\nw 300\nnone\n");
    let weights = at::<Int, D1, Maybe>(&["items", "weight"]);
    let narrowed: Option<Vec<Option<i16>>> = data.narrow(weights).unwrap();
    assert_eq!(narrowed, Some(vec![Some(7), None, Some(300)]));
    let error = data.narrow::<u8, _>(weights).unwrap_err();
    assert_eq!(fields(error.path()), "items[2].weight");
    let limit = at::<Int, D0, Maybe>(&["limit", "value"]);
    let absent: Option<u8> = data.narrow(limit).unwrap();
    assert_eq!(absent, None);
}

#[test]
fn a_choice_arm_narrows_where_it_is_selected() {
    let spec = b"n: int\nitems: [n] choice {\n  \"a\" => small { a: int }\n  \
        \"b\" => large { b: bigint }\n}\n";
    let data = read(spec, b"3 a 5 b 18446744073709551615 b 18446744073709551616");
    let large = at::<BigInt, D1, Maybe>(&["items", "b"]);
    let error = data.narrow::<u64, _>(large).unwrap_err();
    assert_eq!(fields(error.path()), "items[2].b");
    assert_eq!(error.value().as_str(), "18446744073709551616");
    let data = read(spec, b"2 a 5 b 18446744073709551615");
    let narrowed: Option<Vec<Option<u64>>> = data.narrow(large).unwrap();
    assert_eq!(narrowed, Some(vec![None, Some(u64::MAX)]));
}

#[test]
fn a_long_value_shows_its_ends() {
    let digits = "9".repeat(100);
    let data = read(b"x: bigint", digits.as_bytes());
    let error = data
        .narrow::<i64, _>(at::<BigInt, D0, Required>(&["x"]))
        .unwrap_err();
    assert_eq!(error.value().as_str(), digits);
    assert_eq!(
        error.to_string(),
        format!(
            "x: {}…{} (100 digits) does not fit i64 ({} to {})",
            "9".repeat(20),
            "9".repeat(20),
            i64::MIN,
            i64::MAX
        )
    );
}

#[test]
#[should_panic(expected = "field 'jobs.steps.duration' does not match its handle")]
fn a_handle_of_another_spec_panics() {
    let data = read(b"n: int", b"1");
    let _ = data.narrow::<i32, _>(DURATIONS);
}
