import gecode_iris as iris

spec = iris.Spec.load("conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris")
first = spec.read("conformance/cases/1.0/spec-examples/README--opening-jobshop/input.bin")
durations = first.project("jobs", "steps", "duration")

# Values are copies, so a later read leaves them and the first data intact.
second = spec.read(b"1\n1 0 9\n")
print(second.to_dict())
print(durations, first["jobs", 0, "steps", -1])
print("jobs" in first, "machines" in first)
print(first.to_json(), end="")
