import org.gradle.process.ExecOperations
import java.util.Properties
import javax.inject.Inject

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

val appVersion = providers.gradleProperty("kipass.version").get()

// Not in the repository: without it the release build is not signed.
val signing = Properties().apply { rootProject.file("keystore.properties").takeIf { it.exists() }?.inputStream()?.use(::load) }

android {
    namespace = "org.kipass.android"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }
    ndkVersion = "30.0.16248370"

    defaultConfig {
        applicationId = "org.kipass.android"
        minSdk = 26
        targetSdk = 37
        versionName = appVersion
        // 0.1.0 -> 100, 1.2.3 -> 10203
        versionCode = appVersion.split(".").fold(0) { n, part -> n * 100 + part.toInt() }
    }
    signingConfigs {
        if (signing.isNotEmpty()) create("release") {
            storeFile = rootProject.file(signing.getProperty("file"))
            storePassword = signing.getProperty("password")
            keyAlias = "kipass"
            keyPassword = signing.getProperty("password")
        }
    }
    buildTypes {
        all {
            // Another address is for testing the update: -Pkipass.releases=http://localhost:8000
            buildConfigField("String", "RELEASES", "\"${providers.gradleProperty("kipass.releases").getOrElse("https://github.com/Mourat/kipass/releases")}\"")
        }
        release {
            signingConfig = signingConfigs.findByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    // github: updates itself from the GitHub releases. play: Google Play updates it, so no updater and no internet.
    flavorDimensions += "store"
    productFlavors {
        create("github") {
            dimension = "store"
            buildConfigField("boolean", "UPDATES", "true")
        }
        create("play") {
            dimension = "store"
            buildConfigField("boolean", "UPDATES", "false")
        }
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    androidResources {
        generateLocaleConfig = true
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.0")
    // The QR scanner of Google Play services: no camera permission, the camera view is not in this app.
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    // The scanner brings an old Fragment library; results of system pickers need 1.3 or newer.
    implementation("androidx.fragment:fragment:1.9.2")
    testImplementation("junit:junit:4.13.2")
    // Android has org.json built in; plain JVM tests need the real one.
    testImplementation("org.json:json:20240303")
}

/** Builds the Rust library for every phone architecture. Needs `rustup target add` for the three targets. */
abstract class CargoBuild @Inject constructor(private val execOps: ExecOperations) : DefaultTask() {
    @get:InputFiles @get:PathSensitive(PathSensitivity.RELATIVE) abstract val sources: ConfigurableFileCollection
    @get:Internal abstract val crate: DirectoryProperty
    @get:Internal abstract val ndk: DirectoryProperty
    @get:Input abstract val minSdk: Property<Int>
    @get:OutputDirectory abstract val output: DirectoryProperty

    @TaskAction
    fun build() {
        val bin = ndk.get().dir("toolchains/llvm/prebuilt/linux-x86_64/bin")
        val targets = listOf(
            Triple("arm64-v8a", "aarch64-linux-android", "aarch64-linux-android"),
            Triple("armeabi-v7a", "armv7-linux-androideabi", "armv7a-linux-androideabi"),
            Triple("x86_64", "x86_64-linux-android", "x86_64-linux-android"),
        )
        val cargo = File(System.getProperty("user.home"), ".cargo/bin/cargo").takeIf { it.exists() }?.path ?: "cargo"
        for ((abi, target, clang) in targets) {
            execOps.exec {
                workingDir = crate.get().asFile
                environment("CARGO_TARGET_" + target.uppercase().replace('-', '_') + "_LINKER", bin.file("$clang${minSdk.get()}-clang").asFile.path)
                commandLine(cargo, "build", "--release", "--locked", "--lib", "--target", target)
            }
            val lib = "libkipass_core.so"
            crate.file("target/$target/release/$lib").get().asFile.copyTo(output.file("$abi/$lib").get().asFile, overwrite = true)
        }
    }
}

val cargoBuild = tasks.register<CargoBuild>("cargoBuild") {
    val dir = rootProject.layout.projectDirectory.dir("core")
    crate = dir
    sources.from(dir.dir("src"), dir.file("Cargo.toml"), dir.file("Cargo.lock"))
    ndk = androidComponents.sdkComponents.ndkDirectory
    minSdk = 26
}

androidComponents {
    onVariants { it.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoBuild::output) }
}
