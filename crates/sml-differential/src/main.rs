use sml_lunar::LunarDate;
use sml_recurrence::Recurrence;
use sml_weather::WeatherCode;
use std::error::Error;
use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};

type Fallible<T> = Result<T, Box<dyn Error>>;

fn main() -> Fallible<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [input_flag, input, output_flag, output] = args.as_slice() else {
        return Err("usage: sml-differential --input <dir> --output <dir>".into());
    };
    if input_flag != "--input" || output_flag != "--output" {
        return Err("usage: sml-differential --input <dir> --output <dir>".into());
    }
    let input = PathBuf::from(input);
    let output = PathBuf::from(output);
    fs::create_dir_all(&output)?;

    run_fixture(
        &input,
        &output,
        "rrule.tsv",
        '\t',
        "id\trule\tdtstart_ms\tstart_ms\tend_ms\ttz\tnote",
        rrule,
    )?;
    run_fixture(
        &input,
        &output,
        "lunar.csv",
        ',',
        "gregorian_y,gregorian_m,gregorian_d",
        lunar,
    )?;
    run_fixture(&input, &output, "weather.csv", ',', "code", weather)?;
    Ok(())
}

fn run_fixture<const N: usize>(
    input: &Path,
    output: &Path,
    file: &str,
    delimiter: char,
    header: &str,
    run: impl Fn([&str; N]) -> Fallible<String>,
) -> Fallible<()> {
    let contents = fs::read_to_string(input.join(file))?;
    let mut lines = contents.lines();
    if lines.next() != Some(header) {
        return Err(format!("{file}: unexpected header").into());
    }
    let mut records = String::from("id\tstatus\tresult\n");
    for (index, line) in lines.enumerate() {
        let fields: Vec<_> = line.split(delimiter).collect();
        let fields = fields
            .try_into()
            .map_err(|_| format!("{file}:{}: expected {N} columns", index + 2))?;
        let record = run(fields).map_err(|error| format!("{file}:{}: {error}", index + 2))?;
        records.push_str(&record);
    }
    let group = file.split_once('.').unwrap().0;
    fs::write(output.join(format!("{group}-rust-out.tsv")), records)?;
    Ok(())
}

fn rrule([id, rule, dtstart, start, end, tz, _note]: [&str; 7]) -> Fallible<String> {
    let dtstart = dtstart.parse()?;
    let range = start.parse()?..end.parse()?;
    let result =
        Recurrence::parse(rule).and_then(|rule| rule.expand_in_timezone(dtstart, range, tz));
    Ok(match result {
        Ok(instances) => {
            let instances = instances.iter().map(i64::to_string).collect::<Vec<_>>();
            row(id, "ok", &format!("[{}]", instances.join(",")))
        }
        Err(error) => row(id, "error", &format!("{error:?}")),
    })
}

fn date(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

fn lunar([year, month, day]: [&str; 3]) -> Fallible<String> {
    let (year, month, day) = (year.parse()?, month.parse()?, day.parse()?);
    let id = date(year, month, day);
    let lunar = match LunarDate::from_gregorian(year, month, day) {
        Ok(lunar) => lunar,
        Err(error) => return Ok(row(&id, "error", &format!("{error:?}"))),
    };
    let gregorian = match lunar.to_gregorian() {
        Ok((y, m, d)) => date(y, m, d),
        Err(error) => format!("error({error:?})"),
    };
    let result = format!(
        "lunar={},leap={};gregorian={gregorian}",
        date(lunar.year, lunar.month, lunar.day),
        lunar.is_leap_month,
    );
    Ok(row(&id, "ok", &result))
}

fn weather([code]: [&str; 1]) -> Fallible<String> {
    let code = WeatherCode(code.parse()?);
    Ok(match code.info() {
        Some(info) => row(
            code.0,
            "ok",
            &format!("icon={};zh={};en={}", info.icon, info.name_zh, info.name_en),
        ),
        None => row(code.0, "unknown", ""),
    })
}

fn row(id: impl Display, status: &str, result: &str) -> String {
    format!("{id}\t{status}\t{result}\n")
}
