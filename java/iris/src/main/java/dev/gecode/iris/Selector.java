package dev.gecode.iris;

import java.util.Objects;

/**
 * Which instance of a file a read returns: the one at a zero-based index, or the only one with a
 * key.
 *
 * <p>A key never selects by position. A read that selects by key needs a reader spec whose
 * instances have keys of that type; otherwise it fails with {@link ErrorCode#E_CALL_SELECTOR}
 * before it reads any input.
 */
public sealed interface Selector {
  /**
   * Selects the instance at a position in the file.
   *
   * @param index the zero-based index
   */
  record Index(long index) implements Selector {
    /**
     * Checks the index.
     *
     * @throws IllegalArgumentException if the index is negative
     */
    public Index {
      if (index < 0) {
        throw new IllegalArgumentException("negative index " + index);
      }
    }
  }

  /**
   * Selects the only instance with a key.
   *
   * @param key the key
   */
  record Key(InstanceKey key) implements Selector {
    /** Requires a key. */
    public Key {
      Objects.requireNonNull(key);
    }
  }

  /**
   * Returns the selector of the instance at {@code index}, counted from 0 in the order of the file.
   *
   * @param index the zero-based index
   * @return the selector
   * @throws IllegalArgumentException if the index is negative
   */
  static Selector index(long index) {
    return new Index(index);
  }

  /**
   * Returns the selector of the only instance whose key is the int {@code key}.
   *
   * @param key the key, not a position
   * @return the selector
   */
  static Selector key(long key) {
    return new Key(new InstanceKey.IntKey(key));
  }

  /**
   * Returns the selector of the only instance whose key is the string {@code key}.
   *
   * @param key the key
   * @return the selector
   */
  static Selector key(String key) {
    return new Key(new InstanceKey.StringKey(key));
  }
}
