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
 * <p>A {@link dev.gecode.iris.Field} is a typed handle of a field, which {@link
 * dev.gecode.iris.Data#get(Field)} reads. {@link dev.gecode.iris.Fields} makes handles, and
 * generated views declare them.
 *
 * <p>A {@link dev.gecode.iris.Library} gives a reader spec named constants, and {@link
 * dev.gecode.iris.ReadOptions} gives a read its parameters and a maximum of work, at which it
 * throws {@link dev.gecode.iris.ResourceStopException}.
 *
 * <p>Specs, libraries, options, record readers, handles and results are immutable, and threads can
 * share them. A result stays valid after its spec and later reads are gone. A {@link
 * dev.gecode.iris.Value} is a view that copies nothing and keeps the whole result in memory. Its
 * {@code to...Array} methods and {@link dev.gecode.iris.Data#get} return new arrays, and a {@link
 * dev.gecode.iris.RecordReader} copies into the program's own records.
 *
 * <p>This package is stable from the publication of Iris 1.0, except for the wording of messages
 * and the units of work. {@link dev.gecode.iris.ErrorCode} can gain constants. The packages below
 * {@code dev.gecode.iris.internal} are internal, also where the class path makes them reachable.
 */
@NullMarked
package dev.gecode.iris;

import org.jspecify.annotations.NullMarked;
