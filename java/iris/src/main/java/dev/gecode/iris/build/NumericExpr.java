package dev.gecode.iris.build;

/**
 * An expression of numbers, or one whose value type is open.
 *
 * @param <S> the type of the expression
 */
public sealed interface NumericExpr<S> extends OrderedExpr<S>
    permits IntExpr, BigIntExpr, FloatExpr, DynExpr {}
