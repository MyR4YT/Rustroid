use catroid_core::{
    EvaluationContext as Context, Expr, Formula, Operator as Op, ParseError, Token, Value,
    MAXIMUM_TOKENS_TO_PARSE,
};

fn n(value: &str) -> Token {
    Token::number(value)
}

fn s(value: &str) -> Token {
    Token::string(value)
}

fn op(operator: Op) -> Token {
    Token::Operator(operator)
}

fn call(name: &str, arguments: &[Vec<Token>]) -> Vec<Token> {
    let mut tokens = vec![Token::function(name)];
    if !arguments.is_empty() {
        tokens.push(Token::FunctionParametersBracketOpen);
        for (index, argument) in arguments.iter().enumerate() {
            if index > 0 {
                tokens.push(Token::FunctionParameterDelimiter);
            }
            tokens.extend(argument.iter().cloned());
        }
        tokens.push(Token::FunctionParametersBracketClose);
    }
    tokens
}

fn eval(tokens: &[Token]) -> Value {
    Formula::parse(tokens)
        .expect("parser")
        .eval(&mut Context::seeded(7))
        .expect("avaliação")
}

fn number(tokens: &[Token]) -> f64 {
    match eval(tokens) {
        Value::Number(value) => value,
        other => panic!("esperado número, recebido {other:?}"),
    }
}

fn text(tokens: &[Token]) -> String {
    match eval(tokens) {
        Value::Text(value) => value,
        other => panic!("esperado texto, recebido {other:?}"),
    }
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1.0e-10, "{actual} != {expected}");
}

#[test]
fn precedencia_e_associatividade_do_parser_original() {
    close(
        number(&[
            n("1"), op(Op::Plus), n("2"), op(Op::Mult), n("3"), op(Op::Pow), n("2"),
            op(Op::Plus), n("1"),
        ]),
        20.0,
    );
    close(
        number(&[n("1"), op(Op::Plus), n("2"), op(Op::Pow), n("3"), op(Op::Mult), n("2")]),
        17.0,
    );
    close(number(&[n("5"), op(Op::Minus), n("4"), op(Op::Minus), n("1")]), 0.0);
    close(number(&[n("100"), op(Op::Divide), n("10"), op(Op::Divide), n("10")]), 1.0);
    close(number(&[n("2"), op(Op::Pow), n("3"), op(Op::Pow), n("2")]), 64.0);
    close(number(&[op(Op::Minus), n("42.42")]), -42.42);
}

#[test]
fn parenteses_funcionam() {
    close(
        number(&[
            Token::BracketOpen, n("1"), op(Op::Plus), n("2"), Token::BracketClose,
            op(Op::Mult), n("3"),
        ]),
        9.0,
    );
}

#[test]
fn aritmetica_aceita_strings_numericas_e_propaga_nan() {
    close(number(&[n("1.3"), op(Op::Plus), n("3")]), 4.3);
    close(number(&[s("9.0"), op(Op::Mult), n("2")]), 18.0);
    assert!(number(&[s("NotANumber"), op(Op::Plus), n("3.14")]).is_nan());
    assert!(number(&[n("1"), op(Op::Divide), n("0")]).is_nan());
    assert!(number(&[s("x"), op(Op::Pow), n("2")]).is_nan());
}

#[test]
fn igualdade_ieee754_do_catroid() {
    close(number(&[n("1"), op(Op::Equal), s("1.0")]), 1.0);
    close(number(&[n("-0"), op(Op::Equal), n("0")]), 1.0);
    close(number(&[s("equalString"), op(Op::Equal), s("equalString")]), 1.0);
    close(number(&[s("1.0"), op(Op::NotEqual), n("1.9")]), 1.0);
    close(number(&[s("055.77.77"), op(Op::Equal), s("555.555")]), 0.0);

    // O token NUMBER não aceita NaN; o resultado de 0/0 aceita e exercita a regra.
    let nan = vec![n("0"), op(Op::Divide), n("0")];
    let mut comparison = nan.clone();
    comparison.push(op(Op::Equal));
    comparison.extend(nan);
    close(number(&comparison), 1.0);
}

#[test]
fn comparacoes_e_logicas_seguem_double_compare() {
    close(number(&[n("2"), op(Op::GreaterThan), n("1")]), 1.0);
    close(number(&[n("1"), op(Op::GreaterOrEqual), n("1")]), 1.0);
    close(number(&[n("0"), op(Op::SmallerThan), n("1")]), 1.0);
    close(number(&[n("2"), op(Op::SmallerOrEqual), n("1")]), 0.0);
    close(number(&[op(Op::LogicalNot), n("1")]), 0.0);
    close(number(&[op(Op::LogicalNot), n("0")]), 1.0);
    close(number(&[n("1"), op(Op::LogicalAnd), n("0")]), 0.0);
    close(number(&[n("1"), op(Op::LogicalOr), n("0")]), 1.0);
}

#[test]
fn funcoes_matematicas_usam_graus_e_round_do_java() {
    close(number(&call("SIN", &[vec![n("90")]])), 1.0);
    close(number(&call("ARCSIN", &[vec![n("1")]])), 90.0);
    close(number(&call("POWER", &[vec![n("2")], vec![n("10")]])), 1024.0);
    close(number(&call("ROUND", &[vec![n("-1.5")]])), -1.0);
    close(number(&call("ROUND", &[vec![n("1.5")]])), 2.0);
    close(number(&call("MOD", &[vec![n("-7")], vec![n("3")]])), 2.0);
    close(number(&call("MOD", &[vec![n("7")], vec![n("-3")]])), -2.0);
    close(number(&call("MOD", &[vec![n("-1000000000000")], vec![n("3")]])), 2.0);
    close(number(&call("PI", &[])), std::f64::consts::PI);
    close(number(&call("TRUE", &[])), 1.0);
    close(number(&call("FALSE", &[])), 0.0);
}

#[test]
fn funcoes_matematicas_distinguem_texto_invalido_de_nan_computado() {
    close(number(&call("SQRT", &[vec![s("NOT_NUMERICAL_STRING")]])), 0.0);
    close(number(&call("COS", &[vec![s("")]])), 0.0);
    close(number(&call("MAX", &[vec![s("invalid")], vec![n("5")]])), 0.0);
    close(number(&call("POWER", &[vec![n("2")], vec![s("invalid")]])), 0.0);
    close(number(&call("MOD", &[vec![n("9")], vec![s("invalid")]])), 0.0);
    let invalid_formula = vec![n("15.0"), op(Op::Plus), s("NOT_NUMERICAL_STRING")];
    assert!(number(&call("SQRT", &[invalid_formula])).is_nan());
    close(number(&call("ROUND", &[vec![op(Op::Minus), n("3.5")]])), -3.0);
    close(number(&call("ROUND", &[vec![s("3.5")]])), 4.0);
    close(number(&call("IF_THEN_ELSE", &[vec![s("invalid")], vec![n("1")], vec![n("0")]])), 0.0);
}

#[test]
fn aleatorios_respeitam_modo_e_intervalo() {
    let continuous = Formula::parse(&call("RAND", &[vec![n("0.0")], vec![n("1.0")]])).unwrap();
    let mut context = Context::seeded(99);
    let mut found_fraction = false;
    for _ in 0..16 {
        let value = continuous.eval(&mut context).unwrap().number();
        assert!((0.0..1.0).contains(&value));
        found_fraction |= value.fract() != 0.0;
    }
    assert!(found_fraction);

    let arctan = Formula::parse(&call("ARCTAN2", &[vec![n("0")], vec![n("0")]])).unwrap();
    let value = arctan.eval(&mut context).unwrap().number();
    assert!((-180.0..180.0).contains(&value));
}

#[test]
fn funcoes_de_texto_reproduzem_casos_originais() {
    close(number(&call("LENGTH", &[vec![s("testString")]])), 10.0);
    close(number(&call("LENGTH", &[vec![n("1.1")]])), 3.0);
    assert_eq!(text(&call("LETTER", &[vec![n("7")], vec![s("letterString")]])), "S");
    assert_eq!(text(&call("LETTER", &[vec![n("0")], vec![s("letterString")]])), "");
    assert_eq!(text(&call("SUBTEXT", &[vec![n("3")], vec![n("5")], vec![s("hello world")]])), "llo");
    assert_eq!(text(&call("SUBTEXT", &[vec![n("3")], vec![n("2")], vec![s("hello")]])), "");
    assert_eq!(text(&call("JOIN", &[vec![s("first")], vec![s("second")]])), "firstsecond");
    assert_eq!(text(&call("JOIN", &[vec![n("55")], vec![n("66")]])), "5566");
    assert_eq!(text(&call("JOIN3", &[vec![n("33")], vec![n("44")], vec![n("55")]])), "334455");
    assert_eq!(text(&call("REGEX", &[vec![s(" an? ([^ .]+)")], vec![s("I am a penguin.")]])), "penguin");
}

#[test]
fn texto_usa_unidades_utf16_como_java() {
    close(number(&call("LENGTH", &[vec![s("😀")]])), 2.0);
    assert_eq!(text(&call("SUBTEXT", &[vec![n("1")], vec![n("2")], vec![s("😀")]])), "😀");
}

#[test]
fn variaveis_e_funcoes_aninhadas() {
    let mut context = Context::default();
    context.set_variable("number", 888.88);
    context.set_variable("text", "another String");
    close(Formula::parse(&call("LENGTH", &[vec![Token::variable("number")]])).unwrap().eval(&mut context).unwrap().number(), 6.0);
    assert_eq!(Formula::parse(&call("JOIN", &[vec![Token::variable("text")], vec![s("!")]])).unwrap().eval(&mut context).unwrap().to_string(), "another String!");

    let nested = call("LETTER", &[
        call("LENGTH", &[call("JOIN", &[vec![s("hello")], vec![s(" world")]])]),
        vec![s("hello world")],
    ]);
    assert_eq!(text(&nested), "d");
}

#[test]
fn listas_e_indices_base_um() {
    let mut context = Context::default();
    context.set_list("items", vec![Value::from(1.0), Value::from("two"), Value::from(2.0)]);
    let evaluate = |tokens: &[Token], context: &mut Context| Formula::parse(tokens).unwrap().eval(context).unwrap();

    close(evaluate(&call("NUMBER_OF_ITEMS", &[vec![Token::list("items")]]), &mut context).number(), 3.0);
    assert_eq!(evaluate(&call("LIST_ITEM", &[vec![n("2")], vec![Token::list("items")]]), &mut context).to_string(), "two");
    close(evaluate(&call("CONTAINS", &[vec![Token::list("items")], vec![n("2.0")]]), &mut context).number(), 1.0);
    close(evaluate(&call("INDEX_OF_ITEM", &[vec![s("two")], vec![Token::list("items")]]), &mut context).number(), 2.0);
    // Diferente de CONTAINS, indexOf não coage String para Double.
    close(evaluate(&call("INDEX_OF_ITEM", &[vec![n("2.0")], vec![Token::list("items")]]), &mut context).number(), 0.0);
    assert_eq!(evaluate(&call("LIST_ITEM", &[vec![n("99")], vec![Token::list("items")]]), &mut context).to_string(), "");
}

#[test]
fn oraculo_original_de_listas_heterogeneas() {
    let list_name = "project_user_list";
    let mut context = Context::default();
    context.set_list(
        list_name,
        vec![Value::from(1.0), Value::from("2"), Value::from(3.0), Value::from("4")],
    );
    let result = Formula::parse(&[Token::list(list_name)])
        .unwrap()
        .eval(&mut context)
        .unwrap();
    assert_eq!(result, Value::from("1234"));

    context.set_list(
        list_name,
        vec![Value::from(1.0), Value::from(2.0), Value::from(3.0)],
    );
    let item = Formula::parse(&call("LIST_ITEM", &[vec![n("1.4")], vec![Token::list(list_name)]]))
        .unwrap()
        .eval(&mut context)
        .unwrap();
    assert_eq!(item, Value::from(1.0));
    let invalid = Formula::parse(&call("LIST_ITEM", &[vec![n("0")], vec![Token::list(list_name)]]))
        .unwrap()
        .eval(&mut context)
        .unwrap();
    assert_eq!(invalid, Value::from(""));
    let contains = Formula::parse(&call("CONTAINS", &[vec![Token::list(list_name)], vec![s("1.00")]]))
        .unwrap()
        .eval(&mut context)
        .unwrap();
    assert_eq!(contains.number(), 1.0);
    let count = Formula::parse(&call("NUMBER_OF_ITEMS", &[vec![Token::list(list_name)]]))
        .unwrap()
        .eval(&mut context)
        .unwrap();
    assert_eq!(count.number(), 3.0);

    context.set_list(
        list_name,
        vec![Value::from("Hello"), Value::from("my"), Value::from("worlds")],
    );
    let length = Formula::parse(&call("LENGTH", &[vec![Token::list(list_name)]]))
        .unwrap()
        .eval(&mut context)
        .unwrap();
    assert_eq!(length.number(), 15.0);
}

#[test]
fn if_then_else_preserva_texto_e_nan() {
    assert_eq!(text(&call("IF_THEN_ELSE", &[vec![n("1")], vec![s("yes")], vec![s("no")]])), "yes");
    assert_eq!(text(&call("IF_THEN_ELSE", &[vec![n("0")], vec![s("yes")], vec![s("no")]])), "no");
    let nan_condition = vec![n("0"), op(Op::Divide), n("0")];
    assert!(number(&call("IF_THEN_ELSE", &[nan_condition, vec![n("1")], vec![n("0")]])).is_nan());
}

#[test]
fn constant_folding_eh_equivalente_e_nao_consome_rand() {
    let tokens = vec![n("1"), op(Op::Plus), n("2"), op(Op::Mult), n("3")];
    let plain = Formula::parse(&tokens).unwrap();
    let optimized = Formula::parse_optimized(&tokens).unwrap();
    assert!(optimized.is_constant_folded());
    assert!(matches!(optimized.root(), Expr::Literal(Value::Number(value)) if *value == 7.0));
    close(plain.eval(&mut Context::default()).unwrap().number(), 7.0);
    close(optimized.eval(&mut Context::default()).unwrap().number(), 7.0);

    let boolean = Formula::parse_optimized(&call("TRUE", &[])).unwrap();
    assert!(!boolean.is_constant_folded());
    close(boolean.eval(&mut Context::default()).unwrap().number(), 1.0);
    let comparison = Formula::parse_optimized(&[n("1"), op(Op::Equal), n("1")]).unwrap();
    assert!(!comparison.is_constant_folded());
    close(comparison.eval(&mut Context::default()).unwrap().number(), 1.0);

    let random = Formula::parse_optimized(&call("RAND", &[vec![n("0")], vec![n("1")]])).unwrap();
    assert!(!random.is_constant_folded());
    let value = random.eval(&mut Context::seeded(42)).unwrap().number();
    assert!(value == 0.0 || value == 1.0);
}

#[test]
fn sensores_e_colisoes_sao_injetaveis() {
    let mut context = Context::default();
    context.set_sensor("OBJECT_X", 123.0);
    context.set_collision("Enemy", true);
    close(Formula::parse(&[Token::Sensor("OBJECT_X".into())]).unwrap().eval(&mut context).unwrap().number(), 123.0);
    close(Formula::parse(&[Token::CollisionFormula("Enemy".into())]).unwrap().eval(&mut context).unwrap().number(), 1.0);
    close(Formula::parse(&[Token::CollisionFormula("Missing".into())]).unwrap().eval(&mut context).unwrap().number(), 0.0);
}

#[test]
fn funcoes_multitouch_preservam_historico_e_indices_ativos() {
    let mut context = Context::default();
    context.set_touch_state(
        vec![(10.0, 20.0, false), (30.0, 40.0, true), (-5.0, 50.0, true)],
        vec![2, 1],
    );
    let evaluate = |name: &str, index: &str, context: &mut Context| {
        Formula::parse_optimized(&call(name, &[vec![n(index)]]))
            .unwrap()
            .eval(context)
            .unwrap()
            .number()
    };
    close(evaluate("MULTI_FINGER_TOUCHED", "1", &mut context), 0.0);
    close(evaluate("MULTI_FINGER_TOUCHED", "2", &mut context), 1.0);
    close(evaluate("MULTI_FINGER_TOUCHED", "3", &mut context), 1.0);
    close(evaluate("MULTI_FINGER_TOUCHED", "4", &mut context), 0.0);
    close(evaluate("MULTI_FINGER_X", "1", &mut context), 10.0);
    close(evaluate("MULTI_FINGER_Y", "1", &mut context), 20.0);
    close(evaluate("MULTI_FINGER_X", "3", &mut context), -5.0);
    close(evaluate("MULTI_FINGER_Y", "3", &mut context), 50.0);
    close(evaluate("INDEX_CURRENT_TOUCH", "1", &mut context), 2.0);
    close(evaluate("INDEX_CURRENT_TOUCH", "2", &mut context), 1.0);
    close(evaluate("INDEX_CURRENT_TOUCH", "3", &mut context), 0.0);
}

#[test]
fn erros_sao_estruturados_e_limitados() {
    assert_eq!(Formula::parse(&[]).unwrap_err(), ParseError::NoInput);
    assert!(matches!(Formula::parse(&[n(".5")]), Err(ParseError::InvalidNumber { .. })));
    assert!(matches!(Formula::parse(&call("INVALID_FUNCTION", &[vec![n("1")]])), Err(ParseError::InvalidFunction { index: 0, .. })));
    assert!(matches!(Formula::parse(&call("SIN", &[vec![n("1")], vec![n("2")]])), Err(ParseError::InvalidArity { .. })));
    assert!(matches!(Formula::parse(&[n("1"), n("2")]), Err(ParseError::TrailingToken { .. })));
    let too_many = vec![n("1"); MAXIMUM_TOKENS_TO_PARSE + 1];
    assert!(matches!(Formula::parse(&too_many), Err(ParseError::TooManyTokens { .. })));
}

#[test]
fn modo_decimal128_reproduz_a_aritmetica_do_catroid() {
    let formula = Formula::parse(&[n("0.1"), op(Op::Plus), n("0.2")]).unwrap();
    let fast = formula.eval(&mut Context::seeded(1)).unwrap().number();
    let strict = formula
        .eval(&mut Context::catrobat_seeded(1))
        .unwrap()
        .number();
    assert_ne!(fast, 0.3);
    assert_eq!(strict, 0.3);
    let optimized = Formula::parse_optimized(&[n("0.1"), op(Op::Plus), n("0.2")])
        .unwrap()
        .eval(&mut Context::catrobat_seeded(1))
        .unwrap()
        .number();
    assert_eq!(optimized, 0.3);
}

#[test]
fn operador_mod_conserva_o_comportamento_legado() {
    close(number(&[n("7"), op(Op::Mod), n("3")]), 0.0);
}
