package dev.gecode.iris.build;

/**
 * What a {@linkplain Iris#keyed(IntRange, KeyedPayload) keyed} section arm reads after the key: a
 * {@link Reader}, or a scalar with a default.
 *
 * @param <K> the kind of value it reads
 */
public sealed interface KeyedPayload<K extends ValueKind> extends Payload<K>
    permits Reader, ScalarPayload {}
