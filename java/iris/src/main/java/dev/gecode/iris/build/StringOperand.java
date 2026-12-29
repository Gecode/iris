package dev.gecode.iris.build;

/** What stands where an expression needs a string: one of that type, or one whose type is open. */
public sealed interface StringOperand extends Operand permits StringExpr, DynExpr {}
