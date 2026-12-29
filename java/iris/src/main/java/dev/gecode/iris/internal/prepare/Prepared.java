package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Region;
import dev.gecode.iris.internal.syntax.Text;
import java.math.BigInteger;
import java.util.List;
import java.util.Set;
import org.jspecify.annotations.Nullable;

/**
 * A reader spec ready to read inputs: its result shape, its plan and what a read needs.
 *
 * @param spec the reader spec, for the spans of input errors
 * @param shape the shape of the result record, whose fields are optional only where no check
 *     guarantees them
 * @param plan the plan of the root block
 * @param settings how the input is read
 * @param counts the numbers of columns, slots and depths of a read
 * @param spannedColumns which value columns keep the input span of each value, for the witnesses of
 *     checks
 * @param tracksStarts whether a read keeps where each record and array starts, for the witnesses of
 *     checks
 * @param literals the string literals of the reader spec, which start each read's string pool
 * @param bigLiterals the big integers of the reader spec, which start each read's pool of them; the
 *     first is zero
 * @param parameters the parameters in declaration order
 */
public record Prepared(
    Text spec,
    Shape.RecordShape shape,
    Plan.Block plan,
    Settings settings,
    Counts counts,
    Set<Integer> spannedColumns,
    boolean tracksStarts,
    List<String> literals,
    List<BigInteger> bigLiterals,
    List<Parameter> parameters) {
  /** Copies the collections. */
  public Prepared {
    spannedColumns = Set.copyOf(spannedColumns);
    literals = List.copyOf(literals);
    bigLiterals = List.copyOf(bigLiterals);
    parameters = List.copyOf(parameters);
  }

  /**
   * A parameter, whose value a read has in a slot before it opens the input.
   *
   * @param name its name
   * @param region the region of the declared name
   * @param reader the reader of its argument, whose range also bounds a default; it stores nothing
   * @param fallback the value without an argument, or null if the parameter needs one
   * @param slot the slot of the value
   */
  public record Parameter(
      String name, Region region, Plan.Scalar reader, Plan.@Nullable Expr fallback, int slot) {}

  /** {@return the statement {@code instances} that ends the reader spec, or null} */
  public Plan.@Nullable Instances instances() {
    List<Plan.Action> actions = plan.actions();
    return !actions.isEmpty() && actions.getLast() instanceof Plan.Instances instances
        ? instances
        : null;
  }

  /**
   * The numbers of columns, slots, depths and counters that a read allocates.
   *
   * @param values the number of value columns
   * @param offsets the number of offset columns
   * @param starts the number of start columns
   * @param slots the number of slots
   * @param depths the number of block depths
   * @param payloads the number of section arms that count their own rows
   */
  public record Counts(int values, int offsets, int starts, int slots, int depths, int payloads) {}
}
