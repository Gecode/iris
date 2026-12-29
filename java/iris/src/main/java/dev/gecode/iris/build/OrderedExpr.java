package dev.gecode.iris.build;

/**
 * An expression of values with an order: numbers, strings, or values whose type is open.
 *
 * @param <S> the type of the expression
 */
public sealed interface OrderedExpr<S> extends Expr<S> permits NumericExpr, StringExpr {}
