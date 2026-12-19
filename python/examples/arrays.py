# Needs numpy.
import numpy as np

import gecode_iris as iris

qaplib = "conformance/cases/1.0/spec-examples/formats--format-qaplib"
data = iris.Spec.load(f"{qaplib}/spec.iris").read(f"{qaplib}/input.bin")

# A matrix copies into numpy once, with its shape.
flow = data.a.to_numpy()
distance = data.b.to_numpy()
print(flow.shape, flow.dtype, data.a.shape)
print(int((flow * distance).sum()))

# A column gathers one field across arrays; a rectangular one keeps its shape.
jobshop = "conformance/cases/1.0/spec-examples/formats--format-jobshop"
shop = iris.Spec.load(f"{jobshop}/spec.iris").read(f"{jobshop}/input.bin")
durations = shop.column("jobs", "steps", "duration")
print(durations.shape, durations.offsets)
# Narrowing checks every value and names the first that does not fit.
small = durations.to_numpy(np.int8)
print(small.dtype, small.sum(axis=1))
