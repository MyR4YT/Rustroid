use catroid_core::{EvaluationContext, Formula, Operator as Op, Token};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tokens = vec![
        Token::function("JOIN"),
        Token::FunctionParametersBracketOpen,
        Token::string("Catroid Rust: "),
        Token::FunctionParameterDelimiter,
        Token::number("1"),
        Token::Operator(Op::Plus),
        Token::number("2"),
        Token::Operator(Op::Mult),
        Token::number("3"),
        Token::FunctionParametersBracketClose,
    ];
    let formula = Formula::parse_optimized(&tokens)?;
    let result = formula.eval(&mut EvaluationContext::default())?;
    println!("{result}");
    Ok(())
}
