import gecode_iris as iris

case = "conformance/cases/1.0/spec-examples/cases--catalog-rejections"
spec = iris.Spec.load(f"{case}/spec.iris")
path = f"{case}/input.bin"

# A catalog lists every instance with its key and first failed check.
for entry in spec.catalog(path):
    print(entry.index, entry.key, entry.rejection and entry.rejection.message)

# A read selects one instance by key or by index.
print(spec.read(path, key="C").value, spec.read(path, index=0).value)
try:
    spec.read(path, key="B")
except iris.Error as error:
    print(error.code, error.instance, error.path)

# read_all reads every instance of a file whose instances all pass.
shared = "conformance/cases/1.0/spec-examples/cases--all-shared-fields"
instances = iris.Spec.load(f"{shared}/spec.iris").read_all(f"{shared}/input.bin")
print([(instance.count, instance.name, instance.value) for instance in instances])
