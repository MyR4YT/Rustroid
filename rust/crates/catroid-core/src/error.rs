use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    NoInput,
    TooManyTokens { count: usize, maximum: usize },
    InvalidNumber { index: usize, value: String },
    InvalidFunction { index: usize, name: String },
    InvalidArity { index: usize, name: String, expected: usize, actual: usize },
    UnexpectedToken { index: usize, expected: &'static str },
    TrailingToken { index: usize },
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoInput => formatter.write_str("nenhum token informado"),
            Self::TooManyTokens { count, maximum } => {
                write!(formatter, "{count} tokens excedem o limite de {maximum}")
            }
            Self::InvalidNumber { index, value } => {
                write!(formatter, "número inválido `{value}` no token {index}")
            }
            Self::InvalidFunction { index, name } => {
                write!(formatter, "função inválida `{name}` no token {index}")
            }
            Self::InvalidArity { index, name, expected, actual } => write!(
                formatter,
                "função `{name}` no token {index}: esperados {expected} argumentos, recebidos {actual}"
            ),
            Self::UnexpectedToken { index, expected } => {
                write!(formatter, "token inesperado em {index}; esperado {expected}")
            }
            Self::TrailingToken { index } => write!(formatter, "token extra em {index}"),
        }
    }
}

impl Error for ParseError {}

#[derive(Debug, Clone, PartialEq)]
pub enum EvalError {
    MissingVariable(String),
    MissingList(String),
    UnsupportedSensor(String),
    UnsupportedCollision(String),
    UnsupportedFunction(&'static str),
    UnsupportedElement(String),
}

impl fmt::Display for EvalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingVariable(name) => write!(formatter, "variável ausente: {name}"),
            Self::MissingList(name) => write!(formatter, "lista ausente: {name}"),
            Self::UnsupportedSensor(name) => write!(formatter, "sensor não suportado: {name}"),
            Self::UnsupportedCollision(name) => write!(formatter, "colisão não suportada: {name}"),
            Self::UnsupportedFunction(name) => write!(formatter, "função não suportada: {name}"),
            Self::UnsupportedElement(description) => {
                write!(formatter, "elemento não suportado: {description}")
            }
        }
    }
}

impl Error for EvalError {}
