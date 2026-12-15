import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.justingredients.spike"
    compileSdk = 36
    // Without it AGP cannot find llvm-strip and ships libshared.so with debug info (14 MB vs 5 MB).
    ndkVersion = "27.3.13750724"
    defaultConfig {
        applicationId = "com.justingredients.spike"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.0.1"
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.getByName("debug") // spike only, to install the release APK
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlin { compilerOptions { jvmTarget = JvmTarget.JVM_17 } }
    buildFeatures { compose = true }
    sourceSets {
        getByName("main") {
            // facet types (generated/com/...) + BoltFFI bindings (generated/kotlin) + .so files
            kotlin.srcDirs("${projectDir}/../generated/com", "${projectDir}/../generated/kotlin")
            jniLibs.srcDirs("${projectDir}/../generated/jniLibs")
        }
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.material3)
}
