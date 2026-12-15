# Draft extraction fixture

```iris example
id: draft-jobshop
operation: parse
--- spec
jobs: [0..] line {
  m: 0..
  steps: [m] { machine: 0..<m, duration: 1.. }
  check distinct(steps.machine) "repeated machine"
}
--- expected parse
{"iris":"1.0","parsed":true}
```

```iris example
id: draft-count
operation: parse
--- spec
rows: [] [0..] int
--- expected parse
{"iris":"1.0","parsed":true}
```
