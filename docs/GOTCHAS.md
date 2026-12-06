# 坑点大全（实战踩坑记录）

移植 + 双端构建 + 越狱真机交付过程中实际踩到的坑，按主题分类。每条给
**现象 / 根因 / 解法**。多数条目在本仓库的构建/验证流程里都出现过，解法已验证。

## A. iOS 构建与签名

### A1. `.app` 反复附着 `com.apple.FinderInfo` xattr → codesign 报 detritus
- **现象**：`codesign --verify --strict` 失败，报 `resource fork, Finder information, or
  similar detritus not allowed`。
- **根因**：在 macOS 工作区（尤其经 Finder / 打包流程）碰到文件，会自动写 FinderInfo 扩展属性；
  iOS 签名不允许这些元数据。
- **解法**：签名前递归清扩展属性再签：
  ```bash
  find App.app -exec xattr -c {} \;    # 或 xattr -cr App.app
  codesign --force --sign <identity> App.app
  ```
  打 `.tipa` 时用 `ditto --noextattr` / `zip -X` 避免再次带入。

### A2. 静态库 `.a` 架构不对（非 arm64 / fat）
- **现象**：链接 VerifyApp 报架构不匹配，或 `lipo -archs` 不是 `arm64`。
- **根因**：`cargo build` 没指定 iOS target，或 host 是 Apple Silicon 时产出了 arm64-darwin 而非 iOS。
- **解法**：显式 `cargo rustc --target aarch64-apple-ios --crate-type staticlib`，产出后用
  `lipo -archs` + `file -b`（应为 `ar archive`）双校验（见 `scripts/build-ios.sh`）。

### A3. iOS target 未安装
- **现象**：`error: the target aarch64-apple-ios is not installed`。
- **解法**：`rustup target add aarch64-apple-ios`。这是 clone 后构建的前置（README/PORTING 已标）。

### A4. ObjC 链接需 `-lc++`
- **现象**：链接期 `clang` 报 C++ 运行时符号缺失。
- **根因**：Rust 静态库经 `build.rs`/`println!("cargo:rustc-link-arg=-lc++")` 或链接命令显式带 `-lc++`。
- **解法**：`VerifyApp/build.sh` 的 clang 命令保留 `-lc++`（连同 `-framework UIKit/Foundation/Security`）。

## B. 越狱机交付（TrollStore 通道）

### B1. `ideviceinstaller` 直装被 profile 校验挡
- **现象**：报 `0xe8008015`（`ProfileMismatchedEmbeddedProvisioningProfile` 之类）。
- **根因**：当前 iOS 开发 profile 只授权特定 UDID 的设备，换一台手机就装不上。
- **解法**：越狱机走 **TrollStore** 装 `.tipa`，绕过 `installd` 的 profile 校验。

### B2. TrollStore 装的 App 不在 `ideviceinstaller list`
- **现象**：装好了、桌面有图标，但 `ideviceinstaller list` 找不到 bundle id。
- **根因**：TrollStore 绕过 `installd`，不走系统安装登记。
- **解法**：以**桌面图标 + syslog + App 输出文件**为真，别依赖 `ideviceinstaller`。

### B3. Documents 文件拉不回来（AFC `InstallationLookupFailed`）
- **现象**：`afcclient --documents <bundle-id>` 报 `InstallationLookupFailed` / "not present"。
- **根因**：Info.plist 未设 `UIFileSharingEnabled`（且 House Arrest 对 TrollStore App 定位不到容器）。
- **解法**：要么给 App 加 `UIFileSharingEnabled`，要么让 App 把结果 `NSLog` 出来 / 机主在设备上直接读。
  结果文件沙盒容器 UUID 每次重装会变，别写死路径。

### B4. 局域网 HTTP 交付对手机不通（路由器 AP 隔离）
- **现象**：Mac 起 `python -m http.server`，TrollStore「Install from URL」连不上；关掉 Mac 防火墙也没用。
- **根因**：路由器开了 AP/客户端隔离，手机和 Mac 不同广播域，互相 ping 不通。
- **解法**：用 **AirDrop** 传 `.tipa` 到手机再装。AirDrop 是 GUI，无可靠 CLI 发送端。

## C. 跨平台 / 双端桥设计

### C1. 时区感知 RRULE 展开只在一端暴露
- **现象**：Android/JNI 有 `rruleExpandInTimeZone`，iOS/ObjC 桥没有对应入口。
- **根因**：设计取舍——iOS 桥刻意只暴露 11 个入口，时区展开留在 C API 层（`sml_rrule_expand_in_timezone`）。
- **影响**：ObjC 调用方需要时区展开要走 C API，不是 bug。别误当成「iOS 缺功能」。

### C2. 农历闰月的往返一致性
- **现象**：公历→农历→公历对不齐，或闰月标志丢失。
- **根因**：闰月月份编号与「是否闰」是两个独立维度，序列化时只存 month 会丢 leap 标志。
- **解法**：`sml-lunar` 的返回同时带 year/month/day/leap；验证样本用含闰月的日期
  （如 2023-03-22 ↔ 2023 闰二月初一）覆盖。

### C3. RRULE 展开的单位是毫秒偏移
- **现象**：展开结果是 `[0, 86400000, 172800000]` 这类数字。
- **说明**：这是**相对起始时间的毫秒偏移**（DAILY COUNT=3 → 0 / 1 天 / 2 天），不是绝对时间戳。
  对齐 oracle 时按偏移比，别误按日期比。

### C4. 天气/风速/风向是查表不是计算
- **说明**：`rain-light → 小雨 / Light rain`、风速级别 `0 → 微风 / <10m/h`、风向 `2 → East`
  都是**映射表**。移植时最容易出错的是边界级别和 iOS 特有文案（`sml-weather` 里区分通用映射与
  `ios_*` 专用映射）。

## D. Android / JNI

### D1. JNI 不用 `jni` crate，纯符号命名匹配
- **说明**：`sml-jni` 靠 JNI 命名约定导出 `Java_com_smartisan_calendar_smlib_SmlibNative_*`，
  与 Java 侧 `native` 声明对应，**不引入** `jni` crate，减少依赖与 `RegisterNatives` 复杂度。
- **注意**：包名/方法名改动必须两侧同步，否则运行时 `UnsatisfiedLinkError`。

### D2. Android NDK 工具链路径探测
- **现象**：`build-android.sh` 找不到 NDK clang。
- **解法**：脚本按 `ANDROID_HOME/ndk/*`、`~/Library/Android/sdk/ndk/*`、`ndk-build` 所在目录多候选探测，
  取 `llvm/prebuilt/<tag>/bin` 下的 `aarch64-linux-android<api>-clang` + `llvm-ar`/`llvm-ranlib`。
  前置：设好 `ANDROID_HOME`。

## E. 逆向 / 对照方法

### E1. 对照口径搞错平台或版本
- **现象**：拿 iOS 原版 1.6.0 当 oracle 去比 Android 8.1.2 的语义，结论打架。
- **解法**：明确固定 oracle = **Android 8.1.2（com.android.calendar）**；iOS 侧做的是
  「与 Android oracle 语义一致」的跨平台移植验证，不是还原 iOS 原版。

### E2. 期望值不固化就会「每次重推」
- **解法**：把 oracle 期望值固化成结构化文件（`expected.jsonl`），验证脚本读它比对，
  避免靠记忆/手算复现期望值。

## F. 版本控制 / 仓库卫生

### F1. 构建产物混进仓库（.a / .so / .tipa / target）
- **现象**：仓库膨胀到上百 MB，diff 噪音大。
- **解法**：`.gitignore` 排 `target/`、`*.a`、`*.so`、`*.tipa`、`build/`、`Build/`、`DerivedData/`、
  `*.xcframework/`；产物一律由 `scripts/build-*.sh` 现场重建（本仓库纯源码约 3MB）。

### F2. 私密信息误入公开仓库
- **注意**：真机 UDID、签名 Team、本地绝对路径、凭据不要硬编码进源码/脚本/文档。
  签名 Team 在 `VerifyApp/build.sh` 里是**占位**，clone 者需换成自己的身份。
