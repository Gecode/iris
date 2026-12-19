package dev.gecode.iris

import com.intellij.execution.ExecutionException
import com.intellij.execution.configurations.GeneralCommandLine
import com.intellij.execution.process.CapturingProcessHandler
import com.intellij.openapi.application.ApplicationManager
import org.jetbrains.annotations.TestOnly
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/** The language version this plugin highlights, and that its server must read. */
internal const val IRIS_LANGUAGE = "1.0"

/** The language versions listed by `iris --version`, as in `iris 0.1.0 (languages: 1.0)`; empty without a list. */
internal fun irisLanguages(versionOutput: String): List<String> =
    Regex("\\(languages: ([^)\\r\\n]+)\\)").find(versionOutput)?.groupValues?.get(1)
        ?.split(',')?.map { it.trim() }?.filter { it.isNotEmpty() }
        ?: emptyList()

internal fun listsIrisLanguage(versionOutput: String?): Boolean =
    versionOutput != null && IRIS_LANGUAGE in irisLanguages(versionOutput)

/**
 * Runs `iris --version` once per executable file and remembers the answer until the file changes.
 * An answer is the trimmed first line, or the empty string when the process fails, times out or
 * exits nonzero.
 *
 * Running the process blocks, so code under a read action, such as `fileOpened`, only reads the
 * remembered answer through [cached] and asks for a missing one through [probeLater].
 */
internal object IrisServerVersion {
    private data class Key(val path: String, val modified: Long, val length: Long)

    private val answers = ConcurrentHashMap<Key, String>()
    private val waiting = ConcurrentHashMap<Key, MutableList<() -> Unit>>()
    private const val FAILED = ""

    /** The remembered answer for the executable as it is now, without running it; null until probed. */
    fun cached(executable: String): String? = answers[key(executable)]

    /** The answer, null for no usable one, probing if needed; blocks, so never call it under a read action. */
    fun of(executable: String): String? = answers.computeIfAbsent(key(executable)) { probe(it.path) }.takeIf { it != FAILED }

    /**
     * Probes the executable on a pooled thread and then calls [done] there. While a probe of the
     * file runs, further callers wait for it, and each [done] is called once after it.
     */
    fun probeLater(executable: String, done: () -> Unit) {
        val key = key(executable)
        var first = false
        waiting.compute(key) { _, callbacks ->
            (callbacks ?: mutableListOf<() -> Unit>().also { first = true }).apply { add(done) }
        }
        if (!first) return
        ApplicationManager.getApplication().executeOnPooledThread {
            try {
                answers.computeIfAbsent(key) { probe(it.path) }
            } catch (failure: Throwable) {
                // Without an answer a callback would only probe again; a later open tries afresh.
                waiting.remove(key)
                throw failure
            }
            waiting.remove(key)?.forEach { it() }
        }
    }

    /** Forgets failed probes, so that an explicit restart or new settings try those executables again. */
    fun forgetFailures() {
        answers.values.removeIf { it == FAILED }
    }

    private fun key(executable: String): Key {
        val file = File(executable)
        return Key(file.absolutePath, file.lastModified(), file.length())
    }

    private fun probe(executable: String): String {
        probes.incrementAndGet()
        lastProbeThread = Thread.currentThread()
        return try {
            val output = CapturingProcessHandler(GeneralCommandLine(executable, "--version")).runProcess(PROBE_MILLIS, true)
            if (output.isTimeout || output.exitCode != 0) FAILED else output.stdout.trim().lineSequence().firstOrNull() ?: FAILED
        } catch (_: ExecutionException) {
            FAILED
        }
    }

    private const val PROBE_MILLIS = 5_000

    @get:TestOnly
    internal val probes = AtomicInteger()

    @Volatile
    @get:TestOnly
    internal var lastProbeThread: Thread? = null
        private set

    @get:TestOnly
    internal val idle: Boolean get() = waiting.isEmpty()
}
