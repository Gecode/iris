package dev.gecode.iris;

import java.util.Objects;
import java.util.OptionalLong;

/**
 * What an operation on an input takes beyond the input itself: the values of parameters and the
 * most work it may do. Options are immutable.
 *
 * <p>A read without a maximum is not limited: an input of a few bytes can declare any number of
 * instances or elements that read nothing. A maximum bounds the whole operation, from the
 * parameters through the comments, the discarded instances and the final checks to each rendering
 * of the result with {@code toJson} or {@code toDzn}, which goes on from the work that the read
 * left. It never starts again, for example at an instance. An operation that needs more ends with a
 * {@link ResourceStopException} and no partial result. Preparing the reader spec and opening the
 * input are not counted.
 *
 * <p>The work of a read is counted in units:
 *
 * <ul>
 *   <li>one for each parameter, statement, reader, element, instance, section and input line, and
 *       for each node of an expression each time it is evaluated;
 *   <li>one for each byte of the input, so a maximum below the size of the input always stops, and
 *       again for a byte that a section label or a branch of a choice is compared with, or that is
 *       passed to count lines for an error or a rejected instance;
 *   <li>one for each value copied, summed or compared by a function over an array, and for each
 *       character of a string compared;
 *   <li>one for each column of values that an instance has, rejected and discarded ones included;
 *   <li>one for each 64 bits of a big integer added or compared, and <i>w</i>√<i>w</i> for the
 *       conversion of a big integer of <i>w</i> such words from or to decimal;
 *   <li>one for each value and field written, for each character of a string written, and for each
 *       element of an array that {@code toDzn} goes through to find the values of a column.
 * </ul>
 *
 * <p>The units follow this package's own implementation. They can change between versions, and
 * those of other Iris packages differ, so choose a maximum with a wide margin: ten million units
 * end within about a second.
 */
public final class ReadOptions {
  private static final ReadOptions NONE = new ReadOptions(Params.of(), OptionalLong.empty());

  private final Params params;
  private final OptionalLong maxWork;

  private ReadOptions(Params params, OptionalLong maxWork) {
    this.params = params;
    this.maxWork = maxWork;
  }

  /** {@return the options without parameters or a maximum} */
  public static ReadOptions of() {
    return NONE;
  }

  /**
   * Sets the parameters, in place of those set before.
   *
   * @param params the values of the parameters
   * @return these options with the change, which leaves this object as it is
   */
  public ReadOptions withParams(Params params) {
    return new ReadOptions(Objects.requireNonNull(params), maxWork);
  }

  /**
   * Sets the most work that the operation may do.
   *
   * @param units the number of units, at least 0
   * @return these options with the change, which leaves this object as it is
   * @throws IllegalArgumentException if {@code units} is negative
   */
  public ReadOptions withMaxWork(long units) {
    if (units < 0) {
      throw new IllegalArgumentException("a negative amount of work: " + units);
    }
    return new ReadOptions(params, OptionalLong.of(units));
  }

  /** {@return the values of the parameters} */
  public Params params() {
    return params;
  }

  /** {@return the most work that the operation may do, or empty if it is not limited} */
  public OptionalLong maxWork() {
    return maxWork;
  }
}
