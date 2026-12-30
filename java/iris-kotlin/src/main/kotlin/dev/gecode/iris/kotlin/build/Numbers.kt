@file:TrackCaller
@file:Suppress("TooManyFunctions") // One function for each operator and type.

package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.BigIntExpr
import dev.gecode.iris.build.BigIntOperand
import dev.gecode.iris.build.BoolExpr
import dev.gecode.iris.build.DynExpr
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

// An `Int` on the right, which Kotlin does not widen to the `Long` of the other functions. A
// literal
// adapts by itself; a variable or a constant of type `Int` does not.

/** The value [value] as an expression, which also stands where a reader takes a `Long`. */
public fun lit(value: Int): IntExpr = Iris.lit(value.toLong())

/** Whether this is less than [other]: `a < b`. */
public infix fun IntExpr.lt(other: Int): BoolExpr = lt(other.toLong())

/** Whether this is at most [other]: `a <= b`. */
public infix fun IntExpr.le(other: Int): BoolExpr = le(other.toLong())

/** Whether this is greater than [other]: `a > b`. */
public infix fun IntExpr.gt(other: Int): BoolExpr = gt(other.toLong())

/** Whether this is at least [other]: `a >= b`. */
public infix fun IntExpr.ge(other: Int): BoolExpr = ge(other.toLong())

/** Whether this equals [other]: `a == b`. */
public infix fun IntExpr.eq(other: Int): BoolExpr = eq(other.toLong())

/** Whether this differs from [other]: `a != b`. */
public infix fun IntExpr.ne(other: Int): BoolExpr = ne(other.toLong())

/** `this + other`. */
public operator fun IntExpr.plus(other: Int): IntExpr = plus(other.toLong())

/** `this - other`. */
public operator fun IntExpr.minus(other: Int): IntExpr = minus(other.toLong())

/** `this * other`. */
public operator fun IntExpr.times(other: Int): IntExpr = times(other.toLong())

/** `this / other`. */
public operator fun IntExpr.div(other: Int): IntExpr = div(other.toLong())

/** `this % other`. */
public operator fun IntExpr.rem(other: Int): IntExpr = rem(other.toLong())

/** Whether this is less than [other]: `a < b`. */
public infix fun BigIntExpr.lt(other: Int): BoolExpr = lt(other.toLong())

/** Whether this is at most [other]: `a <= b`. */
public infix fun BigIntExpr.le(other: Int): BoolExpr = le(other.toLong())

/** Whether this is greater than [other]: `a > b`. */
public infix fun BigIntExpr.gt(other: Int): BoolExpr = gt(other.toLong())

/** Whether this is at least [other]: `a >= b`. */
public infix fun BigIntExpr.ge(other: Int): BoolExpr = ge(other.toLong())

/** Whether this equals [other]: `a == b`. */
public infix fun BigIntExpr.eq(other: Int): BoolExpr = eq(other.toLong())

/** Whether this differs from [other]: `a != b`. */
public infix fun BigIntExpr.ne(other: Int): BoolExpr = ne(other.toLong())

/** `this + other`. */
public operator fun BigIntExpr.plus(other: Int): BigIntExpr = plus(other.toLong())

/** `this - other`. */
public operator fun BigIntExpr.minus(other: Int): BigIntExpr = minus(other.toLong())

/** Whether this is less than [other]: `a < b`. */
public infix fun DynExpr.lt(other: Int): BoolExpr = lt(other.toLong())

/** Whether this is at most [other]: `a <= b`. */
public infix fun DynExpr.le(other: Int): BoolExpr = le(other.toLong())

/** Whether this is greater than [other]: `a > b`. */
public infix fun DynExpr.gt(other: Int): BoolExpr = gt(other.toLong())

/** Whether this is at least [other]: `a >= b`. */
public infix fun DynExpr.ge(other: Int): BoolExpr = ge(other.toLong())

/** Whether this equals [other]: `a == b`. */
public infix fun DynExpr.eq(other: Int): BoolExpr = eq(other.toLong())

/** Whether this differs from [other]: `a != b`. */
public infix fun DynExpr.ne(other: Int): BoolExpr = ne(other.toLong())

/** `this + other`. */
public operator fun DynExpr.plus(other: Int): DynExpr = plus(other.toLong())

/** `this - other`. */
public operator fun DynExpr.minus(other: Int): DynExpr = minus(other.toLong())

/** `this * other`. */
public operator fun DynExpr.times(other: Int): DynExpr = times(other.toLong())

/** `this / other`. */
public operator fun DynExpr.div(other: Int): DynExpr = div(other.toLong())

/** `this % other`. */
public operator fun DynExpr.rem(other: Int): DynExpr = rem(other.toLong())
