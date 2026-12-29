package dev.gecode.iris;

import java.lang.annotation.Documented;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/**
 * Names the field that a record component reads through {@link Spec#reader}: a field name, or
 * several joined by dots, which lead through records and arrays. Without it, a component reads the
 * field of its own name, spelled exactly as the component is.
 *
 * <pre>{@code
 * record Shop(@FieldPath("n_jobs") long nJobs, @FieldPath("jobs.steps.machine") List<long[]> machine) {}
 * }</pre>
 */
@Documented
@Retention(RetentionPolicy.RUNTIME)
@Target(ElementType.RECORD_COMPONENT)
public @interface FieldPath {
  /** {@return the path, relative to the record that the component's record reads} */
  String value();
}
