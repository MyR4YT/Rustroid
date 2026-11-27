use crate::eval::{eval_expression, ArithmeticMode, EvaluationContext};
use crate::{parser, EvalError, Expr, ParseError, Token, Value};

/// Árvore analisada uma vez e reutilizável em todos os frames.
#[derive(Debug, Clone, PartialEq)]
pub struct Formula {
    root: Expr,
}

impl Formula {
    pub fn from_expr(root: Expr) -> Self {
        Self { root }
    }

    /// Otimiza preservando a aritmética DECIMAL128 do Catroid por padrão.
    pub fn from_expr_optimized(root: Expr) -> Self {
        Self::from_expr_optimized_with_mode(root, ArithmeticMode::Decimal128)
    }

    pub fn from_expr_optimized_with_mode(root: Expr, mode: ArithmeticMode) -> Self {
        let mut formula = Self { root };
        formula.optimize_with_mode(mode);
        formula
    }

    pub fn parse(tokens: &[Token]) -> Result<Self, ParseError> {
        Ok(Self { root: parser::parse(tokens)? })
    }

    /// Otimiza preservando a aritmética DECIMAL128 do Catroid por padrão.
    pub fn parse_optimized(tokens: &[Token]) -> Result<Self, ParseError> {
        Self::parse_optimized_with_mode(tokens, ArithmeticMode::Decimal128)
    }

    pub fn parse_optimized_with_mode(
        tokens: &[Token],
        mode: ArithmeticMode,
    ) -> Result<Self, ParseError> {
        let mut formula = Self::parse(tokens)?;
        formula.optimize_with_mode(mode);
        Ok(formula)
    }

    pub fn root(&self) -> &Expr {
        &self.root
    }

    pub fn eval(&self, context: &mut EvaluationContext) -> Result<Value, EvalError> {
        eval_expression(&self.root, context)
    }

    /// Pré-calcula apenas subárvores determinísticas e independentes de sensores,
    /// variáveis ou listas. O RNG nunca é consumido durante a otimização.
    pub fn optimize(&mut self) {
        self.optimize_with_mode(ArithmeticMode::Decimal128);
    }

    pub fn optimize_with_mode(&mut self, mode: ArithmeticMode) {
        self.root = optimize_expression(
            std::mem::replace(&mut self.root, Expr::String(String::new())),
            mode,
        );
    }

    pub fn is_constant_folded(&self) -> bool {
        matches!(self.root, Expr::Literal(_))
    }
}

fn optimize_expression(expression: Expr, mode: ArithmeticMode) -> Expr {
    let expression = match expression {
        Expr::Unary { operator, expression } => Expr::Unary {
            operator,
            expression: Box::new(optimize_expression(*expression, mode)),
        },
        Expr::Binary { operator, left, right } => Expr::Binary {
            operator,
            left: Box::new(optimize_expression(*left, mode)),
            right: Box::new(optimize_expression(*right, mode)),
        },
        Expr::Function { function, arguments } => Expr::Function {
            function,
            arguments: arguments
                .into_iter()
                .map(|argument| optimize_expression(argument, mode))
                .collect(),
        },
        other => other,
    };

    if matches!(expression, Expr::Number(_) | Expr::String(_) | Expr::Literal(_)) {
        return expression;
    }
    if expression.is_boolean() {
        return expression;
    }
    if expression.is_compile_time_constant() {
        let mut context = EvaluationContext::with_arithmetic_mode(0, mode);
        if let Ok(value) = eval_expression(&expression, &mut context) {
            return Expr::Literal(value);
        }
    }
    expression
}
