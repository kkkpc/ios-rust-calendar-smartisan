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
- `sml-ios/` — include/ SmlKit/ VerifyApp/（桥验证 App）OnDeviceTest/、CalendarApp/（独立 SwiftUI 日历 MVP）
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

`VerifyApp/build.sh` 的签名身份为占位；使用该验证 App 时请自行配置签名，不要提交凭据。

### CalendarApp：独立 iOS 日历 MVP

`CalendarApp` 使用 bundle ID `org.smartisan.calendar.rust`，目标 iOS 15+。SwiftUI 负责界面与公历日期导航，通过 SmlKit/ObjC 桥调用 Rust 农历转换；系统日程由 EventKit 提供，不代表其他 Rust 领域能力都已接入界面。

需要 macOS、Xcode 和 iOS SDK、XcodeGen、Rust 及 `aarch64-apple-ios` target。在仓库根目录执行：

```bash
rustup target add aarch64-apple-ios
sml-ios/CalendarApp/build.sh
```

脚本生成 XCFramework，在实际 `CalendarApp` 目录生成工程，使用 iPhoneOS SDK 的 `-target CalendarApp` 构建，最后验证并打印 `build/releases/<SHA256>/` 下的 IPA/TIPA 路径。两个文件内容相同，应用为 ad-hoc 签名；TIPA 用于兼容设备上的 TrollStore 导入，**不是 App Store 发布包**。将 TIPA 传至手机后在 TrollStore 安装，再由用户启动并检查；打包成功并不证明安装、启动、视觉或权限功能在真机通过。不要修改或重签原版 IPA。

应用会请求系统日历权限，授权后只读展示所选日期的事件；拒绝或系统限制时不能读取，空日显示空状态，“新建”不写入事件。iOS 15–16 使用 `requestAccess(to: .event)`，iOS 17+ 使用 `requestFullAccessToEvents`；工程包含 `NSCalendarsUsageDescription` 和 `NSCalendarsFullAccessUsageDescription`。系统所称“完整访问”不等于本应用会写入；本 MVP 不创建、修改或删除事件。日期统一圆点表示有事件，不宣称复刻原版标记语义。当前没有后台隐私遮罩，切换应用时系统任务切换器可能展示屏幕内容。权限弹窗、数据内容和视觉效果须分别在目标设备验证，不要把构建或模型测试当作真机通过。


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

曾遇到 `ideviceinstaller` 直装被 profile 校验挡；可在支持的设备上通过 **TrollStore** 导入 `.tipa`。AirDrop 是一种传输方式；局域网 HTTP 不通时应排查网络隔离。TrollStore 安装的 App 可能不出现在 `ideviceinstaller list`，列表结果不能单独证明安装或未安装；以设备实际操作为准。某次 VerifyApp 的 Documents 经 AFC House Arrest 返回 `InstallationLookupFailed`，不能据此推断所有应用的容器行为。

## 对照口径

验证对照的是 **Android 原版 `Calendar_8.1.2.apk`（`com.android.calendar`）反编译 oracle 的语义**
（跨平台移植一致性），**不是** iOS 原版 `com.smartisan.calendar` 1.6.0。

## 说明

- 时区感知的 RRULE 展开仅存在于 C ABI / JNI 层；ObjC 桥不暴露 `expand_in_timezone`（调用方需时区
  展开请走 C API）。
- 公开仓库包含对原版 App 协议/行为的逆向重实现产物，仅供研究。
