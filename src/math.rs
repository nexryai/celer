pub fn calculate(input: &str) -> Result<String, &'static str> {
    if input.len() > 256 {
        return Err("Expression is too long");
    }
    let normalized: String = input
        .chars()
        .map(|character| match character {
            '×' => '*',
            '÷' => '/',
            '−' => '-',
            other => other,
        })
        .collect();
    let mut parser = Parser {
        input: &normalized,
        offset: 0,
    };
    let value = parser.expression(0, 0)?;
    if parser.peek().is_some() {
        return Err("Invalid expression");
    }

    let rounded = format!("{value:.11e}").parse::<f64>().unwrap_or(value);
    Ok(if rounded == 0.0 {
        "0".to_owned()
    } else if (1e-8..1e12).contains(&rounded.abs()) {
        rounded.to_string()
    } else {
        format!("{rounded:e}")
    })
}

struct Parser<'a> {
    input: &'a str,
    offset: usize,
}

impl Parser<'_> {
    fn peek(&mut self) -> Option<u8> {
        while matches!(self.byte(), Some(byte) if byte.is_ascii_whitespace()) {
            self.offset += 1;
        }
        self.byte()
    }

    fn byte(&self) -> Option<u8> {
        self.input.as_bytes().get(self.offset).copied()
    }

    fn digits(&mut self) {
        while matches!(self.byte(), Some(b'0'..=b'9')) {
            self.offset += 1;
        }
    }

    fn number(&mut self) -> Result<f64, &'static str> {
        let start = self.offset;
        self.digits();
        if self.byte() == Some(b'.') {
            self.offset += 1;
            self.digits();
        }
        if self.offset == start {
            return Err("Expected a number");
        }
        if matches!(self.byte(), Some(b'e' | b'E')) {
            self.offset += 1;
            if matches!(self.byte(), Some(b'+' | b'-')) {
                self.offset += 1;
            }
            self.digits();
        }
        self.input[start..self.offset]
            .parse()
            .map_err(|_| "Invalid number")
    }

    fn expression(&mut self, minimum: u8, depth: u8) -> Result<f64, &'static str> {
        if depth >= 48 {
            return Err("Expression is too deeply nested");
        }
        let mut left = match self.peek() {
            Some(sign @ (b'+' | b'-')) => {
                self.offset += 1;
                let operand = self.expression(5, depth + 1)?;
                if sign == b'-' { -operand } else { operand }
            }
            Some(b'(') => {
                self.offset += 1;
                let operand = self.expression(0, depth + 1)?;
                if self.peek() != Some(b')') {
                    return Err("Expected a closing parenthesis");
                }
                self.offset += 1;
                operand
            }
            _ => self.number()?,
        };

        while let Some(operator) = self.peek() {
            let (precedence, right_minimum) = match operator {
                b'+' | b'-' => (1, 2),
                b'*' | b'/' | b'%' => (3, 4),
                b'^' => (6, 6),
                _ => break,
            };
            if precedence < minimum {
                break;
            }
            self.offset += 1;
            let right = self.expression(right_minimum, depth + 1)?;
            left = match operator {
                b'+' => left + right,
                b'-' => left - right,
                b'*' => left * right,
                b'/' | b'%' if right == 0.0 => return Err("Division by zero"),
                b'/' => left / right,
                b'%' => left % right,
                b'^' => left.powf(right),
                _ => unreachable!(),
            };
        }
        if left.is_finite() {
            Ok(left)
        } else {
            Err("Result is outside the supported range")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::calculate;

    #[test]
    fn handles_precedence_and_decimal_rounding() {
        for (expression, result) in [
            ("1+1", "2"),
            ("2 + 3 × (4 − 1)", "11"),
            ("2^3^2", "512"),
            ("-2^2", "-4"),
            ("2^-3", "0.125"),
            ("0.1+0.2", "0.3"),
            ("1e-9÷2", "5e-10"),
            ("10%3", "1"),
        ] {
            assert_eq!(calculate(expression).as_deref(), Ok(result), "{expression}");
        }
    }

    #[test]
    fn rejects_invalid_or_unbounded_expressions() {
        for expression in ["1/0", "(1+2", "1+", "1+2unknown", "1e", "0^(-1)", "1e999"] {
            assert!(calculate(expression).is_err(), "{expression}");
        }
        assert!(calculate(&"-".repeat(60)).is_err());
        assert!(calculate(&"1+".repeat(200)).is_err());
    }
}
