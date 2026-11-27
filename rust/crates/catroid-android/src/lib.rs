//! Ponte JNI do Pocket Code Android para o runtime Catroid em Rust.
//!
//! O Java continua sendo o fallback para qualquer token ainda não coberto.
//! Nenhum panic ou erro de parser atravessa a fronteira JNI.

use std::panic::{catch_unwind, AssertUnwindSafe};

use catroid_core::{EvaluationContext, Formula, Operator, Token, Value};
use catroid_project::{load_catrobat, StepRunner, DEFAULT_MAX_STEPS};
use jni::objects::{JClass, JString};
use jni::sys::{jint, jstring};
use jni::JNIEnv;
use serde::Deserialize;
use serde_json::{json, Value as JsonValue};

mod runtime;

const MAX_ANDROID_FRAMES: usize = 10_000;

#[derive(Debug, Deserialize)]
struct TokenDto {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    value: String,
}

pub(crate) fn error_json(error: impl ToString) -> JsonValue {
    json!({ "status": "error", "error": error.to_string() })
}

fn parse_tokens(input: &str) -> Result<Vec<Token>, String> {
    let dto: Vec<TokenDto> = serde_json::from_str(input).map_err(|error| error.to_string())?;
    if dto.is_empty() {
        return Err("lista de tokens vazia".to_owned());
    }
    let mut tokens = Vec::with_capacity(dto.len());
    for token in dto {
        let value = token.value;
        let parsed = match token.kind.as_str() {
            "NUMBER" => Token::number(value),
            "STRING" => Token::string(value),
            "OPERATOR" => Token::Operator(
                Operator::from_name(&value)
                    .ok_or_else(|| format!("operador desconhecido: {value}"))?,
            ),
            "BRACKET_OPEN" => Token::BracketOpen,
            "BRACKET_CLOSE" => Token::BracketClose,
            "FUNCTION_NAME" => Token::function(value),
            "FUNCTION_PARAMETERS_BRACKET_OPEN" => Token::FunctionParametersBracketOpen,
            "FUNCTION_PARAMETERS_BRACKET_CLOSE" => Token::FunctionParametersBracketClose,
            "FUNCTION_PARAMETER_DELIMITER" => Token::FunctionParameterDelimiter,
            "USER_VARIABLE" => Token::variable(value),
            "USER_LIST" => Token::list(value),
            "SENSOR" => Token::Sensor(value),
            "COLLISION_FORMULA" => Token::CollisionFormula(value),
            "PARSER_END_OF_FILE" => continue,
            other => return Err(format!("token não suportado: {other}")),
        };
        tokens.push(parsed);
    }
    if tokens.is_empty() {
        return Err("fórmula sem tokens executáveis".to_owned());
    }
    Ok(tokens)
}

fn evaluate_tokens(input: &str) -> Result<JsonValue, String> {
    let tokens = parse_tokens(input)?;
    let numeric_literal = tokens.len() == 1 && matches!(tokens[0], Token::Number(_));
    let formula = Formula::parse_optimized(&tokens).map_err(|error| error.to_string())?;
    let mut context = EvaluationContext::catrobat_seeded(0);
    match formula.eval(&mut context).map_err(|error| error.to_string())? {
        Value::Number(value) if value.is_finite() => {
            Ok(json!({ "status": "ok", "type": "number", "value": value }))
        }
        Value::Number(_) => Err("resultado não finito; usar fallback Java".to_owned()),
        Value::Text(value) if numeric_literal => {
            let numeric_value = Value::Text(value).number();
            if numeric_value.is_finite() {
                Ok(json!({ "status": "ok", "type": "number", "value": numeric_value }))
            } else {
                Err("resultado não finito; usar fallback Java".to_owned())
            }
        }
        Value::Text(value) => Ok(json!({ "status": "ok", "type": "string", "value": value })),
        Value::List(_) => Err("listas usam fallback Java nesta integração".to_owned()),
    }
}

pub fn evaluate_tokens_json(input: &str) -> String {
    evaluate_tokens(input)
        .unwrap_or_else(error_json)
        .to_string()
}

fn run_catrobat(path: &str, scene: Option<&str>, max_frames: usize) -> Result<JsonValue, String> {
    let project = load_catrobat(path).map_err(|error| error.to_string())?;
    let max_frames = max_frames.clamp(1, MAX_ANDROID_FRAMES);
    let report = StepRunner::seeded(42).run(
        &project,
        scene.filter(|name| !name.is_empty()),
        DEFAULT_MAX_STEPS,
        max_frames,
    );
    let succeeded = report.succeeded();
    Ok(json!({
        "status": "ok",
        "project": &project.name,
        "scene": &report.current_scene,
        "frames": report.frames,
        "steps": report.steps,
        "executedBricks": report.executed_bricks,
        "activeScripts": report.active_scripts,
        "clonesCreated": report.clones_created,
        "clonesDeleted": report.clones_deleted,
        "soundEvents": report.sound_events.len(),
        "errors": &report.errors,
        "unsupportedBricks": &report.unsupported_bricks,
        "finished": report.finished,
        "stoppedOnLimit": report.stopped_on_limit,
        "succeeded": succeeded,
    }))
}

pub fn run_catrobat_json(path: &str, scene: Option<&str>, max_frames: usize) -> String {
    run_catrobat(path, scene, max_frames)
        .unwrap_or_else(error_json)
        .to_string()
}

pub(crate) fn panic_json() -> String {
    error_json("panic interceptado na ponte Rust").to_string()
}

pub(crate) fn into_jni_string(env: &mut JNIEnv, output: String) -> jstring {
    env.new_string(output)
        .map(|value| value.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_org_catrobat_catroid_rust_RustroidBridge_nativeEvaluateTokens(
    mut env: JNIEnv,
    _class: JClass,
    input: JString,
) -> jstring {
    let output = catch_unwind(AssertUnwindSafe(|| {
        match env.get_string(&input) {
            Ok(input) => evaluate_tokens_json(&String::from(input)),
            Err(error) => error_json(error).to_string(),
        }
    }))
    .unwrap_or_else(|_| panic_json());
    into_jni_string(&mut env, output)
}

#[no_mangle]
pub extern "system" fn Java_org_catrobat_catroid_rust_RustroidBridge_nativeRunCatrobat(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
    scene: JString,
    max_frames: jint,
) -> jstring {
    let output = catch_unwind(AssertUnwindSafe(|| {
        let path = match env.get_string(&path) {
            Ok(value) => String::from(value),
            Err(error) => return error_json(error).to_string(),
        };
        let scene = match env.get_string(&scene) {
            Ok(value) => String::from(value),
            Err(error) => return error_json(error).to_string(),
        };
        let frames = if max_frames <= 0 {
            60
        } else {
            max_frames as usize
        };
        run_catrobat_json(&path, Some(scene.as_str()), frames)
    }))
    .unwrap_or_else(|_| panic_json());
    into_jni_string(&mut env, output)
}

#[no_mangle]
pub extern "system" fn Java_org_catrobat_catroid_rust_RustroidBridge_nativeVersion(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    into_jni_string(&mut env, env!("CARGO_PKG_VERSION").to_owned())
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;

    use serde_json::json;
    use zip::write::SimpleFileOptions;

    use super::*;

    #[test]
    fn tokens_constantes_preservam_precedencia() {
        let input = json!([
            {"type": "NUMBER", "value": "1"},
            {"type": "OPERATOR", "value": "PLUS"},
            {"type": "NUMBER", "value": "2"},
            {"type": "OPERATOR", "value": "MULT"},
            {"type": "NUMBER", "value": "3"},
            {"type": "PARSER_END_OF_FILE"}
        ])
        .to_string();
        let result: JsonValue = serde_json::from_str(&evaluate_tokens_json(&input)).unwrap();
        assert_eq!(result["status"], "ok");
        assert_eq!(result["type"], "number");
        assert_eq!(result["value"], 7.0);
    }

    #[test]
    fn token_invalido_retorna_json_de_erro() {
        let result: JsonValue = serde_json::from_str(&evaluate_tokens_json(
            r#"[{"type":"OPERATOR","value":"INVALID"}]"#,
        ))
        .unwrap();
        assert_eq!(result["status"], "error");
        assert!(result["error"].as_str().unwrap().contains("operador"));
    }

    #[test]
    fn executa_um_catrobat_real_gerado_no_teste() {
        let path = std::env::temp_dir().join(format!(
            "rustroid-android-bridge-{}.catrobat",
            std::process::id()
        ));
        let file = File::create(&path).unwrap();
        let mut archive = zip::ZipWriter::new(file);
        archive.start_file("code.xml", SimpleFileOptions::default()).unwrap();
        archive.write_all(br#"<program><header><programName>bridge</programName><catrobatLanguageVersion>1.14</catrobatLanguageVersion><screenWidth>480</screenWidth><screenHeight>800</screenHeight></header><scenes><scene><name>Scene</name><objectList><object name="actor"><scriptList><script type="StartScript"><brickList/></script></scriptList></object></objectList></scene></scenes></program>"#).unwrap();
        archive.finish().unwrap();

        let result: JsonValue = serde_json::from_str(&run_catrobat_json(
            path.to_str().unwrap(),
            Some("Scene"),
            4,
        ))
        .unwrap();
        let _ = std::fs::remove_file(path);
        assert_eq!(result["status"], "ok");
        assert_eq!(result["project"], "bridge");
        assert_eq!(result["scene"], "Scene");
        assert_eq!(result["frames"], 1);
        assert_eq!(result["activeScripts"], 0);
        assert_eq!(result["errors"], json!([]), "{result}");
    }
}
