import gecode_iris as iris

spec = iris.Spec.load("conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris")
for case in ("opening-jobshop-duplicate", "opening-jobshop-missing-duration"):
    try:
        spec.read(f"conformance/cases/1.0/read/{case}/input.bin")
    except iris.Error as error:
        print(error.code, error.error_class, error.path, error.input_span)
        print(error)

# A failed check names the values around its witness.
case = "conformance/cases/1.0/spec-examples/cases--taillard-catalog-spans"
rejection = iris.Spec.load(f"{case}/spec.iris").catalog(f"{case}/input.bin")[1].rejection
assert rejection is not None
print(rejection.path, [(witness.path, witness.input_span) for witness in rejection.context])

# A resource limit stops a read without a result; it is not a language error.
try:
    spec.read("conformance/cases/1.0/spec-examples/README--opening-jobshop/input.bin", max_work=1)
except iris.ResourceStop as stop:
    print(stop.reason)
