package dev.gecode.iris.build;

/**
 * What stands where an expression needs an integer: one of that type, or one whose type is open.
 */
public sealed interface IntOperand extends Operand permits IntExpr, DynExpr {}
