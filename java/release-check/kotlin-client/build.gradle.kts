import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.dsl.jvm.JvmTargetValidationMode
import org.jetbrains.kotlin.gradle.tasks.KotlinJvmCompile

plugins { kotlin("jvm") }

val irisVersion = rootProject.extra["irisVersion"] as String

dependencies {
    // Brings dev.gecode:iris with it, as its published metadata says.
    implementation("dev.gecode:iris-kotlin:$irisVersion")
    // The Java views of the Java client. A Kotlin program can use them too.
    implementation(project(":java-client"))
}

java { toolchain { languageVersion = JavaLanguageVersion.of(27) } }

val generateViews =
    tasks.register<GenerateViews>("generateViews") {
        description = "Prints the Kotlin views of the fixed reader specs with the iris CLI."
        language = "kotlin"
        output = layout.buildDirectory.dir("generated/views")
    }

kotlin {
    sourceSets { main { kotlin.srcDir(generateViews) } }
    compilerOptions {
        jvmTarget = JvmTarget.JVM_26
        allWarningsAsErrors = true
        freeCompilerArgs.add("-Xjspecify-annotations=strict")
    }
}

// Kotlin has no JVM 27 target.
tasks.withType<KotlinJvmCompile>().configureEach {
    jvmTargetValidationMode = JvmTargetValidationMode.IGNORE
}

tasks.compileJava { options.release = 27 }

val runClient =
    tasks.register<JavaExec>("runClient") {
        description = "Runs the client from the class path."
        classpath = sourceSets.main.get().runtimeClasspath
        mainClass = "client.kotlin.MainKt"
        args(rootDir.resolve("specs").path)
    }

tasks.check { dependsOn(runClient) }
