package dev.gecode.iris.build;

import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/**
 * Marks a method of this package whose caller may drop its result, as Error Prone reads it by its
 * simple name: a statement that also returns a name, or a check that returns what it checked.
 */
@Retention(RetentionPolicy.CLASS)
@Target(ElementType.METHOD)
@interface CanIgnoreReturnValue {}
