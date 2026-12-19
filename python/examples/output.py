import gecode_iris as iris

case = "conformance/cases/1.0/spec-examples/formats--format-cnf"
spec = iris.Spec.load(f"{case}/spec.iris")
data = spec.read(f"{case}/input.bin")

print(data.to_dzn(), end="")
print(data.to_json(), end="")
