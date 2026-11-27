use crate::{Expr, Function, ParseError, Token};

pub const MAXIMUM_TOKENS_TO_PARSE: usize = 1000;

pub fn parse(tokens: &[Token]) -> Result<Expr, ParseError> {
    if tokens.is_empty() {
        return Err(ParseError::NoInput);
    }
    if tokens.len() > MAXIMUM_TOKENS_TO_PARSE {
        return Err(ParseError::TooManyTokens {
            count: tokens.len(),
            maximum: MAXIMUM_TOKENS_TO_PARSE,
        });
    }

    let mut parser = Parser { tokens, index: 0 };
    let expression = parser.expression(1)?;
    if parser.index != tokens.len() {
        return Err(ParseError::TrailingToken { index: parser.index });
    }
    Ok(expression)
}

struct Parser<'a> {
    tokens: &'a [Token],
    index: usize,
}

impl Parser<'_> {
    fn expression(&mut self, minimum_precedence: u8) -> Result<Expr, ParseError> {
        let mut left = self.prefix()?;

        loop {
            let Some(Token::Operator(operator)) = self.tokens.get(self.index) else {
                break;
            };
            if !operator.is_binary() || operator.precedence() < minimum_precedence {
                break;
            }

            let operator = *operator;
            let precedence = operator.precedence();
            self.index += 1;
            // O algoritmo original usa `>=` ao subir a árvore: todos os
            // operadores binários, inclusive POW, associam à esquerda.
            let right = self.expression(precedence + 1)?;
            left = Expr::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn prefix(&mut self) -> Result<Expr, ParseError> {
        if let Some(Token::Operator(operator)) = self.tokens.get(self.index) {
            if matches!(operator, crate::Operator::Minus | crate::Operator::LogicalNot) {
                let operator = *operator;
                self.index += 1;
                let expression = self.primary()?;
                return Ok(Expr::Unary {
                    operator,
                    expression: Box::new(expression),
                });
            }
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        let index = self.index;
        let token = self.tokens.get(index).cloned().ok_or(
            ParseError::UnexpectedToken {
                index,
                expected: "número, texto, variável, função ou `(`",
            },
        )?;
        self.index += 1;

        match token {
            Token::Number(value) => {
                if !is_valid_number(&value) {
                    return Err(ParseError::InvalidNumber { index, value });
                }
                Ok(Expr::Number(value))
            }
            Token::String(value) => Ok(Expr::String(value)),
            Token::UserVariable(name) => Ok(Expr::Variable(name)),
            Token::UserList(name) => Ok(Expr::List(name)),
            Token::Sensor(name) => Ok(Expr::Sensor(name)),
            Token::CollisionFormula(name) => Ok(Expr::Collision(name)),
            Token::BracketOpen => {
                let expression = self.expression(1)?;
                self.expect_simple(
                    |token| matches!(token, Token::BracketClose),
                    "`)`",
                )?;
                Ok(expression)
            }
            Token::FunctionName(name) => self.function(index, name),
            _ => Err(ParseError::UnexpectedToken {
                index,
                expected: "número, texto, variável, função ou `(`",
            }),
        }
    }

    fn function(&mut self, function_index: usize, name: String) -> Result<Expr, ParseError> {
        let function = Function::from_name(&name).ok_or_else(|| ParseError::InvalidFunction {
            index: function_index,
            name: name.clone(),
        })?;
        let mut arguments = Vec::new();

        if matches!(
            self.tokens.get(self.index),
            Some(Token::FunctionParametersBracketOpen)
        ) {
            self.index += 1;
            arguments.push(self.expression(1)?);
            while matches!(
                self.tokens.get(self.index),
                Some(Token::FunctionParameterDelimiter)
            ) {
                self.index += 1;
                arguments.push(self.expression(1)?);
            }
            self.expect_simple(
                |token| matches!(token, Token::FunctionParametersBracketClose),
                "fechamento dos parâmetros da função",
            )?;
        }

        let expected = function.arity().expect("todas as funções têm aridade definida");
        if arguments.len() != expected {
            return Err(ParseError::InvalidArity {
                index: function_index,
                name,
                expected,
                actual: arguments.len(),
            });
        }

        Ok(Expr::Function { function, arguments })
    }

    fn expect_simple(
        &mut self,
        predicate: impl FnOnce(&Token) -> bool,
        expected: &'static str,
    ) -> Result<(), ParseError> {
        let index = self.index;
        match self.tokens.get(index) {
            Some(token) if predicate(token) => {
                self.index += 1;
                Ok(())
            }
            _ => Err(ParseError::UnexpectedToken { index, expected }),
        }
    }
}

fn is_valid_number(value: &str) -> bool {
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let mut parts = unsigned.split('.');
    let integer = parts.next().unwrap_or_default();
    let fraction = parts.next();
    if parts.next().is_some()
        || integer.is_empty()
        || !integer.bytes().all(|byte| byte.is_ascii_digit())
    {
        return false;
    }
    match fraction {
        None => true,
        Some(fraction) => {
            !fraction.is_empty() && fraction.bytes().all(|byte| byte.is_ascii_digit())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valida_o_mesmo_formato_numerico_do_parser_java() {
        assert!(is_valid_number("0"));
        assert!(is_valid_number("-42.42"));
        assert!(!is_valid_number(".5"));
        assert!(!is_valid_number("1."));
        assert!(!is_valid_number("1e3"));
        assert!(!is_valid_number("NaN"));
    }
}
