package dev.gecode.iris.build;

/**
 * What a section arm reads after its label: a {@link Reader}, a scalar with a default, or
 * {@linkplain Iris#keyed(IntRange, ScalarPayload) keyed} elements.
 *
 * @param <K> the kind of value it reads
 */
public sealed interface Payload<K extends ValueKind> permits Reader, ScalarPayload, Payload.Keyed {
  /**
   * {@code "LABEL" keyed lo..hi of payload}, where the payload is a scalar or a block.
   *
   * @param <K> the kind of value the payload reads
   * @param keys the keys, each of which one label has
   * @param payload reads the element of one key
   */
  record Keyed<K extends ValueKind>(IntRange keys, Payload<K> payload) implements Payload<K> {}
}
