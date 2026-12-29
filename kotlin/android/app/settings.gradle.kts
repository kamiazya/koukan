pluginManagement {
    repositories {
        google()
        mavenCentral()
    }
}

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
        // The files of `./gradlew release`, as a program would get them from the page of a release
        exclusiveContent {
            forRepository {
                ivy {
                    url = uri("../../build/release/")
                    patternLayout {
                        artifact("kotlin-v[revision]/[module]-[revision](-[classifier]).[ext]")
                        ivy("kotlin-v[revision]/[module]-[revision].ivy.xml")
                    }
                    metadataSources { ivyDescriptor() }
                }
            }
            filter { includeGroup("koukan") }
        }
    }
}

rootProject.name = "check"
