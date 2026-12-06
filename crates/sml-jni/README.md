# 在 Android 工程中接入

在工作区根目录运行以下命令，构建 API 27 及以上的 `arm64-v8a` 共享库。NDK 可通过 Android Studio 的 **SDK Manager → SDK Tools → NDK (Side by side)** 安装。脚本会自动搜索常用路径，也可用 `ANDROID_NDK_HOME` 指定版本目录。

```sh
rustup target add aarch64-linux-android
scripts/build-android.sh
```

将 `sml-android/jniLibs/arm64-v8a/libsml_jni.so` 放入 Android 模块的 `src/main/jniLibs/arm64-v8a/`，将 `sml-android/java/` 中的 `com/` 源码树加入模块的 `src/main/java/`。在应用的 `Application.onCreate()` 调用 `SmlibNative.load()` 可以提前初始化库，`SmlibNative` 的静态初始化器会执行 `System.loadLibrary("sml_jni")`。首次调用任何桥接方法时也会自动初始化。

在模块的 ProGuard/R8 配置中保留 JNI 类及其 native 方法名。

```proguard
-keep class com.smartisan.calendar.smlib.SmlibNative {
    native <methods>;
}
```

用 `SmlRule.parse(...)` 和 try-with-resources 管理规则句柄。`expand(dtstartMs, startMs, endMs, timeZone)` 接收 Unix 纪元毫秒，按本地墙钟展开单条包含规则，返回 UTC 毫秒数组。时区 ID 支持 `UTC`、`America/New_York` 和 `Asia/Shanghai`。`SmlLunar` 提供公历与农历互转，月份从 1 开始。`SmlWeather.lookup(code)` 返回 WMO 图标标识及中英文名称。
