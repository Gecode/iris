package dev.gecode.iris;

import java.util.Iterator;

/**
 * The values of a handle that leaves its type or its number of arrays open, one array at a time.
 *
 * <p>{@link Data#get(Field)} returns it for the handles of {@link Fields#dynamic} and of factories
 * such as {@link Fields#intN}. It is one of three things: nothing, where the field is absent; an
 * array, whose elements {@link #get} returns; or one {@link #value}. Only the library implements
 * it.
 */
public interface Values extends Iterable<Values> {
  /** {@return whether something was read here} */
  boolean isPresent();

  /** {@return whether this is an array} */
  boolean isArray();

  /**
   * {@return the number of elements}
   *
   * @throws IllegalStateException if this is no array
   */
  int size();

  /**
   * {@return an element}
   *
   * @param index its index, from 0
   * @throws IllegalStateException if this is no array
   * @throws IndexOutOfBoundsException if it has no such element
   */
  Values get(int index);

  /**
   * {@return the value}
   *
   * <p>It can be an {@link Value.ArrayValue} only if the path ends at an array, whose elements
   * {@link #get} gives as well.
   *
   * @throws IllegalStateException if nothing was read here, or if this is an array of which the
   *     path names a field of each element
   */
  Value value();

  /**
   * Iterates over the elements.
   *
   * @throws IllegalStateException if this is no array
   */
  @Override
  Iterator<Values> iterator();

  /** {@return the values as JSON, with null for an absent one} */
  @Override
  String toString();
}
