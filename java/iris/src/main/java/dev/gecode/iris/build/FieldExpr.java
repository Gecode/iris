package dev.gecode.iris.build;

/**
 * An expression that names a field of the result: a handle.
 *
 * @param <S> the type of the expression
 */
public sealed interface FieldExpr<S> extends Expr<S> permits Entry {}
