package dev.gecode.iris.build;

/**
 * A scalar reader, with a default or without one.
 *
 * @param <K> the kind of value it reads
 */
public sealed interface ScalarPayload<K extends ValueKind> extends Payload<K>
    permits Scalar, Defaulted {}
