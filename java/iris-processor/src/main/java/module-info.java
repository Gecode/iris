import org.jspecify.annotations.NullMarked;

/**
 * Writes typed handles and a record for an Iris reader spec while javac compiles.
 *
 * <p>A module that annotates a type with {@link dev.gecode.iris.processor.IrisSpec} needs this one
 * only to compile: {@code requires static dev.gecode.iris.processor}.
 */
@NullMarked
module dev.gecode.iris.processor {
  requires dev.gecode.iris;
  requires transitive java.compiler;
  requires jdk.compiler;

  exports dev.gecode.iris.processor;

  provides javax.annotation.processing.Processor with
      dev.gecode.iris.processor.IrisSpecProcessor;
}
