// The readers, which are values. The block of a reader runs when a statement uses the reader.
@file:TrackCaller
@file:Suppress("TooManyFunctions") // One function for each form of reader.

package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.AfterLabels
import dev.gecode.iris.build.BigIntExpr
import dev.gecode.iris.build.BigIntOperand
import dev.gecode.iris.build.BigIntRange
import dev.gecode.iris.build.BoolOperand
import dev.gecode.iris.build.Capture
import dev.gecode.iris.build.Chars
import dev.gecode.iris.build.Decimal
import dev.gecode.iris.build.Entry
import dev.gecode.iris.build.FloatExpr
import dev.gecode.iris.build.FloatOperand
import dev.gecode.iris.build.FloatRange
import dev.gecode.iris.build.IntExpr
import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.IntOperand
import dev.gecode.iris.build.IntRange
import dev.gecode.iris.build.IntScalar
import dev.gecode.iris.build.Iris
import dev.gecode.iris.build.Labels
import dev.gecode.iris.build.Layout
import dev.gecode.iris.build.MatrixReader
import dev.gecode.iris.build.Occurs
import dev.gecode.iris.build.OneOf
import dev.gecode.iris.build.Pattern
import dev.gecode.iris.build.Payload
import dev.gecode.iris.build.Reader
import dev.gecode.iris.build.Scalar
import dev.gecode.iris.build.ScalarPayload
import dev.gecode.iris.build.TrackCaller
import dev.gecode.iris.build.Until
import dev.gecode.iris.build.ValueKind
import java.math.BigInteger

// Scalars

/** An integer: `int`. */
public fun int(): IntScalar = Iris.intType()

/** An integer of any size: `bigint`. */
public fun bigint(): Scalar<ValueKind.BigInt> = Iris.bigintType()

/** A float: `float`. */
public fun float(): Scalar<ValueKind.Float> = Iris.floatType()

/** The characters up to the next space: `word`. */
public fun word(): Scalar<ValueKind.Text> = Iris.word()

/** The rest of the line: `rest`. */
public fun rest(): Scalar<ValueKind.Text> = Iris.rest()

/** A decimal number, read as an integer of units of its last place: `decimal places 2`. */
public fun decimal(places: Int): Decimal = Iris.decimal(places)

/** One of some labels: `one of "a" | "b"`. [OneOf.asIndicesFrom] reads their numbers. */
public fun oneOf(vararg labels: String): OneOf = Iris.oneOf(*labels)

/** A word that names the layout of a matrix: `layouts { ... }`. */
public fun layouts(vararg layouts: Layout): Scalar<ValueKind.Text> = Iris.layouts(*layouts)

/** The layout that [word] names. */
public fun layout(word: String, packing: Layout.Packing): Layout = Iris.layout(word, packing)

// Ranges of ints

/** An integer from [low] on: `low..`. */
public fun atLeast(low: IntOperand): IntRange = Iris.atLeast(low)

/** An integer from [low] on: `low..`. */
public fun atLeast(low: Long): IntRange = Iris.atLeast(low)

/** An integer up to [high]: `..high`. */
public fun atMost(high: IntOperand): IntRange = Iris.atMost(high)

/** An integer up to [high]: `..high`. */
public fun atMost(high: Long): IntRange = Iris.atMost(high)

/** An integer below [high]: `..<high`. */
public fun below(high: IntOperand): IntRange = Iris.below(high)

/** An integer below [high]: `..<high`. */
public fun below(high: Long): IntRange = Iris.below(high)

/** An integer from [low] to [high]: `low..high`. */
public fun range(low: IntOperand, high: IntOperand): IntRange = Iris.range(low, high)

/** An integer from [low] to [high]: `low..high`. */
public fun range(low: IntOperand, high: Long): IntRange = Iris.range(low, high)

/** An integer from [low] to [high]: `low..high`. */
public fun range(low: Long, high: IntOperand): IntRange = Iris.range(low, high)

/** An integer from [low] to [high]: `low..high`. */
public fun range(low: Long, high: Long): IntRange = Iris.range(low, high)

/**
 * An integer from this to [high]: `low..high`.
 *
 * Two Kotlin numbers make Kotlin's own range, which is no reader: `1..36` is [range]`(1, 36)`.
 */
public operator fun IntOperand.rangeTo(high: IntOperand): IntRange = Iris.range(this, high)

/** An integer from this to below [high]: `low..<high`. */
public operator fun IntOperand.rangeUntil(high: IntOperand): IntRange =
    Iris.atLeast(this).below(high)

/** An integer from this to [high]: `low..high`. */
public operator fun IntOperand.rangeTo(high: Long): IntRange = Iris.range(this, high)

/** An integer from this to below [high]: `low..<high`. */
public operator fun IntOperand.rangeUntil(high: Long): IntRange = Iris.atLeast(this).below(high)

/** An integer from this to [high]: `low..high`. */
public operator fun IntOperand.rangeTo(high: Int): IntRange = Iris.range(this, high.toLong())

/** An integer from this to below [high]: `low..<high`. */
public operator fun IntOperand.rangeUntil(high: Int): IntRange =
    Iris.atLeast(this).below(high.toLong())

/** An integer from this to [high]: `low..high`. */
public operator fun Long.rangeTo(high: IntOperand): IntRange = Iris.range(this, high)

/** An integer from this to below [high]: `low..<high`. */
public operator fun Long.rangeUntil(high: IntOperand): IntRange = Iris.atLeast(this).below(high)

/**
 * An integer from this to [high]: `low..high`.
 *
 * Two Kotlin numbers make Kotlin's own range, which is no reader: `1..36` is [range]`(1, 36)`.
 */
public operator fun Int.rangeTo(high: IntOperand): IntRange = Iris.range(toLong(), high)

/** An integer from this to below [high]: `low..<high`. */
public operator fun Int.rangeUntil(high: IntOperand): IntRange = Iris.atLeast(toLong()).below(high)

// Ranges of bigints

/** An integer of any size from [low] on: `low..`. */
public fun bigintAtLeast(low: BigIntOperand): BigIntRange = Iris.bigintAtLeast(low)

/** An integer of any size from [low] on: `low..`. */
public fun bigintAtLeast(low: BigInteger): BigIntRange = Iris.bigintAtLeast(low)

/** An integer of any size from [low] on: `low..`. */
public fun bigintAtLeast(low: Long): BigIntRange = Iris.bigintAtLeast(low)

/** An integer of any size up to [high]: `..high`. */
public fun bigintAtMost(high: BigIntOperand): BigIntRange = Iris.bigintAtMost(high)

/** An integer of any size up to [high]: `..high`. */
public fun bigintAtMost(high: BigInteger): BigIntRange = Iris.bigintAtMost(high)

/** An integer of any size up to [high]: `..high`. */
public fun bigintAtMost(high: Long): BigIntRange = Iris.bigintAtMost(high)

/** An integer of any size below [high]: `..<high`. */
public fun bigintBelow(high: BigIntOperand): BigIntRange = Iris.bigintBelow(high)

/** An integer of any size below [high]: `..<high`. */
public fun bigintBelow(high: BigInteger): BigIntRange = Iris.bigintBelow(high)

/** An integer of any size below [high]: `..<high`. */
public fun bigintBelow(high: Long): BigIntRange = Iris.bigintBelow(high)

/** An integer of any size from [low] to [high]: `low..high`. */
public fun bigintRange(low: BigIntOperand, high: BigIntOperand): BigIntRange =
    Iris.bigintRange(low, high)

/** An integer of any size from [low] to [high]: `low..high`. */
public fun bigintRange(low: BigIntOperand, high: BigInteger): BigIntRange =
    Iris.bigintRange(low, high)

/** An integer of any size from [low] to [high]: `low..high`. */
public fun bigintRange(low: BigIntOperand, high: Long): BigIntRange = Iris.bigintRange(low, high)

/** An integer of any size from [low] to [high]: `low..high`. */
public fun bigintRange(low: BigInteger, high: BigIntOperand): BigIntRange =
    Iris.bigintRange(low, high)

/** An integer of any size from [low] to [high]: `low..high`. */
public fun bigintRange(low: BigInteger, high: BigInteger): BigIntRange = Iris.bigintRange(low, high)

/** An integer of any size from [low] to [high]: `low..high`. */
public fun bigintRange(low: Long, high: BigIntOperand): BigIntRange = Iris.bigintRange(low, high)

/** An integer of any size from [low] to [high]: `low..high`. */
public fun bigintRange(low: Long, high: Long): BigIntRange = Iris.bigintRange(low, high)

/**
 * An integer of any size from this to [high]: `low..high`.
 *
 * Two Kotlin numbers make Kotlin's own range, which is no reader: `1..9` is [bigintRange]`(1, 9)`.
 */
public operator fun BigIntExpr.rangeTo(high: BigIntOperand): BigIntRange =
    Iris.bigintRange(this, high)

/** An integer of any size from this to below [high]: `low..<high`. */
public operator fun BigIntExpr.rangeUntil(high: BigIntOperand): BigIntRange =
    Iris.bigintAtLeast(this).below(high)

/** An integer of any size from this to [high]: `low..high`. */
public operator fun BigIntExpr.rangeTo(high: BigInteger): BigIntRange = Iris.bigintRange(this, high)

/** An integer of any size from this to below [high]: `low..<high`. */
public operator fun BigIntExpr.rangeUntil(high: BigInteger): BigIntRange =
    Iris.bigintAtLeast(this).below(high)

/** An integer of any size from this to [high]: `low..high`. */
public operator fun BigIntExpr.rangeTo(high: Long): BigIntRange = Iris.bigintRange(this, high)

/** An integer of any size from this to below [high]: `low..<high`. */
public operator fun BigIntExpr.rangeUntil(high: Long): BigIntRange =
    Iris.bigintAtLeast(this).below(high)

/** An integer of any size from this to [high]: `low..high`. */
public operator fun BigIntExpr.rangeTo(high: Int): BigIntRange =
    Iris.bigintRange(this, high.toLong())

/** An integer of any size from this to below [high]: `low..<high`. */
public operator fun BigIntExpr.rangeUntil(high: Int): BigIntRange =
    Iris.bigintAtLeast(this).below(high.toLong())

/** An integer of any size from this to [high]: `low..high`. */
public operator fun BigInteger.rangeTo(high: BigIntOperand): BigIntRange =
    Iris.bigintRange(this, high)

/** An integer of any size from this to below [high]: `low..<high`. */
public operator fun BigInteger.rangeUntil(high: BigIntOperand): BigIntRange =
    Iris.bigintAtLeast(this).below(high)

/** An integer of any size from this to [high]: `low..high`. */
public operator fun Long.rangeTo(high: BigIntExpr): BigIntRange = Iris.bigintRange(this, high)

/** An integer of any size from this to below [high]: `low..<high`. */
public operator fun Long.rangeUntil(high: BigIntExpr): BigIntRange =
    Iris.bigintAtLeast(this).below(high)

/** An integer of any size from this to [high]: `low..high`. */
public operator fun Int.rangeTo(high: BigIntExpr): BigIntRange = Iris.bigintRange(toLong(), high)

/** An integer of any size from this to below [high]: `low..<high`. */
public operator fun Int.rangeUntil(high: BigIntExpr): BigIntRange =
    Iris.bigintAtLeast(toLong()).below(high)

// Ranges of floats

/** A float from [low] on: `low..`. */
public fun floatAtLeast(low: FloatOperand): FloatRange = Iris.floatAtLeast(low)

/** A float from [low] on: `low..`. */
public fun floatAtLeast(low: Double): FloatRange = Iris.floatAtLeast(low)

/** A float up to [high]: `..high`. */
public fun floatAtMost(high: FloatOperand): FloatRange = Iris.floatAtMost(high)

/** A float up to [high]: `..high`. */
public fun floatAtMost(high: Double): FloatRange = Iris.floatAtMost(high)

/** A float below [high]: `..<high`. */
public fun floatBelow(high: FloatOperand): FloatRange = Iris.floatBelow(high)

/** A float below [high]: `..<high`. */
public fun floatBelow(high: Double): FloatRange = Iris.floatBelow(high)

/** A float from [low] to [high]: `low..high`. */
public fun floatRange(low: FloatOperand, high: FloatOperand): FloatRange =
    Iris.floatRange(low, high)

/** A float from [low] to [high]: `low..high`. */
public fun floatRange(low: FloatOperand, high: Double): FloatRange = Iris.floatRange(low, high)

/** A float from [low] to [high]: `low..high`. */
public fun floatRange(low: Double, high: FloatOperand): FloatRange = Iris.floatRange(low, high)

/** A float from [low] to [high]: `low..high`. */
public fun floatRange(low: Double, high: Double): FloatRange = Iris.floatRange(low, high)

/**
 * A float from this to [high]: `low..high`.
 *
 * Two Kotlin numbers make Kotlin's own range, which is no reader: `0.0..1.0` is [floatRange]`(0.0,
 * 1.0)`.
 */
public operator fun FloatExpr.rangeTo(high: FloatOperand): FloatRange = Iris.floatRange(this, high)

/** A float from this to below [high]: `low..<high`. */
public operator fun FloatExpr.rangeUntil(high: FloatOperand): FloatRange =
    Iris.floatAtLeast(this).below(high)

/** A float from this to [high]: `low..high`. */
public operator fun FloatExpr.rangeTo(high: Double): FloatRange = Iris.floatRange(this, high)

/** A float from this to below [high]: `low..<high`. */
public operator fun FloatExpr.rangeUntil(high: Double): FloatRange =
    Iris.floatAtLeast(this).below(high)

/**
 * A float from this to [high]: `low..high`.
 *
 * Two Kotlin numbers make Kotlin's own range, which is no reader: `0.0..1.0` is [floatRange]`(0.0,
 * 1.0)`.
 */
public operator fun Double.rangeTo(high: FloatOperand): FloatRange = Iris.floatRange(this, high)

/** A float from this to below [high]: `low..<high`. */
public operator fun Double.rangeUntil(high: FloatOperand): FloatRange =
    Iris.floatAtLeast(this).below(high)

// Text

/** The rest of the line with its spaces: `raw`. */
public fun raw(): Reader<ValueKind.Text> = Iris.raw()

/** The characters of the line, one string for each: `chars`. */
public fun chars(): Reader<ValueKind.Text> = Iris.chars()

/** Characters from an alphabet: `chars "ab"`. [Chars.asIndicesFrom] reads their numbers. */
public fun chars(alphabet: String): Chars = Iris.chars(alphabet)

// Lines and patterns

/** A reader on one line: `line reader`. */
public fun <K : ValueKind> line(reader: Reader<K>): Reader<K> = Iris.line(reader)

/** A line that matches a pattern: `line "{x:int} {y:int}"`. See [pattern]. */
public fun line(template: String, vararg captures: Capture): Reader<ValueKind.Record> =
    Iris.line(template, *captures)

/** A line that matches a pattern. */
public fun line(pattern: Pattern): Reader<ValueKind.Record> = Iris.line(pattern)

/**
 * A pattern: the text [template], where each `{}` stands for the next of [captures] and `{{` and
 * `}}` for braces: `pattern("size {}x{}", capture(rows, int()), capture(columns, int()))`.
 */
public fun pattern(template: String, vararg captures: Capture): Pattern =
    Iris.pattern(template, *captures)

/** A field in a pattern: `{field:reader}`. */
public fun <K : ValueKind> capture(field: Entry<K, *, *>, reader: Scalar<out K>): Capture =
    Iris.capture(field, reader)

/** A part of a pattern that the result does not keep: `{_:reader}`. */
public fun ignored(reader: Scalar<*>): Capture = Iris.ignored(reader)

// Blocks

/**
 * A record: `{ ... }`. A statement can take the block itself, as [StatementScope.read] does. This
 * is for a block inside another reader, such as an arm of [ifThenElse].
 */
public fun block(body: StatementScope.() -> Unit): Reader<ValueKind.Record> =
    Iris.block(statements(body))

/** A variant: `choice { ... }`. */
public fun choice(branches: ChoiceScope.() -> Unit): Reader<ValueKind.Record> = Iris.choice {
    ChoiceScope().branches()
}

/** One of two readers of one type: `if condition then { ... } else { ... }`. */
public fun <K : ValueKind> ifThenElse(
    condition: BoolOperand,
    then: Reader<K>,
    otherwise: Reader<K>,
): Reader<K> = Iris.ifThenElse(condition, then, otherwise)

// Arrays

/** An array of [count] elements: `[count] element`. */
public fun <K : ValueKind> array(count: IntOperand, element: Reader<K>): Reader<K> =
    Iris.array(count, element)

/** An array of [count] elements: `[count] element`. */
public fun <K : ValueKind> array(count: Long, element: Reader<K>): Reader<K> =
    Iris.array(count, element)

/** An array whose elements use their index: `[count as i] element`. */
public fun <K : ValueKind> array(count: IntOperand, element: (IntExpr) -> Reader<K>): Reader<K> =
    Iris.array(count, element)

/** An array whose elements use their index: `[count as i] element`. */
public fun <K : ValueKind> array(count: Long, element: (IntExpr) -> Reader<K>): Reader<K> =
    Iris.array(count, element)

/** An array whose elements use their index, which has the name [index] in the text. */
public fun <K : ValueKind> array(
    count: IntOperand,
    index: String,
    element: (IntExpr) -> Reader<K>,
): Reader<K> = Iris.array(count, index, element)

/** An array of as many elements as the input has, within [length]: `[1..] element`. */
public fun <K : ValueKind> array(length: IntRange, element: Reader<K>): Reader<K> =
    Iris.array(length, element)

/** An array to the end of the line or the input: `[] element`. */
public fun <K : ValueKind> openArray(element: Reader<K>): Reader<K> = Iris.openArray(element)

/** An array up to a blank line: `[until blank] element`. */
public fun <K : ValueKind> arrayUntilBlank(element: Reader<K>): Reader<K> =
    Iris.arrayUntilBlank(element)

/** An array up to a blank line or the end of the input: `[until blank or eof] element`. */
public fun <K : ValueKind> arrayUntilBlankOrEof(element: Reader<K>): Reader<K> =
    Iris.arrayUntilBlankOrEof(element)

/** An array up to a token: `[until "END"] element`. */
public fun <K : ValueKind> arrayUntil(end: String, element: Reader<K>): Reader<K> =
    Iris.arrayUntil(end, element)

/** An array up to an integer: `[until 0] element`. */
public fun <K : ValueKind> arrayUntil(end: Long, element: Reader<K>): Reader<K> =
    Iris.arrayUntil(end, element)

/** An array up to an integer of any size: `[until 0n] element`. */
public fun <K : ValueKind> arrayUntil(end: BigInteger, element: Reader<K>): Reader<K> =
    Iris.arrayUntil(end, element)

/** Rows by their number: `keyed count by id from base line { ... }`. */
public fun keyed(
    count: IntOperand,
    by: IntField<*>,
    from: Long,
    body: StatementScope.() -> Unit,
): Reader<ValueKind.Record> = Iris.keyed(count, by, from, statements(body))

/** Rows by their number: `keyed count by id from base line { ... }`. */
public fun keyed(
    count: Long,
    by: IntField<*>,
    from: Long,
    body: StatementScope.() -> Unit,
): Reader<ValueKind.Record> = Iris.keyed(count, by, from, statements(body))

/** A matrix of ints, bigints or floats: `matrix[rows, columns] cell`. */
public fun <M : ValueKind, C : ValueKind.Cell<M>> matrix(
    rows: IntOperand,
    columns: IntOperand,
    cell: Scalar<C>,
): MatrixReader<M> = Iris.matrix(rows, columns, cell)

/** A matrix of ints, bigints or floats: `matrix[rows, columns] cell`. */
public fun <M : ValueKind, C : ValueKind.Cell<M>> matrix(
    rows: Long,
    columns: Long,
    cell: Scalar<C>,
): MatrixReader<M> = Iris.matrix(rows, columns, cell)

// Sections

/** The end of sections at a line that matches a pattern. See [pattern]. */
public fun until(template: String, vararg captures: Capture): Until =
    Iris.until(template, *captures)

/** The end of sections at a line that matches a pattern. */
public fun until(pattern: Pattern): Until = Iris.until(pattern)

/** The end of sections at the end of the input. */
public fun untilEof(): Until = Iris.untilEof()

/** The labels of an arm that has several: `"SIZE" | "DIM"`. */
public fun labels(vararg labels: String): Labels = Iris.labels(*labels)

/** The label or labels of an arm that reads from the next line on: `after "LABEL"`. */
public fun after(vararg labels: String): AfterLabels = Iris.after(*labels)

/** For an arm whose section may be missing. Its fields are nullable. */
public fun optional(): Occurs = Iris.optional()

/** For an arm whose section may occur any number of times, and makes an array. */
public fun many(): Occurs = Iris.many()

/** For an arm whose section must be there if [condition] holds. Its fields are nullable. */
public fun requiredWhen(condition: BoolOperand): Occurs = Iris.requiredWhen(condition)

/** The payload of sections that each carry a key: `"LABEL" keyed 1..n of reader`. */
public fun <K : ValueKind> keyed(keys: IntRange, payload: ScalarPayload<K>): Payload<K> =
    Iris.keyed(keys, payload)

/** The payload of sections that each carry a key and a record. */
public fun keyed(keys: IntRange, body: StatementScope.() -> Unit): Payload<ValueKind.Record> =
    Iris.keyed(keys, statements(body))
