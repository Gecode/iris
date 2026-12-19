"""Read text instance files with Iris reader specs.

Parse a reader spec with ``Spec.parse`` or ``Spec.load``, then read an
input with ``spec.read``; ``spec.read_all`` reads every instance of an input
and ``spec.catalog`` lists them with their keys. The result is a record: ``data["jobs", 0, "steps"]``
selects a value by its path and ``data.project("jobs", "steps", "duration")``
collects one field across arrays. Language errors raise ``Error``.

The package also installs the ``iris`` command, the same command line as the
Rust ``iris`` binary.
"""

from gecode_iris._data import PathStep, Value
from gecode_iris._error import CallSite, Error, Location
from gecode_iris._native import (
    LANGUAGE_VERSION,
    Catalog,
    CatalogEntry,
    Data,
    Instances,
    Spec,
)

__all__ = [
    "LANGUAGE_VERSION",
    "CallSite",
    "Catalog",
    "CatalogEntry",
    "Data",
    "Error",
    "Instances",
    "Location",
    "PathStep",
    "Spec",
    "Value",
]
