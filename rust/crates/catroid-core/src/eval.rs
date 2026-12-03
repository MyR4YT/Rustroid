use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::str::FromStr;

use bigdecimal::{BigDecimal, Context as DecimalContext, RoundingMode};
use num_traits::{ToPrimitive, Zero};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use regex::RegexBuilder;

use crate::value::{
    equals_catrobat, equals_java_object, flatten_list, java_double_string, parse_java_double,
};
use crate::{EvalError, Expr, Function, Operator, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArithmeticMode {
    FastF64,
    Decimal128,
}

#[derive(Debug, Clone)]
pub struct EvaluationContext {
    variables: HashMap<String, Value>,
    user_defined_inputs: HashMap<String, Value>,
    lists: HashMap<String, Rc<Vec<Value>>>,
    dictionaries: HashMap<String, Rc<BTreeMap<String, Value>>>,
    sensors: HashMap<String, Value>,
    collisions: HashMap<String, bool>,
    touch_positions: Vec<(f64, f64, bool)>,
    active_touch_indices: Vec<usize>,
    rng: StdRng,
    arithmetic_mode: ArithmeticMode,
}

impl EvaluationContext {
    pub fn seeded(seed: u64) -> Self {
        Self::with_arithmetic_mode(seed, ArithmeticMode::FastF64)
    }

    pub fn catrobat_seeded(seed: u64) -> Self {
        Self::with_arithmetic_mode(seed, ArithmeticMode::Decimal128)
    }

    pub fn with_arithmetic_mode(seed: u64, arithmetic_mode: ArithmeticMode) -> Self {
        Self {
            variables: HashMap::new(),
            user_defined_inputs: HashMap::new(),
            lists: HashMap::new(),
            dictionaries: HashMap::new(),
            sensors: HashMap::new(),
            collisions: HashMap::new(),
            touch_positions: Vec::new(),
            active_touch_indices: Vec::new(),
            rng: StdRng::seed_from_u64(seed),
            arithmetic_mode,
        }
    }

    pub fn arithmetic_mode(&self) -> ArithmeticMode {
        self.arithmetic_mode
    }

    pub fn set_variable(&mut self, name: impl Into<String>, value: impl Into<Value>) {
        self.variables.insert(name.into(), value.into());
    }

    pub fn set_user_defined_input(&mut self, name: impl Into<String>, value: impl Into<Value>) {
        self.user_defined_inputs.insert(name.into(), value.into());
    }

    pub fn set_list(&mut self, name: impl Into<String>, values: Vec<Value>) {
        self.lists.insert(name.into(), Rc::new(values));
    }

    pub fn set_list_shared(&mut self, name: impl Into<String>, values: &Rc<Vec<Value>>) {
        self.lists.insert(name.into(), Rc::clone(values));
    }

    pub fn set_dictionary_shared(
        &mut self,
        name: impl Into<String>,
        values: &Rc<BTreeMap<String, Value>>,
    ) {
        self.dictionaries.insert(name.into(), Rc::clone(values));
    }

    pub fn set_sensor(&mut self, name: impl Into<String>, value: impl Into<Value>) {
        self.sensors.insert(name.into(), value.into());
    }

    pub fn set_collision(&mut self, name: impl Into<String>, value: bool) {
        self.collisions.insert(name.into(), value);
    }

    pub fn clear_variables(&mut self) {
        self.variables.clear();
    }

    pub fn clear_user_defined_inputs(&mut self) {
        self.user_defined_inputs.clear();
    }

    pub fn clear_lists(&mut self) {
        self.lists.clear();
    }

    pub fn clear_dictionaries(&mut self) {
        self.dictionaries.clear();
    }

    pub fn clear_sensors(&mut self) {
        self.sensors.clear();
    }

    pub fn clear_collisions(&mut self) {
        self.collisions.clear();
    }

    pub fn next_random(&mut self) -> f64 {
        self.rng.random()
    }

    pub fn set_touch_state(
        &mut self,
        touch_positions: Vec<(f64, f64, bool)>,
        active_touch_indices: Vec<usize>,
    ) {
        self.touch_positions = touch_positions;
        self.active_touch_indices = active_touch_indices;
    }

    pub fn variable(&self, name: &str) -> Option<&Value> {
        self.variables.get(name)
    }

    pub fn list(&self, name: &str) -> Option<&[Value]> {
        self.lists.get(name).map(|values| values.as_slice())
    }

    fn multi_finger_touched(&self, index: i32) -> f64 {
        let active = index
            .checked_sub(1)
            .and_then(|index| self.touch_positions.get(index as usize))
            .is_some_and(|(_, _, active)| *active);
        bool_number(active)
    }

    fn multi_finger_coordinate(&self, index: i32, y_axis: bool) -> f64 {
        index
            .checked_sub(1)
            .and_then(|index| self.touch_positions.get(index as usize))
            .map_or(0.0, |(x, y, _)| if y_axis { *y } else { *x })
    }

    fn index_current_touch(&self, ordinal: i32) -> f64 {
        ordinal
            .checked_sub(1)
            .and_then(|index| self.active_touch_indices.get(index as usize))
            .map_or(0.0, |index| *index as f64)
    }
}

impl Default for EvaluationContext {
    fn default() -> Self {
        Self::seeded(0x43_41_54_52_4f_49_44)
    }
}

pub fn eval_expression(expression: &Expr, context: &mut EvaluationContext) -> Result<Value, EvalError> {
    let value = match expression {
        Expr::Number(value) | Expr::String(value) => Value::Text(value.clone()),
        Expr::Literal(value) => value.clone(),
        Expr::Variable(name) => context
            .variables
            .get(name)
            .cloned()
            .ok_or_else(|| EvalError::MissingVariable(name.clone()))?,
        Expr::UserDefinedInput(name) => context
            .user_defined_inputs
            .get(name)
            .cloned()
            .unwrap_or(Value::Number(0.0)),
        Expr::List(name) => match context.lists.get(name) {
            Some(values) if values.is_empty() => Value::Text(String::new()),
            Some(values) if values.len() == 1 => values[0].clone(),
            Some(values) => Value::Text(flatten_list(values)),
            None => return Err(EvalError::MissingList(name.clone())),
        },
        Expr::Sensor(name) => context
            .sensors
            .get(name)
            .cloned()
            .ok_or_else(|| EvalError::UnsupportedSensor(name.clone()))?,
        Expr::Collision(name) => Value::Number(if context.collisions.get(name).copied().unwrap_or(false) {
            1.0
        } else {
            0.0
        }),
        Expr::Unsupported { element_type, value } => {
            return Err(EvalError::UnsupportedElement(format!(
                "{element_type}({value})"
            )))
        }
        Expr::Unary { operator, expression } => {
            let right = eval_expression(expression, context)?.number();
            Value::Number(match operator {
                Operator::Minus => -right,
                Operator::LogicalNot => bool_number(right == 0.0),
                _ => 0.0,
            })
        }
        Expr::Binary { operator, left, right } => {
            // O original não faz curto-circuito; os dois lados sempre avaliam.
            let left = eval_expression(left, context)?;
            let right = eval_expression(right, context)?;
            Value::Number(eval_binary(
                *operator,
                &left,
                &right,
                context.arithmetic_mode(),
            ))
        }
        Expr::Function { function, arguments } => eval_function(*function, arguments, context)?,
    };
    Ok(value.normalized())
}

fn eval_binary(
    operator: Operator,
    left: &Value,
    right: &Value,
    arithmetic_mode: ArithmeticMode,
) -> f64 {
    let left_number = left.number();
    let right_number = right.number();
    let either_nan = left_number.is_nan() || right_number.is_nan();

    match operator {
        Operator::Plus if !either_nan => {
            arithmetic(arithmetic_mode, operator, left_number, right_number)
        }
        Operator::Minus if !either_nan => {
            arithmetic(arithmetic_mode, operator, left_number, right_number)
        }
        Operator::Mult if !either_nan => {
            arithmetic(arithmetic_mode, operator, left_number, right_number)
        }
        Operator::Divide if !either_nan && right_number != 0.0 => {
            arithmetic(arithmetic_mode, operator, left_number, right_number)
        }
        Operator::Pow if !either_nan => left_number.powf(right_number),
        Operator::Plus
        | Operator::Minus
        | Operator::Mult
        | Operator::Divide
        | Operator::Pow => f64::NAN,
        Operator::Equal => bool_number(equals_catrobat(left, right)),
        Operator::NotEqual => bool_number(!equals_catrobat(left, right)),
        Operator::GreaterThan => bool_number(java_compare(left_number, right_number) > 0),
        Operator::GreaterOrEqual => bool_number(java_compare(left_number, right_number) >= 0),
        Operator::SmallerThan => bool_number(java_compare(left_number, right_number) < 0),
        Operator::SmallerOrEqual => bool_number(java_compare(left_number, right_number) <= 0),
        Operator::LogicalAnd => bool_number(left_number != 0.0 && right_number != 0.0),
        Operator::LogicalOr => bool_number(left_number != 0.0 || right_number != 0.0),
        // FormulaElement.java não possui `case MOD` no operador binário.
        Operator::Mod | Operator::LogicalNot => 0.0,
    }
}

fn arithmetic(mode: ArithmeticMode, operator: Operator, left: f64, right: f64) -> f64 {
    if mode == ArithmeticMode::FastF64 {
        return match operator {
            Operator::Plus => left + right,
            Operator::Minus => left - right,
            Operator::Mult => left * right,
            Operator::Divide => left / right,
            _ => f64::NAN,
        };
    }

    // BigDecimal.valueOf usa a representação textual canônica do double.
    let left = BigDecimal::from_str(&java_double_string(left)).unwrap_or_else(|_| BigDecimal::zero());
    let right = BigDecimal::from_str(&java_double_string(right)).unwrap_or_else(|_| BigDecimal::zero());
    let context = DecimalContext::default()
        .with_prec(34)
        .expect("34 é uma precisão válida")
        .with_rounding_mode(RoundingMode::HalfEven);
    let result = match operator {
        Operator::Plus => context.add_refs(&left, &right),
        Operator::Minus => context.add_refs(&left, &-right),
        Operator::Mult => context.multiply(&left, &right),
        Operator::Divide if right.is_zero() => return f64::NAN,
        // `.cargo/config.toml` fixa a divisão em 34 dígitos, evitando uma
        // primeira divisão a 100 dígitos seguida de duplo arredondamento.
        Operator::Divide => (left / right).with_prec(34),
        _ => return f64::NAN,
    };
    result.to_f64().unwrap_or(f64::NAN)
}

fn java_compare(left: f64, right: f64) -> i8 {
    if left < right {
        -1
    } else if left > right {
        1
    } else if left == right {
        0
    } else {
        // Double.compare: NaN é igual a NaN e maior que qualquer outro valor.
        let left_bits = left.to_bits() as i64;
        let right_bits = right.to_bits() as i64;
        if left_bits == right_bits {
            0
        } else if left_bits < right_bits {
            -1
        } else {
            1
        }
    }
}

fn eval_function(
    function: Function,
    arguments: &[Expr],
    context: &mut EvaluationContext,
) -> Result<Value, EvalError> {
    let mut values = Vec::with_capacity(arguments.len());
    for argument in arguments {
        values.push(eval_expression(argument, context)?);
    }
    if requires_numeric_arguments(function)
        && values
            .iter()
            .any(|value| convert_function_argument(value).is_none())
    {
        return Ok(Value::Number(0.0));
    }
    if function == Function::IfThenElse && convert_function_argument(&values[0]).is_none() {
        return Ok(Value::Number(0.0));
    }
    let number = |index: usize| {
        convert_function_argument(&values[index]).unwrap_or(f64::NAN)
    };

    Ok(match function {
        Function::Pi => Value::Number(std::f64::consts::PI),
        Function::True => Value::Number(1.0),
        Function::False => Value::Number(0.0),
        Function::Sin => Value::Number(number(0).to_radians().sin()),
        Function::Cos => Value::Number(number(0).to_radians().cos()),
        Function::Tan => Value::Number(number(0).to_radians().tan()),
        Function::Ln => Value::Number(number(0).ln()),
        Function::Log => Value::Number(number(0).log10()),
        Function::Sqrt => Value::Number(number(0).sqrt()),
        Function::Abs => Value::Number(number(0).abs()),
        Function::Round => Value::Number(java_round(number(0))),
        Function::ArcSin => Value::Number(number(0).asin().to_degrees()),
        Function::ArcCos => Value::Number(number(0).acos().to_degrees()),
        Function::ArcTan => Value::Number(number(0).atan().to_degrees()),
        Function::ArcTan2 => {
            let first = number(0);
            let second = number(1);
            Value::Number(if first == 0.0 && second == 0.0 {
                context.rng.random::<f64>() * 360.0 - 180.0
            } else {
                first.atan2(second).to_degrees()
            })
        }
        Function::Exp => Value::Number(number(0).exp()),
        Function::Power => Value::Number(number(0).powf(number(1))),
        Function::Floor => Value::Number(number(0).floor()),
        Function::Ceil => Value::Number(number(0).ceil()),
        Function::Max => Value::Number(java_max(number(0), number(1))),
        Function::Min => Value::Number(java_min(number(0), number(1))),
        Function::Mod => Value::Number(catroid_mod(number(0), number(1))),
        Function::Rand => {
            let from = number(0);
            let to = number(1);
            let low = java_min(from, to);
            let high = java_max(from, to);
            if low == high {
                Value::Number(low)
            } else {
                let integer_bounds = is_integer(low)
                    && is_integer(high)
                    && !number_literal_has_decimal(&arguments[0])
                    && !number_literal_has_decimal(&arguments[1]);
                let sample = context.rng.random::<f64>();
                Value::Number(if integer_bounds {
                    (sample * ((high + 1.0) - low)).floor() + low
                } else {
                    sample * (high - low) + low
                })
            }
        }
        Function::Length => Value::Number(eval_length(&arguments[0], &values[0], context) as f64),
        Function::Letter => {
            let index = java_int(&values[0]) - 1;
            let text: Vec<u16> = values[1].to_java_string().encode_utf16().collect();
            Value::Text(if index < 0 || index as usize >= text.len() {
                String::new()
            } else {
                String::from_utf16_lossy(&text[index as usize..=index as usize])
            })
        }
        Function::Subtext => {
            let start = java_int(&values[0]) - 1;
            let end = java_int(&values[1]);
            let text: Vec<u16> = values[2].to_java_string().encode_utf16().collect();
            Value::Text(if start < 0 || end < 0 || start > end || end as usize > text.len() {
                String::new()
            } else {
                String::from_utf16_lossy(&text[start as usize..end as usize])
            })
        }
        Function::Join | Function::Join3 => {
            let mut output = String::new();
            for (argument, value) in arguments.iter().zip(&values) {
                output.push_str(&function_string(argument, value));
            }
            Value::Text(output)
        }
        Function::Regex => {
            let pattern = function_string(&arguments[0], &values[0]);
            let matcher = function_string(&arguments[1], &values[1]);
            match RegexBuilder::new(&pattern)
                .dot_matches_new_line(true)
                .multi_line(true)
                .build()
            {
                Ok(regex) => Value::Text(
                    regex
                        .captures(&matcher)
                        .and_then(|captures| {
                            let group = if regex.captures_len() == 1 { 0 } else { 1 };
                            captures.get(group).map(|value| value.as_str().to_owned())
                        })
                        .unwrap_or_default(),
                ),
                Err(error) => Value::Text(error.to_string()),
            }
        }
        Function::DictionaryValue | Function::DictionaryContains => {
            let dictionary = function_string(&arguments[0], &values[0]);
            let key = function_string(&arguments[1], &values[1]);
            let entry = context.dictionaries.get(&dictionary).and_then(|items| items.get(&key));
            if function == Function::DictionaryContains {
                Value::Number(bool_number(entry.is_some()))
            } else {
                entry.cloned().unwrap_or_else(|| Value::Text(String::new()))
            }
        }
        Function::DictionarySize => {
            let dictionary = function_string(&arguments[0], &values[0]);
            Value::Number(context.dictionaries.get(&dictionary).map_or(0, |items| items.len()) as f64)
        }
        Function::ListItem => {
            let index = java_int(&values[0]) - 1;
            let list = match &arguments[1] {
                Expr::List(name) => context.lists.get(name),
                _ => None,
            };
            match list {
                Some(values) if index >= 0 && (index as usize) < values.len() => {
                    values[index as usize].clone()
                }
                _ => Value::Text(String::new()),
            }
        }
        Function::Contains => {
            let list = match &arguments[0] {
                Expr::List(name) => context.lists.get(name),
                _ => None,
            };
            Value::Number(bool_number(list.is_some_and(|items| {
                items.iter().any(|item| equals_catrobat(item, &values[1]))
            })))
        }
        Function::IndexOfItem => {
            let list = match &arguments[1] {
                Expr::List(name) => context.lists.get(name),
                _ => None,
            };
            Value::Number(match list {
                Some(items) => items
                    .iter()
                    .position(|item| equals_java_object(item, &values[0]))
                    .map_or(0.0, |index| index as f64 + 1.0),
                None => 0.0,
            })
        }
        Function::NumberOfItems => match &arguments[0] {
            Expr::List(name) => Value::Number(
                context.lists.get(name).map_or(0, |values| values.len()) as f64,
            ),
            _ => Value::Number(eval_length(&arguments[0], &values[0], context) as f64),
        },
        Function::IfThenElse => {
            let condition = number(0);
            if condition.is_nan() {
                Value::Number(f64::NAN)
            } else {
                let branch = if condition != 0.0 { &values[1] } else { &values[2] };
                match branch {
                    Value::List(_) => Value::Number(0.0),
                    Value::Number(_) | Value::Text(_) => branch.clone(),
                }
            }
        }
        Function::Flatten => Value::Text(function_string(&arguments[0], &values[0])),
        Function::MultiFingerX => {
            Value::Number(context.multi_finger_coordinate(java_int(&values[0]), false))
        }
        Function::MultiFingerY => {
            Value::Number(context.multi_finger_coordinate(java_int(&values[0]), true))
        }
        Function::MultiFingerTouched => {
            Value::Number(context.multi_finger_touched(java_int(&values[0])))
        }
        Function::IndexCurrentTouch => {
            Value::Number(context.index_current_touch(java_int(&values[0])))
        }
    })
}

fn eval_length(argument: &Expr, value: &Value, context: &EvaluationContext) -> usize {
    match argument {
        Expr::Number(text) | Expr::String(text) => text.encode_utf16().count(),
        Expr::Variable(_) | Expr::UserDefinedInput(_) => match value {
            Value::Number(number) if is_integer(*number) => {
                trim_integer(*number).encode_utf16().count()
            }
            _ => value.to_java_string().encode_utf16().count(),
        },
        Expr::List(name) => match context.lists.get(name) {
            None => 0,
            Some(values) if values.is_empty() => 0,
            Some(values) if values.len() == 1 => match values[0] {
                Value::Number(number) if number.is_finite() => {
                    trim_integer(number.trunc()).encode_utf16().count()
                }
                _ => value.to_java_string().encode_utf16().count(),
            },
            Some(_) => value.to_java_string().encode_utf16().count(),
        },
        _ => match value {
            Value::Number(number) if number.is_nan() => 0,
            _ => value.to_java_string().encode_utf16().count(),
        },
    }
}

fn function_string(argument: &Expr, value: &Value) -> String {
    match argument {
        Expr::String(text) => text.clone(),
        Expr::Number(text) => {
            let number = parse_java_double(text);
            if number.is_nan() {
                String::new()
            } else if is_integer(number) {
                trim_integer(number)
            } else {
                java_double_string(number)
            }
        }
        _ => value.to_display_string(),
    }
}

fn trim_integer(number: f64) -> String {
    (number as i32).to_string()
}

fn convert_function_argument(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => Some(*number),
        Value::Text(text) => {
            // Conversions.tryParseDouble rejeita explicitamente sufixos f/F/d/D.
            if text.chars().any(|character| matches!(character, 'f' | 'F' | 'd' | 'D')) {
                return None;
            }
            let trimmed = text.trim();
            match trimmed {
                "NaN" => Some(f64::NAN),
                _ => trimmed.parse::<f64>().ok(),
            }
        }
        Value::List(_) => None,
    }
}

fn requires_numeric_arguments(function: Function) -> bool {
    matches!(
        function,
        Function::Sin
            | Function::Cos
            | Function::Tan
            | Function::Ln
            | Function::Log
            | Function::Sqrt
            | Function::Rand
            | Function::Round
            | Function::Abs
            | Function::Mod
            | Function::ArcSin
            | Function::ArcCos
            | Function::ArcTan
            | Function::ArcTan2
            | Function::Exp
            | Function::Power
            | Function::Floor
            | Function::Ceil
            | Function::Max
            | Function::Min
            | Function::MultiFingerX
            | Function::MultiFingerY
            | Function::MultiFingerTouched
            | Function::IndexCurrentTouch
    )
}

fn java_int(value: &Value) -> i32 {
    value.number() as i32
}

fn is_integer(value: f64) -> bool {
    value.is_finite() && value == value.round()
}

fn java_round(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        (value + 0.5).floor()
    }
}

fn java_max(left: f64, right: f64) -> f64 {
    if left.is_nan() || right.is_nan() {
        f64::NAN
    } else if left == 0.0 && right == 0.0 {
        if left.is_sign_positive() || right.is_sign_positive() { 0.0 } else { -0.0 }
    } else if left >= right {
        left
    } else {
        right
    }
}

fn java_min(left: f64, right: f64) -> f64 {
    if left.is_nan() || right.is_nan() {
        f64::NAN
    } else if left == 0.0 && right == 0.0 {
        if left.is_sign_negative() || right.is_sign_negative() { -0.0 } else { 0.0 }
    } else if left <= right {
        left
    } else {
        right
    }
}

/// Mesmo resultado do laço de MathFunctionProvider, sem O(|dividend/divisor|).
fn catroid_mod(dividend: f64, divisor: f64) -> f64 {
    if dividend == 0.0 || divisor == 0.0 || dividend.is_nan() || divisor.is_nan() {
        return dividend;
    }
    let remainder = dividend % divisor;
    if divisor > 0.0 && remainder < 0.0 {
        remainder + divisor.abs()
    } else if divisor < 0.0 && dividend > 0.0 {
        remainder + divisor
    } else {
        remainder
    }
}

fn number_literal_has_decimal(expression: &Expr) -> bool {
    matches!(expression, Expr::Number(value) if value.contains('.'))
}

const fn bool_number(value: bool) -> f64 {
    if value { 1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_nao_precisa_do_laco_linear_do_java() {
        assert_eq!(catroid_mod(-1.0e12, 3.0), 2.0);
        assert_eq!(catroid_mod(-7.0, 3.0), 2.0);
        assert_eq!(catroid_mod(7.0, -3.0), -2.0);
        assert_eq!(catroid_mod(-7.0, -3.0), -1.0);
        assert_eq!(catroid_mod(0.0, 0.0), 0.0);
    }

    #[test]
    fn java_round_empata_para_cima() {
        assert_eq!(java_round(-1.5), -1.0);
        assert_eq!(java_round(1.5), 2.0);
        assert_eq!(java_round(f64::NAN), 0.0);
    }

    #[test]
    fn user_defined_input_usa_escopo_proprio_e_zero_quando_ausente() {
        let mut context = EvaluationContext::default();
        let input = Expr::UserDefinedInput("input".into());
        assert_eq!(eval_expression(&input, &mut context).unwrap(), Value::Number(0.0));
        context.set_user_defined_input("input", 4.0);
        context.set_variable("input", 99.0);
        assert_eq!(eval_expression(&input, &mut context).unwrap(), Value::Number(4.0));
        context.clear_user_defined_inputs();
        assert_eq!(eval_expression(&input, &mut context).unwrap(), Value::Number(0.0));
        assert_eq!(context.variable("input"), Some(&Value::Number(99.0)));
    }
}
