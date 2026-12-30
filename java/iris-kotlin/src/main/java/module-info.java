/**
 * Kotlin extensions for the data that Iris reads, in {@code dev.gecode.iris.kotlin}, and a Kotlin
 * spec builder with the factories of typed handles, in {@code dev.gecode.iris.kotlin.build}.
 *
 * <p>The extensions, and the factories that generated views call, are stable from the publication
 * of Iris 1.0. The stability of the rest of the builder is not decided yet.
 */
module dev.gecode.iris.kotlin {
  requires transitive dev.gecode.iris;
  requires transitive kotlin.stdlib;

  exports dev.gecode.iris.kotlin;
  exports dev.gecode.iris.kotlin.build;
}
