/**
 * Builds Iris 1.0 reader specs from Java code, with typed handles to read the data.
 *
 * <p>{@link dev.gecode.iris.build.Iris} holds the statements, readers, patterns, expression
 * functions and handle factories; import its members statically. A handle names a field of the
 * result by its path. {@code int2("jobs.steps.machine")}, for instance, is an {@link
 * dev.gecode.iris.build.IntField} below two arrays, which is both an expression in the reader spec
 * and a {@link dev.gecode.iris.Field} that {@link dev.gecode.iris.Data#get(Field)} reads as a
 * {@code List<long[]>}.
 *
 * <p>The builder writes the text of a reader spec, which {@link
 * dev.gecode.iris.build.Builder#source} returns, and prepares it as {@link
 * dev.gecode.iris.Spec#parse(String, String, java.util.List)} does, so a built spec reads exactly
 * as its text does. A mistake throws {@link dev.gecode.iris.build.BuildException}, whose call site
 * is the line of the caller's code that made the statement. An error of the built spec names that
 * line too, through {@link dev.gecode.iris.IrisException#callSite}.
 *
 * <p>The stability of the builder is not decided yet. The views that {@code iris gen --lang java}
 * and the annotation processor generate take their handle classes and factories from this package.
 * Their names and types are part of the contract of generated views, whatever is decided for the
 * statements, readers and expressions.
 */
@NullMarked
package dev.gecode.iris.build;

import dev.gecode.iris.Field;
import org.jspecify.annotations.NullMarked;
