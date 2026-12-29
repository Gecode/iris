package dev.gecode.iris.internal.read;

import java.util.List;

/**
 * The columns of one read's result: a column of values per scalar field path, a column of offsets
 * per array level, which starts with 0 and gains the end of each array as it is read, and the pool
 * of the read's strings, which string values index.
 *
 * <p>A read fills its own storage and hands it over complete; nothing changes it afterwards, so
 * threads can share it.
 */
public final class Storage {
  private final Column[] values;
  private final Column[] offsets;
  private final List<String> strings;

  Storage(Column[] values, Column[] offsets, List<String> strings) {
    this.values = values;
    this.offsets = offsets;
    this.strings = strings;
  }

  /** Returns the value of {@code column} at {@code row}. */
  public long value(int column, int row) {
    return values[column].get(row);
  }

  /** Returns the string with pool index {@code index}. */
  public String string(long index) {
    return strings.get((int) index);
  }

  /** Returns entry {@code row} of offsets column {@code column}: where an array's rows start. */
  public int offset(int column, int row) {
    return (int) offsets[column].get(row);
  }
}
