# sml-capi

C ABI 使用 UTF-8、NUL 结尾字符串。`size_t` 对应 Rust `usize`；布尔和结构体布局应使用 C 的 `_Bool` 和声明匹配的字段。

## 导出

```c
const char *sml_version(void);
uint64_t sml_features(void);
uint64_t sml_rrule_parse(const char *input);
int32_t sml_rrule_to_string(uint64_t id, char *output, size_t capacity);
int32_t sml_rrule_expand(uint64_t id, int64_t start_ms, int64_t end_ms, int64_t *output, size_t capacity, size_t *written);
int32_t sml_rrule_free(uint64_t id);
uint64_t sml_holiday_load(const uint8_t *input, size_t length);
int32_t sml_holiday_lookup(uint64_t id, int32_t ymd);
const char *sml_weather_icon(int32_t code);
int32_t sml_smartrec_parse(const char *input, char *output, size_t capacity);
void sml_string_free(char *value);
typedef struct { int32_t year; uint32_t month, day; _Bool is_leap_month; } LunarC;
typedef struct { int32_t year; uint32_t month, day; } YmdC;
int32_t sml_lunar_from_gregorian(int32_t year, uint32_t month, uint32_t day, LunarC *out);
int32_t sml_lunar_to_gregorian(const LunarC *lunar, YmdC *out);
int32_t sml_lunar_solar_term(const LunarC *lunar, const char **out);
char *sml_ics_escape_text(const char *input);
char *sml_ics_unescape_text(const char *input);
int32_t sml_ics_component_count(const char *input, const char *name);
typedef struct { const char *icon, *name_zh, *name_en; } WeatherInfoC;
int32_t sml_weather_info(int32_t code, WeatherInfoC *out);
const char *sml_ios_weather_icon(const char *code);
const char *sml_ios_wind_direction(const char *code);
const char *sml_ios_wind_speed_zh(const char *code);
const char *sml_ios_wind_speed_en(const char *code);
```

`WeatherInfoC` 分别为 WMO 图标标识、中文和英文描述，均为无量纲文本。天气代码未知或输出指针为空时 `sml_weather_info` 返回 `INVALID_ARG`，且不写输出。iOS 映射未知、输入为空或非 UTF-8 时返回空指针。扩展范围为 `[start_ms, end_ms)`，起点同时作为 DTSTART；`written` 返回所需元素数。`sml_rrule_parse` 和 `sml_holiday_load` 返回至少为 8 的句柄、失败返回 0、panic 返回 5；`sml_holiday_lookup` 的 0/1/2 分别表示未找到或句柄无效/节假日/工作日。`sml_smartrec_parse` 需要启用 smartrec feature。

## 返回码

| 名称 | 值 | 含义 |
|---|---:|---|
| OK | 0 | 成功 |
| INVALID_ARG | 1 | 参数无效 |
| PARSE | 2 | 解析失败 |
| IO | 3 | I/O 错误 |
| UNSUPPORTED | 4 | 不支持 |
| PANIC | 5 | 捕获到 panic |
| FEATURE_DISABLED | 6 | 功能未启用 |
| NO_SPACE | 7 | 输出空间不足 |

这些码只适用于返回状态的函数；句柄、指针、feature 位图和节假日查询有上述各自的约定。

## 所有权

| 返回值 | 所有权和释放方式 |
|---|---|
| `sml_ics_escape_text`、`sml_ics_unescape_text` 的非空返回值 | 调用者拥有，必须各调用一次 `sml_string_free` 释放。 |
| `sml_version`、`sml_weather_icon`、`sml_ios_weather_icon`、`sml_ios_wind_direction`、`sml_ios_wind_speed_zh`、`sml_ios_wind_speed_en` 的返回值 | 库拥有，进程生命周期内有效；不得修改或释放。 |
| `sml_lunar_solar_term` 写入的非空字符串 | 库拥有，进程生命周期内有效；不得修改或释放。 |
| `sml_weather_info` 写入的字符串字段 | 库拥有，进程生命周期内有效；不得修改或释放。 |

`sml_string_free(NULL)` 安全；不可用它释放上述借用字符串或调用者提供的输出缓冲区。调用者负责自己的输出缓冲区。规则句柄使用 `sml_rrule_free` 释放；现有节假日句柄没有释放接口。

## C 示例

```c
#include <stdint.h>
#include <stdio.h>
typedef struct { const char *icon, *name_zh, *name_en; } WeatherInfoC;
extern int32_t sml_weather_info(int32_t, WeatherInfoC *);
int main(void) {
    WeatherInfoC info;
    if (sml_weather_info(0, &info) == 0) puts(info.name_en);
    return 0;
}
```

## Swift 示例

```swift
// 用桥接头声明上方 WeatherInfoC 和 sml_weather_info。
var info = WeatherInfoC()
if sml_weather_info(0, &info) == 0, let name = info.name_en {
    print(String(cString: name))
}
```

## 农历和 ICS

农历接口支持公历与农历日期互转及查询节气；节气不存在时输出空指针。ICS 接口支持 TEXT 转义、反转义和组件计数。组件计数的非负结果可能与状态码数值重叠；调用前应确保参数有效。

C 示例（使用上方声明）：

```c
LunarC lunar;
if (sml_lunar_from_gregorian(2024, 2, 10, &lunar) == 0) {
    printf("%d-%u-%u\n", lunar.year, lunar.month, lunar.day);
}
char *escaped = sml_ics_escape_text("hello, world");
if (escaped) {
    puts(escaped);
    sml_string_free(escaped);
}
```

Swift 示例（通过桥接头导入上方声明）：

```swift
var lunar = LunarC()
if sml_lunar_from_gregorian(2024, 2, 10, &lunar) == 0 {
    print("\(lunar.year)-\(lunar.month)-\(lunar.day)")
}
if let escaped = sml_ics_escape_text("hello, world") {
    print(String(cString: escaped))
    sml_string_free(escaped)
}
```
