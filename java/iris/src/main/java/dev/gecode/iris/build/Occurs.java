package dev.gecode.iris.build;

import dev.gecode.iris.build.Token.Level;
import java.util.List;
import org.jspecify.annotations.Nullable;

/**
 * How often a section occurs, if not once: {@code optional}, {@code many} or {@code required when}.
 */
public final class Occurs {
  static final Occurs OPTIONAL = new Occurs("optional ", null);
  static final Occurs MANY = new Occurs("many ", null);

  private final String text;
  private final @Nullable List<Op> condition;

  private Occurs(String text, @Nullable List<Op> condition) {
    this.text = text;
    this.condition = condition;
  }

  static Occurs when(Operand condition) {
    return new Occurs("required when ", Terms.ops(condition));
  }

  void write(Block block, StackTraceElement site) {
    block.text(text);
    if (condition != null) {
      block.expression(condition, Level.ANY, site);
      block.text(" ");
    }
  }
}
