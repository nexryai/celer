use std::collections::HashMap;
use std::str::FromStr;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use regex::Regex;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::Number;

const RATE_URL: &str = "https://api.frankfurter.dev/v2/rate";
const RATE_TTL: Duration = Duration::from_secs(30 * 60);

static CONVERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^([+-]?(?:(?:[0-9]{1,3}(?:,[0-9]{3})+|[0-9]+)(?:\.[0-9]+)?|\.[0-9]+))\s*([A-Za-z]{3})(?:(?:\s+(?:(?i:to|in)\s+)?|\s*→\s*)([A-Za-z]{3}))?$",
    )
    .expect("valid conversion expression")
});

#[derive(Clone, Debug, PartialEq)]
pub struct Conversion {
    pub amount: Decimal,
    pub base: String,
    pub quote: String,
}

impl Conversion {
    pub fn parse(input: &str, default_currency: &str) -> Option<Result<Self, &'static str>> {
        let matches = CONVERSION.captures(input)?;
        let amount = Decimal::from_str(&matches[1].replace(',', ""));
        let target = matches
            .get(3)
            .map_or(default_currency, |code| code.as_str());
        Some(match (amount, currency_code(target)) {
            (Ok(amount), Some(quote)) => Ok(Self {
                amount,
                base: matches[2].to_ascii_uppercase(),
                quote,
            }),
            (Err(_), _) => Err("Amount is outside the supported range"),
            (_, None) => Err("Use a three-letter currency code"),
        })
    }

    pub fn source(&self) -> String {
        format!("{} {}", self.amount.normalize(), self.base)
    }
}

pub fn currency_code(input: &str) -> Option<String> {
    (input.len() == 3 && input.bytes().all(|byte| byte.is_ascii_alphabetic()))
        .then(|| input.to_ascii_uppercase())
}

#[derive(Debug, PartialEq)]
pub struct Converted {
    pub amount: String,
    pub date: Option<String>,
}

impl Converted {
    fn new(amount: Decimal, date: Option<String>) -> Self {
        let digits = if amount.abs() < Decimal::new(1, 2) {
            8
        } else {
            2
        };
        Self {
            amount: amount.round_dp(digits).normalize().to_string(),
            date,
        }
    }
}

pub struct Rates {
    agent: ureq::Agent,
    cache: HashMap<(String, String), (Instant, Rate)>,
}

impl Default for Rates {
    fn default() -> Self {
        Self {
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(5)))
                .build()
                .into(),
            cache: HashMap::new(),
        }
    }
}

impl Rates {
    pub fn convert(&mut self, request: &Conversion) -> Result<Converted, &'static str> {
        if currency_code(&request.base).as_ref() != Some(&request.base)
            || currency_code(&request.quote).as_ref() != Some(&request.quote)
        {
            return Err("Use a three-letter currency code");
        }
        if request.base == request.quote {
            return Ok(Converted::new(request.amount, None));
        }

        let pair = (request.base.clone(), request.quote.clone());
        if let Some((fetched, rate)) = self.cache.get(&pair)
            && fetched.elapsed() < RATE_TTL
        {
            return rate.convert(request.amount);
        }

        let url = format!("{RATE_URL}/{}/{}", request.base, request.quote);
        let mut response = self.agent.get(&url).call().map_err(|error| match error {
            ureq::Error::StatusCode(400 | 404 | 422) => "Currency pair is unavailable",
            _ => "Could not reach Frankfurter",
        })?;
        let payload: RateResponse = response
            .body_mut()
            .with_config()
            .limit(8192)
            .read_json()
            .map_err(|_| "Invalid response from Frankfurter")?;
        let rate = Rate::from_response(payload, &request.base, &request.quote)?;
        let result = rate.convert(request.amount);
        self.cache.insert(pair, (Instant::now(), rate));
        result
    }
}

#[derive(Deserialize)]
struct RateResponse {
    date: String,
    base: String,
    quote: String,
    rate: Number,
}

struct Rate {
    value: Decimal,
    date: String,
}

impl Rate {
    fn from_response(
        response: RateResponse,
        base: &str,
        quote: &str,
    ) -> Result<Self, &'static str> {
        let error = "Invalid response from Frankfurter";
        if response.base != base || response.quote != quote {
            return Err(error);
        }
        let raw = response.rate.to_string();
        let value = Decimal::from_str(&raw)
            .or_else(|_| Decimal::from_scientific(&raw))
            .map_err(|_| error)?;
        if value <= Decimal::ZERO {
            return Err(error);
        }
        Ok(Self {
            value,
            date: response.date,
        })
    }

    fn convert(&self, amount: Decimal) -> Result<Converted, &'static str> {
        let result = self
            .value
            .checked_mul(amount)
            .ok_or("Converted amount is too large")?;
        Ok(Converted::new(result, Some(self.date.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::{Conversion, Rate, RateResponse, Rates};
    use rust_decimal::Decimal;

    #[test]
    fn parses_compact_and_explicit_currency_queries() {
        for (query, amount, base, quote) in [
            ("1usd", "1", "USD", "JPY"),
            ("1,234.50 EUR in usd", "1234.50", "EUR", "USD"),
            ("-.5 usd→eur", "-0.5", "USD", "EUR"),
            ("12 EUR JPY", "12", "EUR", "JPY"),
        ] {
            assert_eq!(
                Conversion::parse(query, "jpy").unwrap().unwrap(),
                Conversion {
                    amount: amount.parse().unwrap(),
                    base: base.into(),
                    quote: quote.into()
                }
            );
        }
        assert!(Conversion::parse("1,2usd", "JPY").is_none());
        assert!(Conversion::parse("1Password", "JPY").is_none());
        assert!(Conversion::parse("1usd", "bad/code").unwrap().is_err());
    }

    #[test]
    fn converts_reference_rates_and_checks_the_response_pair() {
        let fixture = r#"{"date":"2026-11-28","base":"USD","quote":"JPY","rate":159.42}"#;
        let response: RateResponse = serde_json::from_str(fixture).unwrap();
        let rate = Rate::from_response(response, "USD", "JPY").unwrap();
        let result = rate.convert(Decimal::new(150, 2)).unwrap();
        assert_eq!(result.amount, "239.13");
        assert_eq!(result.date.as_deref(), Some("2026-11-28"));
        let response = serde_json::from_str(fixture).unwrap();
        assert!(Rate::from_response(response, "EUR", "JPY").is_err());
    }

    #[test]
    fn same_currency_needs_no_network() {
        let request = Conversion::parse("42 jpy", "JPY").unwrap().unwrap();
        let result = Rates::default().convert(&request).unwrap();
        assert_eq!(result.amount, "42");
        assert_eq!(result.date, None);
    }
}
