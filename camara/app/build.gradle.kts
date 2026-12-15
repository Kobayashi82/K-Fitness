import java.net.URI

plugins {
    id("com.android.application")
}

android {
    namespace = "net.kobayashi82.camara"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    defaultConfig {
        applicationId = "net.kobayashi82.camara"
        minSdk = 29
        targetSdk = 36
        versionCode = 5
        versionName = "0.5"
        ndk { abiFilters += "arm64-v8a" }
    }
    buildTypes {
        release {
            // De momento solo se instala por cable: basta la firma de pruebas.
            signingConfig = signingConfigs.getByName("debug")
        }
    }
    buildFeatures { buildConfig = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    androidResources { noCompress += "task" }
}

kotlin {
    jvmToolchain(21)
}

// El modelo (5,8 MB, Apache 2.0) no está en el repo: se baja la primera vez.
val modelo = file("src/main/assets/pose.task")
val bajarModelo = tasks.register("bajarModelo") {
    val destino = modelo
    outputs.file(destino)
    onlyIf { !destino.exists() }
    doLast {
        destino.parentFile.mkdirs()
        val parte = File(destino.path + ".part")
        URI("https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_lite/float16/1/pose_landmarker_lite.task").toURL().openStream().use { e -> parte.outputStream().use { e.copyTo(it) } }
        check(parte.renameTo(destino)) { "no se pudo guardar el modelo" }
    }
}
tasks.named("preBuild") { dependsOn(bajarModelo) }

dependencies {
    val camerax = "1.7.0"
    implementation("androidx.camera:camera-camera2:$camerax")
    implementation("androidx.camera:camera-lifecycle:$camerax")
    implementation("androidx.camera:camera-view:$camerax")
    implementation("androidx.lifecycle:lifecycle-service:2.11.1")
    implementation("androidx.activity:activity-ktx:1.13.0")
    implementation("androidx.core:core-ktx:1.19.1")
    implementation("com.google.mediapipe:tasks-vision:1.4.0")
}
