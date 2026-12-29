package dev.gecode.iris.build;

/** What stands where an expression needs a float: one of that type, or one whose type is open. */
public sealed interface FloatOperand extends Operand permits FloatExpr, DynExpr {}
