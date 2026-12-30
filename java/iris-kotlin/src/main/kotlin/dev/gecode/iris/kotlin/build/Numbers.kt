@file:TrackCaller
@file:Suppress("TooManyFunctions") // One function for each operator and type.

package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.BigIntExpr
import dev.gecode.iris.build.BigIntOperand
import dev.gecode.iris.build.FloatExpr
import dev.gecode.iris.build.FloatOperand
import dev.gecode.iris.build.IntExpr
import dev.gecode.iris.build.IntOperand
import dev.gecode.iris.build.Iris
import dev.gecode.iris.build.TrackCaller
import java.math.BigInteger

// A Kotlin number on the left of an operator, as in `2 * x`. A comparison starts with an
// expression, so its number goes on the right or through `lit`.

/** `this + other`. */
public operator fun Long.plus(other: IntOperand): IntExpr = Iris.lit(this).plus(other)

/** `this - other`. */
public operator fun Long.minus(other: IntOperand): IntExpr = Iris.lit(this).minus(other)

/** `this * other`. */
public operator fun Long.times(other: IntOperand): IntExpr = Iris.lit(this).times(other)

/** `this / other`. */
public operator fun Long.div(other: IntOperand): IntExpr = Iris.lit(this).div(other)

/** `this % other`. */
public operator fun Long.rem(other: IntOperand): IntExpr = Iris.lit(this).rem(other)

/** `this + other`. */
public operator fun Int.plus(other: IntOperand): IntExpr = Iris.lit(toLong()).plus(other)

/** `this - other`. */
public operator fun Int.minus(other: IntOperand): IntExpr = Iris.lit(toLong()).minus(other)

/** `this * other`. */
public operator fun Int.times(other: IntOperand): IntExpr = Iris.lit(toLong()).times(other)

/** `this / other`. */
public operator fun Int.div(other: IntOperand): IntExpr = Iris.lit(toLong()).div(other)

/** `this % other`. */
public operator fun Int.rem(other: IntOperand): IntExpr = Iris.lit(toLong()).rem(other)

/** `this + other`. */
public operator fun Long.plus(other: BigIntExpr): BigIntExpr =
    Iris.lit(BigInteger.valueOf(this)).plus(other)

/** `this - other`. */
public operator fun Long.minus(other: BigIntExpr): BigIntExpr =
    Iris.lit(BigInteger.valueOf(this)).minus(other)

/** `this + other`. */
public operator fun Int.plus(other: BigIntExpr): BigIntExpr =
    Iris.lit(BigInteger.valueOf(toLong())).plus(other)

/** `this - other`. */
public operator fun Int.minus(other: BigIntExpr): BigIntExpr =
    Iris.lit(BigInteger.valueOf(toLong())).minus(other)

/** `this + other`. */
public operator fun BigInteger.plus(other: BigIntOperand): BigIntExpr = Iris.lit(this).plus(other)

/** `this - other`. */
public operator fun BigInteger.minus(other: BigIntOperand): BigIntExpr = Iris.lit(this).minus(other)

/** `this + other`. */
public operator fun Double.plus(other: FloatOperand): FloatExpr = Iris.lit(this).plus(other)

/** `this - other`. */
public operator fun Double.minus(other: FloatOperand): FloatExpr = Iris.lit(this).minus(other)

/** `this * other`. */
public operator fun Double.times(other: FloatOperand): FloatExpr = Iris.lit(this).times(other)

/** `this / other`. */
public operator fun Double.div(other: FloatOperand): FloatExpr = Iris.lit(this).div(other)
