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
        // The files of `./gradlew release`, or with `-Preleases=<url>` those of a release, as a program gets them
        exclusiveContent {
            forRepository {
                ivy {
                    url = uri(providers.gradleProperty("releases").getOrElse("../../build/release/"))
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
