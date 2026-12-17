// `:core`: the Rust core as an Android library. Everything comes from ../generated/, written
// by mobile/scripts/build-android.sh (never edited, never committed): the Crux types
// (generated/com), the BoltFFI bindings (generated/kotlin), libshared.so (generated/jniLibs).
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.android)
}

android {
    namespace = "com.justingredients.core"
    compileSdk = 36
    // Without it AGP cannot find llvm-strip and ships libshared.so with debug info (M0).
    ndkVersion = "27.3.13750724"
    defaultConfig {
        minSdk = 26
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
        consumerProguardFiles("consumer-rules.pro")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlin { compilerOptions { jvmTarget = JvmTarget.JVM_17 } }
    sourceSets {
        getByName("main") {
            kotlin.srcDirs("${projectDir}/../generated/com", "${projectDir}/../generated/kotlin")
            jniLibs.srcDirs("${projectDir}/../generated/jniLibs")
        }
    }
}

// rustls-platform-verifier's Kotlin part must have the version that Cargo resolved for
// rustls-platform-verifier-android, or the JNI calls fail at run time. Read from Cargo.lock
// (the README's recipe, kept configuration-cache friendly).
abstract class RustlsVersion : ValueSource<String, RustlsVersion.Params> {
    interface Params : ValueSourceParameters {
        val lockFile: RegularFileProperty
    }

    override fun obtain(): String {
        val lines = parameters.lockFile.get().asFile.readLines()
        val at = lines.indexOfFirst { it.trim() == "name = \"$CRATE\"" }
        val version = if (at < 0) null else lines.drop(at + 1)
            .firstOrNull { it.trimStart().startsWith("version = ") }
            ?.substringAfter('"', "")?.substringBefore('"', "")?.takeIf { it.isNotEmpty() }
        return version ?: error("$CRATE not found in Cargo.lock")
    }

    companion object {
        const val CRATE = "rustls-platform-verifier-android"
    }
}

val rustlsVersion = providers.of(RustlsVersion::class.java) {
    parameters.lockFile.set(layout.projectDirectory.file("../../../Cargo.lock"))
}

dependencies {
    // Versioned here, not in the catalog: the version is Cargo's.
    api("org.rustls:rustls-platform-verifier:${rustlsVersion.get()}")
}
