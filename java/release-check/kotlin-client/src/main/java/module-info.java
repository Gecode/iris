/** A Kotlin program that reads with the published artifacts of Iris. */
module client.kotlin {
  // Brings dev.gecode.iris and the Kotlin standard library with it.
  requires dev.gecode.iris.kotlin;
  // The Java views.
  requires client;

  // Contract looks for the members of the views at run time.
  exports client.kotlin.views;
}
