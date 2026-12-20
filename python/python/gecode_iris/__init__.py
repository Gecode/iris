"""Read text instance files with Iris reader specs.

Parse a reader spec with ``Spec.parse`` or ``Spec.load``, then read an
input with ``spec.read``; ``spec.read_all`` reads every instance of an input
and ``spec.catalog`` lists them with their keys. The result is a record view:
``data.jobs`` and ``data["jobs"]`` select a field, ``data["jobs", 0, "steps"]``
selects a value by its path, ``data.column("jobs", "steps", "duration")``
collects one field across arrays, and ``data[handle]`` reads a typed handle,
such as ``declared(("jobs", "m"), IntField[list[int]])``, as its type says. Language errors raise ``Error``; a stop at a
resource limit raises ``ResourceStop``.

The package also installs the ``iris`` command, the same command line as the
Rust ``iris`` binary.
"""

from gecode_iris._data import BigInt, PathStep, PlainValue, Value
from gecode_iris._error import (
    CallSite,
    Error,
    Location,
    NarrowingError,
    ResourceStop,
    Witness,
)
from gecode_iris._handle import (
    BigIntField,
    BoolField,
    DynField,
    Field,
    FloatField,
    IntField,
    MatrixField,
    RecordField,
    StrField,
    declared,
)
from gecode_iris._native import (
    LANGUAGE_VERSION,
    Array,
    CancellationToken,
    Catalog,
    CatalogEntry,
    Column,
    Data,
    Instances,
    Library,
    Matrix,
    Record,
    Spec,
    fields,
    narrow,
    schema_of,
    tag,
    to_python,
)
from gecode_iris._schema import Schema

__all__ = [
    "LANGUAGE_VERSION",
    "Array",
    "BigInt",
    "BigIntField",
    "BoolField",
    "CallSite",
    "CancellationToken",
    "Catalog",
    "CatalogEntry",
    "Column",
    "Data",
    "DynField",
    "Error",
    "Field",
    "FloatField",
    "Instances",
    "IntField",
    "Library",
    "Location",
    "Matrix",
    "MatrixField",
    "NarrowingError",
    "PathStep",
    "PlainValue",
    "Record",
    "RecordField",
    "ResourceStop",
    "Schema",
    "Spec",
    "StrField",
    "Value",
    "Witness",
    "declared",
    "fields",
    "narrow",
    "schema_of",
    "tag",
    "to_python",
]
