//! Operadores do Catrobat e precedência usada por `InternFormulaParser`.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operator {
    LogicalAnd,
    LogicalOr,
    Equal,
    NotEqual,
    SmallerOrEqual,
    GreaterOrEqual,
    SmallerThan,
    GreaterThan,
    Plus,
    Minus,
    Mult,
    Divide,
    Mod,
    Pow,
    LogicalNot,
}

impl Operator {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "LOGICAL_AND" => Self::LogicalAnd,
            "LOGICAL_OR" => Self::LogicalOr,
            "EQUAL" => Self::Equal,
            "NOT_EQUAL" => Self::NotEqual,
            "SMALLER_OR_EQUAL" => Self::SmallerOrEqual,
            "GREATER_OR_EQUAL" => Self::GreaterOrEqual,
            "SMALLER_THAN" => Self::SmallerThan,
            "GREATER_THAN" => Self::GreaterThan,
            "PLUS" => Self::Plus,
            "MINUS" => Self::Minus,
            "MULT" => Self::Mult,
            "DIVIDE" => Self::Divide,
            "MOD" => Self::Mod,
            "POW" => Self::Pow,
            "LOGICAL_NOT" => Self::LogicalNot,
            _ => return None,
        })
    }

    /// Mesmas prioridades de `Operators.java`; maior número = maior precedência.
    pub const fn precedence(self) -> u8 {
        match self {
            Self::LogicalOr => 1,
            Self::LogicalAnd => 2,
            Self::Equal => 3,
            Self::NotEqual
            | Self::SmallerOrEqual
            | Self::GreaterOrEqual
            | Self::SmallerThan
            | Self::GreaterThan
            | Self::LogicalNot => 4,
            Self::Plus | Self::Minus => 5,
            Self::Mult | Self::Divide | Self::Mod => 6,
            Self::Pow => 7,
        }
    }

    pub const fn is_binary(self) -> bool {
        !matches!(self, Self::LogicalNot)
    }
}
