package client.kotlin

import client.kotlin.views.Suite
import dev.gecode.iris.ErrorCode
import dev.gecode.iris.InstanceKey
import dev.gecode.iris.IrisError
import dev.gecode.iris.ReadOptions
import dev.gecode.iris.ResourceStopException
import dev.gecode.iris.Schema
import dev.gecode.iris.Selector
import dev.gecode.iris.Span
import dev.gecode.iris.kotlin.component1
import dev.gecode.iris.kotlin.component2
import dev.gecode.iris.kotlin.component3
import dev.gecode.iris.kotlin.get
import dev.gecode.iris.kotlin.getValue
import dev.gecode.iris.kotlin.project
import dev.gecode.iris.kotlin.toLongArray

/** Whole files: an instance by its key or its index, every instance, and the catalog. */
class Suites(private val files: Files) {
    private val spec = files.spec("suite.iris")
    private val file = files.path("suite.txt")

    fun check() {
        selection()
        rejection()
        catalog()
        all()
        onlyInstance()
    }

    private fun selection() {
        equal(true, spec.keySchema() is Schema.StringSchema, "the schema of the key")
        val byKey = spec.read(file, Selector.key("ft03"))
        val name: String by byKey
        val count: Int by byKey
        equal("ft03", name, "the key of the instance")
        equal(name, byKey[Suite.name], "the key through its handle")
        equal(3, count, "the prefix that each instance repeats")
        equal(byKey.toJson(), spec.read(file, Selector.index(2)).toJson(), "the same by its index")
        sameByName(byKey, SUITE)

        // A key is never a position, and an int is no key of a string path.
        failure(ErrorCode.E_CALL_SELECTION) { spec.read(file, Selector.key("2")) }
        failure(ErrorCode.E_CALL_SELECTOR) { spec.read(file, Selector.key(2)) }
        failure(ErrorCode.E_CALL_SELECTION) { spec.read(file, Selector.index(3)) }
        failure(ErrorCode.E_CALL_SELECTION) { spec.read(file) }
        thrown<IllegalArgumentException> { Selector.index(-1) }
    }

    /** The rejected instance fails with its index, its path and both of its places. */
    private fun rejection() {
        located(failure(ErrorCode.E_CHECK_FAILED) { spec.read(file, Selector.key("ft02")) })
        located(failure(ErrorCode.E_CHECK_FAILED) { spec.readAll(file) })
    }

    private fun located(error: IrisError) {
        equal(1L, error.instance, "the index of the instance")
        equal("jobs[0].steps[1].machine", path(error), "its path")
        equal(Span(file.toString(), 34, 35, 6, 7), error.inputSpan, "its place in the input")
        equal("suite.iris", error.specSpan?.origin, "the reader spec of the check")
        equal(11L, error.specSpan?.line, "its line in the reader spec")
    }

    private fun catalog() {
        val catalog = spec.catalog(file)
        val lines = catalog.map { (index, key, rejection) ->
            val name =
                when (key) {
                    is InstanceKey.StringKey -> key.value
                    is InstanceKey.IntKey -> "${key.value}"
                    null -> "no key"
                }
            "$index $name ${rejection?.code ?: "valid"}"
        }
        equal(listOf("0 ft01 valid", "1 ft02 E-CHECK-FAILED", "2 ft03 valid"), lines, "the entries")
        located(checkNotNull(catalog[1].rejection))
        thrown<ResourceStopException> { spec.catalog(file, ReadOptions.of().withMaxWork(1)) }
    }

    private fun all() {
        val valid = files.text("suite.txt").replace("2 0 2 0 3", "2 0 2 1 3")
        val instances = spec.readAll(valid, "valid.txt")
        equal(3, instances.size(), "every instance")
        equal(listOf("ft01", "ft02", "ft03"), instances.map { it[Suite.name] }, "their names")
        instances.forEach { sameByName(it, SUITE) }
        val durations = instances[1]["jobs"].project("steps", "duration")
        equal(longArrayOf(2, 3), durations[0].toLongArray(), "the durations of an instance")
        equal(3L, spec.catalog(valid, "valid.txt").count { it.rejection == null }.toLong(), "valid")
    }

    /** A file whose spec has no `instances` is one instance, at index 0. */
    private fun onlyInstance() {
        val single = files.spec("jobshop.iris")
        val jobs = files.path("jobs.txt")
        val instances = single.readAll(jobs)
        equal(1, instances.size(), "the only instance")
        equal(
            instances[0].toJson(),
            single.read(jobs, Selector.index(0)).toJson(),
            "the only instance by its index",
        )
        val (index, key, rejection) = single.catalog(jobs).single()
        equal(listOf(0L, null, null), listOf(index, key, rejection), "its entry in the catalog")
        equal(null, single.keySchema(), "a spec without a key")
        failure(ErrorCode.E_CALL_SELECTOR) { single.read(jobs, Selector.key("ft01")) }
    }
}
