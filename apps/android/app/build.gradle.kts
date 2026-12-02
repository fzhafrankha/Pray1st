plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// ABI list for both cargo-ndk and the APK filter: -Pabis=arm64-v8a,x86_64
val abis = (findProperty("abis") as String? ?: "arm64-v8a,x86_64")
    .split(",").map { it.trim() }.filter { it.isNotEmpty() }
val bridgeDir = rootDir.resolve("../../crates/android-bridge").canonicalFile
val jniLibsDir = projectDir.resolve("src/main/jniLibs")
// Per-ABI APKs for release only; debug stays one universal app-debug.apk (AGP rejects
// ndk.abiFilters together with ABI splits, so exactly one of the two is applied).
val releaseSplits = gradle.startParameter.taskNames.any { it.contains("Release", ignoreCase = true) }
// Release signing from the user's ~/.gradle/gradle.properties; the keystore never enters the repo.
// The prayer.* property keys keep the pre-Pray1st prefix on purpose: they live outside the repo.
val releaseKeystore = findProperty("prayer.keystore") as String?

android {
    namespace = "id.pray1st.app"
    compileSdk = 35
    buildToolsVersion = "35.0.0"
    ndkVersion = "30.0.16248370"
    defaultConfig {
        applicationId = "id.pray1st.app"
        minSdk = 26
        targetSdk = 35
        versionCode = 2
        versionName = "0.2.0"
        if (!releaseSplits) ndk { abiFilters += abis }
    }
    signingConfigs {
        if (releaseKeystore != null) create("release") {
            storeFile = file(releaseKeystore)
            storePassword = findProperty("prayer.keystorePassword") as String?
            keyAlias = findProperty("prayer.keyAlias") as String?
            keyPassword = findProperty("prayer.keyPassword") as String?
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = false
            if (releaseKeystore != null) {
                signingConfig = signingConfigs.getByName("release")
            } else {
                logger.warn("prayer.keystore not set in ~/.gradle/gradle.properties: release APK is unsigned")
            }
        }
    }
    splits {
        abi {
            isEnable = releaseSplits
            reset()
            include(*abis.toTypedArray())
            isUniversalApk = false
        }
    }
    // .so stored compressed: sideload download size matters more than first-start time.
    packaging { jniLibs.useLegacyPackaging = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    // LockService names the app in front in logcat only when BuildConfig.DEBUG.
    buildFeatures { buildConfig = true }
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
