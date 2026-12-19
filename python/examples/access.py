import gecode_iris as iris

spec = iris.Spec.load("conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris")
first = spec.read("conformance/cases/1.0/spec-examples/README--opening-jobshop/input.bin")

# Fields are attributes and keys; records and arrays are views of the data.
job = first.jobs[0]
print(job.m, job["steps"][-1].duration, first["jobs", 0, "steps", 1, "machine"])
print(iris.fields(job), len(first.jobs), [step.machine for step in job.steps])

# Views and copies stay valid after later reads.
durations = first.project("jobs", "steps", "duration")
second = spec.read(b"1\n1 0 9\n")
print(second.to_dict())
print(durations, iris.to_python(first["jobs", 0, "steps", -1]))
print("jobs" in first, "machines" in first)
print(first.to_json(), end="")
