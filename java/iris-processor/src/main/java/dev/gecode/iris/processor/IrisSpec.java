package dev.gecode.iris.processor;

import java.lang.annotation.Documented;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/**
 * Generates typed handles and a record for the reader spec in a file, at compile time.
 *
 * <p>On a top-level type {@code Jobshop}, {@link IrisSpecProcessor} reads the file, checks the
 * reader spec, and writes two classes beside the type:
 *
 * <ul>
 *   <li>{@code JobshopHandles}, with the parsed {@code Spec} as {@code spec}, a typed handle for
 *       each field of a result, named and typed as {@code iris gen --lang java} names and types it,
 *       and a {@code RecordReader} as {@code reader};
 *   <li>{@code JobshopData}, a record with a component for each field, which {@code reader} reads.
 * </ul>
 *
 * <pre>{@code
 * @IrisSpec("formats/jobshop/jobshop.iris")
 * final class Jobshop {}
 *
 * Data data = JobshopHandles.spec.read(input);
 * List<long[]> machine = data.get(JobshopHandles.jobsStepsMachine);
 * JobshopData shop = JobshopHandles.reader.read(input);
 * long first = shop.jobs().getFirst().steps().getFirst().machine();
 * }</pre>
 *
 * <p>A field that holds a record has a record class of its own, nested in {@code JobshopData} and
 * named after its path, such as {@code JobshopData.JobsSteps}. What a choice reads is a {@code
 * Value.VariantValue}. A record with components of more than 254 parameter slots, where a {@code
 * long} or {@code double} takes two, cannot have a class, since a constructor takes at most 254: a
 * nested one is a {@code Value.RecordValue}, and without {@code JobshopData} there is no {@code
 * reader}, which the processor notes.
 *
 * <p>A spec that names constants of libraries needs their declarations in {@link #libraries}.
 *
 * <p>A relative path resolves against the directory that the processor option {@code iris.root}
 * names, as in {@code -Airis.root=/path/to/project}, or without the option against the directory of
 * the annotated type's source file. The generated classes keep the text of the files, which are not
 * needed at run time; a build that should regenerate them when a file changes declares it as an
 * input of the compilation.
 *
 * <p>The annotation is kept only in the source, so the processor's jar is needed only to compile.
 */
@Documented
@Retention(RetentionPolicy.SOURCE)
@Target(ElementType.TYPE)
public @interface IrisSpec {
  /**
   * The path of the reader spec.
   *
   * @return the path, absolute or relative as the annotation's documentation says
   */
  String value();

  /**
   * The paths of the declarations of the libraries whose constants the reader spec names.
   *
   * @return the paths, absolute or relative as the annotation's documentation says
   */
  String[] libraries() default {};
}
