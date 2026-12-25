//! Pure-Rust (MIT/Apache-safe) recursive-descent math & logic expression evaluator
//! for Rainmeter-style custom widget formulas and Quick Command Palette calculations.

use std::collections::HashMap;
use thiserror::Error;

/// Error returned when parsing or evaluating an expression fails.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ExprError {
    /// Unexpected character or token.
    #[error("syntax error: {0}")]
    Syntax(String),
    /// Unknown variable or function identifier.
    #[error("unknown identifier: {0}")]
    UnknownIdent(String),
    /// Wrong number of function arguments.
    #[error("invalid argument count for '{0}'")]
    Arity(String),
}

/// Evaluates an expression against a map of floating-point variables.
pub fn eval_expression(input: &str, vars: &HashMap<String, f64>) -> Result<f64, ExprError> {
    let tokens = tokenize(input)?;
    let mut parser = Parser {
        tokens: &tokens,
        pos: 0,
        vars,
    };
    let val = parser.parse_ternary()?;
    if parser.pos < parser.tokens.len() {
        return Err(ExprError::Syntax("unexpected trailing tokens".to_string()));
    }
    Ok(val)
}

/// Formats bytes into human-readable binary units (`GiB`, `MiB`, `KiB`, `B`).
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.1} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.1} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Formats uptime seconds into `Xd Yh Zm`.
#[must_use]
pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {mins}m")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Num(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret,
    Bang,
    Lt,
    Le,
    Gt,
    Ge,
    EqEq,
    BangEq,
    AndAnd,
    OrOr,
    Question,
    Colon,
    Comma,
    LParen,
    RParen,
}

fn tokenize(src: &str) -> Result<Vec<Token>, ExprError> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let raw: String = chars[start..i].iter().collect();
            let num = raw
                .parse::<f64>()
                .map_err(|_| ExprError::Syntax(format!("bad number '{raw}'")))?;
            out.push(Token::Num(num));
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '.')
            {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            out.push(Token::Ident(ident));
            continue;
        }
        let next = chars.get(i + 1).copied();
        match (ch, next) {
            ('<', Some('=')) => {
                out.push(Token::Le);
                i += 2;
            }
            ('>', Some('=')) => {
                out.push(Token::Ge);
                i += 2;
            }
            ('=', Some('=')) => {
                out.push(Token::EqEq);
                i += 2;
            }
            ('!', Some('=')) => {
                out.push(Token::BangEq);
                i += 2;
            }
            ('&', Some('&')) => {
                out.push(Token::AndAnd);
                i += 2;
            }
            ('|', Some('|')) => {
                out.push(Token::OrOr);
                i += 2;
            }
            ('+', _) => {
                out.push(Token::Plus);
                i += 1;
            }
            ('-', _) => {
                out.push(Token::Minus);
                i += 1;
            }
            ('*', _) => {
                out.push(Token::Star);
                i += 1;
            }
            ('/', _) => {
                out.push(Token::Slash);
                i += 1;
            }
            ('%', _) => {
                out.push(Token::Percent);
                i += 1;
            }
            ('^', _) => {
                out.push(Token::Caret);
                i += 1;
            }
            ('!', _) => {
                out.push(Token::Bang);
                i += 1;
            }
            ('<', _) => {
                out.push(Token::Lt);
                i += 1;
            }
            ('>', _) => {
                out.push(Token::Gt);
                i += 1;
            }
            ('?', _) => {
                out.push(Token::Question);
                i += 1;
            }
            (':', _) => {
                out.push(Token::Colon);
                i += 1;
            }
            (',', _) => {
                out.push(Token::Comma);
                i += 1;
            }
            ('(', _) => {
                out.push(Token::LParen);
                i += 1;
            }
            (')', _) => {
                out.push(Token::RParen);
                i += 1;
            }
            _ => return Err(ExprError::Syntax(format!("unexpected char '{ch}'"))),
        }
    }
    Ok(out)
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    vars: &'a HashMap<String, f64>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn consume(&mut self) -> Option<&Token> {
        let tok = self.tokens.get(self.pos);
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn parse_ternary(&mut self) -> Result<f64, ExprError> {
        let cond = self.parse_or()?;
        if matches!(self.peek(), Some(Token::Question)) {
            self.consume();
            let t_val = self.parse_ternary()?;
            if !matches!(self.consume(), Some(Token::Colon)) {
                return Err(ExprError::Syntax("expected ':' in ternary".to_string()));
            }
            let f_val = self.parse_ternary()?;
            Ok(if cond != 0.0 { t_val } else { f_val })
        } else {
            Ok(cond)
        }
    }

    fn parse_or(&mut self) -> Result<f64, ExprError> {
        let mut lhs = self.parse_and()?;
        while matches!(self.peek(), Some(Token::OrOr)) {
            self.consume();
            let rhs = self.parse_and()?;
            lhs = if lhs != 0.0 || rhs != 0.0 { 1.0 } else { 0.0 };
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<f64, ExprError> {
        let mut lhs = self.parse_cmp()?;
        while matches!(self.peek(), Some(Token::AndAnd)) {
            self.consume();
            let rhs = self.parse_cmp()?;
            lhs = if lhs != 0.0 && rhs != 0.0 { 1.0 } else { 0.0 };
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self) -> Result<f64, ExprError> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Some(Token::Lt) => 0,
                Some(Token::Le) => 1,
                Some(Token::Gt) => 2,
                Some(Token::Ge) => 3,
                Some(Token::EqEq) => 4,
                Some(Token::BangEq) => 5,
                _ => break,
            };
            self.consume();
            let rhs = self.parse_add()?;
            let res = match op {
                0 => lhs < rhs,
                1 => lhs <= rhs,
                2 => lhs > rhs,
                3 => lhs >= rhs,
                4 => (lhs - rhs).abs() < 1e-9,
                _ => (lhs - rhs).abs() >= 1e-9,
            };
            lhs = if res { 1.0 } else { 0.0 };
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<f64, ExprError> {
        let mut lhs = self.parse_mul()?;
        loop {
            match self.peek() {
                Some(Token::Plus) => {
                    self.consume();
                    lhs += self.parse_mul()?;
                }
                Some(Token::Minus) => {
                    self.consume();
                    lhs -= self.parse_mul()?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<f64, ExprError> {
        let mut lhs = self.parse_pow()?;
        loop {
            match self.peek() {
                Some(Token::Star) => {
                    self.consume();
                    lhs *= self.parse_pow()?;
                }
                Some(Token::Slash) => {
                    self.consume();
                    let rhs = self.parse_pow()?;
                    lhs = if rhs.abs() < 1e-12 { 0.0 } else { lhs / rhs };
                }
                Some(Token::Percent) => {
                    self.consume();
                    let rhs = self.parse_pow()?;
                    lhs = if rhs.abs() < 1e-12 { 0.0 } else { lhs % rhs };
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_pow(&mut self) -> Result<f64, ExprError> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.consume();
            let exp = self.parse_pow()?;
            Ok(base.powf(exp))
        } else {
            Ok(base)
        }
    }

    fn parse_unary(&mut self) -> Result<f64, ExprError> {
        match self.peek() {
            Some(Token::Minus) => {
                self.consume();
                Ok(-self.parse_unary()?)
            }
            Some(Token::Plus) => {
                self.consume();
                self.parse_unary()
            }
            Some(Token::Bang) => {
                self.consume();
                Ok(if self.parse_unary()? == 0.0 { 1.0 } else { 0.0 })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<f64, ExprError> {
        match self.consume().cloned() {
            Some(Token::Num(n)) => Ok(n),
            Some(Token::LParen) => {
                let v = self.parse_ternary()?;
                if !matches!(self.consume(), Some(Token::RParen)) {
                    return Err(ExprError::Syntax("expected ')'".to_string()));
                }
                Ok(v)
            }
            Some(Token::Ident(name)) => {
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.consume();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen)) {
                        loop {
                            args.push(self.parse_ternary()?);
                            if matches!(self.peek(), Some(Token::Comma)) {
                                self.consume();
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.consume(), Some(Token::RParen)) {
                        return Err(ExprError::Syntax("expected ')' after args".to_string()));
                    }
                    call_builtin(&name, &args)
                } else if name.eq_ignore_ascii_case("pi") {
                    Ok(std::f64::consts::PI)
                } else {
                    self.vars
                        .get(&name)
                        .copied()
                        .ok_or(ExprError::UnknownIdent(name))
                }
            }
            _ => Err(ExprError::Syntax("expected value".to_string())),
        }
    }
}

fn call_builtin(name: &str, args: &[f64]) -> Result<f64, ExprError> {
    match name {
        "abs" => single(name, args).map(f64::abs),
        "round" => single(name, args).map(f64::round),
        "floor" => single(name, args).map(f64::floor),
        "ceil" => single(name, args).map(f64::ceil),
        "sqrt" => single(name, args).map(|x| x.max(0.0).sqrt()),
        "sin" => single(name, args).map(f64::sin),
        "cos" => single(name, args).map(f64::cos),
        "min" => {
            if args.len() != 2 {
                return Err(ExprError::Arity(name.to_string()));
            }
            Ok(args[0].min(args[1]))
        }
        "max" => {
            if args.len() != 2 {
                return Err(ExprError::Arity(name.to_string()));
            }
            Ok(args[0].max(args[1]))
        }
        "clamp" => {
            if args.len() != 3 {
                return Err(ExprError::Arity(name.to_string()));
            }
            Ok(args[0].clamp(args[1], args[2]))
        }
        "lerp" => {
            if args.len() != 3 {
                return Err(ExprError::Arity(name.to_string()));
            }
            Ok(args[0] + (args[1] - args[0]) * args[2])
        }
        "pct" => {
            if args.len() != 2 {
                return Err(ExprError::Arity(name.to_string()));
            }
            Ok(if args[1].abs() < 1e-12 {
                0.0
            } else {
                (args[0] / args[1]) * 100.0
            })
        }
        _ => Err(ExprError::UnknownIdent(name.to_string())),
    }
}

fn single(name: &str, args: &[f64]) -> Result<f64, ExprError> {
    if args.len() != 1 {
        return Err(ExprError::Arity(name.to_string()));
    }
    Ok(args[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_math_logic_and_functions() {
        let mut vars = HashMap::new();
        vars.insert("cpu".to_string(), 72.5);
        vars.insert("ram".to_string(), 12.0);
        vars.insert("ram_total".to_string(), 32.0);

        assert_eq!(eval_expression("2 + 3 * 4", &vars).expect("math"), 14.0);
        assert_eq!(
            eval_expression("cpu > 70 ? clamp(cpu, 0, 100) : 0", &vars).expect("ternary"),
            72.5
        );
        assert_eq!(
            eval_expression("round(pct(ram, ram_total))", &vars).expect("fn"),
            38.0
        );
        assert_eq!(eval_expression("2 ^ 10", &vars).expect("pow"), 1024.0);
    }
}
