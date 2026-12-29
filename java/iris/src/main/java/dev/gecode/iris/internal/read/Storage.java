package dev.gecode.iris.internal.read;

import dev.gecode.iris.internal.prepare.Shape;
import java.math.BigInteger;

/**
 * The columns of one read's result: a column of values per scalar field path, a column of offsets
 * per array level, which starts with 0 and gains the end of each array as it is read, and the pools
 * of the read's strings and that of its big integers, which such values index.
 *
 * <p>A read fills its own storage and hands it over complete; nothing changes it afterwards, so
 * threads can share it. The records of a file's instances share the columns of its prefix.
 */
public final class Storage {
  private final Shape.RecordShape root;
  private final Column[] values;
  private final Column[] offsets;
  private final Pool<String> strings;
  private final Pool<BigInteger> bigs;

  Storage(
      Shape.RecordShape root,
      Column[] values,
      Column[] offsets,
      Pool<String> strings,
      Pool<BigInteger> bigs) {
    this.root = root;
    this.values = values;
    this.offsets = offsets;
    this.strings = strings;
    this.bigs = bigs;
  }

  /** Returns the shape of the result record, which is at row 0. */
  public Shape.RecordShape root() {
    return root;
  }

  /** Returns the value of {@code column} at {@code row}. */
  public long value(int column, int row) {
    return values[column].get(row);
  }

  /** Returns the string with pool index {@code index}. */
  public String string(long index) {
    return strings.get(index);
  }

  /** Returns the big integer with pool index {@code index}. */
  public BigInteger big(long index) {
    return bigs.get(index);
  }

  /** Returns entry {@code row} of offsets column {@code column}: where an array's rows start. */
  public int offset(int column, int row) {
    return (int) offsets[column].get(row);
  }
}
