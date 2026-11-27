use crate::Operator;

/// Tokens internos equivalentes aos `InternToken` do editor Catroid.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Number(String),
    String(String),
    Operator(Operator),
    BracketOpen,
    BracketClose,
    FunctionName(String),
    FunctionParametersBracketOpen,
    FunctionParameterDelimiter,
    FunctionParametersBracketClose,
    UserVariable(String),
    UserList(String),
    Sensor(String),
    CollisionFormula(String),
}

impl Token {
    pub fn number(value: impl Into<String>) -> Self {
        Self::Number(value.into())
    }

    pub fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }

    pub fn function(name: impl Into<String>) -> Self {
        Self::FunctionName(name.into())
    }

    pub fn variable(name: impl Into<String>) -> Self {
        Self::UserVariable(name.into())
    }

    pub fn list(name: impl Into<String>) -> Self {
        Self::UserList(name.into())
    }
}
