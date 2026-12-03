use std::path::PathBuf;
use std::time::Instant;

use catroid_project::{load_catrobat, StepRunner};

fn stats(label: &str, mut values: Vec<f64>) {
    if values.is_empty() {
        println!("{label}: sem amostras");
        return;
    }
    values.sort_by(f64::total_cmp);
    let percentile = |p: f64| values[((values.len() - 1) as f64 * p).round() as usize];
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let over_budget = values.iter().filter(|value| **value > 16.7).count();
    println!(
        "{label}: n={} mean={:.3}ms p50={:.3}ms p95={:.3}ms p99={:.3}ms max={:.3}ms >16.7ms={}",
        values.len(), mean, percentile(0.50), percentile(0.95), percentile(0.99),
        values[values.len() - 1], over_budget
    );
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let path = PathBuf::from(arguments.next().expect("caminho .catrobat"));
    let scene = arguments.next();
    let frames: usize = arguments.next().map(|value| value.parse().unwrap()).unwrap_or(2_000);
    let load_started = Instant::now();
    let project = load_catrobat(&path).expect("carregar MoonLight");
    println!("load: {:.3}ms; scenes={}", load_started.elapsed().as_secs_f64() * 1000.0,
        project.scenes.iter().map(|scene| scene.name.as_str()).collect::<Vec<_>>().join(", "));

    let mut scheduler_frames = Vec::with_capacity(frames);
    let mut snapshot_frames = Vec::with_capacity(frames);
    let mut previous_observer_exit: Option<Instant> = None;
    let mut maximum_instances = 0usize;
    let mut maximum_states = 0usize;
    let run_started = Instant::now();
    let report = StepRunner::seeded(42).run_observed(
        &project,
        scene.as_deref(),
        50_000_000,
        frames,
        |execution| {
            if let Some(previous) = previous_observer_exit {
                scheduler_frames.push(previous.elapsed().as_secs_f64() * 1000.0);
            }
            let snapshot_started = Instant::now();
            let snapshot = execution.visual_frame_snapshot();
            snapshot_frames.push(snapshot_started.elapsed().as_secs_f64() * 1000.0);
            maximum_instances = maximum_instances.max(snapshot.instances.len());
            maximum_states = maximum_states.max(snapshot.report.states.len());
            previous_observer_exit = Some(Instant::now());
            true
        },
    );
    println!("run_total_including_observer: {:.3}ms", run_started.elapsed().as_secs_f64() * 1000.0);
    stats("scheduler_between_observers", scheduler_frames);
    stats("visual_frame_snapshot", snapshot_frames);
    println!("maximum_instances={maximum_instances}; maximum_states={maximum_states}");
    println!(
        "report: frames={} steps={} bricks={} clones={} peak={} active={} errors={} unsupported={} scene={:?}",
        report.frames, report.steps, report.executed_bricks, report.clones_created,
        report.peak_clones, report.active_clones, report.errors.len(),
        report.unsupported_bricks.len(), report.current_scene
    );
    if !report.errors.is_empty() {
        println!("errors_sample={:?}", report.errors.iter().take(8).collect::<Vec<_>>());
    }
    if !report.unsupported_bricks.is_empty() {
        println!("unsupported_sample={:?}", report.unsupported_bricks.iter().take(8).collect::<Vec<_>>());
    }
}
