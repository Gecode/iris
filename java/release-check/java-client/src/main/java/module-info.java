import org.jspecify.annotations.NullMarked;

/** A program that reads with the published artifacts of Iris. */
@NullMarked
module client {
  requires transitive dev.gecode.iris;
  // Contract looks for @Nullable at run time, which Iris itself does not need there.
  requires org.jspecify;
  // Only javac needs the processor's module.
  requires static dev.gecode.iris.processor;

  exports client.views;
}
