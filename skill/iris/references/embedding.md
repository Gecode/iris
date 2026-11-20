# Using a reader spec from a program

Load this when the task is to use a spec from Gecode or another host
program, rather than to write the spec. Only the APIs below and on the
site pages they link to exist today; do not guess others.

## Any language: the `iris` CLI

`iris read --json SPEC FILE` prints canonical JSON:

```json
{"iris":"0.1","entries":[
  {"name":"n","type":"int","depth":0,"value":3},
  {"name":"a","type":"int","depth":2,"value":[[1,2,3],[9]]}
]}
```

Entries come in definition order. `type` is `int`, `float`, or `string`;
`depth` is 0 for a scalar and the number of array levels otherwise. Float
values may be written without a decimal point (`1`, `3e2`), so use `type`,
not the spelling, to tell floats from integers. Exit status 0 means success;
1 means a language or file error (message on stderr); 2 means a usage
error. `--dzn` prints MiniZinc data instead, and `--param NAME=VALUE`
supplies parameters, including `instance=N` or `instance=NAME`.

## Gecode 6.5.0 (C++)

Gecode's instance module (`#include <gecode/instance.hh>`, namespace
`Gecode::Instance`) implements Iris 0.1; the language differences are listed
in appendix C of the Specification. A script embeds its spec as a raw string
and reads the instance file named on the command line through
`InstanceOptions` (`#include <gecode/driver.hh>`):

```cpp
const char* instance_spec = R"(format dimacs-cnf
comment "c"
line "p cnf {vars:0..gecode.int_max} {clauses:0..}"
repeat clauses {
  list clause: -vars..vars until 0
}
)";

int main(int argc, char* argv[]) {
  InstanceOptions opt("SAT", instance_spec);
  opt.parse(argc, argv);
  try {
    (void) opt.data();  // read now, to report errors before solving
  } catch (const Instance::Error& e) {
    std::cerr << e.what() << std::endl;
    return 1;
  }
  Script::run<Sat, DFS, InstanceOptions>(opt);
  return 0;
}
```

In the script's constructor:

```cpp
Instance::Data d = opt.data();
int vars = static_cast<int>(d.integer("vars"));
for (int c = 0; c < d.size("clause"); c++) {
  IntArgs literals = d.ints("clause", {c});  // row c of a depth-2 entry
  // ...
}
```

Such a script accepts `-spec FILE` to read with a replacement spec, which
must define the same data, and `-param NAME=VALUE` (repeat it, or separate
pairs by commas) for spec parameters such as `instance=3`. Accessors throw
`Instance::Error` for an unknown name, a wrong type or depth, or an index out
of range, and `d.ints` also for an integer that does not fit in `int`; specs
whose arrays a script posts as `IntArgs` bound their values by
`gecode.int_max`.

The guide for Gecode users,
<https://iris.gecode.dev/guides/gecode/>, has the rest: a table of every
`gecode/instance.hh` call and its counterpart in the iris C++ library, the
options of the `gecode-instance` tool and their `iris` counterparts, a Gecode
script's instance reading ported to the iris library, and an example from an
instance file through `iris read --dzn` to a solved MiniZinc model. Read it
before moving a program between the two.

## Rust

The Iris repository's `rust/gecode-iris` crate, published on crates.io, is the
reference implementation's API:

```rust
use gecode_iris::{Params, Spec};

let spec = Spec::parse(b"n:int row[n]:int", "example.iris")?;
let data = spec.read(b"3 10 20 30", "input.txt", &Params::new())?;
assert_eq!(data.int("n")?, 3);
assert_eq!(data.ints("row", &[])?, &[10, 20, 30]);
```

## Python

The `gecode-iris` package on PyPI binds the Rust crate
(`uv pip install gecode-iris`, or `pip install gecode-iris`); import it as
`gecode_iris`.

## Standalone C++

The native C++ library is released as a source archive on GitHub
(`iris-cpp-VERSION.tar.gz` under the `cpp-vVERSION` release). Build it
through CMake's FetchContent of the archive URL, or install it and use
`find_package(iris)`; either way, link `iris::iris`.
The guide <https://iris.gecode.dev/using/cpp/> documents its API, and
<https://iris.gecode.dev/guides/gecode/> maps Gecode's instance module to it.

## Java and Kotlin

The native Java library and its Kotlin module are implemented in the Iris
repository but not yet published to Maven Central. Until they are, build
them from `java/` or run the `iris` CLI and parse its JSON.
