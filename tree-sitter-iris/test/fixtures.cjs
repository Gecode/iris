module.exports = [
  [
    "settings and declarations",
    `format "test"
comment "#" "c"
stop "%"
ignore blank lines
separators ","
param n: 0.. = 2
let k = n + 2 * 3
x = k
line { line: int, y: float }
type T = [n] int
instances (key) key row.id { row: { id: int, value: T } }
`,
  ],
  [
    "reader families",
    `a: if true then [2 as i] line { x: 0.. subtract 1, check i >= 0 "index" } else [] line { x: int }
b: [0..] int
c: [until blank or eof] line chars "ab" as indices from 1
d: [until -1n] 1n..<999n
e: keyed (size(a)) by id from 1 line { id: int, value: word }
f: matrix[2, 3] decimal places 2 in 0..<100 strict
g: matrix[0, 0] int wrapped
h: matrix[0, 0] int layout packing
j: line raw
k: line chars
line of "*"
skip blank lines
expect "END"
`,
  ],
  [
    "choices sections and layouts",
    `type Packing = layouts { "FULL" => full, "LOW" => lower diagonal by rows, "UP" => upper by columns }
x: choice {
 line "soft {w:0..}" => soft { cost: int }
 "hard" => hard {}
 otherwise => other {}
}
sections until eof skip other {
 optional n: "N:" | "COUNT:" 0.. default 0
 many r: "R:" { a: int, b: word }
 required when x is soft title: "TITLE:" rest
 weights: "W:" keyed 1..n of 0.. default 1
 body: after "BODY"
 [n] line int
}
`,
  ],
  [
    "expressions and binders",
    `let result = sum(x in rows where x.ok && !(x.n == 0): x.n * 2 + x.m / 3 % 4)
check all(r in rows: r.n >= 0) || any(r in rows: r.n != 2) at rows[0].n "failed"
let f = -1.5e+2 + 3e-1
let b = 999999999999999999999999999999n
check x is soft "tag"
`,
  ],
  [
    "contextual names and range endings",
    `line: int
if: word
type: float
true: int
lower: 0..upper
strictness: 0..default_value
x: matrix[1, 1] 0.. strict
y: matrix[1, 1] 0.. wrapped
z: matrix[1, 1] 0.. layout lower
q: if true then 0.. else 0..
sections until "END" { n: "N" 0.. default 0 }
a: { b: 0.., c: 0.. }
`,
  ],
  [
    "CRLF comments and separators",
    'a: int, # comma\r\nb: 0.. # range\r\n# blank comment\r\nc: line "é {n:0..}"\r\n',
  ],
  [
    "breaks inside brackets and where a rule permits them",
    `param n: # comment
  0.. =
  2
x: [
  n # comment
  +
  1
] matrix[2,
  n
] int
let k = n +
  2 *
  (3
    - n)
y: one of "a" |
  "b"
check all(
  r in x: r[
    0] >=
    0) &&
  k is
  tag at x[0]
  "message"
type T =
  int
e: [until "end"] line { a: int }
`,
  ],
];
