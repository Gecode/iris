A solver for the vehicle routing problem with time windows (VRPTW) reads
instances in Solomon's format, which the Solomon and Gehring-Homberger
benchmark files use. Write a reader spec for it.
`{RUN_DIR}/work/h105.txt` is a sample.

The format:

- the instance name on the first line;
- a line `VEHICLE`, a line of column labels `NUMBER` and `CAPACITY`, and a
  line with the number of vehicles and their capacity;
- a line `CUSTOMER`, a line of column labels (`CUST NO.`, `XCOORD.`,
  `YCOORD.`, `DEMAND`, `READY TIME`, `DUE DATE`, `SERVICE TIME`), then one
  line per customer until the end of the file: the customer number, the x and
  y coordinates, the demand, the ready time, the due date and the service
  time. Customer 0, the first, is the depot.

Blank lines, which may hold spaces, can appear between any two lines and at
the end. All numbers are integers, and the spacing varies.

The contract: `iris read --json` must print exactly these fields and no others.

```text
{
  "name": string,
  "vehicles": int,
  "capacity": int,
  "customers": [               one record per customer line, in file order
    {"id": int, "x": int, "y": int, "demand": int,
     "ready": int, "due": int, "service": int}
  ]
}
```

The reader must make these checks:

- a customer's demand is at most the capacity; a larger demand fails at that
  demand;
- a customer's ready time is at most its due date; a reversed window fails at
  the due date, not at the ready time;
- the depot, the first customer, has demand 0; another demand fails at that
  demand.
