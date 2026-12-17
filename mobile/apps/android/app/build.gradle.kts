import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

// The debug build talks to staging, the release build to production. The server's
// assetlinks.json (APP_ANDROID_PACKAGE, APP_ANDROID_CERT_SHA256) names this applicationId and
// the signing key of the build it serves: the debug key on staging, the upload key on prod.
val staging = "just-ingredients-staging.fly.dev"
val production = "just-ingredients.fly.dev"
// `-Pserver=http://10.0.2.2:8787`: the debug build talks to scripts/fake-server.py on the Mac
// (the library built with `build-android.sh --dev-http`).
val devServer = providers.gradleProperty("server").orNull

android {
    namespace = "com.justingredients.app"
    compileSdk = 36
    ndkVersion = "27.3.13750724"
    defaultConfig {
        applicationId = "com.justingredients.app"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }
    buildTypes {
        debug {
            buildConfigField("String", "SERVER", "\"${devServer ?: "https://$staging"}\"")
            manifestPlaceholders["serverHost"] = staging
        }
        release {
            buildConfigField("String", "SERVER", "\"https://$production\"")
            manifestPlaceholders["serverHost"] = production
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Signing: the upload key, set up at M11 (Play). Until then the release APK is unsigned.
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlin { compilerOptions { jvmTarget = JvmTarget.JVM_17 } }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    packaging { jniLibs { useLegacyPackaging = false } }
}

dependencies {
    implementation(project(":core"))
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.browser)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.material3)
}
