package dev.gecode.iris.internal.read;

/**
 * The columns of one read's result: a column of values per scalar field path, and a column of
 * offsets per array level, which starts with 0 and gains the end of each array as it is read.
 *
 * <p>A read fills its own storage and hands it over complete; nothing changes it afterwards, so
 * threads can share it.
 */
public final class Storage {
  private final Column[] values;
  private final Column[] offsets;

  Storage(Column[] values, Column[] offsets) {
    this.values = values;
    this.offsets = offsets;
  }

  /** Returns the value of {@code column} at {@code row}. */
  public long value(int column, int row) {
    return values[column].get(row);
  }

  /** Returns entry {@code row} of offsets column {@code column}: where an array's rows start. */
  public int offset(int column, int row) {
    return (int) offsets[column].get(row);
  }
}
