package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.Scalar
import dev.gecode.iris.build.ValueKind

// Short names for what a helper takes, beside the star import of this package.

/** A reader of one int, as in `fun StatementScope.header(count: IntReader)`. */
public typealias IntReader = Scalar<ValueKind.Int>

/** A reader of one integer of any size. */
public typealias BigIntReader = Scalar<ValueKind.BigInt>

/** A reader of one float. */
public typealias FloatReader = Scalar<ValueKind.Float>

/** A reader of one string. */
public typealias StringReader = Scalar<ValueKind.Text>
