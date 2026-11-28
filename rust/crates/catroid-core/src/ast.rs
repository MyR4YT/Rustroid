use crate::{Function, Operator, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Mantido como texto porque `FormulaElement.NUMBER` retorna a lexema original.
    Number(String),
    String(String),
    Variable(String),
    UserDefinedInput(String),
    List(String),
    Sensor(String),
    Collision(String),
    /// Nó reconhecido no XML, mas cuja execução ainda depende de outro subsistema.
    Unsupported {
        element_type: String,
        value: String,
    },
    Unary {
        operator: Operator,
        expression: Box<Expr>,
    },
    Binary {
        operator: Operator,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Function {
        function: Function,
        arguments: Vec<Expr>,
    },
    /// Resultado de constant folding; só criado pelo otimizador.
    Literal(Value),
}

impl Expr {
    pub fn is_boolean(&self) -> bool {
        match self {
            Self::Binary { operator, .. } => matches!(
                operator,
                crate::Operator::LogicalAnd
                    | crate::Operator::LogicalOr
                    | crate::Operator::Equal
                    | crate::Operator::NotEqual
                    | crate::Operator::SmallerOrEqual
                    | crate::Operator::GreaterOrEqual
                    | crate::Operator::SmallerThan
                    | crate::Operator::GreaterThan
            ),
            Self::Unary {
                operator: crate::Operator::LogicalNot,
                ..
            } => true,
            Self::Function { function, .. } => matches!(
                function,
                crate::Function::True
                    | crate::Function::False
                    | crate::Function::Contains
                    | crate::Function::MultiFingerTouched
            ),
            _ => false,
        }
    }

    pub fn is_compile_time_constant(&self) -> bool {
        match self {
            Self::Number(_) | Self::String(_) | Self::Literal(_) => true,
            Self::Unary { expression, .. } => expression.is_compile_time_constant(),
            Self::Binary { left, right, .. } => {
                left.is_compile_time_constant() && right.is_compile_time_constant()
            }
            Self::Function { function, arguments } => {
                function.is_deterministic()
                    && arguments.iter().all(Self::is_compile_time_constant)
            }
            Self::Variable(_)
            | Self::UserDefinedInput(_)
            | Self::List(_)
            | Self::Sensor(_)
            | Self::Collision(_)
            | Self::Unsupported { .. } => false,
        }
    }
}
