#![deny(unsafe_op_in_unsafe_fn)]

use sml_recurrence::{RecurWarning, Recurrence};
use std::io::{self, BufRead};
use std::process::ExitCode;

fn main() -> ExitCode {
    if let Err(error) = run() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [command, rule] if command == "rrule-parse" => {
            println!("{}", parse_rule(rule)?);
        }
        [command] if command == "rrule-roundtrip" => {
            for line in io::stdin().lock().lines() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                let rule = parse_rule(&line)?;
                let canonical = rule.to_string();
                if Recurrence::parse(&canonical)? != rule {
                    return Err("RRULE changed during roundtrip".into());
                }
                println!("{canonical}");
            }
        }
        [command] if command == "version" => println!("{}", env!("CARGO_PKG_VERSION")),
        _ => return Err("usage: sml-cli rrule-parse <RRULE> | rrule-roundtrip | version".into()),
    }
    Ok(())
}

fn parse_rule(input: &str) -> Result<Recurrence, sml_recurrence::RecurError> {
    let rule = Recurrence::parse(input)?;
    if rule.warnings.contains(&RecurWarning::UntilAndCount) {
        eprintln!("warning: RRULE contains both UNTIL and COUNT");
    }
    Ok(rule)
}
