package dev.gecode.iris.build;

import java.lang.annotation.Documented;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/**
 * Marks code whose results a caller must use. This package carries it: a reader, an expression or a
 * handle that nothing uses adds nothing to the reader spec, as in {@code array(3, intType());}
 * without a {@code read} around it.
 *
 * <p>Error Prone knows the annotation by its simple name and reports such a call as {@code
 * CheckReturnValue}, an error by default. The result of {@code let} and of {@code defineType} may
 * be dropped, since both are statements of the reader spec.
 */
@Documented
@Retention(RetentionPolicy.CLASS)
@Target({ElementType.PACKAGE, ElementType.TYPE, ElementType.METHOD})
public @interface CheckReturnValue {}
