plugins {
    id("com.android.library") version "9.5.3"
    id("com.vanniktech.maven.publish") version "0.37.0"
}

// The version of the Rust workspace, so every package is released as one.
val workspaceVersion =
    Regex("""(?m)^version\s*=\s*"([^"]+)"""")
        .find(file("../../Cargo.toml").readText())!!
        .groupValues[1]

group = "sh.calvin.openqr"
version = workspaceVersion

android {
    namespace = "sh.calvin.openqr"
    compileSdk = 36

    defaultConfig {
        minSdk = 24
        consumerProguardFiles("consumer-rules.pro")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    testOptions {
        unitTests.all { test ->
            // Unit tests run on this machine's JVM against the library that
            // `cargo build -p open-qr-uniffi` leaves in the workspace target folder.
            test.systemProperty(
                "jna.library.path",
                providers.gradleProperty("openqr.hostLibraryDir")
                    .getOrElse(file("../../target/debug").absolutePath),
            )
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_11
    }
}

dependencies {
    // The bindings call the native library through JNA. Its AAR carries
    // libjnidispatch.so for every Android ABI.
    api("net.java.dev.jna:jna:5.19.1@aar")

    testImplementation("net.java.dev.jna:jna:5.19.1")
    testImplementation("junit:junit:4.13.2")
    // Real bitmaps in the unit tests
    testImplementation("org.robolectric:robolectric:4.18.1")
}

mavenPublishing {
    publishToMavenCentral()
    signAllPublications()

    coordinates("sh.calvin.openqr", "open-qr", workspaceVersion)

    pom {
        name = "Open QR"
        description =
            "QR code generator and scanner: the smallest code for your data, styled SVG and PNG output, and a camera-grade reader"
        inceptionYear = "2026"
        url = "https://github.com/Calvin-LL/open-qr"
        licenses {
            license {
                name = "The Apache License, Version 2.0"
                url = "https://www.apache.org/licenses/LICENSE-2.0.txt"
                distribution = "repo"
            }
        }
        developers {
            developer {
                id = "Calvin-LL"
                name = "Calvin Liang"
                email = "me@calvin.sh"
                url = "https://github.com/Calvin-LL"
            }
        }
        scm {
            url = "https://github.com/Calvin-LL/open-qr"
            connection = "scm:git:git://github.com/Calvin-LL/open-qr.git"
            developerConnection = "scm:git:ssh://git@github.com/Calvin-LL/open-qr.git"
        }
    }
}
