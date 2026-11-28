mod apps;
mod blur;
mod launcher;

use std::env;
use std::process::ExitCode;

use celer::currency::{Rates, currency_code};
use celer::query::{Query, classify};

fn main() -> ExitCode {
    let result = run();
    if let Err(error) = result {
        eprintln!("Celer: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn run() -> Result<(), String> {
    let currency = env::var("CELER_CURRENCY").unwrap_or_else(|_| "JPY".into());
    let currency = currency_code(&currency).ok_or("CELER_CURRENCY must be a three-letter code")?;

    let arguments: Vec<_> = env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => launcher::run(currency).map_err(|error| error.to_string()),
        [flag] if flag == "--version" => {
            println!("Celer {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [flag] if flag == "--help" => {
            println!("Usage: celer [--query EXPRESSION | --version]");
            Ok(())
        }
        [flag, query] if flag == "--query" => match classify(query, &currency) {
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
        _ => Err("Usage: celer [--query EXPRESSION | --version]".into()),
    }
}
