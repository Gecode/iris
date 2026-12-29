package dev.gecode.iris.build;

/** An expression of records or of variants. */
public sealed interface RecordExpr extends Expr<RecordExpr> permits RecordField, Terms.RecordTerm {
  /**
   * {@return {@code this is tag}: whether a variant has this tag}
   *
   * @param tag the tag of an arm
   */
  default BoolExpr is(String tag) {
    return Terms.is(this, tag);
  }

  /**
   * Selects the field of a handle from this record. The text has the path from this record to the
   * field, so {@code job.get(machine)} is {@code job.steps.machine} if {@code job} is an element of
   * {@code jobs} and {@code machine} is {@code jobs.steps.machine}.
   *
   * @param <S> the type of the field's expressions
   * @param field the handle of a field below this record
   * @return the field, or an array of it if there are arrays on the way
   */
  default <S> S get(FieldExpr<S> field) {
    return Terms.select(this, field);
  }

  /**
   * Selects a field that has no handle here.
   *
   * @param name the name of the field, or a path of names with points between them
   * @return the field
   */
  default DynExpr member(String name) {
    return Terms.member(this, name);
  }
}
