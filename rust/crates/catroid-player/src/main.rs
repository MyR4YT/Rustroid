mod assets;
mod audio;
mod render;

use std::env;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use assets::Assets;
use audio::AudioBackend;
use catroid_project::{
    load_catrobat, FrameSnapshot, Project, RunReport, RuntimeEvent, SoundEvent, SoundStopEvent,
    StepRunner,
};
use macroquad::prelude::*;
use render::Viewport;

struct AudioPacket {
    scene: String,
    new_sounds: Vec<SoundEvent>,
    new_stops: Vec<SoundStopEvent>,
}

struct Options {
    project: PathBuf,
    scene: Option<String>,
    frames: Option<usize>,
    screenshot: Option<PathBuf>,
    tap: Option<(f64, f64)>,
    dump: bool,
    render_scale: f32,
}

fn options() -> Result<Option<Options>, String> {
    let mut args = env::args().skip(1);
    let Some(project) = args.next() else {
        return Ok(None);
    };
    if project == "--help" || project == "-h" {
        return Ok(None);
    }
    let mut options = Options {
        project: PathBuf::from(project),
        scene: None,
        frames: None,
        screenshot: None,
        tap: None,
        dump: false,
        render_scale: 1.0,
    };
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--frames" => {
                let value = args.next().ok_or("--frames exige um valor")?;
                options.frames = Some(value.parse().map_err(|_| format!("--frames inválido: {value}"))?);
            }
            "--screenshot" => {
                let value = args.next().ok_or("--screenshot exige um caminho")?;
                options.screenshot = Some(PathBuf::from(value));
            }
            "--tap" => {
                let value = args.next().ok_or("--tap exige x,y")?;
                let (x, y) = value.split_once(',').ok_or("--tap exige x,y")?;
                options.tap = Some((
                    x.parse().map_err(|_| format!("--tap x inválido: {x}"))?,
                    y.parse().map_err(|_| format!("--tap y inválido: {y}"))?,
                ));
            }
            "--dump" => options.dump = true,
            "--render-scale" => {
                let value = args.next().ok_or("--render-scale exige um valor")?;
                let scale: f32 = value.parse().map_err(|_| format!("--render-scale inválido: {value}"))?;
                if !scale.is_finite() || !(0.1..=1.0).contains(&scale) {
                    return Err("--render-scale deve ficar entre 0.1 e 1.0".into());
                }
                options.render_scale = scale;
            }
            flag if flag.starts_with("--") => return Err(format!("flag desconhecida: {flag}")),
            scene if options.scene.is_none() => options.scene = Some(scene.to_owned()),
            extra => return Err(format!("posicional excedente: {extra}")),
        }
    }
    Ok(Some(options))
}

fn window() -> Conf {
    Conf {
        window_title: "Catroid Rust Player".into(),
        window_width: 960,
        window_height: 800,
        window_resizable: true,
        high_dpi: true,
        platform: miniquad::conf::Platform {
            swap_interval: Some(if env::var_os("CATROID_VSYNC").is_some() { 1 } else { 0 }),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[macroquad::main(window)]
async fn main() {
    let options = match options() {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("uso: player <projeto.catrobat> [cena] [--tap x,y] [--frames N] [--screenshot arquivo.png]");
            return;
        }
        Err(error) => {
            eprintln!("{error}");
            return;
        }
    };
    let project = match load_catrobat(&options.project) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("{}: {error}", options.project.display());
            return;
        }
    };
    let Some(source_path) = project.source_path.clone() else {
        eprintln!("o player exige um .catrobat com assets");
        return;
    };
    let mut assets = Assets::new(source_path);
    let mut audio = AudioBackend::new();
    let mut audio_scene: Option<String> = None;
    let trace_render = env::var_os("CATROID_TRACE_RENDER").is_some();
    let (input_tx, input_rx) = mpsc::channel::<RuntimeEvent>();
    let (frame_tx, frame_rx) = mpsc::sync_channel::<FrameSnapshot>(1);
    let (audio_tx, audio_rx) = mpsc::channel::<AudioPacket>();
    let running = Arc::new(AtomicBool::new(true));
    let simulation = spawn_simulation(
        project.clone(),
        options.scene.clone(),
        input_rx,
        frame_tx,
        audio_tx,
        Arc::clone(&running),
    );
    if let Some((x, y)) = options.tap {
        let _ = input_tx.send(RuntimeEvent::PointerDown { pointer: 0, x, y });
        let _ = input_tx.send(RuntimeEvent::PointerUpWithIndex { pointer: 0 });
    }
    simulate_mouse_with_touch(false);
    let mut latest: Option<FrameSnapshot> = None;
    let mut rendered_frames = 0_usize;
    let mut last_stats = render::RenderStats::default();
    let mut target_state: Option<(RenderTarget, u32, u32)> = None;
    let mut previous_loop_started = Instant::now();
    let mut render_deadline = Instant::now();
    loop {
        let loop_started = Instant::now();
        let frame_ms = loop_started
            .duration_since(previous_loop_started)
            .as_secs_f64()
            * 1000.0;
        previous_loop_started = loop_started;
        while let Ok(packet) = audio_rx.try_recv() {
            sync_scene(
                &project,
                &mut assets,
                &mut audio,
                &mut audio_scene,
                &packet.scene,
                trace_render,
            );
            for event in &packet.new_sounds {
                audio.play(&packet.scene, event, &mut assets);
            }
            for event in &packet.new_stops {
                audio.stop(&packet.scene, event);
            }
        }
        while let Ok(snapshot) = frame_rx.try_recv() {
            let scene = snapshot.scene_name.clone().unwrap_or_default();
            sync_scene(
                &project,
                &mut assets,
                &mut audio,
                &mut audio_scene,
                &scene,
                trace_render,
            );
            latest = Some(snapshot);
        }
        process_input(&project, &input_tx);
        if let Some(snapshot) = &latest {
            let draw_started = Instant::now();
            let target_width = (screen_width() * options.render_scale).round().max(1.0) as u32;
            let target_height = (screen_height() * options.render_scale).round().max(1.0) as u32;
            if target_state.as_ref().is_none_or(|(_, width, height)| {
                *width != target_width || *height != target_height
            }) {
                let target = render_target(target_width, target_height);
                target.texture.set_filter(FilterMode::Nearest);
                target_state = Some((target, target_width, target_height));
            }
            let target = &target_state.as_ref().expect("render target").0;
            let mut camera = Camera2D::from_display_rect(Rect::new(
                0.0,
                0.0,
                target_width as f32,
                target_height as f32,
            ));
            camera.render_target = Some(target.clone());
            set_camera(&camera);
            last_stats = render::draw_with_size(
                &project,
                snapshot,
                &mut assets,
                target_width as f32,
                target_height as f32,
            );
            set_default_camera();
            clear_background(BLACK);
            draw_texture_ex(
                &target.texture,
                0.0,
                0.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(screen_width(), screen_height())),
                    flip_y: true,
                    ..Default::default()
                },
            );
            let draw_ms = draw_started.elapsed().as_secs_f64() * 1000.0;
            if trace_render {
                eprintln!(
                    "RENDER frame={rendered_frames} sim={} cena={:?} fundo={} draw_ms={draw_ms:.3} frame_ms={frame_ms:.3} candidatos={} desenhados={} cortados={} ausentes={}",
                    snapshot.report.frames,
                    snapshot.scene_name,
                    last_stats.background_drawn,
                    last_stats.candidates,
                    last_stats.sprites,
                    last_stats.culled,
                    last_stats.missing_textures
                );
            }
        } else {
            clear_background(BLACK);
            draw_text("Carregando projeto...", 24.0, 48.0, 32.0, WHITE);
        }
        rendered_frames += 1;
        if options.frames.is_some_and(|limit| rendered_frames >= limit) {
            if let Some(snapshot) = &latest {
                if options.dump {
                    dump_snapshot(&project, snapshot);
                }
            }
            if let Some(path) = &options.screenshot {
                get_screen_data().export_png(path.to_string_lossy().as_ref());
                println!(
                    "screenshot={} sprites={} texturas_ausentes={}",
                    path.display(),
                    last_stats.sprites,
                    last_stats.missing_textures
                );
            }
            break;
        }
        next_frame().await;
        if env::var_os("CATROID_VSYNC").is_none() {
            pace_frame(&mut render_deadline);
        }
        if is_quit_requested() || is_key_pressed(KeyCode::Escape) {
            break;
        }
    }
    running.store(false, Ordering::Relaxed);
    drop(frame_rx);
    drop(audio_rx);
    drop(input_tx);
    match simulation.join() {
        Ok((report, dropped)) => {
            print_report(&report, &audio);
            println!("snapshots_descartados={dropped}");
        }
        Err(_) => eprintln!("thread de simulação terminou com panic"),
    }
}

fn sync_scene(
    project: &Project,
    assets: &mut Assets,
    audio: &mut AudioBackend,
    audio_scene: &mut Option<String>,
    scene: &str,
    trace_render: bool,
) {
    if audio_scene.as_deref() == Some(scene) {
        return;
    }
    if let Some(previous) = audio_scene.as_deref() {
        audio.stop_previous_scene(previous, Some(scene));
    }
    if env::var_os("CATROID_NO_PRELOAD").is_none() {
        if let Some(definition) = project.scenes.iter().find(|item| item.name == scene) {
            let started = Instant::now();
            let (loaded, failed) = assets.preload_scene(definition);
            if trace_render {
                eprintln!(
                    "PRELOAD cena={} carregadas={} falhas={} ms={:.3}",
                    scene,
                    loaded,
                    failed,
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
    }
    *audio_scene = Some(scene.to_owned());
}

fn spawn_simulation(
    project: Project,
    scene: Option<String>,
    input_rx: mpsc::Receiver<RuntimeEvent>,
    frame_tx: mpsc::SyncSender<FrameSnapshot>,
    audio_tx: mpsc::Sender<AudioPacket>,
    running: Arc<AtomicBool>,
) -> thread::JoinHandle<(RunReport, usize)> {
    thread::spawn(move || {
        let mut dropped = 0_usize;
        let mut deadline = Instant::now();
        let trace_render = env::var_os("CATROID_TRACE_RENDER").is_some();
        let simulation_started = Instant::now();
        let mut previous_sim = simulation_started;
        let report = StepRunner::seeded(42).run_observed(
            &project,
            scene.as_deref(),
            usize::MAX,
            usize::MAX,
            |execution| {
                if !running.load(Ordering::Relaxed) {
                    execution.finish();
                    return false;
                }
                for event in input_rx.try_iter() {
                    execution.queue_input(event);
                }
                let new_sounds = execution.take_sound_events();
                let new_stops = execution.take_sound_stop_events();
                execution.clear_transient_history();
                let snapshot = execution.frame_snapshot();
                if trace_render {
                    let now = Instant::now();
                    eprintln!(
                        "SIM frame={} sim_ms={:.3} elapsed_ms={:.3} steps={}",
                        snapshot.report.frames,
                        now.duration_since(previous_sim).as_secs_f64() * 1000.0,
                        now.duration_since(simulation_started).as_secs_f64() * 1000.0,
                        snapshot.report.steps
                    );
                    previous_sim = now;
                }
                let packet = AudioPacket {
                    scene: snapshot.scene_name.clone().unwrap_or_default(),
                    new_sounds,
                    new_stops,
                };
                if (!packet.new_sounds.is_empty() || !packet.new_stops.is_empty())
                    && audio_tx.send(packet).is_err()
                {
                    execution.finish();
                    return false;
                }
                match frame_tx.try_send(snapshot) {
                    Ok(()) => {}
                    Err(mpsc::TrySendError::Full(_)) => dropped += 1,
                    Err(mpsc::TrySendError::Disconnected(_)) => {
                        execution.finish();
                        return false;
                    }
                }
                pace_frame(&mut deadline);
                true
            },
        );
        (report, dropped)
    })
}

fn pace_frame(deadline: &mut Instant) {
    *deadline += Duration::from_secs_f64(1.0 / 60.0);
    let now = Instant::now();
    if *deadline > now {
        let remaining = *deadline - now;
        if remaining > Duration::from_millis(2) {
            thread::sleep(remaining - Duration::from_millis(1));
        }
        while *deadline > Instant::now() {
            std::hint::spin_loop();
        }
    } else if now - *deadline > Duration::from_millis(250) {
        // Recupere atrasos curtos executando frames sem sleep, mas evite uma
        // espiral infinita depois de uma suspensão longa do processo.
        *deadline = now;
    }
}

fn process_input(project: &Project, sender: &mpsc::Sender<RuntimeEvent>) {
    let viewport = Viewport::new(project);
    let mouse = mouse_position();
    let (x, y) = viewport.to_catroid(vec2(mouse.0, mouse.1));
    if is_mouse_button_pressed(MouseButton::Left) {
        let _ = sender.send(RuntimeEvent::PointerDown { pointer: 0, x, y });
    } else if is_mouse_button_down(MouseButton::Left) {
        let _ = sender.send(RuntimeEvent::PointerMove { pointer: 0, x, y });
    }
    if is_mouse_button_released(MouseButton::Left) {
        let _ = sender.send(RuntimeEvent::PointerUpWithIndex { pointer: 0 });
    }

    for touch in touches() {
        let pointer = touch.id as u32;
        let (x, y) = viewport.to_catroid(touch.position);
        match touch.phase {
            TouchPhase::Started => {
                let _ = sender.send(RuntimeEvent::PointerDown { pointer, x, y });
            }
            TouchPhase::Moved | TouchPhase::Stationary => {
                let _ = sender.send(RuntimeEvent::PointerMove { pointer, x, y });
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let _ = sender.send(RuntimeEvent::PointerUpWithIndex { pointer });
            }
        }
    }
}

fn dump_snapshot(project: &Project, snapshot: &FrameSnapshot) {
    let Some(scene_name) = snapshot.scene_name.as_deref() else {
        return;
    };
    let Some(scene) = project.scenes.iter().find(|scene| scene.name == scene_name) else {
        return;
    };
    println!("DUMP cena={scene_name} frame={}", snapshot.report.frames);
    for instance in &snapshot.instances {
        if !instance.active {
            continue;
        }
        let Some(state) = snapshot.report.states.get(&instance.name) else {
            continue;
        };
        let definition = scene.sprites.get(instance.definition_index);
        let look = definition
            .and_then(|sprite| state.look_index.and_then(|index| sprite.looks.get(index)));
        println!(
            "{} def={} look={} x={:.1} y={:.1} z={} size={:.1} alpha={:.1} visible={}/{}",
            instance.name,
            definition.map_or("?", |sprite| sprite.name.as_str()),
            look.map_or("?", |look| look.name.as_str()),
            state.x,
            state.y,
            state.z_index,
            state.size,
            state.transparency,
            state.visible,
            state.look_visible
        );
    }
}

fn print_report(report: &RunReport, audio: &AudioBackend) {
    println!(
        "cena={:?} frames={} passos={} bricks={} sons={} paradas={} erros={} sem_suporte={}",
        report.current_scene,
        report.frames,
        report.steps,
        report.executed_bricks,
        audio.played,
        audio.stopped,
        report.errors.len(),
        report.unsupported_bricks.len()
    );
    for error in &report.errors {
        println!("[erro] {error}");
    }
    for brick in &report.unsupported_bricks {
        println!("[sem suporte] {brick}");
    }
}
