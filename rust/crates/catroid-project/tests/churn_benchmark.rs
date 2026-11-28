use std::collections::BTreeMap;
use std::time::Instant;

use catroid_core::{Expr, Formula};
use catroid_project::{
    Brick, LookData, PhysicsObjectType, Project, Scene, Script, SoundData, Sprite, StepRunner,
};

fn brick(kind: &str) -> Brick {
    Brick {
        kind: kind.into(),
        commented_out: false,
        formulas: BTreeMap::new(),
        variable: None,
        list: None,
        list_bindings: BTreeMap::new(),
        look_name: None,
        broadcast_message: None,
        clone_target: None,
        motion_target: None,
        spinner_selection: 0,
        physics_type: PhysicsObjectType::None,
        sound_name: None,
        text_alignment: 1,
        scene_name: None,
        ..Brick::default()
    }
}

fn script(kind: &str, bricks: Vec<Brick>) -> Script {
    Script {
        kind: kind.into(),
        commented_out: false,
        bricks,
        condition: None,
        broadcast_message: None,
        bounce_target: None,
        ..Script::default()
    }
}

fn project() -> Project {
    let mut shot_sound = brick("PlaySoundBrick");
    shot_sound.sound_name = Some("shot".into());
    let mut tick = brick("BroadcastBrick");
    tick.broadcast_message = Some("tick".into());
    let mut listener = script("BroadcastScript", vec![brick("NoteBrick")]);
    listener.broadcast_message = Some("tick".into());
    let mut condition = script("WhenConditionScript", vec![brick("NoteBrick")]);
    condition.condition = Some(Formula::from_expr_optimized(Expr::Number("1".into())));
    Project {
        name: "churn-benchmark".into(),
        language_version: 1.12,
        screen_width: 480,
        screen_height: 800,
        legacy_format: false,
        user_data: Default::default(),
        source_path: None,
        visual_collision_cache: Default::default(),
        scenes: vec![Scene {
            name: "Scene".into(),
            sprites: vec![Sprite {
                name: "actor".into(),
                looks: vec![LookData {
                    name: "square".into(),
                    file_name: String::new(),
                    width: Some(10),
                    height: Some(10),
                    collision_polygon: None,
                    collision_rectangles: None,
                }],
                sounds: vec![SoundData {
                    name: "shot".into(),
                    file_name: "shot.ogg".into(),
                    duration_seconds: Some(0.1),
                }],
                scripts: vec![
                    script(
                        "StartScript",
                        vec![
                            brick("ForeverBrick"),
                            brick("CloneBrick"),
                            tick,
                            brick("LoopEndlessBrick"),
                        ],
                    ),
                    script("WhenClonedScript", vec![shot_sound, brick("DeleteThisCloneBrick")]),
                    listener,
                    condition,
                ],
            }],
        }],
    }
}

#[test]
#[ignore]
fn mede_custo_de_churn_com_sons_e_eventos() {
    let project = project();
    for frames in [250, 500, 1_000, 2_000] {
        let mut times = Vec::new();
        let mut previous = Instant::now();
        let started = previous;
        let mut max_instances = 0_usize;
        let mut sounds = 0_usize;
        let report = StepRunner::seeded(42).run_observed(
            &project,
            None,
            10_000_000,
            frames,
            |execution| {
                sounds += execution.take_sound_events().len();
                let _ = execution.take_sound_stop_events();
                execution.clear_transient_history();
                let snapshot = execution.frame_snapshot();
                max_instances = max_instances.max(snapshot.instances.len());
                let now = Instant::now();
                times.push(now.duration_since(previous).as_secs_f64() * 1000.0);
                previous = now;
                true
            },
        );
        let first: Vec<f64> = times.iter().take(50).copied().collect();
        let last: Vec<f64> = times.iter().rev().take(50).copied().collect();
        let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len().max(1) as f64;
        println!(
            "frames={frames} total_ms={:.3} first50_ms={:.4} last50_ms={:.4} clones={} deleted={} instances_max={} instances_final={} sons={} passos={}",
            started.elapsed().as_secs_f64() * 1000.0,
            mean(&first),
            mean(&last),
            report.clones_created,
            report.clones_deleted,
            max_instances,
            report.states.len(),
            sounds,
            report.steps
        );
    }
}
