// A reader ends in a block, as `[n] line { ... }` does. An opening is the part before the block, so
// that a statement can take the block as its last lambda: `read(jobs, array(n).line()) { ... }`.
@file:TrackCaller
@file:Suppress("TooManyFunctions") // One function for each form of opening.

package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.IntField
import dev.gecode.iris.build.IntOperand
import dev.gecode.iris.build.IntRange
import dev.gecode.iris.build.Iris
import dev.gecode.iris.build.Payload
import dev.gecode.iris.build.Reader
import dev.gecode.iris.build.TrackCaller
import dev.gecode.iris.build.ValueKind

/**
 * The part of a reader before its block, as [array], [line], [choice] and [keyed] make it. The
 * block has the statements of [S].
 *
 * @see StatementScope.read
 */
@TrackCaller
public sealed class ReaderOpening<S : Scope> {
    internal abstract fun reader(body: S.() -> Unit): Reader<ValueKind.Record>
}

private class Closed<S : Scope>(val make: (S.() -> Unit) -> Reader<ValueKind.Record>) :
    ReaderOpening<S>() {
    override fun reader(body: S.() -> Unit): Reader<ValueKind.Record> = make(body)
}

/**
 * What stands between the label of an arm and its block, as [after] and [keyed] make it. The block
 * has the statements of [S].
 *
 * @see SectionsScope.arm
 */
@TrackCaller
public class ArmOpening<S : Scope>
internal constructor(internal val payload: (S.() -> Unit) -> Payload<ValueKind.Record>)

/**
 * Arrays and lines before a block, from the outside in: `array(n).line()` is `[n] line { ... }`,
 * and `array(n).array(m)` is `[n] [m] { ... }`. An array up to a sentinel, as `arrayUntil` makes
 * it, holds only scalars and so has no opening.
 */
@TrackCaller
@Suppress("TooManyFunctions") // One function for each form of array.
public class Elements
internal constructor(private val wrap: (Reader<ValueKind.Record>) -> Reader<ValueKind.Record>) :
    ReaderOpening<StatementScope>() {
    override fun reader(body: StatementScope.() -> Unit): Reader<ValueKind.Record> =
        wrap(block(body))

    private fun then(inner: (Reader<ValueKind.Record>) -> Reader<ValueKind.Record>): Elements =
        Elements {
            wrap(inner(it))
        }

    /** [count] elements: `[count]`. */
    public fun array(count: IntOperand): Elements = then { Iris.array(count, it) }

    /** [count] elements: `[count]`. */
    public fun array(count: Long): Elements = then { Iris.array(count, it) }

    /** As many elements as the block has, within [length]: `[1..]`. */
    public fun array(length: IntRange): Elements = then { Iris.array(length, it) }

    /** Elements to the end of the line or the input: `[]`. */
    public fun openArray(): Elements = then { Iris.openArray(it) }

    /** Elements up to a blank line: `[until blank]`. */
    public fun arrayUntilBlank(): Elements = then { Iris.arrayUntilBlank(it) }

    /** Elements up to a blank line or the end of the input: `[until blank or eof]`. */
    public fun arrayUntilBlankOrEof(): Elements = then { Iris.arrayUntilBlankOrEof(it) }

    /** One line: `line`. */
    public fun line(): Elements = then { Iris.line(it) }

    /** Variants: `choice { ... }`. */
    public fun choice(): ReaderOpening<ChoiceScope> = Closed {
        wrap(dev.gecode.iris.kotlin.build.choice(it))
    }

    /** Rows by their number: `keyed count by id from base line { ... }`. */
    public fun keyed(
        count: IntOperand,
        by: IntField<*>,
        from: Long,
    ): ReaderOpening<StatementScope> = Closed {
        wrap(Iris.keyed(count, by, from, statements(it)))
    }

    /** Rows by their number: `keyed count by id from base line { ... }`. */
    public fun keyed(count: Long, by: IntField<*>, from: Long): ReaderOpening<StatementScope> =
        Closed {
            wrap(Iris.keyed(count, by, from, statements(it)))
        }
}

private val outermost = Elements { it }

/** [count] records: `[count] { ... }`. */
public fun array(count: IntOperand): Elements = outermost.array(count)

/** [count] records: `[count] { ... }`. */
public fun array(count: Long): Elements = outermost.array(count)

/** As many records as the block has, within [length]: `[1..] { ... }`. */
public fun array(length: IntRange): Elements = outermost.array(length)

/** Records to the end of the line or the input: `[] { ... }`. */
public fun openArray(): Elements = outermost.openArray()

/** Records up to a blank line: `[until blank] { ... }`. */
public fun arrayUntilBlank(): Elements = outermost.arrayUntilBlank()

/** Records up to a blank line or the end of the input: `[until blank or eof] { ... }`. */
public fun arrayUntilBlankOrEof(): Elements = outermost.arrayUntilBlankOrEof()

/** A record on one line: `line { ... }`. */
public fun line(): Elements = outermost.line()

/** A variant: `choice { ... }`, whose block has the branches. */
public fun choice(): ReaderOpening<ChoiceScope> = outermost.choice()

/**
 * Rows by their number: `keyed count by id from base line { ... }`. The block reads the field [by],
 * the number of its row, which counts from [from].
 */
public fun keyed(count: IntOperand, by: IntField<*>, from: Long): ReaderOpening<StatementScope> =
    outermost.keyed(count, by, from)

/** Rows by their number, a fixed number of them. */
public fun keyed(count: Long, by: IntField<*>, from: Long): ReaderOpening<StatementScope> =
    outermost.keyed(count, by, from)

/** The payload of an arm that begins on the line after its label: `after "LABEL" { ... }`. */
public fun after(): ArmOpening<StatementScope> = ArmOpening { Iris.after(block(it)) }

/** The payload of an arm that begins after its label: `after "LABEL" [n] line { ... }`. */
public fun <S : Scope> after(opening: ReaderOpening<S>): ArmOpening<S> = ArmOpening {
    Iris.after(opening.reader(it))
}

/** The payload of an arm whose sections each carry a key: `"LABEL" keyed 1..n of { ... }`. */
public fun keyed(keys: IntRange): ArmOpening<StatementScope> = ArmOpening {
    Iris.keyed(keys, statements(it))
}
