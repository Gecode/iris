/**
 * Reads text instance files described by Iris reader specs.
 *
 * <p>{@link dev.gecode.iris.Spec} parses a reader spec and reads inputs into {@link
 * dev.gecode.iris.Data}, whose {@link dev.gecode.iris.Value}s give the entries. Errors in a reader
 * spec or an input throw {@link dev.gecode.iris.IrisException}.
 *
 * <p>An int of the data is a {@code long}. Asked for as an {@code int} that it does not fit, it
 * throws {@link dev.gecode.iris.NarrowingException} with its path.
 *
 * <p>A {@link dev.gecode.iris.Library} gives a reader spec named constants, and {@link
 * dev.gecode.iris.ReadOptions} gives a read its parameters and a maximum of work, at which it
 * throws {@link dev.gecode.iris.ResourceStopException}.
 */
@NullMarked
package dev.gecode.iris;

import org.jspecify.annotations.NullMarked;
