package dev.gecode.iris.internal.syntax;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import dev.gecode.iris.Spec;
import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.prepare.Preparer;
import dev.gecode.iris.internal.read.Arguments;
import dev.gecode.iris.internal.read.Executor;
import dev.gecode.iris.internal.read.InstanceSink;
import dev.gecode.iris.internal.read.Work;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.OptionalLong;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.BooleanSupplier;
import java.util.function.Predicate;
import org.junit.jupiter.api.Test;

/**
 * The pool of large-stack threads: its bound, and what an interrupt of a waiting caller does.
 *
 * <p>The machines that run these tests can be heavily loaded, so the waits are generous. A test
 * that the work stops compares the time it takes to stop with the time the same work takes to end
 * without an interrupt, measured just before.
 */
class LargeStackTest {
  private static final Duration PATIENCE = Duration.ofMinutes(2);

  private static final Text SMALL_SPEC =
      new Text(
          "n: int\nrows: [n] {\n  x: int\n}\ncheck distinct(rows.x) \"repeated\"\n"
              .getBytes(StandardCharsets.US_ASCII),
          null);

  private static final InstanceSink NO_SINK = (index, key, rejection, record) -> {};

  private static final Text SMALL_INPUT =
      new Text("2\n1\n2\n".getBytes(StandardCharsets.US_ASCII), null);

  @Test
  void concurrentParsesUseAtMostTheBoundInThreads() throws Exception {
    String deep = "a: {\n".repeat(200) + "x: int\n" + "}\n".repeat(200);
    int callerCount = 2 * LargeStack.THREAD_LIMIT + 2;
    var start = new CountDownLatch(1);
    var mostThreads = new AtomicInteger();
    var callersDone = new AtomicBoolean();
    var sampler =
        Thread.ofPlatform()
            .daemon()
            .start(() -> {
              while (!callersDone.get()) {
                mostThreads.accumulateAndGet(largeStackThreads().size(), Math::max);
                Thread.onSpinWait();
              }
            });
    List<CompletableFuture<Void>> callers = new ArrayList<>();
    for (int k = 0; k < callerCount; k++) {
      callers.add(
          CompletableFuture.runAsync(
              () -> {
                awaitUninterruptibly(start);
                for (int parse = 0; parse < 20; parse++) {
                  Spec.parse(deep);
                }
              },
              runnable -> Thread.ofPlatform().daemon().start(runnable)));
    }
    start.countDown();
    CompletableFuture.allOf(callers.toArray(CompletableFuture[]::new))
        .get(PATIENCE.toSeconds(), TimeUnit.SECONDS);
    callersDone.set(true);
    sampler.join();
    // Threads stay idle in the pool for a while after their work, so a pool that made more than the
    // bound still shows them here.
    int threads = Math.max(mostThreads.get(), largeStackThreads().size());
    assertTrue(
        threads <= LargeStack.THREAD_LIMIT,
        threads + " large-stack threads for a bound of " + LargeStack.THREAD_LIMIT);
  }

  @Test
  void anInterruptedCallerStopsItsReadAndStaysInterrupted() throws Exception {
    // The read checks once per element, so that it runs long after it is seen to start.
    Spec spec = Spec.parse("n: int\nxs: [n] int\n");
    int count = 12_000_000;
    byte[] input = (count + " 1".repeat(count)).getBytes(StandardCharsets.US_ASCII);
    assertInterruptStopsWork(
        () -> spec.read(input), name -> name.startsWith("dev.gecode.iris.internal.read."));
  }

  @Test
  void anInterruptAfterLexingStopsThePreparation() throws Exception {
    int count = 1_000_000;
    var source = new StringBuilder();
    for (int k = 0; k < count; k++) {
      source.append("a").append(k).append(": int\n");
    }
    String text = source.toString();
    assertInterruptStopsWork(
        () -> Spec.parse(text),
        name -> name.equals(Parser.class.getName()) || name.equals(Preparer.class.getName()));
  }

  @Test
  void anAlreadyInterruptedCallerIsAlwaysCancelled() {
    // Work this small often ends before its caller waits for it, which must not hide the interrupt.
    for (int call = 0; call < 100_000; call++) {
      Thread.currentThread().interrupt();
      try {
        Spec.parse("");
        throw new AssertionError("call " + call + " ended without an exception");
      } catch (CancellationException expected) {
        assertTrue(Thread.interrupted(), "call " + call + " cleared the interrupt status");
      }
    }
  }

  @Test
  void anInterruptedWorkerIsCancelledInANestedCall() {
    boolean cancelled =
        LargeStack.call(() -> {
          Thread.currentThread().interrupt();
          try {
            LargeStack.call(() -> "ended");
            return false;
          } catch (CancellationException expected) {
            return Thread.interrupted();
          }
        });
    assertTrue(cancelled, "the nested call ended, or cleared the interrupt status");
  }

  @Test
  void theParserStopsOnAnInterrupt() {
    assertStopsOnAnInterrupt(() -> Parser.parse(SMALL_SPEC));
  }

  @Test
  void preparationStopsOnAnInterrupt() {
    Ast.Program program = Parser.parse(SMALL_SPEC);
    assertStopsOnAnInterrupt(() -> Preparer.prepare(SMALL_SPEC, program, List.of()));
  }

  @Test
  void readingStopsOnAnInterrupt() {
    Prepared prepared = Preparer.prepare(SMALL_SPEC, Parser.parse(SMALL_SPEC), List.of());
    Arguments none = Executor.admit(prepared, Map.of(), new Work(OptionalLong.empty()));
    Runnable read =
        () -> Executor.run(prepared, SMALL_INPUT, none, new Work(OptionalLong.empty()), NO_SINK);
    read.run();
    assertStopsOnAnInterrupt(read);
  }

  @Test
  void workThatChecksForInterruptsEndsWhenItsCallerIsInterrupted() throws Exception {
    var workEnded = new CountDownLatch(1);
    var started = new CountDownLatch(1);
    var failure = new CompletableFuture<Throwable>();
    var caller =
        Thread.ofPlatform()
            .daemon()
            .start(() -> {
              try {
                LargeStack.call(() -> {
                  started.countDown();
                  try {
                    while (true) {
                      LargeStack.stopIfInterrupted();
                      Thread.onSpinWait();
                    }
                  } finally {
                    workEnded.countDown();
                  }
                });
              } catch (Throwable thrown) {
                failure.complete(thrown);
              }
            });
    assertTrue(started.await(PATIENCE.toSeconds(), TimeUnit.SECONDS));

    caller.interrupt();

    assertInstanceOf(
        CancellationException.class, failure.get(PATIENCE.toSeconds(), TimeUnit.SECONDS));
    assertTrue(workEnded.await(PATIENCE.toSeconds(), TimeUnit.SECONDS), "the work never ended");
  }

  @Test
  void aNestedCallRunsOnItsCallersThread() {
    List<Thread> threads =
        LargeStack.call(
            () -> List.of(Thread.currentThread(), LargeStack.call(Thread::currentThread)));
    assertEquals(threads.getFirst(), threads.getLast());
  }

  /** Runs {@code pass} on the current thread with its interrupt status set, which it must keep. */
  private static void assertStopsOnAnInterrupt(Runnable pass) {
    Thread.currentThread().interrupt();
    try {
      assertThrows(CancellationException.class, pass::run);
    } finally {
      assertTrue(Thread.interrupted(), "the interrupt status was cleared");
    }
  }

  /**
   * Interrupts a caller of {@code work} once a large-stack thread runs code of a class that {@code
   * phase} accepts, and requires the caller to be cancelled with its interrupt status kept, and the
   * thread to stop in a quarter of the time that the whole work takes without an interrupt.
   */
  private static void assertInterruptStopsWork(Runnable work, Predicate<String> phase)
      throws Exception {
    long start = System.nanoTime();
    work.run();
    Duration uninterrupted = Duration.ofNanos(System.nanoTime() - start);

    var failure = new CompletableFuture<Throwable>();
    var stillInterrupted = new AtomicBoolean();
    var caller =
        Thread.ofPlatform()
            .daemon()
            .start(() -> {
              try {
                work.run();
                failure.complete(new AssertionError("the work ended without an exception"));
              } catch (Throwable thrown) {
                failure.complete(thrown);
              }
              stillInterrupted.set(Thread.currentThread().isInterrupted());
            });
    Thread worker = awaitWorkerIn(phase);

    long interrupted = System.nanoTime();
    caller.interrupt();

    assertInstanceOf(
        CancellationException.class, failure.get(PATIENCE.toSeconds(), TimeUnit.SECONDS));
    caller.join(PATIENCE);
    assertTrue(stillInterrupted.get(), "the caller's interrupt status was cleared");
    awaitCondition(() -> !runsIris(worker), "the work to stop on its large-stack thread");
    Duration stopping = Duration.ofNanos(System.nanoTime() - interrupted);
    assertTrue(
        stopping.compareTo(uninterrupted.dividedBy(4)) < 0,
        "the work took "
            + stopping.toMillis()
            + " ms to stop, but only "
            + uninterrupted.toMillis()
            + " ms to end without an interrupt");
  }

  /** Waits for a large-stack thread to run code of a class that {@code phase} accepts. */
  private static Thread awaitWorkerIn(Predicate<String> phase) throws InterruptedException {
    long deadline = System.nanoTime() + PATIENCE.toNanos();
    while (true) {
      for (Thread thread : largeStackThreads()) {
        if (Arrays.stream(thread.getStackTrace())
            .anyMatch(frame -> phase.test(frame.getClassName()))) {
          return thread;
        }
      }
      if (System.nanoTime() > deadline) {
        throw new AssertionError("timed out waiting for the work to start on a large-stack thread");
      }
      Thread.sleep(1);
    }
  }

  /** Returns whether {@code thread} runs code of the library other than its pool of threads. */
  private static boolean runsIris(Thread thread) {
    return Arrays.stream(thread.getStackTrace())
        .map(StackTraceElement::getClassName)
        .anyMatch(name ->
            name.startsWith("dev.gecode.iris.") && !name.startsWith(LargeStack.class.getName()));
  }

  private static List<Thread> largeStackThreads() {
    return Thread.getAllStackTraces().keySet().stream()
        .filter(thread -> thread.getName().equals("iris-large-stack"))
        .toList();
  }

  private static void awaitCondition(BooleanSupplier condition, String what)
      throws InterruptedException {
    long deadline = System.nanoTime() + PATIENCE.toNanos();
    while (!condition.getAsBoolean()) {
      if (System.nanoTime() > deadline) {
        throw new AssertionError("timed out waiting for " + what);
      }
      Thread.sleep(1);
    }
  }

  private static void awaitUninterruptibly(CountDownLatch latch) {
    while (true) {
      try {
        latch.await();
        return;
      } catch (InterruptedException e) {
        // The test never interrupts the callers.
      }
    }
  }
}
