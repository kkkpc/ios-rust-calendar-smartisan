#!/usr/bin/env python3
"""Regenerate data.rs and full_range.tsv offline using Python's standard library.

Usage: python3 crates/sml-lunar/tests/gen_expect.py /path/to/LunarCalendar.db
"""

from bisect import bisect_right
from datetime import date, timedelta
from hashlib import sha256
from math import floor, radians, sin
from pathlib import Path
import sqlite3
import sys

DB_SHA256 = "889349c8a7f8286dcb1f65dd4e960b193a2f7c8bdafb9903d1bffbc8da12a3b4"
FIRST = date(1900, 1, 1)
LAST = date(2100, 12, 31)
ONE_DAY = timedelta(days=1)
DAYS = "初一 初二 初三 初四 初五 初六 初七 初八 初九 初十 十一 十二 十三 十四 十五 十六 十七 十八 十九 二十 廿一 廿二 廿三 廿四 廿五 廿六 廿七 廿八 廿九 三十".split()
MONTHS = "正月 二月 三月 四月 五月 六月 七月 八月 九月 十月 冬月 腊月".split()
FESTIVALS = {
    "春节": (1, 1), "元宵": (1, 15), "端午": (5, 5), "七夕": (7, 7),
    "中秋": (8, 15), "重阳": (9, 9), "腊八": (12, 8), "小年": (12, 23),
}
TERMS = "小寒 大寒 立春 雨水 惊蛰 春分 清明 谷雨 立夏 小满 芒种 夏至 小暑 大暑 立秋 处暑 白露 秋分 寒露 霜降 立冬 小雪 大雪 冬至".split()
# The raw labels remain in the fixture. These two isolated labels contradict
# both neighboring day numbers and their own reconstructed month starts.
LABEL_CORRECTIONS = {
    date(1987, 5, 10): ("初七", "十三"),
    date(1988, 5, 8): ("初七", "廿三"),
}


def sin_deg(angle):
    return sin(radians(angle))


def new_moon(k):
    """Meeus, Astronomical Algorithms, chapter 49, new moon JDE (TT)."""
    t = k / 1236.85
    e = 1 - 0.002516 * t - 0.0000074 * t**2
    m = 2.5534 + 29.10535670 * k - 0.0000014 * t**2 - 0.00000011 * t**3
    p = (201.5643 + 385.81693528 * k + 0.0107582 * t**2
         + 0.00001238 * t**3 - 0.000000058 * t**4)
    f = (160.7108 + 390.67050284 * k - 0.0016118 * t**2
         - 0.00000227 * t**3 + 0.000000011 * t**4)
    node = 124.7746 - 1.56375580 * k + 0.0020672 * t**2 + 0.00000215 * t**3
    terms = (
        (-0.40720, p), (0.17241 * e, m), (0.01608, 2 * p), (0.01039, 2 * f),
        (0.00739 * e, p - m), (-0.00514 * e, p + m), (0.00208 * e**2, 2 * m),
        (-0.00111, p - 2 * f), (-0.00057, p + 2 * f), (0.00056 * e, 2 * p + m),
        (-0.00042, 3 * p), (0.00042 * e, m + 2 * f), (0.00038 * e, m - 2 * f),
        (-0.00024 * e, 2 * p - m), (-0.00017, node), (-0.00007, p + 2 * m),
        (0.00004, 2 * p - 2 * f), (0.00004, 3 * m), (0.00003, p + m - 2 * f),
        (0.00003, 2 * p + 2 * f), (-0.00003, p + m + 2 * f),
        (0.00003, p - m + 2 * f), (-0.00002, p - m - 2 * f),
        (-0.00002, 3 * p + m), (0.00002, 4 * p),
        (0.000325, 299.77 + 0.107408 * k - 0.009173 * t**2),
        (0.000165, 251.88 + 0.016321 * k), (0.000164, 251.83 + 26.651886 * k),
        (0.000126, 349.42 + 36.412478 * k), (0.000110, 84.66 + 18.206239 * k),
        (0.000062, 141.74 + 53.303771 * k), (0.000060, 207.14 + 2.453732 * k),
        (0.000056, 154.84 + 7.306860 * k), (0.000047, 34.52 + 27.261239 * k),
        (0.000042, 207.19 + 0.121824 * k), (0.000040, 291.34 + 1.844379 * k),
        (0.000037, 161.72 + 24.198154 * k), (0.000035, 239.56 + 25.513099 * k),
        (0.000023, 331.55 + 3.592518 * k),
    )
    mean = (2451550.09765 + 29.530588853 * k + 0.0001337 * t**2
            - 0.000000150 * t**3 + 0.00000000073 * t**4)
    return mean + sum(amplitude * sin_deg(angle) for amplitude, angle in terms)


def delta_t(year):
    """Espenak–Meeus piecewise TT−UT approximation, in seconds."""
    if year < 1900:
        t = year - 1860
        return 7.62 + 0.5737*t - 0.251754*t**2 + 0.01680668*t**3 - 0.0004473624*t**4 + t**5/233174
    if year < 1920:
        t = year - 1900
        return -2.79 + 1.494119*t - 0.0598939*t**2 + 0.0061966*t**3 - 0.000197*t**4
    if year < 1941:
        t = year - 1920
        return 21.20 + 0.84493*t - 0.076100*t**2 + 0.0020936*t**3
    if year < 1961:
        t = year - 1950
        return 29.07 + 0.407*t - t**2/233 + t**3/2547
    if year < 1986:
        t = year - 1975
        return 45.45 + 1.067*t - t**2/260 - t**3/718
    if year < 2005:
        t = year - 2000
        return 63.86 + 0.3345*t - 0.060374*t**2 + 0.0017275*t**3 + 0.000651814*t**4 + 0.00002373599*t**5
    if year < 2050:
        t = year - 2000
        return 62.92 + 0.32217*t + 0.005589*t**2
    return -20 + 32*((year - 1820)/100)**2 - 0.5628*(2150 - year)


def civil_day(jde):
    # At UT midnight, subtract 1721424.5 to obtain the Python ordinal.
    year = 2000 + (jde - 2451545.0) / 365.2425
    return date.fromordinal(floor(jde - 1721424.5 - delta_t(year) / 86400 + 8 / 24))


def solar_longitude(jde):
    """Meeus chapter 25, apparent ecliptic solar longitude."""
    t = (jde - 2451545.0) / 36525
    l0 = 280.46646 + 36000.76983*t + 0.0003032*t**2
    m = 357.52911 + 35999.05029*t - 0.0001537*t**2
    center = ((1.914602 - 0.004817*t - 0.000014*t**2) * sin_deg(m)
              + (0.019993 - 0.000101*t)*sin_deg(2*m) + 0.000289*sin_deg(3*m))
    return (l0 + center - 0.00569 - 0.00478*sin_deg(125.04 - 1934.136*t)) % 360


def principal_terms(year):
    # Use the third week of each Gregorian month to bracket its principal term.
    for month in range(1, 13):
        longitude = (270 + 30 * month) % 360
        estimate = date(year, month, 21).toordinal() + 1721424.5
        low, high = estimate - 5, estimate + 5
        for _ in range(32):
            midpoint = (low + high) / 2
            angle = (solar_longitude(midpoint) - longitude + 180) % 360 - 180
            if angle < 0:
                low = midpoint
            else:
                high = midpoint
        yield civil_day((low + high) / 2)


def astronomical_months():
    """Number months between winter solstices using UTC+8 civil dates."""
    moons = [civil_day(new_moon(k)) for k in range(-1300, 1300)]
    term_days = [d for year in range(1898, 2103) for d in principal_terms(year)]
    term_months = {bisect_right(moons, d) - 1 for d in term_days}
    solstices = term_days[11::12]
    solstice_months = [bisect_right(moons, d) - 1 for d in solstices]
    months = {}
    for solstice, first, end in zip(solstices, solstice_months, solstice_months[1:]):
        assert end - first in (12, 13)
        leap = next(i for i in range(first + 1, end) if i not in term_months) if end - first == 13 else None
        year = solstice.year
        month = 10
        for index in range(first, end):
            if index != leap:
                month = month % 12 + 1
                if month == 1:
                    year += 1
            start = moons[index]
            length = (moons[index + 1] - start).days
            assert length in (29, 30)
            months[start] = (year, month, int(index == leap), length)
    return months


def load_db(path):
    assert sha256(path.read_bytes()).hexdigest() == DB_SHA256
    with sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True) as db:
        rows = db.execute("SELECT date, lunnarStr, festivalInLaw FROM sm_chineseCalendar ORDER BY date")
        raw = {date.fromisoformat(day): (label, flag) for day, label, flag in rows}
    assert len(raw) == 24843
    assert (min(raw), max(raw)) == (date(1969, 12, 29), date(2038, 1, 3))
    assert (max(raw) - min(raw)).days + 1 == len(raw)
    return raw


def database_months(raw, astronomy):
    starts = set()
    observations = {}
    new_years = []
    for day, (label, _) in raw.items():
        if day in LABEL_CORRECTIONS:
            original, corrected = LABEL_CORRECTIONS[day]
            assert label == original
            assert raw[day - ONE_DAY][0] == DAYS[DAYS.index(corrected) - 1]
            assert raw[day + ONE_DAY][0] == DAYS[DAYS.index(corrected) + 1]
            label = corrected
        if label in DAYS:
            starts.add(day - timedelta(days=DAYS.index(label)))
        elif label in TERMS or label == "除夕":
            continue
        else:
            month, lunar_day = FESTIVALS[label] if label in FESTIVALS else (MONTHS.index(label) + 1, 1)
            start = day - timedelta(days=lunar_day - 1)
            starts.add(start)
            observations.setdefault(start, set()).add((month, label in FESTIVALS))
        if label == "春节":
            new_years.append(day)
    starts = sorted(starts)
    assert all((b - a).days in (29, 30) for a, b in zip(starts, starts[1:]))
    assert all(day + ONE_DAY in starts for day, (label, _) in raw.items() if label == "除夕")

    # The two truncated lunar years use the astronomical starts outside the DB.
    first_new_year = max(d for d, (_, month, leap, _) in astronomy.items()
                         if month == 1 and not leap and d < starts[0])
    last_new_year = min(d for d, (_, month, leap, _) in astronomy.items()
                        if month == 1 and not leap and d > starts[-1])
    extended_starts = sorted(set(starts) | {
        d for d in astronomy if first_new_year <= d < starts[0] or starts[-1] < d <= last_new_year
    })
    db_months = {}
    boundaries = [first_new_year, *new_years, last_new_year]
    for first, end in zip(boundaries, boundaries[1:]):
        year_starts = [d for d in extended_starts if first <= d < end]
        assert len(year_starts) in (12, 13)
        candidates = []
        leap_months = range(1, 13) if len(year_starts) == 13 else (0,)
        for leap in leap_months:
            numbering = [(m, 0) for m in range(1, 13)]
            if leap:
                numbering.insert(leap, (leap, 1))
            if all(observed == m and (not festival or not is_leap)
                   for d, (m, is_leap) in zip(year_starts, numbering)
                   for observed, festival in observations.get(d, ())):
                candidates.append(numbering)
        assert len(candidates) == 1, (first, candidates)
        for start, next_start, (month, leap) in zip(year_starts, year_starts[1:] + [end], candidates[0]):
            if start in starts:
                db_months[start] = first.year, month, leap, (next_start - start).days
    return db_months, new_years


def merge_months(raw, astronomy, db_months, db_new_years):
    first_db, last_db = min(db_months), max(db_months)
    months = {d: value for d, value in astronomy.items() if d < first_db or d > max(raw)}
    months.update(db_months)
    expected_next_start = last_db + timedelta(days=db_months[last_db][-1])
    assert db_months[first_db] == astronomy[first_db]
    assert db_months[last_db] == astronomy[last_db]
    assert expected_next_start == min(d for d in months if d > last_db)
    starts = sorted(months)
    for a, b in zip(starts, starts[1:]):
        year, month, leap, length = months[a]
        next_year, next_month, next_leap, _ = months[b]
        assert (b - a).days == length and length in (29, 30), (a, b, length)
        if next_leap:
            assert (next_year, next_month, leap) == (year, month, 0)
        elif month == 12:
            assert (next_year, next_month) == (year + 1, 1)
        else:
            assert (next_year, next_month) == (year, month + 1)
    cny = [d for d in starts if months[d][1:3] == (1, 0)]
    assert [d for d in cny if min(raw) <= d <= max(raw)] == db_new_years
    assert all(b.year == a.year + 1 and (b - a).days in (353, 354, 355, 383, 384, 385)
               for a, b in zip(cny, cny[1:]))
    return months


def write(months, raw):
    root = Path(__file__).resolve().parent.parent
    starts = sorted(months)
    first_year = months[starts[bisect_right(starts, FIRST) - 1]][0]
    last_year = months[starts[bisect_right(starts, LAST) - 1]][0]
    selected = [start for start in starts if first_year <= months[start][0] <= last_year]
    data = [
        "// Generated by tests/gen_expect.py.",
        "// LunarCalendar.db SHA-256: " + DB_SHA256,
        "// See tests/README.md for date coverage and decoding rules.",
        "",
        "use super::LunarMonth;",
        "",
        "pub(super) const MONTHS: &[LunarMonth] = &[",
    ]
    for start in selected:
        year, month, leap, length = months[start]
        offset = (start - FIRST).days
        data.append(f"    LunarMonth::new({offset}, {year}, {month}, {str(bool(leap)).lower()}, {length}),")
    data += ["];", "", "pub(super) const DISPLAYED_SOLAR_TERMS: &[(i32, &str)] = &["]
    for day, (label, _) in raw.items():
        if label in TERMS:
            data.append(f'    ({(day - FIRST).days}, "{label}"),')
    data += ["];", ""]
    (root / "src/data.rs").write_text("\n".join(data), encoding="utf-8")

    with (root / "tests/full_range.tsv").open("w", encoding="utf-8", newline="\n") as fixture:
        fixture.write("gregorian\tlunar_year\tlunar_month\tlunar_day\tleap\tsource\tlunnarStr\tfestivalInLaw\n")
        for offset in range((LAST - FIRST).days + 1):
            day = FIRST + timedelta(days=offset)
            start = selected[bisect_right(selected, day) - 1]
            year, month, leap, _ = months[start]
            lunar_day = (day - start).days + 1
            source, label, flag = ("db", *raw[day]) if day in raw else ("astronomy", "", "")
            fixture.write(f"{day}\t{year}\t{month}\t{lunar_day}\t{leap}\t{source}\t{label}\t{flag}\n")
    print(f"db_rows={len(raw)} tsv_rows={(LAST - FIRST).days + 1} month_records={len(selected)}")


def main(path):
    raw = load_db(path)
    astronomy = astronomical_months()
    db_months, new_years = database_months(raw, astronomy)
    write(merge_months(raw, astronomy, db_months, new_years), raw)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
