package dev.gecode.iris.build;

import dev.gecode.iris.build.Block.Place;

/**
 * What a statement reads: a scalar, a matrix, a block, or an array of those.
 *
 * <p>The methods of {@link Iris} make readers, and one reader takes another: {@code array(n,
 * line(intType()))} is {@code [n] line int}. The last one can be the body of a record, so that
 * {@code array(n, line(() -> { ... }))} is {@code [n] line { ... }}. The statement that a reader is
 * given to writes it and runs the bodies of its blocks. A reader can be kept and used again.
 *
 * @param <K> the kind of value it reads, at any depth
 */
public sealed class Reader<K extends ValueKind> implements KeyedPayload<K>
    permits Scalar, Chars, MatrixReader {
  /** Writes a reader into {@code block}; the fields of the blocks in it belong to {@code place}. */
  interface Body {
    void write(Block block, Place place, StackTraceElement site);
  }

  final Body body;

  Reader(Body body) {
    this.body = body;
  }
}
