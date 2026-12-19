import gecode_iris as iris

spec = iris.Spec.parse(
    """n: 1..
jobs: [n] line {
  m: 0..
  steps: [m] {
    machine: 0..<m
    duration: 0..
  }
  check distinct(steps.machine) "machine used twice"
}
""",
    origin="jobshop.iris",
)
data = spec.read(b"2\n2 0 4 1 3\n0\n", origin="jobs.txt")

print(data.n)
print(data.jobs[0].steps[1].duration)
print(data["jobs", 0, "steps", 1, "duration"])
print(iris.to_python(data.jobs[-1]))
print(data.project("jobs", "steps", "duration"))
