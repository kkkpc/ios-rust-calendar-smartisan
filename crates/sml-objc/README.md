# 在 Xcode 中接入 SmlKit

从工作区根目录运行 `./scripts/build-ios.sh`，将 `sml-ios/lib/arm64-ios/libsml_objc.a` 拖入 Xcode，并加入目标的 **Link Binary With Libraries**。将 **Header Search Paths** 指向 `sml-ios/include/`，将 **Swift Compiler – Search Paths → Import Paths**（`SWIFT_INCLUDE_PATHS`）指向 `sml-ios/SmlKit/`。Swift 用 `import SmlKit` 调用 C ABI。需要使用 `SmlRule`、`SmlLunar.LunarDate` 和 `SmlWeather` 时，将 `sml-ios/SmlKit/SmlKit.swift` 加入应用目标的 **Compile Sources**，应用的模块名需与 C 模块 `SmlKit` 不同。混合工程可在 ObjC 桥接头中加入 `#import "sml_kit.h"`，ObjC 源文件也可直接导入该头。将 **Enable Bitcode**（`ENABLE_BITCODE`）设为 `NO`，并在 **Other Linker Flags**（`OTHER_LDFLAGS`）保留 `$(inherited)` 并添加 `-lc++`。

脚本默认生成 arm64 真机静态库。安装完整 Xcode 后，可运行 `./scripts/build-ios.sh --xcframework` 生成 `sml-ios/lib/SmlKit.xcframework`。该 XCFramework 包含 arm64 真机库和 C 模块。Swift 包装文件仍可加入应用目标。
