import gecode_iris as iris

spec = iris.Spec.load("conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris")
for case in ("opening-jobshop-duplicate", "opening-jobshop-missing-duration"):
    try:
        spec.read(f"conformance/cases/1.0/read/{case}/input.bin")
    except iris.Error as error:
        print(error.code, error.path, error.input_span)
        print(error)
