//! A consumer reads the opening job shop through a typed library and a
//! parameter and exports dzn. With `IRIS_MINIZINC` naming a MiniZinc 2.11
//! executable, the ignored test loads exported documents into small models.
use gecode_iris::{Data, Failure, Library, LibraryValue, Params, Spec};
use std::{path::PathBuf, process::Command};

const JOBSHOP: &str = "param max_jobs: 1..Shop.max_jobs = Shop.max_jobs
n: 1..max_jobs
jobs: [n] line {
  m: 0..Shop.max_machines
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) \"machine used twice\"
}";

fn shop() -> Library {
    Library::new(
        "Shop",
        [
            ("max_jobs", LibraryValue::Int(3)),
            ("max_machines", LibraryValue::Int(2)),
        ],
    )
    .unwrap()
}

#[test]
fn the_opening_job_shop_reads_through_a_typed_library_a_parameter_and_dzn() {
    let spec = Spec::parse_with_libraries(JOBSHOP.as_bytes(), "jobshop.iris", &[shop()]).unwrap();
    let input = b"3\n2 0 4 1 3\n0\n1 0 9\n";
    let data = spec.read(input, "jobs.txt", &Params::new()).unwrap();
    assert_eq!(
        data.to_dzn().unwrap(),
        "n = 3;\njobs_m = [2, 0, 1];\njobs_steps_offsets = [0, 2, 2, 3];\n\
         jobs_steps_machine = [0, 1, 0];\njobs_steps_duration = [4, 3, 9];\n"
    );
    // The parameter is a caller's limit below the library's.
    let mut params = Params::new();
    params.set("max_jobs", "2");
    let Err(Failure::Language(error)) = spec.read(input, "jobs.txt", &params) else {
        panic!("three jobs exceed the parameter")
    };
    assert_eq!(error.code.as_str(), "E-INPUT-BOUNDS");
    params.set("max_jobs", "4");
    let Err(Failure::Language(error)) = spec.read(input, "jobs.txt", &params) else {
        panic!("the parameter exceeds the library")
    };
    assert_eq!(error.code.as_str(), "E-CALL-PARAMETER");
    // The typed table has a portable declaration other hosts can read.
    let portable = Library::parse(shop().declaration().as_bytes(), "shop.iris").unwrap();
    assert_eq!(portable.get("max_jobs"), Some(&LibraryValue::Int(3)));
}

/// The dzn export of a draft case's spec and input.
fn exported(case: &str) -> Result<String, Failure> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/1.0/spec-examples")
        .join(case);
    let spec = Spec::parse(&std::fs::read(directory.join("spec.iris")).unwrap(), "spec")?;
    let data: Data = spec.read(
        &std::fs::read(directory.join("input.bin")).unwrap(),
        "input",
        &Params::new(),
    )?;
    Ok(data.to_dzn()?)
}

/// What MiniZinc prints for `model` with the data `dzn`.
fn minizinc(executable: &str, model: &str, dzn: &str) -> String {
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("dzn-minizinc");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("model.mzn"), model).unwrap();
    std::fs::write(work.join("data.dzn"), dzn).unwrap();
    let output = Command::new(executable)
        .arg(work.join("model.mzn"))
        .arg(work.join("data.dzn"))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
#[ignore = "needs MiniZinc 2.11 named by IRIS_MINIZINC"]
fn exported_dzn_loads_in_minizinc() {
    let executable = std::env::var("IRIS_MINIZINC").expect("IRIS_MINIZINC names MiniZinc");
    let version = Command::new(&executable).arg("--version").output().unwrap();
    assert!(
        String::from_utf8_lossy(&version.stdout).contains("version 2.11"),
        "{version:?}"
    );
    // The pairs of each job, around the empty middle one.
    let pairs = "array[int] of int: jobs_steps_offsets;
array[int] of int: jobs_steps_machine;
array[int] of int: jobs_steps_duration;
int: jobs = length(jobs_steps_offsets) - 1;
solve satisfy;
output [\"job \\(j):\" ++ concat([\" (\\(jobs_steps_machine[s]),\\(jobs_steps_duration[s]))\"
  | s in jobs_steps_offsets[j] + 1..jobs_steps_offsets[j + 1]]) ++ \"\\n\" | j in 1..jobs];
";
    assert_eq!(
        minizinc(
            &executable,
            pairs,
            &exported("cases--empty-middle-offsets").unwrap()
        ),
        "job 1: (0,4) (1,3)\njob 2:\njob 3: (1,9)\n----------\n"
    );
    let choice = "array[int] of record(string: tag, opt int: x, opt string: name): items;
solve satisfy;
output [\"\\(items[i].tag) \\(items[i].x) \\(items[i].name)\\n\" | i in index_set(items)];
";
    assert_eq!(
        minizinc(
            &executable,
            choice,
            &exported("cases--simple-choice-dzn").unwrap()
        ),
        "\"number\" 3 <>\n----------\n"
    );
    // Bigints keep their exact digits as strings.
    let weights = "array[int] of string: numbers;
array[int] of string: terms;
string: total;
solve satisfy;
output [\"\\(numbers) \\(terms) \\(total)\\n\"];
";
    assert_eq!(
        minizinc(
            &executable,
            weights,
            &exported("cases--bigint-dzn").unwrap()
        ),
        "[\"0\", \"0\", \"-7\"] [] \"0\"\n----------\n"
    );
    // A float with an exponent keeps a decimal point and a fractional
    // digit, as the Specification asks, and loads as the same float.
    let floats = Spec::parse(b"x: float\nys: [2] float", "spec")
        .unwrap()
        .read(b"1e300 -1e-5 2.5", "input", &Params::new())
        .unwrap()
        .to_dzn()
        .unwrap();
    let compare = "float: x;
array[int] of float: ys;
solve satisfy;
output [\"\\(x = 1.0e300) \\(ys[1] = -1.0e-5) \\(ys[2])\\n\"];
";
    assert_eq!(
        minizinc(&executable, compare, &floats),
        "true true 2.5\n----------\n"
    );
    // A collision fails before any text exists to load.
    let Err(Failure::Language(error)) = exported("errors--error-export-name") else {
        panic!("a collision")
    };
    assert_eq!(error.code.as_str(), "E-EXPORT-NAME");
}
