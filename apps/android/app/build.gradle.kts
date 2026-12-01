plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// ABI list for both cargo-ndk and the APK filter: -Pabis=arm64-v8a,x86_64
val abis = (findProperty("abis") as String? ?: "arm64-v8a,x86_64")
    .split(",").map { it.trim() }.filter { it.isNotEmpty() }
val bridgeDir = rootDir.resolve("../../crates/android-bridge").canonicalFile
val jniLibsDir = projectDir.resolve("src/main/jniLibs")

android {
    namespace = "id.prayerreminder.app"
    compileSdk = 35
    buildToolsVersion = "35.0.0"
    ndkVersion = "30.0.16248370"
    defaultConfig {
        applicationId = "id.prayerreminder.app"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += abis }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
}

dependencies {
    implementation("androidx.core:core:1.13.1")
    testImplementation("junit:junit:4.13.2")
}

// Single build entry: the Rust bridge is (re)built by cargo-ndk before every Android build.
val cargoNdk by tasks.registering(Exec::class) {
    workingDir = bridgeDir
    commandLine(
        listOf("cargo", "ndk") + abis.flatMap { listOf("-t", it) } +
            listOf("-P", "${android.defaultConfig.minSdk}", "-o", jniLibsDir.path, "build", "--release")
    )
    doFirst {
        // slint's Java helper needs android.jar >= 34; cargo-ndk -P would point it at API 26.
        environment("ANDROID_JAR", android.sdkDirectory.resolve("platforms/android-${android.compileSdk}/android.jar").path)
        environment("ANDROID_NDK_HOME", android.ndkDirectory.path)
    }
}
tasks.named("preBuild") { dependsOn(cargoNdk) }
