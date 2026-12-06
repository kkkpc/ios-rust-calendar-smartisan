# ios-rust-calendar-smartisan

锤子科技 Smartisan OS 日历 App 的核心逻辑 **全栈 Rust 重实现**：平台无关的核心领域 crate +
**双端桥**（iOS = Objective-C 静态库 `sml-objc`，Android = JNI 共享库 `sml-jni`），核心逻辑只写
一次、两端共用同一份代码。

**详细文档**：
- [docs/PORTING.md](docs/PORTING.md) — 移植方法与架构（oracle 来源、分层设计、双端桥、验证流程）
- [docs/GOTCHAS.md](docs/GOTCHAS.md) — 坑点大全（iOS 签名 xattr、TrollStore 交付、时区/闰月/RRULE、JNI 命名、NDK 工具链…每条现象/根因/解法）

本仓从更大的「锤子日历移植」工作抽出，可独立 clone、编译、真机验证。

## 内容

**Rust 核心（14 crate，0 外部 crates.io 依赖）**

领域层（平台无关）：
- `sml-lunar`：公历↔农历互转（含闰月）
- `sml-recurrence`：RRULE 解析与展开（→ 毫秒偏移序列）
- `sml-holiday`：节假日（`include_str!` 内置 `data/holidays.csv`，无运行时文件依赖）
- `sml-weather`：天气代码 / 风速 / 风向 → 文案·图标映射（含 iOS 专用文案）
- `sml-ics` / `sml-time` / `sml-smartrec` / `sml-data` / `sml-store`

C ABI 与双端桥：
- `sml-capi`：稳定 C 符号封装（`sml_version/features/holiday_lookup/weather_icon/rrule_*`），含时区感知 `sml_rrule_expand_in_timezone`
- `sml-objc`：**iOS 桥**（`staticlib`），11 个 `sml_objc_*`
- `sml-jni`：**Android 桥**（`cdylib`），`Java_com_smartisan_calendar_smlib_SmlibNative_*`（含 `rruleExpandInTimeZone`）

工具：
- `sml-cli` / `sml-differential`：差分验证 harness

**平台集成**
- `sml-ios/` — include/ SmlKit/ VerifyApp/（真机验证 App）OnDeviceTest/
- `sml-android/` — java/（SmlibNative / SmlWeather / SmlRule / SmlLunar）

**构建脚本**
- `scripts/build-ios.sh`（→ arm64 `libsml_objc.a`，可选 `--xcframework`）
- `scripts/build-android.sh`（→ arm64-v8a `libsml_jni.so`，需 NDK）

## 构建与验证

前置：macOS + Xcode（iOS SDK）、Rust、`rustup target add aarch64-apple-ios`。

```bash
# 1. 构建 arm64 iOS 静态库（产出到 sml-ios/lib/arm64-ios/libsml_objc.a）
bash scripts/build-ios.sh            # 加 --xcframework 可额外生成 SmlKit.xcframework

# 2. 构建 VerifyApp（.app + .tipa，签名需换成你自己的 Team）
cd sml-ios/VerifyApp && bash build.sh
```

`VerifyApp/build.sh` 内的 codesign Team（`DV57RD2796`）为占位，请改成你自己的签名身份。

### 真机验证结果

11 个 `sml_objc_*` 导出在越狱 iPhone 13 mini（iOS 15.7.1，Dopamine rootless + TrollStore）上
真机执行，**11/11 PASS**，逐项返回值均等于期望语义：

| 入口 | 真机值 |
|---|---|
| `sml_objc_bridge_version` | `0.1.0` |
| `sml_objc_lunar_from_gregorian` | `2023-2-1 leap=1`（2023 闰二月初一） |
| `sml_objc_lunar_to_gregorian` | `2023-3-22` |
| `sml_objc_rrule_parse` | `handle=8` |
| `sml_objc_rrule_expand` | `count=3 [0, 86400000, 172800000]` |
| `sml_objc_rrule_free` | `rc=0` |
| `sml_objc_weather_info` | `rain-light / 小雨 / Light rain` |
| `sml_objc_ios_weather_icon` | `00 → Sunny` |
| `sml_objc_ios_wind_speed_en` | `0 → <10m/h` |
| `sml_objc_ios_wind_speed_zh` | `0 → 微风` |
| `sml_objc_ios_wind_direction` | `2 → East` |

**设备复现记录**：2026-12-06 在第二台 iPhone 13 mini（iPhone14,4，iOS 15.7.1，Dopamine 3.0.10 + TrollStore）人工打开 VerifyApp 校核；屏幕截图与 USB syslog 中的 11 项结果一致，**11/11 PASS、0 FAIL**。验证截图由操作者留存；结果文件成功写入 App Documents。设备 UDID 与动态容器路径不纳入仓库。

### 越狱机交付通道

`ideviceinstaller` 直装被 profile 校验挡；装机走 **TrollStore**（.tipa）。传 `.tipa` 到手机最稳的是
**AirDrop**（局域网 HTTP 常因路由器 AP 隔离对手机不通）。TrollStore 装的 App 不在
`ideviceinstaller list`，其 Documents 的 AFC House Arrest 返回 `InstallationLookupFailed`
（Info.plist 未设 `UIFileSharingEnabled`），结果文件需 App 内 NSLog 或手读回传。

## 对照口径

验证对照的是 **Android 原版 `Calendar_8.1.2.apk`（`com.android.calendar`）反编译 oracle 的语义**
（跨平台移植一致性），**不是** iOS 原版 `com.smartisan.calendar` 1.6.0。

## 说明

- 时区感知的 RRULE 展开仅存在于 C ABI / JNI 层；ObjC 桥不暴露 `expand_in_timezone`（调用方需时区
  展开请走 C API）。
- 公开仓库包含对原版 App 协议/行为的逆向重实现产物，仅供研究。
