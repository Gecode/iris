package dev.gecode.iris;

import dev.gecode.iris.internal.prepare.Plan;
import dev.gecode.iris.internal.prepare.Prepared;
import dev.gecode.iris.internal.read.InstanceSink;
import dev.gecode.iris.internal.read.Storage;
import java.util.List;
import java.util.Objects;
import java.util.function.Supplier;
import org.jspecify.annotations.Nullable;

/**
 * Finds the one instance of a file that a read returns, and keeps no other. The whole file is read
 * before the selection is resolved, and only then does a rejection of the instance count.
 */
final class Selection implements InstanceSink {
  private final @Nullable Selector selector;

  /** The number of instances so far, and of those that match the selector. */
  private long instances;

  private long matches;

  /** The record of the only match so far, or null if it is rejected. */
  private @Nullable Storage record;

  private @Nullable IrisError rejection;

  /**
   * Makes the selection of a read.
   *
   * @param selector the selector, or null for the only instance of the file
   */
  Selection(@Nullable Selector selector) {
    this.selector = selector;
  }

  /**
   * Requires that the key of {@code selector}, if it has one, has the type of the declared key.
   *
   * @throws IrisException if it has not
   */
  static void admit(Selector selector, Prepared prepared) {
    if (!(selector instanceof Selector.Key(InstanceKey key))) {
      return;
    }
    Plan.Instances instances = prepared.instances();
    if (instances == null || instances.key() == null) {
      throw failure(ErrorCode.E_CALL_SELECTOR, "the reader spec declares no instance key");
    }
    if (instances.hasIntKey() != key instanceof InstanceKey.IntKey) {
      throw failure(
          ErrorCode.E_CALL_SELECTOR,
          instances.hasIntKey()
              ? "the instance key is an int, not a string"
              : "the instance key is a string, not an int");
    }
  }

  @Override
  public void accept(
      long index,
      @Nullable InstanceKey key,
      @Nullable IrisError rejection,
      Supplier<Storage> record) {
    instances++;
    boolean selected =
        switch (selector) {
          case null -> true;
          case Selector.Index(long wanted) -> wanted == index;
          case Selector.Key(InstanceKey wanted) -> wanted.equals(key);
        };
    if (!selected) {
      return;
    }
    matches++;
    // A second match makes the selection ambiguous, whatever the first one is.
    this.rejection = matches == 1 ? rejection : null;
    this.record = matches == 1 && rejection == null ? record.get() : null;
  }

  /**
   * Returns the record of the selected instance.
   *
   * @throws IrisException if there is not exactly one, or a check rejected it
   */
  Storage result() {
    if (matches != 1) {
      throw failure(ErrorCode.E_CALL_SELECTION, problem());
    }
    if (rejection != null) {
      throw new IrisException(rejection);
    }
    return Objects.requireNonNull(record);
  }

  private String problem() {
    return switch (selector) {
      case null -> "the file has " + instances + " instances, so a read needs a selector";
      case Selector.Index(long index) -> "the file has no instance at index " + index;
      case Selector.Key(InstanceKey key) when matches == 0 ->
          "no instance has the key " + shown(key);
      case Selector.Key(InstanceKey key) ->
          matches + " instances have the key " + shown(key) + "; select one by index";
    };
  }

  private static String shown(InstanceKey key) {
    return switch (key) {
      case InstanceKey.IntKey(long value) -> Long.toString(value);
      case InstanceKey.StringKey(String value) -> {
        StringBuilder out = new StringBuilder();
        Json.string(out, value);
        yield out.toString();
      }
    };
  }

  private static IrisException failure(ErrorCode code, String message) {
    return new IrisException(new IrisError(code, message, null, null, null, null, List.of()));
  }
}
