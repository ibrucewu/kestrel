plugins {
    kotlin("jvm") version "2.1.0"
    application
}

group = "com.kestrel.demo"
version = "0.1.0"

repositories {
    mavenCentral()
}

kotlin {
    jvmToolchain(21)
}

application {
    mainClass.set("com.kestrel.demo.MainKt")
}
