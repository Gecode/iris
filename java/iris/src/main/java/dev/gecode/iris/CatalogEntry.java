package dev.gecode.iris;

import org.jspecify.annotations.Nullable;

/**
 * What a {@link Catalog} tells about an instance.
 *
 * @param index its zero-based index in the file
 * @param key its key, or null if the reader spec declares none or the key is absent
 * @param rejection the first check that the instance failed, an {@link ErrorCode#E_CHECK_FAILED}
 *     error with its index, or null for a valid instance; its {@link IrisError#callSite} names the
 *     statement of a spec builder
 */
public record CatalogEntry(long index, @Nullable InstanceKey key, @Nullable IrisError rejection) {}
