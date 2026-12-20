# Python release check

This checks the published contract of the Python package as a caller sees
it: the documented reading, data and error API of `gecode_iris`, and the
views that `iris gen --lang python` writes. It is the Python counterpart of
`java/release-check` and of `rust/gecode-iris/tests/opening_consumer.rs`.

`client.py` is written by hand. It spells out the expected name of every
handle in each view, its handle type, what `data[handle]` returns and its
presence. It reads fixed inputs through typed and dynamic access and compares
the results. It covers the opening job shop bounded by a `Gecode` library with
an empty job, a QAPLIB matrix and WCNF bigints. It also checks errors with
their paths and spans, bulk narrowing, retained results, and selection by
index and key. Finally it checks that nothing imports `gecode_iris.build`.

`specs/` holds the client's own copies of the reader specs and the library
declaration, so a change to `formats/` cannot silently change the contract:

- `jobshop.iris`, the opening job shop with `n: 1..Gecode.max_int`;
- `gecode.iris-library`, the portable declaration of Gecode's integer limits;
- `qaplib.iris` and `wcnf.iris`, copied from `formats/`.

This check is separate from the generator's output tests (`iris-gen`'s
`python_view`), the corpus check of views (`gecode-iris`'s `python_views`) and
the builder round trip. Those compare the generator with itself; this one
compares it with what callers wrote. Until publication, update the client with
each intentional change of the API or the generated interfaces. After
publication a failure here is a breaking change.

## Recipe

In `python/`, with an environment that has the package, numpy and the `lint`
dependency group:

```sh
uv run --no-sync --with numpy python -I release-check/check.py
```

`check.py` writes the views of `specs/` with the environment's `iris` script
into a new temporary directory and copies `client.py` beside them. It
type-checks them with `mypy --strict` and with pyright in strict mode, then
runs the client. It fails, rather than skipping, when mypy, pyright,
typing-extensions or numpy is missing. The `client` job of
`.github/workflows/python.yml` runs it against the manylinux wheel on Python
3.10 and 3.15.
