@file:TrackCaller
@file:Suppress("TooManyFunctions") // One function for each operator and type.

package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.BigIntExpr
import dev.gecode.iris.build.BigIntOperand
import dev.gecode.iris.build.BoolExpr
import dev.gecode.iris.build.BoolOperand
import dev.gecode.iris.build.DynExpr
import dev.gecode.iris.build.Expr
import dev.gecode.iris.build.FloatExpr
import dev.gecode.iris.build.FloatOperand
import dev.gecode.iris.build.IntExpr
import dev.gecode.iris.build.IntOperand
import dev.gecode.iris.build.Iris
import dev.gecode.iris.build.NumericExpr
import dev.gecode.iris.build.Over
import dev.gecode.iris.build.RecordExpr
import dev.gecode.iris.build.StringExpr
import dev.gecode.iris.build.StringOperand
import dev.gecode.iris.build.TrackCaller
import java.math.BigInteger

// Values

/** The value [value] as an expression. */
public fun lit(value: Long): IntExpr = Iris.lit(value)

/** The value [value] as an expression. */
public fun lit(value: BigInteger): BigIntExpr = Iris.lit(value)

/** The value [value] as an expression. */
public fun lit(value: Double): FloatExpr = Iris.lit(value)

/** The value [value] as an expression. */
public fun lit(value: String): StringExpr = Iris.lit(value)

/** The value [value] as an expression. */
public fun lit(value: Boolean): BoolExpr = Iris.lit(value)

/**
 * The constant [constant] of a library, which the reader spec is built with: `Library.constant`.
 */
public fun library(library: String, constant: String): DynExpr = Iris.library(library, constant)

/** What a name or a path in scope stands for. A handle says the same with its type. */
public fun name(path: String): DynExpr = Iris.name(path)

// Functions

/** The number of elements of [array]. */
public fun size(array: Expr<*>): IntExpr = Iris.size(array)

/** Whether no two elements of [array] are equal. */
public fun distinct(array: Expr<*>): BoolExpr = Iris.distinct(array)

/** Whether [value] is there. */
public fun present(value: Expr<*>): BoolExpr = Iris.present(value)

/** The sum of the elements of [array]. */
public fun <S : Any> sum(array: NumericExpr<S>): S = Iris.sum(array)

/** The least element of [array]. */
public fun <S : Any> min(array: NumericExpr<S>): S = Iris.min(array)

/** The greatest element of [array]. */
public fun <S : Any> max(array: NumericExpr<S>): S = Iris.max(array)

/** The elements of the arrays in [arrays], as one array. */
public fun <S : Any> flatten(arrays: Expr<S>): S = Iris.flatten(arrays)

/** The greatest integer up to [value]. */
public fun floor(value: FloatOperand): IntExpr = Iris.floor(value)

/** The least integer from [value] on. */
public fun ceil(value: FloatOperand): IntExpr = Iris.ceil(value)

/** The integer nearest to [value]. */
public fun round(value: FloatOperand): IntExpr = Iris.round(value)

/**
 * The elements of [array], for a comprehension: `over(jobs).all { it[size] gt 0 }` is `all(job in
 * jobs: job.size > 0)`. See [Over].
 */
public fun <S : Any> over(array: Expr<S>): Over<S> = Iris.over(array)

// Kotlin takes `+`, `-`, `*`, `/`, `%`, `!` and `x[field]` from the names of the Java methods.

/** The value with the opposite sign. */
public operator fun IntExpr.unaryMinus(): IntExpr = neg()

/** The value with the opposite sign. */
public operator fun BigIntExpr.unaryMinus(): BigIntExpr = neg()

/** The value with the opposite sign. */
public operator fun FloatExpr.unaryMinus(): FloatExpr = neg()

/** The value with the opposite sign. */
public operator fun DynExpr.unaryMinus(): DynExpr = neg()

// The infix forms call the Java methods of the same names. They all have one precedence, below that
// of the arithmetic operators, so a condition of several comparisons needs parentheses:
// `(a le b) and (b le c)`.

/** Whether this is less than [other]: `a < b`. */
public infix fun IntExpr.lt(other: IntOperand): BoolExpr = lt(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun IntExpr.lt(other: Long): BoolExpr = lt(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun IntExpr.le(other: IntOperand): BoolExpr = le(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun IntExpr.le(other: Long): BoolExpr = le(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun IntExpr.gt(other: IntOperand): BoolExpr = gt(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun IntExpr.gt(other: Long): BoolExpr = gt(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun IntExpr.ge(other: IntOperand): BoolExpr = ge(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun IntExpr.ge(other: Long): BoolExpr = ge(other)

/** Whether this equals [other]: `a == b`. */
public infix fun IntExpr.eq(other: IntOperand): BoolExpr = eq(other)

/** Whether this equals [other]: `a == b`. */
public infix fun IntExpr.eq(other: Long): BoolExpr = eq(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun IntExpr.ne(other: IntOperand): BoolExpr = ne(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun IntExpr.ne(other: Long): BoolExpr = ne(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun BigIntExpr.lt(other: BigIntOperand): BoolExpr = lt(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun BigIntExpr.lt(other: BigInteger): BoolExpr = lt(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun BigIntExpr.lt(other: Long): BoolExpr = lt(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun BigIntExpr.le(other: BigIntOperand): BoolExpr = le(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun BigIntExpr.le(other: BigInteger): BoolExpr = le(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun BigIntExpr.le(other: Long): BoolExpr = le(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun BigIntExpr.gt(other: BigIntOperand): BoolExpr = gt(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun BigIntExpr.gt(other: BigInteger): BoolExpr = gt(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun BigIntExpr.gt(other: Long): BoolExpr = gt(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun BigIntExpr.ge(other: BigIntOperand): BoolExpr = ge(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun BigIntExpr.ge(other: BigInteger): BoolExpr = ge(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun BigIntExpr.ge(other: Long): BoolExpr = ge(other)

/** Whether this equals [other]: `a == b`. */
public infix fun BigIntExpr.eq(other: BigIntOperand): BoolExpr = eq(other)

/** Whether this equals [other]: `a == b`. */
public infix fun BigIntExpr.eq(other: BigInteger): BoolExpr = eq(other)

/** Whether this equals [other]: `a == b`. */
public infix fun BigIntExpr.eq(other: Long): BoolExpr = eq(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun BigIntExpr.ne(other: BigIntOperand): BoolExpr = ne(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun BigIntExpr.ne(other: BigInteger): BoolExpr = ne(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun BigIntExpr.ne(other: Long): BoolExpr = ne(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun FloatExpr.lt(other: FloatOperand): BoolExpr = lt(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun FloatExpr.lt(other: Double): BoolExpr = lt(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun FloatExpr.le(other: FloatOperand): BoolExpr = le(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun FloatExpr.le(other: Double): BoolExpr = le(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun FloatExpr.gt(other: FloatOperand): BoolExpr = gt(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun FloatExpr.gt(other: Double): BoolExpr = gt(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun FloatExpr.ge(other: FloatOperand): BoolExpr = ge(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun FloatExpr.ge(other: Double): BoolExpr = ge(other)

/** Whether this equals [other]: `a == b`. */
public infix fun FloatExpr.eq(other: FloatOperand): BoolExpr = eq(other)

/** Whether this equals [other]: `a == b`. */
public infix fun FloatExpr.eq(other: Double): BoolExpr = eq(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun FloatExpr.ne(other: FloatOperand): BoolExpr = ne(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun FloatExpr.ne(other: Double): BoolExpr = ne(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun StringExpr.lt(other: StringOperand): BoolExpr = lt(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun StringExpr.lt(other: String): BoolExpr = lt(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun StringExpr.le(other: StringOperand): BoolExpr = le(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun StringExpr.le(other: String): BoolExpr = le(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun StringExpr.gt(other: StringOperand): BoolExpr = gt(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun StringExpr.gt(other: String): BoolExpr = gt(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun StringExpr.ge(other: StringOperand): BoolExpr = ge(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun StringExpr.ge(other: String): BoolExpr = ge(other)

/** Whether this equals [other]: `a == b`. */
public infix fun StringExpr.eq(other: StringOperand): BoolExpr = eq(other)

/** Whether this equals [other]: `a == b`. */
public infix fun StringExpr.eq(other: String): BoolExpr = eq(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun StringExpr.ne(other: StringOperand): BoolExpr = ne(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun StringExpr.ne(other: String): BoolExpr = ne(other)

/** Whether this equals [other]: `a == b`. */
public infix fun BoolExpr.eq(other: BoolOperand): BoolExpr = eq(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun BoolExpr.ne(other: BoolOperand): BoolExpr = ne(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun DynExpr.lt(other: Expr<*>): BoolExpr = lt(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun DynExpr.lt(other: Long): BoolExpr = lt(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun DynExpr.lt(other: Double): BoolExpr = lt(other)

/** Whether this is less than [other]: `a < b`. */
public infix fun DynExpr.lt(other: String): BoolExpr = lt(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun DynExpr.le(other: Expr<*>): BoolExpr = le(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun DynExpr.le(other: Long): BoolExpr = le(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun DynExpr.le(other: Double): BoolExpr = le(other)

/** Whether this is at most [other]: `a <= b`. */
public infix fun DynExpr.le(other: String): BoolExpr = le(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun DynExpr.gt(other: Expr<*>): BoolExpr = gt(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun DynExpr.gt(other: Long): BoolExpr = gt(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun DynExpr.gt(other: Double): BoolExpr = gt(other)

/** Whether this is greater than [other]: `a > b`. */
public infix fun DynExpr.gt(other: String): BoolExpr = gt(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun DynExpr.ge(other: Expr<*>): BoolExpr = ge(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun DynExpr.ge(other: Long): BoolExpr = ge(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun DynExpr.ge(other: Double): BoolExpr = ge(other)

/** Whether this is at least [other]: `a >= b`. */
public infix fun DynExpr.ge(other: String): BoolExpr = ge(other)

/** Whether this equals [other]: `a == b`. */
public infix fun DynExpr.eq(other: Expr<*>): BoolExpr = eq(other)

/** Whether this equals [other]: `a == b`. */
public infix fun DynExpr.eq(other: Long): BoolExpr = eq(other)

/** Whether this equals [other]: `a == b`. */
public infix fun DynExpr.eq(other: Double): BoolExpr = eq(other)

/** Whether this equals [other]: `a == b`. */
public infix fun DynExpr.eq(other: String): BoolExpr = eq(other)

/** Whether this equals [other]: `a == b`. */
public infix fun DynExpr.eq(other: Boolean): BoolExpr = eq(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun DynExpr.ne(other: Expr<*>): BoolExpr = ne(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun DynExpr.ne(other: Long): BoolExpr = ne(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun DynExpr.ne(other: Double): BoolExpr = ne(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun DynExpr.ne(other: String): BoolExpr = ne(other)

/** Whether this differs from [other]: `a != b`. */
public infix fun DynExpr.ne(other: Boolean): BoolExpr = ne(other)

/**
 * Whether this and [other] hold: `a && b`.
 *
 * All infix functions have one precedence, so `a or b and c` is `(a or b) and c`, unlike in Iris.
 * Use parentheses, or [allOf] and [anyOf].
 */
public infix fun BoolExpr.and(other: BoolOperand): BoolExpr = and(other)

/**
 * Whether this or [other] holds: `a || b`.
 *
 * All infix functions have one precedence, so `a or b and c` is `(a or b) and c`, unlike in Iris.
 * Use parentheses, or [allOf] and [anyOf].
 */
public infix fun BoolExpr.or(other: BoolOperand): BoolExpr = or(other)

/** Whether this and [other] hold: `a && b`. See the `and` of [BoolExpr] for its precedence. */
public infix fun DynExpr.and(other: Expr<*>): DynExpr = and(other)

/** Whether this or [other] holds: `a || b`. See the `or` of [BoolExpr] for its precedence. */
public infix fun DynExpr.or(other: Expr<*>): DynExpr = or(other)

/**
 * Whether [first] and all of [others] hold: `a && b && c`. Its arguments need no parentheses:
 * `allOf(x ge 1, x le 9)`.
 */
public fun allOf(first: BoolOperand, vararg others: BoolOperand): BoolExpr =
    others.fold(first.asBool()) { all, other -> all.and(other) }

/**
 * Whether [first] or one of [others] holds: `a || b || c`. Its arguments need no parentheses:
 * `anyOf(size(xs) eq 1, allOf(size(xs) gt 1, min(xs) gt 0))`.
 */
public fun anyOf(first: BoolOperand, vararg others: BoolOperand): BoolExpr =
    others.fold(first.asBool()) { any, other -> any.or(other) }

private fun BoolOperand.asBool(): BoolExpr =
    when (this) {
        is BoolExpr -> this
        is DynExpr -> asBool()
    }

/** Whether a choice took the branch with the tag [tag]: `x is tag`. */
public infix fun RecordExpr.isTag(tag: String): BoolExpr = `is`(tag)

/** Whether a choice took the branch with the tag [tag]: `x is tag`. */
public infix fun DynExpr.isTag(tag: String): BoolExpr = `is`(tag)
