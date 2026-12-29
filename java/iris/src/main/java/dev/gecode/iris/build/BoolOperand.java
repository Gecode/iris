package dev.gecode.iris.build;

/** What stands where an expression needs a boolean: one of that type, or one whose type is open. */
public sealed interface BoolOperand extends Operand permits BoolExpr, DynExpr {}
