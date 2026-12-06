#ifndef SML_KIT_H
#define SML_KIT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define SML_OK 0
#define SML_INVALID_ARG 1
#define SML_PARSE 2
#define SML_IO 3
#define SML_UNSUPPORTED 4
#define SML_PANIC 5
#define SML_FEATURE_DISABLED 6
#define SML_NO_SPACE 7

typedef struct {
    int32_t year;
    uint32_t month;
    uint32_t day;
    bool is_leap_month;
} LunarC;

typedef struct {
    int32_t year;
    uint32_t month;
    uint32_t day;
} YmdC;

/* All strings are borrowed, NUL-terminated UTF-8 and valid for the process lifetime. */
typedef struct {
    const char *icon;
    const char *name_zh;
    const char *name_en;
} WeatherInfoC;

const char *sml_objc_bridge_version(void);

/* Dates are supported for Gregorian years 1900 through 2100, inclusive. */
int32_t sml_objc_lunar_from_gregorian(int32_t year, uint32_t month, uint32_t day, LunarC *out);
int32_t sml_objc_lunar_to_gregorian(const LunarC *input, YmdC *out);

/* Free valid handles (>= 8) exactly once. Parse returns 0 on invalid input or SML_PANIC. */
uint64_t sml_objc_rrule_parse(const char *input);
/*
 * Expands in UTC using start_ms as DTSTART and the window [start_ms, end_ms).
 * written is required. Pass out = NULL and cap = 0 to query the size.
 * SML_NO_SPACE gives the required count in written and leaves out unchanged.
 */
int32_t sml_objc_rrule_expand(uint64_t handle, int64_t start_ms, int64_t end_ms,
                             int64_t *out, size_t cap, size_t *written);
int32_t sml_objc_rrule_free(uint64_t handle);

/* WMO weather lookup. Unknown codes return SML_INVALID_ARG. */
int32_t sml_objc_weather_info(int32_t code, WeatherInfoC *out);

/* iOS resource and label lookups. NULL means missing or invalid input. */
const char *sml_objc_ios_weather_icon(const char *code);
const char *sml_objc_ios_wind_direction(const char *code);
const char *sml_objc_ios_wind_speed_zh(const char *code);
const char *sml_objc_ios_wind_speed_en(const char *code);

#ifdef __cplusplus
}
#endif

#endif
