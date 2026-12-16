plugins {
    id("com.android.application") version "9.5.3"
}

// The folder `export-frames.mjs` wrote, packaged as the test's assets.
val frames = providers.gradleProperty("frames")

android {
    namespace = "sh.calvin.openqr.benchmark"
    compileSdk = 36

    defaultConfig {
        applicationId = "sh.calvin.openqr.benchmark"
        minSdk = 24
        targetSdk = 36
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    sourceSets {
        getByName("androidTest") {
            if (frames.isPresent) assets.srcDir(frames.get())
        }
    }

    androidResources {
        // PNGs are read as they are, so recompressing them only costs time.
        noCompress += "png"
    }
}

dependencies {
    // The model ships in the library, so nothing is downloaded on the device.
    // It is part of the app and not of the test, because ML Kit starts from
    // a content provider in the app's manifest.
    implementation("com.google.mlkit:barcode-scanning:17.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
}
