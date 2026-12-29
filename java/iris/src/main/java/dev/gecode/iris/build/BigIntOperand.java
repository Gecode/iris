package dev.gecode.iris.build;

/**
 * What stands where an expression needs a big integer: one of that type, or one whose type is open.
 */
public sealed interface BigIntOperand extends Operand permits BigIntExpr, DynExpr {}
