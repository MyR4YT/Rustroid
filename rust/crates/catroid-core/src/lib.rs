//! Núcleo independente de Android para fórmulas Catrobat.
//!
//! Esta crate é uma portagem incremental: cobre o parser interno, operadores,
//! funções matemáticas/texto/listas e valores/sensores injetados por contexto.

mod ast;
mod error;
mod eval;
mod formula;
mod function;
mod operator;
mod parser;
mod token;
mod value;

pub use ast::Expr;
pub use error::{EvalError, ParseError};
pub use eval::{eval_expression, ArithmeticMode, EvaluationContext};
pub use formula::Formula;
pub use function::Function;
pub use operator::Operator;
pub use parser::MAXIMUM_TOKENS_TO_PARSE;
pub use token::Token;
pub use value::{equals_catrobat, equals_java_object, flatten_list, Value};
