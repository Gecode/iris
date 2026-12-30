plugins {
    `java-library`
    id("iris.java-conventions")
    id("iris.published")
}

description = "Writes typed handles and a record for an Iris reader spec while javac compiles"

// The processor checks a spec and takes its schema through the library's public API. The generated
// code needs only dev.gecode:iris.
dependencies {
    implementation(project(":iris"))
    // The tests hold the generated classes to google-java-format's layout.
    testImplementation(libs.google.java.format)
}

tasks.javadoc { (options as StandardJavadocDocletOptions).addBooleanOption("Xwerror", true) }

tasks.check { dependsOn(tasks.javadoc) }

tasks.test {
    dependsOn(tasks.jar)
    systemProperty("iris.processorJar", tasks.jar.get().archiveFile.get().asFile.path)
    systemProperty("iris.repository", rootDir.parentFile.path)
    // google-java-format parses with javac's internal API.
    jvmArgs(
        listOf("api", "code", "file", "parser", "tree", "util").map {
            "--add-exports=jdk.compiler/com.sun.tools.javac.$it=ALL-UNNAMED"
        }
    )
    inputs.dir(rootDir.parentFile.resolve("formats")).withPathSensitivity(PathSensitivity.RELATIVE)
}
