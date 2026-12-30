@file:TrackCaller

package dev.gecode.iris.kotlin.build

import dev.gecode.iris.build.AfterLabels
import dev.gecode.iris.build.BigIntParam
import dev.gecode.iris.build.BoolOperand
import dev.gecode.iris.build.Capture
import dev.gecode.iris.build.Entry
import dev.gecode.iris.build.Expr
import dev.gecode.iris.build.FloatParam
import dev.gecode.iris.build.IntExpr
import dev.gecode.iris.build.IntOperand
import dev.gecode.iris.build.IntParam
import dev.gecode.iris.build.Iris
import dev.gecode.iris.build.Labels
import dev.gecode.iris.build.Occurs
import dev.gecode.iris.build.OpenBlock
import dev.gecode.iris.build.Pattern
import dev.gecode.iris.build.Payload
import dev.gecode.iris.build.Reader
import dev.gecode.iris.build.Scalar
import dev.gecode.iris.build.ScalarPayload
import dev.gecode.iris.build.StringParam
import dev.gecode.iris.build.TrackCaller
import dev.gecode.iris.build.Until
import dev.gecode.iris.build.ValueKind

/** Marks the receivers of blocks, so that a block has only the statements of its own receiver. */
@DslMarker @Target(AnnotationTarget.CLASS) public annotation class IrisDsl

/** What the blocks of a reader spec have in common. Its subclasses have the statements. */
@IrisDsl
@TrackCaller
public sealed class Scope {
    private val block = OpenBlock.current()

    /** Checks that this is the innermost open block, where a statement would go. */
    internal fun require() {
        block.require()
    }

    /** Takes the place of Kotlin's own `check`, which would add nothing to the reader spec. */
    @Deprecated(KOTLINS_CHECK, level = DeprecationLevel.ERROR)
    public fun check(value: Boolean): Unit = throw UnsupportedOperationException("check($value)")

    /** Takes the place of Kotlin's own `check`, which would add nothing to the reader spec. */
    @Deprecated(KOTLINS_CHECK, level = DeprecationLevel.ERROR)
    public fun check(value: Boolean, lazyMessage: () -> Any): Unit =
        throw UnsupportedOperationException("check($value) { ${lazyMessage()} }")
}

private const val KOTLINS_CHECK =
    "This is Kotlin's check, which runs while the reader spec is built. A check of the input is " +
        "check(condition, \"message\"), and == between handles compares the handles: write a eq b."

/**
 * The statements of a block.
 *
 * A helper that several blocks use is an extension: `fun StatementScope.point() { ... }`. It names
 * its fields with [path].
 */
@TrackCaller
@Suppress("TooManyFunctions") // One function for each form of statement.
public open class StatementScope internal constructor() : Scope() {
    /** Reads a field: `field: reader`. */
    public fun <K : ValueKind> read(field: Entry<K, *, *>, reader: Reader<out K>) {
        require()
        Iris.read(field, reader)
    }

    /** Reads a record: `field: { ... }`. */
    public fun read(field: Entry<in ValueKind.Record, *, *>, body: StatementScope.() -> Unit) {
        require()
        Iris.read(field, block(body))
    }

    /**
     * Reads records or variants: `field: [n] line { ... }`, with the block that [opening] takes.
     */
    public fun <S : Scope> read(
        field: Entry<in ValueKind.Record, *, *>,
        opening: ReaderOpening<S>,
        body: S.() -> Unit,
    ) {
        require()
        Iris.read(field, opening.reader(body))
    }

    /** Reads records with their index: `field: [n as i] line { ... }`. */
    public fun read(
        field: Entry<in ValueKind.Record, *, *>,
        opening: IndexedElements,
        body: StatementScope.(IntExpr) -> Unit,
    ) {
        require()
        Iris.read(field, opening.reader(body))
    }

    /**
     * Reads something that the result does not keep: `_: reader`. The handles of the fields in it
     * have paths that start at the record that it reads.
     */
    public fun discard(reader: Reader<*>) {
        require()
        Iris.discard(reader)
    }

    /** Reads a record that the result does not keep: `_: { ... }`. */
    public fun discard(body: StatementScope.() -> Unit) {
        require()
        Iris.discard(block(body))
    }

    /** Reads records that the result does not keep: `_: [n] line { ... }`. */
    public fun <S : Scope> discard(opening: ReaderOpening<S>, body: S.() -> Unit) {
        require()
        Iris.discard(opening.reader(body))
    }

    /** Reads records with their index and does not keep them: `_: [n as i] line { ... }`. */
    public fun discard(opening: IndexedElements, body: StatementScope.(IntExpr) -> Unit) {
        require()
        Iris.discard(opening.reader(body))
    }

    /** Computes a field: `field = value`. */
    public fun <S : Any> compute(field: Entry<*, *, S>, value: Expr<S>) {
        require()
        Iris.compute(field, value)
    }

    /**
     * Names a value that the result does not keep: `let name = value`. Later expressions of this
     * block use the value that this returns.
     */
    public fun <S : Any> let(name: String, value: Expr<S>): S {
        require()
        return Iris.let(name, value)
    }

    /**
     * Names a reader: `type name = reader`. The handles of the fields in it have paths that start
     * at the record that it reads.
     */
    public fun <K : ValueKind> defineType(name: String, reader: Reader<K>): Reader<K> {
        require()
        return Iris.defineType(name, reader)
    }

    /** Names a scalar reader: `type name = reader`. */
    public fun <K : ValueKind> defineType(name: String, reader: Scalar<K>): Scalar<K> {
        require()
        return Iris.defineType(name, reader)
    }

    /** Names the reader of a record: `type name = { ... }`. */
    public fun defineType(
        name: String,
        body: StatementScope.() -> Unit,
    ): Reader<ValueKind.Record> {
        require()
        return Iris.defineType(name, block(body))
    }

    /** Names a reader with a block: `type name = [n] line { ... }`. */
    public fun <S : Scope> defineType(
        name: String,
        opening: ReaderOpening<S>,
        body: S.() -> Unit,
    ): Reader<ValueKind.Record> {
        require()
        return Iris.defineType(name, opening.reader(body))
    }

    /** Names a reader of records with their index: `type name = [n as i] line { ... }`. */
    public fun defineType(
        name: String,
        opening: IndexedElements,
        body: StatementScope.(IntExpr) -> Unit,
    ): Reader<ValueKind.Record> {
        require()
        return Iris.defineType(name, opening.reader(body))
    }

    /**
     * Checks the input: `check condition "message"`.
     *
     * A condition compares with [lt], [le], [gt], [ge], [eq] and [ne], where Kotlin has `<` and
     * `==`, and combines with [and], [or], [allOf], [anyOf] and `!`, where Kotlin has `&&` and
     * `||`. It starts with an expression: a number on the left of a comparison goes through [lit].
     *
     * ```
     * check((n gt 0) and (size(xs) eq n), "wrong size")
     * ```
     */
    public fun check(condition: BoolOperand, message: String) {
        require()
        Iris.check(condition, message)
    }

    /** Checks the input, with errors at the value [at]: `check condition at value "message"`. */
    public fun checkAt(condition: BoolOperand, at: Expr<*>, message: String) {
        require()
        Iris.checkAt(condition, at, message)
    }

    /** Reads a token: `expect "token"`. */
    public fun expect(token: String) {
        require()
        Iris.expect(token)
    }

    /** Skips blank lines: `skip blank lines`. */
    public fun skipBlankLines() {
        require()
        Iris.skipBlankLines()
    }

    /** Reads one line that matches a pattern: `line "p cnf {n:int}"`. See [pattern]. */
    public fun readLine(template: String, vararg captures: Capture) {
        require()
        Iris.readLine(template, *captures)
    }

    /** Reads one line that matches a pattern. */
    public fun readLine(pattern: Pattern) {
        require()
        Iris.readLine(pattern)
    }

    /**
     * Reads one line with statements: `line { ... }`. Its fields are fields of the block around it.
     */
    public fun readLine(body: StatementScope.() -> Unit) {
        require()
        Iris.readLine(statements(body))
    }

    /** Reads one line of copies of a text, such as a rule of dashes: `line of "text"`. */
    public fun lineOf(text: String) {
        require()
        Iris.lineOf(text)
    }

    /**
     * Reads sections that come in any order, each of which begins with a label: `sections until end
     * { ... }`. With [skipOther] it skips the sections whose label no arm has. Their fields are
     * fields of the block around them.
     */
    public fun sections(end: Until, skipOther: Boolean = false, arms: SectionsScope.() -> Unit) {
        require()
        val body = Runnable { SectionsScope().arms() }
        if (skipOther) Iris.sections(end, Iris.skipOther(), body) else Iris.sections(end, body)
    }
}

/** The top level of a reader spec: its settings, and the statements of a block. */
@TrackCaller
@Suppress("TooManyFunctions") // One function for each setting.
public class SpecScope internal constructor() : StatementScope() {
    /** Names the format: `format "name"`. */
    public fun format(name: String) {
        require()
        Iris.format(name)
    }

    /** Skips comments, which begin with one of [prefixes]: `comment "#"`. */
    public fun comment(vararg prefixes: String) {
        require()
        Iris.comment(*prefixes)
    }

    /** Ends the input at a line: `stop "EOF"`. */
    public fun stop(line: String) {
        require()
        Iris.stop(line)
    }

    /** Skips blank lines everywhere: `ignore blank lines`. */
    public fun ignoreBlankLines() {
        require()
        Iris.ignoreBlankLines()
    }

    /** Reads [characters] as spaces: `separators ",;"`. */
    public fun separators(characters: String) {
        require()
        Iris.separators(characters)
    }

    /** Declares a parameter: `param name: reader`, with a default if [reader] has one. */
    public fun param(parameter: IntParam, reader: ScalarPayload<ValueKind.Int>) {
        require()
        Iris.param(parameter, reader)
    }

    /** Declares a parameter that is an integer of any size. */
    public fun param(parameter: BigIntParam, reader: ScalarPayload<ValueKind.BigInt>) {
        require()
        Iris.param(parameter, reader)
    }

    /** Declares a float parameter. */
    public fun param(parameter: FloatParam, reader: ScalarPayload<ValueKind.Float>) {
        require()
        Iris.param(parameter, reader)
    }

    /** Declares a string parameter. */
    public fun param(parameter: StringParam, reader: ScalarPayload<ValueKind.Text>) {
        require()
        Iris.param(parameter, reader)
    }

    /**
     * Reads the instances of a file: `instances count key field { ... }`. Without a [count] they go
     * on to the end of the input. The [key] is a field of the instance that selects it.
     */
    public fun instances(
        count: IntOperand? = null,
        key: Expr<*>? = null,
        body: StatementScope.() -> Unit,
    ) {
        require()
        Iris.instances(count, key?.let { Iris.key(it) }, statements(body))
    }
}

/** The arms of [StatementScope.sections]. */
@TrackCaller
@Suppress("TooManyFunctions") // One overload for each form of arm.
public class SectionsScope internal constructor() : Scope() {
    /**
     * Reads the section with a label into a field: `field: "LABEL" payload`. A section occurs once,
     * unless [occurs] is [optional], [many] or [requiredWhen].
     */
    public fun <K : ValueKind> arm(
        field: Entry<K, *, *>,
        label: String,
        payload: Payload<out K>,
        occurs: Occurs? = null,
    ) {
        arm(field, Iris.labels(label), payload, occurs)
    }

    /** Reads the section with one of [labels] into a field. */
    public fun <K : ValueKind> arm(
        field: Entry<K, *, *>,
        labels: Labels,
        payload: Payload<out K>,
        occurs: Occurs? = null,
    ) {
        require()
        if (occurs == null) Iris.arm(field, labels, payload)
        else Iris.arm(field, labels, occurs, payload)
    }

    /** Reads the section with a label as a record: `field: "LABEL" { ... }`. */
    public fun arm(
        field: Entry<in ValueKind.Record, *, *>,
        label: String,
        occurs: Occurs? = null,
        body: StatementScope.() -> Unit,
    ) {
        arm(field, Iris.labels(label), block(body), occurs)
    }

    /** Reads the section with one of [labels] as a record. */
    public fun arm(
        field: Entry<in ValueKind.Record, *, *>,
        labels: Labels,
        occurs: Occurs? = null,
        body: StatementScope.() -> Unit,
    ) {
        arm(field, labels, block(body), occurs)
    }

    /** Reads the section with a label with the block that [opening] takes. */
    public fun <S : Scope> arm(
        field: Entry<in ValueKind.Record, *, *>,
        label: String,
        opening: ArmOpening<S>,
        occurs: Occurs? = null,
        body: S.() -> Unit,
    ) {
        arm(field, Iris.labels(label), opening.payload(body), occurs)
    }

    /** Reads the section with one of [labels] with the block that [opening] takes. */
    public fun <S : Scope> arm(
        field: Entry<in ValueKind.Record, *, *>,
        labels: Labels,
        opening: ArmOpening<S>,
        occurs: Occurs? = null,
        body: S.() -> Unit,
    ) {
        arm(field, labels, opening.payload(body), occurs)
    }

    /**
     * Reads the records on the line of a label with their index: `field: "LABEL" [n as i] { ... }`.
     */
    public fun arm(
        field: Entry<in ValueKind.Record, *, *>,
        label: String,
        opening: IndexedElements,
        occurs: Occurs? = null,
        body: StatementScope.(IntExpr) -> Unit,
    ) {
        arm(field, Iris.labels(label), opening.reader(body), occurs)
    }

    /** Reads the records on the line of one of [labels] with their index. */
    public fun arm(
        field: Entry<in ValueKind.Record, *, *>,
        labels: Labels,
        opening: IndexedElements,
        occurs: Occurs? = null,
        body: StatementScope.(IntExpr) -> Unit,
    ) {
        arm(field, labels, opening.reader(body), occurs)
    }

    /** Reads the lines after a label into a field: `field: after "LABEL" reader`. */
    public fun <K : ValueKind> arm(
        field: Entry<K, *, *>,
        labels: AfterLabels,
        reader: Reader<out K>,
        occurs: Occurs? = null,
    ) {
        require()
        if (occurs == null) Iris.arm(field, labels, reader)
        else Iris.arm(field, labels, occurs, reader)
    }

    /** Reads the lines after a label as a record: `field: after "LABEL" { ... }`. */
    public fun arm(
        field: Entry<in ValueKind.Record, *, *>,
        labels: AfterLabels,
        occurs: Occurs? = null,
        body: StatementScope.() -> Unit,
    ) {
        arm(field, labels, block(body), occurs)
    }

    /** Reads the lines after a label with the block that [opening] takes. */
    public fun <S : Scope> arm(
        field: Entry<in ValueKind.Record, *, *>,
        labels: AfterLabels,
        opening: ReaderOpening<S>,
        occurs: Occurs? = null,
        body: S.() -> Unit,
    ) {
        arm(field, labels, opening.reader(body), occurs)
    }

    /**
     * Reads the records after a label with their index: `field: after "LABEL" [n as i] { ... }`.
     */
    public fun arm(
        field: Entry<in ValueKind.Record, *, *>,
        labels: AfterLabels,
        opening: IndexedElements,
        occurs: Occurs? = null,
        body: StatementScope.(IntExpr) -> Unit,
    ) {
        arm(field, labels, opening.reader(body), occurs)
    }

    /**
     * Reads the section with a label and does not keep it: `_: "LABEL" payload`. The handles of the
     * fields in it have paths that start at the record that it reads.
     */
    public fun discardArm(label: String, payload: Payload<*>, occurs: Occurs? = null) {
        discardArm(Iris.labels(label), payload, occurs)
    }

    /** Reads the section with one of [labels] and does not keep it. */
    public fun discardArm(labels: Labels, payload: Payload<*>, occurs: Occurs? = null) {
        require()
        if (occurs == null) Iris.discardArm(labels, payload)
        else Iris.discardArm(labels, occurs, payload)
    }

    /** Reads the section with a label as a record and does not keep it. */
    public fun discardArm(
        label: String,
        occurs: Occurs? = null,
        body: StatementScope.() -> Unit,
    ) {
        discardArm(Iris.labels(label), block(body), occurs)
    }

    /** Reads the section with one of [labels] as a record and does not keep it. */
    public fun discardArm(
        labels: Labels,
        occurs: Occurs? = null,
        body: StatementScope.() -> Unit,
    ) {
        discardArm(labels, block(body), occurs)
    }

    /** Reads the section with a label, with a block, and does not keep it. */
    public fun <S : Scope> discardArm(
        label: String,
        opening: ArmOpening<S>,
        occurs: Occurs? = null,
        body: S.() -> Unit,
    ) {
        discardArm(Iris.labels(label), opening.payload(body), occurs)
    }

    /** Reads the section with one of [labels], with a block, and does not keep it. */
    public fun <S : Scope> discardArm(
        labels: Labels,
        opening: ArmOpening<S>,
        occurs: Occurs? = null,
        body: S.() -> Unit,
    ) {
        discardArm(labels, opening.payload(body), occurs)
    }

    /** Reads the records on the line of a label with their index and does not keep them. */
    public fun discardArm(
        label: String,
        opening: IndexedElements,
        occurs: Occurs? = null,
        body: StatementScope.(IntExpr) -> Unit,
    ) {
        discardArm(Iris.labels(label), opening.reader(body), occurs)
    }

    /** Reads the records on the line of one of [labels] with their index and does not keep them. */
    public fun discardArm(
        labels: Labels,
        opening: IndexedElements,
        occurs: Occurs? = null,
        body: StatementScope.(IntExpr) -> Unit,
    ) {
        discardArm(labels, opening.reader(body), occurs)
    }

    /** Reads the lines after a label and does not keep them: `_: after "LABEL" reader`. */
    public fun discardArm(labels: AfterLabels, reader: Reader<*>, occurs: Occurs? = null) {
        require()
        if (occurs == null) Iris.discardArm(labels, reader)
        else Iris.discardArm(labels, occurs, reader)
    }

    /** Reads the lines after a label as a record and does not keep it. */
    public fun discardArm(
        labels: AfterLabels,
        occurs: Occurs? = null,
        body: StatementScope.() -> Unit,
    ) {
        discardArm(labels, block(body), occurs)
    }

    /** Reads the lines after a label, with a block, and does not keep them. */
    public fun <S : Scope> discardArm(
        labels: AfterLabels,
        opening: ReaderOpening<S>,
        occurs: Occurs? = null,
        body: S.() -> Unit,
    ) {
        discardArm(labels, opening.reader(body), occurs)
    }

    /** Reads the records after a label with their index and does not keep them. */
    public fun discardArm(
        labels: AfterLabels,
        opening: IndexedElements,
        occurs: Occurs? = null,
        body: StatementScope.(IntExpr) -> Unit,
    ) {
        discardArm(labels, opening.reader(body), occurs)
    }
}

/** The branches of [choice]. */
@TrackCaller
public class ChoiceScope internal constructor() : Scope() {
    /** Takes this branch if the next token is [token]: `"token" => tag { ... }`. */
    public fun whenToken(token: String, tag: String, body: StatementScope.() -> Unit) {
        require()
        Iris.`when`(token, tag, statements(body))
    }

    /** Takes this branch if the next token matches a pattern. */
    public fun whenToken(token: Pattern, tag: String, body: StatementScope.() -> Unit) {
        require()
        Iris.`when`(token, tag, statements(body))
    }

    /** Takes this branch if the next line is [line]: `line "text" => tag { ... }`. */
    public fun whenLine(line: String, tag: String, body: StatementScope.() -> Unit) {
        require()
        Iris.whenLine(line, tag, statements(body))
    }

    /** Takes this branch if the next line matches a pattern. */
    public fun whenLine(line: Pattern, tag: String, body: StatementScope.() -> Unit) {
        require()
        Iris.whenLine(line, tag, statements(body))
    }

    /** Takes this branch if no other fits: `otherwise => tag { ... }`. */
    public fun otherwise(tag: String, body: StatementScope.() -> Unit) {
        require()
        Iris.otherwise(tag, statements(body))
    }
}

/** The statements of [body] in the block that is open when they run. */
internal fun statements(body: StatementScope.() -> Unit): Runnable = Runnable {
    StatementScope().body()
}
