import groovy.json.JsonSlurper

plugins {
    alias(libs.plugins.android)
    alias(libs.plugins.compose)
}

val bridgeFolder = layout.buildDirectory.dir("bridge").get().asFile.path
val bridgeTargets = providers.gradleProperty("kova.targets").orElse("x86_64")
val bridgeProfile = providers.gradleProperty("kova.profile").orElse("dev")

val buildBridge = tasks.register<Exec>("buildBridge") {
    commandLine(
        listOf(
            "$rootDir/../crates/kova-mobile/build-android.sh",
            "$bridgeFolder/libraries",
            "$bridgeFolder/kotlin",
            bridgeProfile.get(),
        ) + bridgeTargets.get().split(","),
    )
}

tasks.named("preBuild") {
    dependsOn(buildBridge)
}

val certificateCheckVersion = providers
    .fileContents(layout.projectDirectory.file("../../Cargo.lock"))
    .asText
    .map { lock ->
        val version = Regex("name = \"rustls-platform-verifier-android\"\nversion = \"(.*)\"")
        version.find(lock)?.groupValues?.get(1) ?: error("rustls-platform-verifier is not locked")
    }

val finalStep = 99

val kovaVersion = providers
    .fileContents(layout.projectDirectory.file("../../Cargo.toml"))
    .asText
    .map { manifest ->
        val version = Regex("^version = \"(.*)\"", RegexOption.MULTILINE)
        version.find(manifest)?.groupValues?.get(1) ?: error("Cargo.toml has no version")
    }
    .get()

fun versionCodeOf(version: String): Int {
    val (major, minor, patch) = version.substringBefore("-").split(".").map(String::toInt)
    val label = version.substringAfter("-", "")
    val candidate = label.substringBefore("dev").trimEnd('.')
    val step = if (label.isEmpty()) finalStep else candidate.takeLastWhile(Char::isDigit).toIntOrNull() ?: 0
    require(minor < 100 && patch < 100 && (label.isEmpty() || step < finalStep)) {
        "$version does not fit into an Android version code"
    }
    return ((major * 100 + minor) * 100 + patch) * 100 + step
}

val keystore = layout.projectDirectory.file("../../secrets/release.keystore").asFile
val keystorePassword = providers
    .fileContents(layout.projectDirectory.file("../../secrets/keystore-password"))
    .asText

val pushSettings = providers
    .fileContents(layout.projectDirectory.file("../../secrets/google-services.json"))
    .asText
    .map { file ->
        val settings = JsonSlurper().parseText(file) as Map<*, *>
        val project = settings["project_info"] as Map<*, *>
        val app = (settings["client"] as List<*>).first() as Map<*, *>
        val key = (app["api_key"] as List<*>).first() as Map<*, *>
        mapOf(
            "google_app_id" to (app["client_info"] as Map<*, *>)["mobilesdk_app_id"],
            "google_api_key" to key["current_key"],
            "gcm_defaultSenderId" to project["project_number"],
            "project_id" to project["project_id"],
        )
    }

android {
    namespace = "dev.alessiodam.kova"
    compileSdk {
        version = release(37) {
            minorApiLevel = 2
        }
    }
    buildToolsVersion = "37.0.0"

    defaultConfig {
        applicationId = "dev.alessiodam.kova"
        minSdk = 29
        targetSdk = 37
        versionCode = versionCodeOf(kovaVersion)
        versionName = kovaVersion
        pushSettings.orNull?.forEach { (name, value) -> resValue("string", name, "$value") }
        ndk {
            abiFilters += bridgeTargets.get().split(",")
        }
    }

    signingConfigs {
        if (keystore.exists()) {
            create("release") {
                storeFile = keystore
                storePassword = keystorePassword.get().trim()
                keyAlias = "kova"
                keyPassword = keystorePassword.get().trim()
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    sourceSets {
        getByName("main") {
            assets.directories.add("../../assets/fonts")
            res.directories.add("../../assets/sounds")
            jniLibs.directories.add("$bridgeFolder/libraries")
            kotlin.directories.add("$bridgeFolder/kotlin")
        }
    }

    androidResources {
        ignoreAssetsPattern = "!KovaEmoji.ttf:!NotoColorEmoji-OFL.txt"
    }

    buildFeatures {
        buildConfig = true
        compose = true
        resValues = true
    }
}

dependencies {
    implementation(files("$bridgeFolder/webrtc/libwebrtc.jar") { builtBy(buildBridge) })
    implementation(certificateCheckVersion.map { "org.rustls:rustls-platform-verifier:$it" })
    implementation(libs.activity.compose)
    implementation(libs.compose.foundation)
    implementation(libs.core)
    implementation(libs.firebase.messaging)
    implementation(libs.jna) {
        artifact {
            type = "aar"
        }
    }
    implementation(libs.lifecycle.compose)
    implementation(libs.media3.player)
    testImplementation(libs.junit)
    constraints {
        implementation(libs.fragment) {
            because("Firebase asks for 1.1.0, which breaks permission requests")
        }
    }
}
