package dev.gecode.iris.internal.read;

import dev.gecode.iris.InstanceKey;
import dev.gecode.iris.IrisError;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;

/** Receives the instances of a file in order, and keeps what an operation needs of each. */
@FunctionalInterface
public interface InstanceSink {
  /**
   * Receives a complete instance. An error later in the file still fails the operation.
   *
   * @param index its zero-based index
   * @param key its key, or null if it has none
   * @param rejection the first check that it failed, or null
   * @param record gives its record, at most once and only during the call
   */
  void accept(
      long index,
      @Nullable InstanceKey key,
      @Nullable IrisError rejection,
      Supplier<Storage> record);
}
