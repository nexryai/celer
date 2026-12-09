mod apps;
mod blur;
mod launcher;
mod launchpad;

use std::env;
use std::process::ExitCode;

use celer::currency::{Rates, currency_code};
use celer::query::{Query, classify};
use launcher::Mode;

const USAGE: &str = "Usage: celer [--spotlight | --launchpad | --query EXPRESSION | --version]";

fn main() -> ExitCode {
    let result = run();
    if let Err(error) = result {
        eprintln!("Celer: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<(), String> {
    let arguments: Vec<_> = env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => spotlight(),
        [flag] if flag == "--spotlight" => spotlight(),
        [flag] if flag == "--launchpad" => {
            launcher::run(Mode::Launchpad).map_err(|error| error.to_string())
        }
        [flag] if flag == "--version" => {
            println!("Celer {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [flag] if flag == "--help" => {
            println!("{USAGE}");
            Ok(())
        }
        [flag, query] if flag == "--query" => match classify(query, &default_currency()?) {
            Query::Arithmetic(answer) => {
                println!("{answer}");
                Ok(())
            }
            Query::Currency(request) => {
                let result = Rates::default().convert(&request)?;
                println!("{} {}", result.amount, request.quote);
                if let Some(date) = result.date {
                    eprintln!("Frankfurter reference rate on {date}");
                }
                Ok(())
            }
            Query::Invalid(message) => Err(message.into()),
            Query::Apps(_) => Err("Enter an arithmetic expression or a currency amount".into()),
        },
        _ => Err(USAGE.into()),
    }
}

fn default_currency() -> Result<String, String> {
    let currency = env::var("CELER_CURRENCY").unwrap_or_else(|_| "JPY".into());
    currency_code(&currency).ok_or_else(|| "CELER_CURRENCY must be a three-letter code".into())
}

fn spotlight() -> Result<(), String> {
    launcher::run(Mode::Spotlight(default_currency()?)).map_err(|error| error.to_string())
}
