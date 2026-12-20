A solver for the resource-constrained project scheduling problem (RCPSP)
reads instances in the Patterson format (`.rcp` files, as in the Patterson set
and PSPLIB's RCP files). Write a reader spec for it.
`{RUN_DIR}/work/pat10.rcp` is a sample.

The format is a sequence of integers separated by spaces, tabs and line
breaks. Blank lines can appear anywhere, and a line break can occur anywhere
inside an activity's data: long successor lists continue on the next line.

- the number of activities n, including the dummy start and end activities,
  and the number of renewable resources;
- the capacity of each resource;
- for each activity, in order (activities are numbered 1 to n, implicitly):
  its duration, its demand for each resource, its number of successors, and
  the successors' activity numbers.

Activities are numbered so that every successor has a larger number than its
predecessor, and the last activity has no successors.

The contract: `iris read --json` must print exactly these fields and no others.

```text
{
  "n": int,
  "resources": int,
  "capacity": [int],           one per resource
  "activities": [              one record per activity, in order
    {"duration": int, "demand": [int], "successors": [int]}
  ]
}
```

`successors` holds the 1-based activity numbers as they appear in the file.
The successor counts are not exported.

The reader must make these checks:

- each successor's number is greater than its own activity's number and at
  most n; a successor that breaks this fails at that number;
- the last activity has no successors; a successor listed for it fails at
  that successor.
