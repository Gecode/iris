package dev.gecode.iris.build;

import dev.gecode.iris.build.Token.Level;
import java.util.List;

/**
 * A reader of a matrix, {@code matrix[rows, columns] cell}, whose rows may break anywhere unless a
 * layout says otherwise.
 *
 * @param <K> the kind of the matrix
 */
public final class MatrixReader<K extends ValueKind> extends Reader<K> {
  MatrixReader(Body body) {
    super(body);
  }

  /** {@return the matrix with one line for each row, {@code strict}} */
  public MatrixReader<K> strict() {
    return suffixed(" strict");
  }

  /** {@return the matrix with each row starting on a line of its own, {@code wrapped}} */
  public MatrixReader<K> wrapped() {
    return suffixed(" wrapped");
  }

  /**
   * {@return the matrix packed as a field that {@link Iris#layouts} read says, {@code layout path}}
   *
   * @param layout the field
   */
  public MatrixReader<K> layout(StringOperand layout) {
    List<Op> ops = Terms.ops(layout);
    return new MatrixReader<>((block, place, site) -> {
      body.write(block, place, site);
      block.text(" layout ");
      block.expression(ops, Level.ATOM, site);
    });
  }

  private MatrixReader<K> suffixed(String suffix) {
    return new MatrixReader<>((block, place, site) -> {
      body.write(block, place, site);
      block.text(suffix);
    });
  }
}
