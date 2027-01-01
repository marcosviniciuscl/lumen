# kotlinx.serialization
-keepattributes *Annotation*, InnerClasses
-keepclassmembers class app.lumen.remote.** { *** Companion; }
-keepclasseswithmembers class app.lumen.remote.** { kotlinx.serialization.KSerializer serializer(...); }
-dontwarn okhttp3.internal.platform.**
-dontwarn org.conscrypt.**
-dontwarn org.bouncycastle.**
-dontwarn org.openjsse.**
# Ktor: partes que só existem no Java do computador.
-dontwarn java.lang.management.**
-dontwarn org.slf4j.**
