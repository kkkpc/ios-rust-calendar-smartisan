# 农历数据与逐日验收

使用本机 Python 3.11 或更新版本重新导出。导出脚本用标准库只读打开 SQLite，并检查原文件的 SHA-256。Rust 引擎与测试直接使用生成结果。

```sh
python3 crates/sml-lunar/tests/gen_expect.py \
  '/Users/benm1/IPA锤子日历/work/build/Payload/SMCalendar.app/LunarCalendar.db'
cargo test -p sml-lunar --release -- --nocapture
cargo test --workspace
```

| 文件 | SHA-256 |
| --- | --- |
| LunarCalendar.db | `889349c8a7f8286dcb1f65dd4e960b193a2f7c8bdafb9903d1bffbc8da12a3b4` |
| gen_expect.py | `5802c7ace4ac333f358625204bf0bce7c10fc85f173923a8e14e3098a9b39e30` |
| full_range.tsv | `4575f9e3dfb00ee1f304a7400a3bb7632aa7e874571350b7f8a9c8addc58b778` |

原文件大小为 1,626,112 字节。唯一的表 `sm_chineseCalendar` 有 24,843 行连续的公历日期。

| 列 | 含义 |
| --- | --- |
| `date TEXT PRIMARY KEY` | 格式为 `YYYYMMDD` 的公历日期 |
| `lunnarStr TEXT` | 当天唯一的展示标签，可为农历日号、月名、节气或节日 |
| `festivalInLaw INTEGER` | App 的法定节日展示标记，原库有 748 行为 1，其余 24,095 行为 0 |

农历年、月、日和闰月标记由春节、日号、月名和固定农历节日共同还原。节气可以覆盖当天的日期标签，原库共有 1,566 个实际显示的节气。引擎通过 `LunarDate::displayed_solar_term` 返回这些标签。原库没有干支字段。`festivalInLaw` 随 TSV 原样保留。

| 公历区间（含两端） | 天数 | TSV 来源 |
| --- | ---: | --- |
| 1900-01-01 至 1969-12-28 | 25,564 | `astronomy` |
| 1969-12-29 至 2038-01-03 | 24,843 | `db` |
| 2038-01-04 至 2100-12-31 | 23,007 | `astronomy` |

补段按 Meeus 的朔日和太阳视黄经算法计算，使用 Espenak–Meeus ΔT 近似和 UTC+8 民用日期。冬至所在月为十一月。两个冬至月之间有 13 个月时，首个无中气月为闰月。生成器核对两端共有的农历月、连续月序、每月长度和春节序列。验收测试再核对 201 个春节及两个接缝前后的具体日期。

原库对 2033 年采用闰七月，8 月 25 日再次显示「七月」，12 月 22 日显示「冬月」。引擎沿用原库的闰七月。补段算法单独推算 2033 年会得到闰十一月。

原库在 1987-05-10 和 1988-05-08 均显示「初七」，相邻日期分别确定为「十三」和「廿三」。TSV 保留原始标签，验收将这两项单独计入 `raw_label_conflicts`，转换按还原的连续日序校验。

TSV 含 73,414 行日期及一行表头。逐日零差异统计针对还原后的数据库日期和算法补段。原库区间之外的逐日比对验证引擎符合算法基准。
