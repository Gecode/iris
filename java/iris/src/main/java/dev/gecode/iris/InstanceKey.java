package dev.gecode.iris;

import java.util.Objects;

/**
 * The key of an instance: the value of the path after {@code key} in the reader spec's {@code
 * instances} statement, an int or a string.
 *
 * <p>Keys are equal if their types and values are, so the string {@code "2"} is not the int 2. A
 * key's text is that of its value, without quotes.
 */
public sealed interface InstanceKey {
  /**
   * The key of an instance with an int key.
   *
   * @param value the key, an exact decimal in units of its last place
   */
  record IntKey(long value) implements InstanceKey {
    @Override
    public String toString() {
      return Long.toString(value);
    }
  }

  /**
   * The key of an instance with a string key.
   *
   * @param value the key
   */
  record StringKey(String value) implements InstanceKey {
    /** Requires a key. */
    public StringKey {
      Objects.requireNonNull(value);
    }

    @Override
    public String toString() {
      return value;
    }
  }
}
