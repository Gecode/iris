package dev.gecode.iris.internal.prepare;

import dev.gecode.iris.internal.syntax.Text;
import java.util.Set;

/**
 * A reader spec ready to read inputs: its result shape, its plan and the columns a read needs.
 *
 * @param spec the reader spec, for the spans of input errors
 * @param shape the shape of the result record
 * @param plan the plan of the root block
 * @param valueColumns the number of value columns
 * @param offsetColumns the number of offset columns
 * @param spannedColumns which value columns keep the input span of each value, for the witnesses of
 *     checks
 * @param depths the number of block depths
 */
public record Prepared(
    Text spec,
    Shape.RecordShape shape,
    Plan.Block plan,
    int valueColumns,
    int offsetColumns,
    Set<Integer> spannedColumns,
    int depths) {
  /** Copies the set. */
  public Prepared {
    spannedColumns = Set.copyOf(spannedColumns);
  }
}
