plugins { id("iris.java-conventions") }

// A consumer of the published module, as an application that reads job shop instances would use
// it. It is not published.
dependencies { implementation(project(":iris")) }

tasks.test {
  // A read must stop on a huge count before it allocates for it.
  maxHeapSize = "64m"
}
