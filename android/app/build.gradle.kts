import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// La versión es la misma que la de escritorio: sale de Cargo.toml.
val appVersion = Regex("^version = \"(.+)\"", RegexOption.MULTILINE)
    .find(rootDir.resolve("../Cargo.toml").readText())!!.groupValues[1]

android {
    namespace = "com.gonzacass.lapicleaner"
    compileSdk = 34
    defaultConfig {
        applicationId = "com.gonzacass.lapicleaner"
        minSdk = 26
        targetSdk = 34
        versionName = appVersion
        versionCode = appVersion.split(".").map(String::toInt).let { (a, b, c) -> a * 10000 + b * 100 + c }
    }
    // La clave de publicación nunca va al repo: se lee de android/keystore.properties si existe.
    // Sin ese archivo se firma con la de pruebas, que alcanza para instalarla en tu teléfono.
    val keys = rootProject.file("keystore.properties").takeIf { it.exists() }?.let { f -> Properties().apply { f.inputStream().use(::load) } }
    if (keys != null) signingConfigs.create("release") {
        storeFile = rootProject.file(keys.getProperty("storeFile"))
        storePassword = keys.getProperty("storePassword")
        keyAlias = keys.getProperty("keyAlias")
        keyPassword = keys.getProperty("keyPassword")
    }
    buildTypes {
        release {
            signingConfig = signingConfigs.getByName(if (keys != null) "release" else "debug")
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    buildFeatures { buildConfig = true }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    kotlinOptions { jvmTarget = "17" }
}

dependencies { testImplementation("junit:junit:4.13.2") }
