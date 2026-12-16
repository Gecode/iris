import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.dsl.jvm.JvmTargetValidationMode
import org.jetbrains.kotlin.gradle.tasks.KotlinJvmCompile

plugins {
    java
    kotlin("jvm") version "2.4.21"
}

val stagedRepository = providers.gradleProperty("irisRepository").get()
val irisVersion = providers.gradleProperty("irisVersion").get()

repositories {
    exclusiveContent {
        forRepository { maven { url = uri(stagedRepository) } }
        filter { includeGroup("dev.gecode") }
    }
    mavenCentral()
}

java { toolchain { languageVersion = JavaLanguageVersion.of(27) } }

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_26
        allWarningsAsErrors = true
        freeCompilerArgs.add("-Xjspecify-annotations=strict")
    }
}

tasks.withType<KotlinJvmCompile>().configureEach {
    jvmTargetValidationMode = JvmTargetValidationMode.IGNORE
}

dependencies {
    implementation("dev.gecode:iris-kotlin:$irisVersion")
    compileOnly("dev.gecode:iris-processor:$irisVersion")
    annotationProcessor("dev.gecode:iris-processor:$irisVersion")
}

tasks.compileJava {
    options.release = 27
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Xlint:all", "-Xlint:-processing", "-Werror"))
    options.compilerArgs.add("-Airis.root=$projectDir")
    inputs.dir("specs")
}

val javaConsumer =
    tasks.register<JavaExec>("javaConsumer") {
        dependsOn(tasks.classes)
        classpath = sourceSets.main.get().runtimeClasspath
        mainClass = "consumer.JavaConsumer"
    }

val kotlinConsumer =
    tasks.register<JavaExec>("kotlinConsumer") {
        dependsOn(tasks.classes)
        classpath = sourceSets.main.get().runtimeClasspath
        mainClass = "consumer.KotlinConsumerKt"
    }

tasks.check { dependsOn(javaConsumer, kotlinConsumer) }
