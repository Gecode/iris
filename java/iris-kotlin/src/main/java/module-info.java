/**
 * Kotlin extensions for the data that Iris reads, in {@code dev.gecode.iris.kotlin}, and a Kotlin
 * spec builder, in {@code dev.gecode.iris.kotlin.build}.
 *
 * <p>The extensions are stable from the publication of Iris 1.0. The stability of the builder is
 * not decided yet.
 */
module dev.gecode.iris.kotlin {
  requires transitive dev.gecode.iris;
  requires transitive kotlin.stdlib;

  exports dev.gecode.iris.kotlin;
  exports dev.gecode.iris.kotlin.build;
}
