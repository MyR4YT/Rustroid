use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

use catroid_project::{load_project, Execution, RuntimeEvent, StepRunner};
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

fn snapshot_json(execution: &mut Execution) -> String {
    let sounds = execution.take_sound_events();
    let stopped_sounds = execution.take_sound_stop_events();
    execution.clear_transient_history();
    let snapshot = execution.visual_frame_snapshot();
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
    json!({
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
    })
    .to_string()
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
                        response_tx.send(snapshot_json(execution)).is_err()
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

fn step_runtime(handle: i64, input: &str) -> Result<String, String> {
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
        .send(RuntimeCommand::Step(input.to_owned()))
        .map_err(|_| "runtime Rust já encerrado".to_owned())?;
    session
        .responses
        .recv()
        .map_err(|_| "runtime Rust encerrou sem snapshot".to_owned())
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
        assert!(close_runtime(handle).unwrap());
        let _ = std::fs::remove_dir_all(root);
    }
}
