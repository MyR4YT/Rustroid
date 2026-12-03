use std::collections::{BTreeMap, HashMap};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

use catroid_core::Value;
use catroid_project::{
    load_project, EditorUserDataSnapshot, Execution, RuntimeEvent, StepRunner,
};
use jni::objects::{JClass, JString};
use jni::sys::{jlong, jstring};
use jni::JNIEnv;
use serde::Deserialize;
use serde_json::{json, Value as JsonValue};

use crate::{error_json, into_jni_string, panic_json};

static NEXT_RUNTIME_HANDLE: AtomicI64 = AtomicI64::new(1);
static RUNTIMES: OnceLock<Mutex<HashMap<i64, Arc<Mutex<RuntimeSession>>>>> = OnceLock::new();

enum RuntimeCommand {
    Step(String),
    ExportUserData,
    Close,
}

struct RuntimeSession {
    commands: Sender<RuntimeCommand>,
    responses: Receiver<String>,
    worker: Option<JoinHandle<()>>,
}

impl RuntimeSession {
    fn shutdown(&mut self) {
        let _ = self.commands.send(RuntimeCommand::Close);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[derive(Debug, Deserialize)]
struct InputDto {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    pointer: u32,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
}

fn runtimes() -> &'static Mutex<HashMap<i64, Arc<Mutex<RuntimeSession>>>> {
    RUNTIMES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn queue_inputs(execution: &mut Execution, input: &str) -> Result<(), String> {
    let inputs: Vec<InputDto> = serde_json::from_str(input).map_err(|error| error.to_string())?;
    for input in inputs {
        let event = match input.kind.as_str() {
            "down" => RuntimeEvent::PointerDown {
                pointer: input.pointer,
                x: input.x,
                y: input.y,
            },
            "move" => RuntimeEvent::PointerMove {
                pointer: input.pointer,
                x: input.x,
                y: input.y,
            },
            "up" => RuntimeEvent::PointerUpWithIndex {
                pointer: input.pointer,
            },
            other => return Err(format!("input desconhecido: {other}")),
        };
        execution.queue_input(event);
    }
    Ok(())
}

fn value_json(value: &Value) -> JsonValue {
    match value {
        Value::Number(number) if number.is_finite() => json!(number),
        Value::Number(_) => JsonValue::String(value.to_java_string()),
        Value::Text(text) => json!(text),
        Value::List(values) => JsonValue::Array(values.iter().map(value_json).collect()),
    }
}

fn variables_json(values: &BTreeMap<String, Value>) -> JsonValue {
    JsonValue::Object(
        values
            .iter()
            .map(|(name, value)| (name.clone(), value_json(value)))
            .collect(),
    )
}

fn lists_json(values: &BTreeMap<String, Vec<Value>>) -> JsonValue {
    JsonValue::Object(
        values
            .iter()
            .map(|(name, values)| {
                (
                    name.clone(),
                    JsonValue::Array(values.iter().map(value_json).collect()),
                )
            })
            .collect(),
    )
}

fn dictionaries_json(values: &BTreeMap<String, BTreeMap<String, Value>>) -> JsonValue {
    JsonValue::Object(
        values
            .iter()
            .map(|(name, entries)| (name.clone(), variables_json(entries)))
            .collect(),
    )
}

fn user_data_json(snapshot: &EditorUserDataSnapshot) -> JsonValue {
    let mut scenes = serde_json::Map::new();
    for scene in snapshot
        .scene_variables
        .keys()
        .chain(snapshot.scene_lists.keys())
        .chain(snapshot.scene_dictionaries.keys())
    {
        if scenes.contains_key(scene) {
            continue;
        }
        let sprite_variables = snapshot
            .scene_variables
            .get(scene)
            .map(|sprites| {
                sprites
                    .iter()
                    .map(|(sprite, values)| (sprite.clone(), variables_json(values)))
                    .collect()
            })
            .unwrap_or_default();
        let sprite_lists = snapshot
            .scene_lists
            .get(scene)
            .map(|sprites| {
                sprites
                    .iter()
                    .map(|(sprite, values)| (sprite.clone(), lists_json(values)))
                    .collect()
            })
            .unwrap_or_default();
        let sprite_dictionaries = snapshot
            .scene_dictionaries
            .get(scene)
            .map(|sprites| {
                sprites
                    .iter()
                    .map(|(sprite, values)| (sprite.clone(), dictionaries_json(values)))
                    .collect()
            })
            .unwrap_or_default();
        scenes.insert(
            scene.clone(),
            json!({
                "spriteVariables": JsonValue::Object(sprite_variables),
                "spriteLists": JsonValue::Object(sprite_lists),
                "spriteDictionaries": JsonValue::Object(sprite_dictionaries),
            }),
        );
    }
    json!({
        "globalVariables": variables_json(&snapshot.global_variables),
        "globalLists": lists_json(&snapshot.global_lists),
        "globalDictionaries": dictionaries_json(&snapshot.global_dictionaries),
        "scenes": JsonValue::Object(scenes),
    })
}

fn snapshot_json(execution: &mut Execution, include_user_data: bool) -> String {
    let include_user_data = include_user_data || execution.is_finished();
    let sounds = execution.take_sound_events();
    let stopped_sounds = execution.take_sound_stop_events();
    execution.clear_transient_history();
    let snapshot = execution.visual_frame_snapshot();
    let user_data = include_user_data.then(|| execution.editor_user_data_snapshot());
    let sprites: Vec<JsonValue> = snapshot
        .instances
        .iter()
        .filter_map(|instance| {
            snapshot.report.states.get(&instance.name).map(|state| {
                json!({
                    "name": &instance.name,
                    "definitionIndex": instance.definition_index,
                    "x": state.x,
                    "y": state.y,
                    "direction": state.direction,
                    "rotationStyle": state.rotation_style,
                    "size": state.size,
                    "transparency": state.transparency,
                    "brightness": state.brightness,
                    "color": state.color,
                    "visible": state.visible,
                    "lookVisible": state.look_visible,
                    "lookIndex": state.look_index,
                    "zIndex": state.z_index,
                })
            })
        })
        .collect();
    let text_overlays: Vec<JsonValue> = snapshot
        .report
        .text_overlays
        .iter()
        .map(|overlay| {
            json!({
                "sprite": &overlay.sprite,
                "variable": &overlay.variable.name,
                "text": &overlay.text,
                "x": overlay.x,
                "y": overlay.y,
                "relativeSize": overlay.relative_size,
                "color": &overlay.color,
                "alignment": overlay.alignment,
            })
        })
        .collect();
    let new_sounds: Vec<JsonValue> = sounds
        .iter()
        .map(|sound| {
            json!({
                "sprite": &sound.sprite,
                "sound": &sound.sound,
                "fileName": &sound.file_name,
                "durationSeconds": sound.duration_seconds,
            })
        })
        .collect();
    let stopped_sounds: Vec<JsonValue> = stopped_sounds
        .iter()
        .map(|sound| {
            json!({
                "sprite": &sound.sprite,
                "sound": &sound.sound,
                "fileName": &sound.file_name,
            })
        })
        .collect();
    let passed_assertions = snapshot
        .report
        .assertions
        .iter()
        .filter(|assertion| assertion.passed)
        .count();
    let succeeded = snapshot.report.succeeded();
    let mut output = json!({
        "status": "ok",
        "scene": &snapshot.scene_name,
        "sprites": sprites,
        "textOverlays": text_overlays,
        "newSounds": new_sounds,
        "stoppedSounds": stopped_sounds,
        "frames": snapshot.report.frames,
        "steps": snapshot.report.steps,
        "executedBricks": snapshot.report.executed_bricks,
        "finished": snapshot.report.finished,
        "stoppedOnLimit": snapshot.report.stopped_on_limit,
        "succeeded": succeeded,
        "assertions": snapshot.report.assertions.len(),
        "passedAssertions": passed_assertions,
        "errors": &snapshot.report.errors,
        "unsupportedBricks": &snapshot.report.unsupported_bricks,
    });
    if let Some(user_data) = user_data {
        output["userData"] = user_data_json(&user_data);
    }
    output.to_string()
}

fn create_runtime(path: &str, scene: Option<&str>) -> Result<i64, String> {
    let project = load_project(path).map_err(|error| error.to_string())?;
    let scene = scene
        .filter(|name| !name.is_empty())
        .map(str::to_owned);
    if let Some(name) = &scene {
        if !project.scenes.iter().any(|candidate| &candidate.name == name) {
            return Err(format!("cena inexistente no runtime Rust: {name}"));
        }
    }
    let (command_tx, command_rx) = std::sync::mpsc::channel();
    let (response_tx, response_rx) = std::sync::mpsc::channel();
    let worker = std::thread::Builder::new()
        .name("rustroid-runtime".to_owned())
        .spawn(move || {
            StepRunner::seeded(42).run_observed(
                &project,
                scene.as_deref(),
                usize::MAX,
                usize::MAX,
                |execution| match command_rx.recv() {
                    Ok(RuntimeCommand::Step(input)) => {
                        if let Err(error) = queue_inputs(execution, &input) {
                            let _ = response_tx.send(error_json(error).to_string());
                            return false;
                        }
                        response_tx.send(snapshot_json(execution, false)).is_err()
                    }
                    Ok(RuntimeCommand::ExportUserData) => {
                        response_tx.send(snapshot_json(execution, true)).is_err()
                    }
                    Ok(RuntimeCommand::Close) | Err(_) => {
                        execution.finish();
                        true
                    }
                },
            );
        })
        .map_err(|error| error.to_string())?;
    let handle = NEXT_RUNTIME_HANDLE.fetch_add(1, Ordering::Relaxed);
    let session = RuntimeSession {
        commands: command_tx,
        responses: response_rx,
        worker: Some(worker),
    };
    runtimes()
        .lock()
        .map_err(|_| "registry de runtimes envenenado".to_owned())?
        .insert(handle, Arc::new(Mutex::new(session)));
    Ok(handle)
}

fn request_runtime(handle: i64, command: RuntimeCommand) -> Result<String, String> {
    let session = runtimes()
        .lock()
        .map_err(|_| "registry de runtimes envenenado".to_owned())?
        .get(&handle)
        .cloned()
        .ok_or_else(|| format!("runtime inexistente: {handle}"))?;
    let session = session
        .lock()
        .map_err(|_| "sessão de runtime envenenada".to_owned())?;
    session
        .commands
        .send(command)
        .map_err(|_| "runtime Rust já encerrado".to_owned())?;
    session
        .responses
        .recv()
        .map_err(|_| "runtime Rust encerrou sem snapshot".to_owned())
}

fn step_runtime(handle: i64, input: &str) -> Result<String, String> {
    request_runtime(handle, RuntimeCommand::Step(input.to_owned()))
}

fn export_user_data(handle: i64) -> Result<String, String> {
    request_runtime(handle, RuntimeCommand::ExportUserData)
}

fn close_runtime(handle: i64) -> Result<bool, String> {
    let session = runtimes()
        .lock()
        .map_err(|_| "registry de runtimes envenenado".to_owned())?
        .remove(&handle);
    if let Some(session) = session {
        session
            .lock()
            .map_err(|_| "sessão de runtime envenenada".to_owned())?
            .shutdown();
        return Ok(true);
    }
    Ok(false)
}

#[no_mangle]
pub extern "system" fn Java_org_catrobat_catroid_rust_RustroidBridge_nativeCreateRuntime(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
    scene: JString,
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
        match create_runtime(&path, Some(scene.as_str())) {
            Ok(handle) => json!({ "status": "ok", "handle": handle }).to_string(),
            Err(error) => error_json(error).to_string(),
        }
    }))
    .unwrap_or_else(|_| panic_json());
    into_jni_string(&mut env, output)
}

#[no_mangle]
pub extern "system" fn Java_org_catrobat_catroid_rust_RustroidBridge_nativeStepRuntime(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
    input: JString,
) -> jstring {
    let output = catch_unwind(AssertUnwindSafe(|| {
        let input = match env.get_string(&input) {
            Ok(value) => String::from(value),
            Err(error) => return error_json(error).to_string(),
        };
        step_runtime(handle, &input).unwrap_or_else(|error| error_json(error).to_string())
    }))
    .unwrap_or_else(|_| panic_json());
    into_jni_string(&mut env, output)
}

#[no_mangle]
pub extern "system" fn Java_org_catrobat_catroid_rust_RustroidBridge_nativeExportRuntimeUserData(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jstring {
    let output = catch_unwind(AssertUnwindSafe(|| {
        export_user_data(handle).unwrap_or_else(|error| error_json(error).to_string())
    }))
    .unwrap_or_else(|_| panic_json());
    into_jni_string(&mut env, output)
}

#[no_mangle]
pub extern "system" fn Java_org_catrobat_catroid_rust_RustroidBridge_nativeCloseRuntime(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jstring {
    let output = catch_unwind(AssertUnwindSafe(|| match close_runtime(handle) {
        Ok(closed) => json!({ "status": "ok", "closed": closed }).to_string(),
        Err(error) => error_json(error).to_string(),
    }))
    .unwrap_or_else(|_| panic_json());
    into_jni_string(&mut env, output)
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::path::Path;

    use super::*;

    fn extract_fixture(root: &Path, fixture: &Path) {
        let mut archive = zip::ZipArchive::new(File::open(fixture).unwrap()).unwrap();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let Some(relative) = entry.enclosed_name() else {
                continue;
            };
            let output = root.join(relative);
            if entry.is_dir() {
                std::fs::create_dir_all(&output).unwrap();
            } else {
                std::fs::create_dir_all(output.parent().unwrap()).unwrap();
                let mut file = File::create(output).unwrap();
                std::io::copy(&mut entry, &mut file).unwrap();
            }
        }
    }

    #[test]
    fn sessao_persistente_avanca_um_projeto_descompactado() {
        let root = std::env::temp_dir().join(format!(
            "rustroid-live-session-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../catroid-project/tests/fixtures/Pong_Starter.catrobat");
        extract_fixture(&root, &fixture);

        let handle = create_runtime(root.to_str().unwrap(), Some("")).unwrap();
        let first: JsonValue = serde_json::from_str(&step_runtime(handle, "[]").unwrap()).unwrap();
        let second: JsonValue = serde_json::from_str(
            &step_runtime(
                handle,
                r#"[{"type":"down","pointer":0,"x":10,"y":20},{"type":"up","pointer":0}]"#,
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(first["status"], "ok");
        assert!(first["sprites"].as_array().unwrap().len() >= 3);
        assert!(second["frames"].as_u64().unwrap() > first["frames"].as_u64().unwrap());
        assert!(second["executedBricks"].as_u64().unwrap() > 0);
        assert!(close_runtime(handle).unwrap());
        assert!(!close_runtime(handle).unwrap());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn sessao_persistente_entrega_snapshot_terminal_com_listas() {
        let root = std::env::temp_dir().join(format!(
            "rustroid-live-lists-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../catroid-project/tests/fixtures/testInsertIntoList.catrobat");
        extract_fixture(&root, &fixture);

        let handle = create_runtime(root.to_str().unwrap(), Some("")).unwrap();
        let exported: JsonValue =
            serde_json::from_str(&export_user_data(handle).unwrap()).unwrap();
        assert_eq!(exported["status"], "ok");
        assert!(exported["userData"]["globalLists"].is_object());
        let mut snapshot = JsonValue::Null;
        for _ in 0..200 {
            snapshot = serde_json::from_str(&step_runtime(handle, "[]").unwrap()).unwrap();
            if snapshot["finished"].as_bool().unwrap_or(false) {
                break;
            }
        }
        assert_eq!(snapshot["status"], "ok");
        assert_eq!(snapshot["finished"], true);
        assert_eq!(snapshot["succeeded"], true);
        assert_eq!(snapshot["assertions"], 28);
        assert_eq!(snapshot["passedAssertions"], 28);
        let global_has_values = snapshot["userData"]["globalLists"]
            .as_object()
            .unwrap()
            .values()
            .any(|values| values.as_array().is_some_and(|values| !values.is_empty()));
        let local_has_values = snapshot["userData"]["scenes"]
            .as_object()
            .unwrap()
            .values()
            .any(|scene| {
                scene["spriteLists"].as_object().is_some_and(|sprites| {
                    sprites.values().any(|lists| {
                        lists.as_object().is_some_and(|lists| {
                            lists.values().any(|values| {
                                values.as_array().is_some_and(|values| !values.is_empty())
                            })
                        })
                    })
                })
            });
        assert!(global_has_values || local_has_values, "{}", snapshot["userData"]);
        assert!(close_runtime(handle).unwrap());
        let _ = std::fs::remove_dir_all(root);
    }
}
