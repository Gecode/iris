package dev.gecode.iris.internal.read;

import dev.gecode.iris.internal.prepare.Shape;

/**
 * Where a value of the read in progress is stored: its shape and row. A place locates its value in
 * the result and in the input without copying a path.
 *
 * @param shape the shape
 * @param row the row
 */
record Place(Shape shape, int row) {}
