# Python changelog

## Unreleased

- Add `Error.input_location`, `Error.spec_location` and `Error.context`, and
  the `Location` type with `origin`, `line` and `column`, so that an error
  carries both its input location and its reader spec location, as in Rust,
  TypeScript, C++ and Java. `line`, `column` and `origin` are unchanged.
- Document that `Data.to_dzn` quotes an entry name that is not an identifier
  and raises `RuntimeError` for one that MiniZinc cannot quote. This follows a
  fix in the Rust renderer for data a host builds; a read gives only Iris
  names, so read data is unchanged.
- Convert arrays of any depth to Python objects without native recursion.
  `data[name]`, `Data.to_dict` and `Data.array` used one native stack frame
  per array level, so an array of 1,000 dimensions crashed a thread with a
  64 KiB stack. The values and their types are unchanged. With numpy, an array
  deeper than numpy allows still raises numpy's `ValueError`.

## 0.1.0 - 2026-11-08

- Add the `gecode-iris` package, imported as `gecode_iris`, which binds the Rust
  reference implementation with PyO3 and adds no reader behavior of its own.
- Ship abi3 wheels for Python 3.10 and later on Linux (manylinux and musllinux,
  x86-64 and AArch64), macOS (Arm and Intel) and Windows (x86-64), and a source
  distribution.
- Add type stubs, optional numpy array access, and the `iris` console script.
- Add `gecode_iris.build`, which builds any Iris 0.1 reader spec from Python
  code with typed handles: blocks are `with` statements, line patterns are
  t-strings on Python 3.14 and later and tuples on every version, and builder
  errors name the caller's line.
- Let `data[handle]`, `handle in data`, `Data.ints` and `Data.array` take a
  builder handle, typed by the handle, and add `Error.call_site` and
  `CallSite` for errors while reading a built spec.
- Type the `layout` option of `gecode_iris.build` reading types as any operand,
  so that a matrix layout name such as `"LOWER_COL"` type-checks.
