# The Rust library finds these functions by name.
-keep class org.kipass.android.Native { *; }

# Optimizing the Play services code scanner breaks it: it crashed with a NullPointerException on start.
-keep class com.google.mlkit.** { *; }
-keep class com.google.android.gms.internal.mlkit_code_scanner.** { *; }
