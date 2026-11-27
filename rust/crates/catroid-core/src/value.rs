use std::fmt;

/// Valores dinâmicos do Catrobat: números IEEE-754, texto e listas.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
    List(Vec<Value>),
}

impl Value {
    pub fn number(&self) -> f64 {
        match self {
            Self::Number(value) => *value,
            Self::Text(value) => parse_java_double(value),
            Self::List(values) => Self::Text(flatten_list(values)).number(),
        }
    }

    /// Forma usada por `String.valueOf` antes das remoções decorativas do Catroid.
    pub fn to_java_string(&self) -> String {
        match self {
            Self::Number(value) => java_double_string(*value),
            Self::Text(value) => value.clone(),
            Self::List(values) => flatten_list(values),
        }
    }

    /// Forma de exibição/JOIN: números inteiros perdem o sufixo `.0`.
    pub fn to_display_string(&self) -> String {
        trim_trailing_decimal_zero(&self.to_java_string())
    }

    pub fn normalized(self) -> Self {
        match self {
            Self::Number(value) if value == f64::INFINITY => Self::Number(f64::MAX),
            Self::Number(value) if value == f64::NEG_INFINITY => Self::Number(-f64::MAX),
            other => other,
        }
    }

    pub fn utf16_len(&self) -> usize {
        self.to_java_string().encode_utf16().count()
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

impl fmt::Display for Value {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_display_string())
    }
}

pub fn parse_java_double(text: &str) -> f64 {
    let trimmed = text.trim();
    match trimmed {
        "NaN" => f64::NAN,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => trimmed.parse::<f64>().unwrap_or(f64::NAN),
    }
}

pub fn equals_catrobat(left: &Value, right: &Value) -> bool {
    let left_text = left.to_java_string();
    let right_text = right.to_java_string();
    let left_number = parse_java_double(&left_text);
    let right_number = parse_java_double(&right_text);

    if is_numeric_literal(&left_text) && is_numeric_literal(&right_text) {
        // O Catroid trata NaN == NaN como verdadeiro, mas só depois de ambos
        // os textos passarem por Double.parseDouble.
        return (left_number.is_nan() && right_number.is_nan()) || left_number == right_number;
    }
    // Se qualquer parse falhar, o Java cai no catch e compara as strings.
    left_text == right_text
}

fn is_numeric_literal(text: &str) -> bool {
    let trimmed = text.trim();
    matches!(trimmed, "NaN" | "Infinity" | "+Infinity" | "-Infinity")
        || trimmed.parse::<f64>().is_ok()
}

pub fn java_double_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value == f64::INFINITY {
        return "Infinity".to_owned();
    }
    if value == f64::NEG_INFINITY {
        return "-Infinity".to_owned();
    }
    if value == 0.0 && value.is_sign_negative() {
        return "-0.0".to_owned();
    }
    if value.fract() == 0.0 && value.abs() < 1.0e7 {
        return format!("{value:.1}");
    }
    value.to_string()
}

pub fn trim_trailing_decimal_zero(text: &str) -> String {
    text.strip_suffix(".0").unwrap_or(text).to_owned()
}

/// Igualdade de `Double.equals`/`String.equals`, usada por `List.indexOf`.
pub fn equals_java_object(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => {
            left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
        }
        (Value::Text(left), Value::Text(right)) => left == right,
        (Value::List(left), Value::List(right)) => {
            left.len() == right.len()
                && left.iter().zip(right).all(|(a, b)| equals_java_object(a, b))
        }
        _ => false,
    }
}

pub fn flatten_list(values: &[Value]) -> String {
    let rendered: Vec<String> = values.iter().map(Value::to_display_string).collect();
    let separator = if rendered.iter().all(|value| value.encode_utf16().count() <= 1) {
        ""
    } else {
        " "
    };
    rendered.join(separator)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nan_e_zero_negativo_seguem_o_catroid() {
        assert!(equals_catrobat(&Value::from(f64::NAN), &Value::from("NaN")));
        assert!(equals_catrobat(&Value::from(-0.0), &Value::from(0.0)));
        assert!(!equals_catrobat(&Value::from("NotANumber"), &Value::from("NaN")));
    }

    #[test]
    fn listas_de_caracteres_nao_recebem_espacos() {
        assert_eq!(flatten_list(&[Value::from("a"), Value::from("b")]), "ab");
        assert_eq!(flatten_list(&[Value::from("a"), Value::from("bb")]), "a bb");
    }
}
