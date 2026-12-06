# ios-rust-calendar-smartisan

锤子科技 Smartisan OS 日历 App 的**核心逻辑 Rust 重实现** + **iOS（Objective-C）绑定桥**，
以静态库形式嵌入 iOS App / 验证 Harness。

本项目是从更大范围的「锤子日历移植」工作里**抽出 iOS 相关部分**独立成仓，便于单独 clone、
编译、真机验证。

## 内容

- `crates/` — Rust 核心逻辑（9 个 crate，`sml-objc` 为 iOS 桥入口）：
  - `sml-objc`：Objective-C 桥（`crate-type = ["staticlib","rlib"]`），暴露 11 个 `sml_objc_*` 导出
  - `sml-capi`：C ABI 层（被 sml-objc 调用）
  - `sml-lunar`：农历公历互转（含闰月）
  - `sml-recurrence`：RRULE 重复规则解析与展开
  - `sml-holiday`：节假日（数据 `include_str!` 内置 `data/holidays.csv`，无外部文件依赖）
  - `sml-ics` / `sml-weather` / `sml-time` / `sml-smartrec`：ICS、天气/风速/风向映射、时区、智能推荐
- `sml-ios/` — iOS 桥目录：
  - `include/`：C 头文件
  - `SmlKit/`：Xcode module map
  - `lib/`：`scripts/build-ios.sh` 产出的 arm64 静态库（构建后生成，不入库）
  - `VerifyApp/`：单文件 ObjC 真机验证 App（跑 11 个 `sml_objc_*` 导出，输出 PASS/FAIL）
  - `OnDeviceTest/`：Xcode on-device 测试 harness
- `scripts/build-ios.sh` — 从 Rust 源码构建 arm64 iOS 静态库 `libsml_objc.a`（可选 `--xcframework`）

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
