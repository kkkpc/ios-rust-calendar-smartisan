# 移植方法与架构说明

本文说明 `smlib` 全栈是怎么从锤子 Smartisan OS 日历 App 的逆向产物**重建**为跨平台 Rust 库的：
分层架构、移植方法、双端桥设计、以及如何验证移植正确性。

## 0. 核心思路：核心逻辑一次重写，两端各挂薄桥

原版日历的核心领域逻辑（农历、重复规则 RRULE、天气图标/风速/风向映射、节假日、ICS）是
平台无关的纯计算。把它用 **Rust 重实现为平台无关的核心 crate**，再在两端各挂一层**薄桥**
（iOS = Objective-C 静态库，Android = JNI 共享库），App 侧只调桥。

```
                     ┌─────────────────────────────┐
   领域逻辑（纯 Rust，平台无关）                       │
   sml-lunar  sml-recurrence  sml-weather             │
   sml-holiday sml-ics  sml-time  sml-data            │
   sml-store  sml-smartrec                            │
                     └──────────────┬──────────────┘
                                    │ 调用
                     ┌──────────────▼──────────────┐
                     │   sml-capi（C ABI 薄封装）     │
                     └──────┬───────────────┬──────┘
                            │               │
              ┌─────────────▼───┐      ┌────▼──────────────┐
              │ sml-objc        │      │ sml-jni            │
              │ (iOS staticlib) │      │ (Android cdylib)   │
              │ 11 个 sml_objc_*│      │ Java_com_smartisan…│
              └────────┬────────┘      └────┬───────────────┘
                       │                    │
              iOS App / VerifyApp      Android App (Java)
```

**关键原则**：领域 crate 不 `#[cfg]` 平台、不碰 FFI；所有平台差异收敛到桥层。这样核心逻辑
只写一次，两端行为由同一份代码保证一致。

## 1. Oracle：正确性从哪来

移植不是凭记忆重写，而是**对照原版 App 的可观测行为**：

- **Android oracle**：反编译 `Calendar_8.1.2.apk`（`com.android.calendar`），提取
  农历算法、RRULE 展开、天气/风速/风向的映射表，作为期望值的**权威语义源**。
- 期望值固化在 `outputs/.../oracle/expected.jsonl`（移植工作区，未随本仓发布），
  形如每个入口的输入→期望输出。
- **验证即对照**：同一输入喂给 Rust 实现，逐项比对 oracle 语义。

> 口径注意：iOS 侧的对照是 **Android 8.1.2 oracle**（跨平台移植一致性），
> **不是** iOS 原版 `com.smartisan.calendar` 1.6.0（两者不同平台、不同版本）。

## 2. 分层详解

### 2.1 领域 crate（纯 Rust，0 外部依赖）
| crate | 职责 |
|---|---|
| `sml-time` | 时间/时区基础类型 |
| `sml-lunar` | 公历↔农历互转（含闰月，如 2023 闰二月初一） |
| `sml-recurrence` | RRULE 解析与展开（`FREQ`/`COUNT`/`INTERVAL`…→ 毫秒时间戳序列） |
| `sml-holiday` | 节假日查询；数据 `include_str!("../data/holidays.csv")` **编译期内置**，无运行时文件依赖 |
| `sml-weather` | 天气代码、风速/风向 → 文案/图标映射 |
| `sml-ics` | iCalendar 解析 |
| `sml-smartrec` | 智能推荐（可选 feature） |
| `sml-data` / `sml-store` | 数据准备与存储辅助 |

依赖方向：领域 crate 只依赖更基础的领域 crate，**绝不反向依赖 capi/桥**。

### 2.2 C ABI 层 `sml-capi`
把领域能力封装成稳定 C 符号，供两端桥共用：
`sml_version` / `sml_features` / `sml_holiday_lookup` / `sml_weather_icon` / `sml_rrule_*` /
`sml_string_free`（内存归还约定，见 GOTCHAS 的 FFI 内存一节）。
时区感知的 RRULE 展开 `sml_rrule_expand_in_timezone` 在此层暴露。

### 2.3 iOS 桥 `sml-objc`
- `crate-type = ["staticlib","rlib"]`，产物 `libsml_objc.a`（arm64）。
- 导出 11 个 `sml_objc_*` C 符号，App 通过 `include/sml_kit.h` 调用。
- **不暴露**时区感知展开（调用方需时区展开请走 C API）。原因见 GOTCHAS。

### 2.4 Android 桥 `sml-jni`
- `crate-type = ["cdylib"]`，产物 `libsml_jni.so`（arm64-v8a）。
- 按 **JNI 命名约定**导出 `Java_com_smartisan_calendar_smlib_SmlibNative_*`，
  与 `sml-android/java/.../SmlibNative.java` 的 `native` 声明一一对应。
- **不用** `jni` crate 的注册机制，纯静态符号命名匹配，减少依赖。
- 暴露 `rruleExpandInTimeZone`（时区展开，iOS 桥没有的那条）。

## 3. 移植工作流（可复现的方法）

1. **取 oracle**：反编译原版 APK，定位目标算法（农历/RRULE/天气映射），抽成
   「输入→期望输出」样本集。
2. **重写为 Rust**：按样本实现领域 crate，单元测试对齐样本。
3. **封 C ABI**：`sml-capi` 暴露稳定符号，定义内存所有权与归还约定。
4. **挂双端桥**：`sml-objc` / `sml-jni` 各自包一层，命名对齐平台惯例。
5. **双端验证**：
   - 桌面/差分：`sml-differential`（`sml-cli`）跑样本比对。
   - 真机：`sml-ios/VerifyApp` 跑 11 个入口输出 PASS/FAIL（见 README 真机结果 11/11）；
     Android 侧走 `sml-android` Java 包装。
6. **固化**：期望值、脚本、文档进版本控制。

## 4. 目录导航

```
crates/            14 个 Rust crate（见 §2.1）
  sml-capi/        C ABI 薄封装
  sml-objc/        iOS 桥（staticlib）
  sml-jni/         Android 桥（cdylib）
sml-ios/           iOS 集成：include/ SmlKit/ VerifyApp/ OnDeviceTest/ CalendarApp/
sml-android/       Android 集成：java/（SmlibNative 等 4 个包装类）
scripts/           build-ios.sh（→ libsml_objc.a）、build-android.sh（→ libsml_jni.so）
docs/              PORTING.md（本文）、GOTCHAS.md（坑点大全）
```

## 5. 构建入口

- iOS：`bash scripts/build-ios.sh`（可选 `--xcframework`）→ `sml-ios/lib/arm64-ios/libsml_objc.a`
- Android：`bash scripts/build-android.sh`（需 Android NDK）→ `libsml_jni.so`
- VerifyApp（iOS 真机验证）：`cd sml-ios/VerifyApp && bash build.sh`

前置：iOS 需 `rustup target add aarch64-apple-ios` + Xcode；Android 需 `ANDROID_HOME`/NDK。

## 6. CalendarApp MVP：实际接线与验收边界

CalendarApp 是独立于原版的 SwiftUI iOS 15+ 应用，bundle ID `org.smartisan.calendar.rust`。调用链是 SwiftUI 日期界面 → `CalendarModel` → `SmlLunar` Swift 包装 → `sml_objc_lunar_from_gregorian` → Rust 农历核心；其余 Rust crate 的存在不代表已接入这个页面。EventKit 是独立的系统日程读取路径，不经过 Rust 桥。页面展示所选日期事件和事件日期圆点；不创建、修改或删除事件，“新建”仅说明只读限制。

日历授权在 iOS 15–16 走 `requestAccess(to: .event)`，iOS 17+ 走 `requestFullAccessToEvents`；`project.yml` 配置旧版及新版两个日历用途说明。系统的 full access 权限本身也允许写入，但本应用的实现范围是只读。无授权、系统限制、空事件和权限请求错误应区分处理；日期边界使用本地日历而非固定 86400 秒。用户选择不加后台隐私遮罩，因此系统任务切换器可能显示日程内容。

构建入口 `sml-ios/CalendarApp/build.sh` 需要 Rust iOS target、Xcode/iOS SDK 和 XcodeGen。它在实际 app 目录生成工程并以 `-target CalendarApp -sdk iphoneos${sdk_version}` 构建，生成相同内容的 IPA/TIPA；使用 ad-hoc 签名，不是 App Store 分发签名。TrollStore 安装与冷启动、权限弹窗、真实事件和界面需在目标手机分别验证。程序模型测试、Rust 测试、构建和包校验各有独立范围，不能替代真机验证；不要将个人日程文本写入测试日志或文档。

视觉依据是已观察到的 iOS 原版月视图，日期标记统一用圆点表示真实事件，并非已证实的原版星/点规则；Android oracle 的算法语义与 iOS 页面视觉证据是不同维度，不能相互代替。
