# Local Mac environment for the Android build, sourced by the build scripts when
# ANDROID_NDK_HOME is not set (the agent shell does not read ~/.zshrc). CI sets its own.
# NDK r27d: the version the Android app pins as `ndkVersion` (M0).
export JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home}"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.3.13750724}"
export PATH="$PATH:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator"
