# TSPTW

[tsptw.iris](tsptw.iris) is the reader of the
[TSP with time windows](../../spec/1.0/formats.md#tsp-with-time-windows)
section of the Specification. It reads the node count (including the
depot), a square travel-time matrix, then each node's ready and due times
on a line of their own. Node 0 is the depot. The reader requires each time
window to be ordered and the depot to open at time 0. Data contains `n`,
`dist` and the `nodes` records with `ready` and `due`.

The format source is López-Ibáñez and Blum's
[TSPTW instance format](https://lopez-ibanez.eu/tsptw-instances).
The reader started as the reader spec of
[Gecode's tsptw.cpp](https://github.com/Gecode/gecode/blob/599f977b7855dba2a1a5f67db1892722372067d3/examples/tsptw.cpp#L126).

- [three-nodes](cases/three-nodes/) has a depot and two customers, with
  asymmetric travel times and valid windows.
- [reversed-window](cases/reversed-window/) gives the first customer
  ready time 8 and due time 2. It fails with `E-CHECK-FAILED` at
  `nodes[1].due`, the `2` on line 6.

These are hand-made samples under the repository's MIT license, and their
expectations follow from the Specification. See the
[library README](../README.md) for case layout and Gecode notices.

## From Iris 0.1

The Iris 0.1 reader stored the windows as the columns `ready` and `due`,
bounded the times by Gecode's `int_max` and reported a reversed window at
the start of its line. In Iris 1.0 each node is a record on its own line,
and the check blames its `due` operand
([records](../../spec/1.0/appendix-a-from-0.1.md#records-replace-implicit-columns),
[checks](../../spec/1.0/appendix-a-from-0.1.md#checks-use-ordinary-values-and-explicit-quantifiers)).
The 0.1 reader and its cases are at the saved revision, as the
[library README](../README.md#the-iris-01-library) describes.
