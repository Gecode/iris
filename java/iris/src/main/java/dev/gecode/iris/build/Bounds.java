package dev.gecode.iris.build;

import dev.gecode.iris.build.Token.Level;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** The bounds of a range, {@code low..high} or {@code low..<high}, where either can be missing. */
record Bounds(@Nullable List<Op> low, @Nullable List<Op> high, boolean inclusive)
    implements Reader.Body {
  static Bounds from(@Nullable Operand low) {
    return new Bounds(low == null ? null : Terms.ops(low), null, true);
  }

  Bounds to(Operand bound) {
    return new Bounds(low, Terms.ops(bound), true);
  }

  Bounds below(Operand bound) {
    return new Bounds(low, Terms.ops(bound), false);
  }

  @Override
  public void write(Block block, Block.Place place, StackTraceElement site) {
    if (low != null) {
      block.expression(low, Level.SUM, site);
    }
    block.text(inclusive ? ".." : "..<");
    if (high != null) {
      block.expression(high, Level.SUM, site);
    }
  }
}
