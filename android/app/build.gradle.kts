plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.maplyric.app"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.maplyric.app"
        minSdk = 26
        targetSdk = 34
        versionCode = 12
        versionName = "2.0.0"
    }

    // Khoá ký riêng không nằm trong kho. Có file này thì bản tự build cài đè được lên APK phát hành,
    // không có thì Gradle dùng khoá debug mặc định của máy.
    val ownKey = file("maplyric-debug.keystore")
    if (ownKey.exists()) {
        signingConfigs.getByName("debug") {
            storeFile = ownKey
            storePassword = "android"
            keyAlias = "maplyric"
            keyPassword = "android"
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
}
