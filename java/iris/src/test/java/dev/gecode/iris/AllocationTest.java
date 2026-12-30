package dev.gecode.iris;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.lang.management.ManagementFactory;
import java.util.function.LongSupplier;
import org.junit.jupiter.api.Test;

/** Bounds on the bytes that reads and accesses allocate on the calling thread. */
class AllocationTest {
  private static final int COUNT = 10_000;

  private static final com.sun.management.ThreadMXBean THREADS =
      (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();

  /** Returns the bytes that {@code work} allocates, after one run that loads its classes. */
  private static long allocated(LongSupplier work) {
    long expected = work.getAsLong();
    long before = THREADS.getCurrentThreadAllocatedBytes();
    long result = work.getAsLong();
    long bytes = THREADS.getCurrentThreadAllocatedBytes() - before;
    assertEquals(expected, result);
    return bytes;
  }

  @Test
  void anElementAllocatesNoMoreThanItsValue() {
    Value.ArrayValue xs =
        Spec.parse("n: 0..\nxs: [n] int\n")
            .read(COUNT + "\n" + "123456789 ".repeat(COUNT))
            .root()
            .getArray("xs");
    long bytes =
        allocated(() -> {
          long sum = 0;
          for (int i = 0; i < xs.size(); i++) {
            sum += xs.getLong(i);
          }
          return sum;
        });
    // An IntValue takes 16 or 24 bytes. The text of an index would take 48 more.
    assertTrue(bytes < 40L * COUNT, () -> bytes + " bytes for " + COUNT + " elements");
  }

  @Test
  void aMismatchNamesTheElement() {
    Value.ArrayValue xs = Spec.parse("xs: [3] int\n").read("1 2 3").root().getArray("xs");
    IllegalStateException failure =
        assertThrows(IllegalStateException.class, () -> xs.getString(2));
    String message = String.valueOf(failure.getMessage());
    assertTrue(message.contains("[2]"), message);
  }
}
