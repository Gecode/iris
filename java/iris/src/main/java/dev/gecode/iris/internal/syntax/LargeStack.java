package dev.gecode.iris.internal.syntax;

import java.util.concurrent.CancellationException;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;

/**
 * Runs recursive work on a stack of known size.
 *
 * <p>The parser, preparation and reading recurse as deep as a reader spec nests its blocks, arrays
 * and expressions, so the stack of the caller cannot be relied on. The parser stops a reader spec
 * that nests more than {@code Parser.MAX_NESTING} deep, a resource stop reported as an {@link
 * IllegalStateException}, and this stack holds every reader spec within that. A JVM may ignore the
 * requested size; an overflow is then reported in the same way.
 *
 * <p>At most {@link #THREAD_LIMIT} threads run the work, one per available processor. The work
 * computes on bytes already in memory and never blocks, so more threads than processors would add
 * no throughput, only stacks of 4 MiB each. Calls beyond the limit wait in line for a thread.
 *
 * <p>A caller that is interrupted before or while it waits stops and throws {@link
 * CancellationException} with its interrupt status set, even if the work would have ended at once.
 * The work is then interrupted too, and stops at its next {@link #stopIfInterrupted} check. The
 * lexer and parser check once per token, preparation once per statement and reader, and reading
 * once per action, array element and input line.
 */
public final class LargeStack {
  static final int THREAD_LIMIT = Runtime.getRuntime().availableProcessors();

  private static final long SIZE = 4L * 1024 * 1024;

  /**
   * Keeps threads between calls, as starting one takes longer than a small read. Idle threads end
   * soon, and being daemons they never keep a JVM alive.
   */
  private static final ThreadPoolExecutor THREADS = newThreads();

  private LargeStack() {}

  private static ThreadPoolExecutor newThreads() {
    var threads =
        new ThreadPoolExecutor(
            THREAD_LIMIT,
            THREAD_LIMIT,
            10,
            TimeUnit.SECONDS,
            new LinkedBlockingQueue<>(),
            Worker::new);
    threads.allowCoreThreadTimeOut(true);
    return threads;
  }

  /** A thread with a large stack. */
  private static final class Worker extends Thread {
    Worker(Runnable work) {
      super(null, work, "iris-large-stack", SIZE);
      setDaemon(true);
    }
  }

  /**
   * Returns the result of {@code work}, run on a large stack. Work that calls this again already
   * has one and runs on its own thread, so that it never waits for a thread it holds.
   *
   * @throws CancellationException if the caller is interrupted before the work ends, with the
   *     caller's interrupt status set
   */
  public static <T> T call(Supplier<T> work) {
    // A task that ends before the caller waits for it would hide an interrupt that came first.
    stopIfInterrupted();
    if (Thread.currentThread() instanceof Worker) {
      return work.get();
    }
    var task = new FutureTask<>(work::get);
    THREADS.execute(task);
    try {
      return task.get();
    } catch (InterruptedException e) {
      task.cancel(true);
      THREADS.remove(task);
      Thread.currentThread().interrupt();
      var cancellation = new CancellationException("interrupted while waiting for deep work");
      cancellation.initCause(e);
      throw cancellation;
    } catch (ExecutionException e) {
      throw rethrown(e.getCause());
    }
  }

  /**
   * Runs {@code work} as {@link #call(Supplier)} does.
   *
   * @throws CancellationException if the caller is interrupted before the work ends, with the
   *     caller's interrupt status set
   */
  public static void run(Runnable work) {
    call(() -> {
      work.run();
      return work;
    });
  }

  /**
   * Ends the work of the current thread if it is interrupted, as the work of an interrupted caller
   * is. Work that can run long calls this at least once per token, statement, reader, array
   * element, or input line. The interrupt status stays set.
   *
   * @throws CancellationException if the current thread is interrupted
   */
  public static void stopIfInterrupted() {
    if (Thread.currentThread().isInterrupted()) {
      throw new CancellationException("interrupted");
    }
  }

  /** Returns what to throw for {@code failure}, or throws it if it is an unchecked exception. */
  private static IllegalStateException rethrown(@Nullable Throwable failure) {
    if (failure instanceof RuntimeException exception) {
      throw exception;
    }
    if (failure instanceof StackOverflowError) {
      return new IllegalStateException("the JVM stack is too small for this work", failure);
    }
    if (failure instanceof Error error) {
      throw error;
    }
    return new IllegalStateException(failure);
  }
}
