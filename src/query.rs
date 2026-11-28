use crate::{currency::Conversion, math::calculate};

#[derive(Debug, PartialEq)]
pub enum Query<'a> {
    Apps(&'a str),
    Arithmetic(String),
    Currency(Conversion),
    Invalid(&'static str),
}

pub fn classify<'a>(input: &'a str, default_currency: &str) -> Query<'a> {
    let input = input.trim();
    if let Some(query) = Conversion::parse(input, default_currency) {
        return match query {
            Ok(request) => Query::Currency(request),
            Err(message) => Query::Invalid(message),
        };
    }

    let operators = "+-*/^%()×÷−";
    let explicit = input.strip_prefix('=');
    let resembles_math = input.chars().any(|character| character.is_ascii_digit())
        && input.chars().any(|character| operators.contains(character))
        && input.chars().all(|character| {
            character.is_ascii_digit()
                || character.is_ascii_whitespace()
                || ".eE".contains(character)
                || operators.contains(character)
        });
    if explicit.is_some() || resembles_math {
        match calculate(explicit.unwrap_or(input)) {
            Ok(result) => Query::Arithmetic(result),
            Err(message) => Query::Invalid(message),
        }
    } else {
        Query::Apps(input)
    }
}

#[cfg(test)]
mod tests {
    use super::{Query, classify};

    #[test]
    fn recognizes_calculations_without_hijacking_app_queries() {
        assert_eq!(classify("1+1", "JPY"), Query::Arithmetic("2".into()));
        assert_eq!(classify("=42", "JPY"), Query::Arithmetic("42".into()));
        assert_eq!(classify("1/0", "JPY"), Query::Invalid("Division by zero"));
        assert_eq!(classify("1Password", "JPY"), Query::Apps("1Password"));
        assert_eq!(classify("libre-office", "JPY"), Query::Apps("libre-office"));
        assert!(matches!(classify("1usd", "JPY"), Query::Currency(_)));
    }
}
