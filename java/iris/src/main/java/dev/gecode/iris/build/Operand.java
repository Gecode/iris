package dev.gecode.iris.build;

/** What stands in an expression: an {@link Expr} of some type. */
public sealed interface Operand
    permits Expr, IntOperand, BigIntOperand, FloatOperand, StringOperand, BoolOperand {}
