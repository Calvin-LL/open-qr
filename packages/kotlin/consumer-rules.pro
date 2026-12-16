# The bindings reach the native library through JNA, which finds classes,
# fields and methods by name at run time.
-dontwarn java.awt.*
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }
-keep class * implements com.sun.jna.** { *; }
-keep class sh.calvin.openqr.** { *; }
