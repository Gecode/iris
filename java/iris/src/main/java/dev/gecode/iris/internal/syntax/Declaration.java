package dev.gecode.iris.internal.syntax;

import java.util.List;

/**
 * A parsed library declaration.
 *
 * @param text its text, whose origin its errors carry
 * @param name the namespace of its constants
 * @param constants its constants in order, with distinct names
 */
public record Declaration(Text text, Ast.Name name, List<Constant> constants) {
  /** Copies the constants. */
  public Declaration {
    constants = List.copyOf(constants);
  }

  /**
   * A constant.
   *
   * @param name its name
   * @param value an int, bigint, float, string or bool literal
   */
  public record Constant(Ast.Name name, Ast.Expression value) {}
}
