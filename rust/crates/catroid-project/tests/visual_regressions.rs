use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use catroid_project::{load_catrobat, FrameSnapshot, StepRunner};

fn external_path(variable: &str, default: &str) -> Option<PathBuf> {
    let path = std::env::var_os(variable)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(default));
    path.exists().then_some(path)
}

fn drawable(snapshot: &FrameSnapshot, name: &str) -> bool {
    let active = snapshot
        .instances
        .iter()
        .find(|instance| instance.name == name)
        .is_some_and(|instance| instance.active);
    active
        && snapshot.report.states.get(name).is_some_and(|state| {
            state.visible
                && state.look_visible
                && state.transparency < 100.0
                && state.size > 0.0
                && state.look_index.is_some()
        })
}

#[test]
fn spinyard_objetos_estaveis_nao_piscam_por_um_frame() {
    let Some(path) = external_path(
        "CATROID_SPINYARD_PROJECT",
        "C:/Users/Gilvania/Downloads/Spinyard/Project_ Double 2.5.catrobat",
    ) else {
        eprintln!("Spinyard externo ausente; defina CATROID_SPINYARD_PROJECT");
        return;
    };
    let project = load_catrobat(&path).expect("carregar Spinyard externo");
    let watched = [
        "Fundo", "Player", "Controle", "Ataque", "Trocar", "Vida", "Moedas", "Icons",
    ];
    let mut samples: Vec<BTreeMap<&str, bool>> = Vec::new();
    let report = StepRunner::seeded(42).run_observed(
        &project,
        Some("Survival"),
        100_000,
        300,
        |execution| {
            let snapshot = execution.frame_snapshot();
            if samples.len() < 2 {
                println!(
                    "snapshot inicial frame={} Fundo={:?} Fade={:?}",
                    snapshot.report.frames,
                    snapshot.report.states.get("Fundo"),
                    snapshot.report.states.get("Fade")
                );
            }
            samples.push(
                watched
                    .into_iter()
                    .map(|name| (name, drawable(&snapshot, name)))
                    .collect(),
            );
            true
        },
    );
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
    let mut blinks = BTreeSet::new();
    for name in watched {
        let changes: Vec<_> = samples
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| pair[0][name] != pair[1][name])
            .map(|(index, _)| index + 1)
            .collect();
        println!("{name}: mudanças de visibilidade={changes:?}");
        for (index, window) in samples.windows(3).enumerate() {
            if window[0][name] != window[1][name] && window[0][name] == window[2][name] {
                blinks.insert((name, index + 1));
            }
        }
    }
    assert!(blinks.is_empty(), "piscadas de um frame: {blinks:?}");
}

#[test]
fn spinyard_fade_completa_cinquenta_passos_no_tempo_esperado() {
    let Some(path) = external_path(
        "CATROID_SPINYARD_PROJECT",
        "C:/Users/Gilvania/Downloads/Spinyard/Project_ Double 2.5.catrobat",
    ) else {
        eprintln!("Spinyard externo ausente; defina CATROID_SPINYARD_PROJECT");
        return;
    };
    let project = load_catrobat(&path).expect("carregar Spinyard externo");
    println!("bricks com física no projeto: {:?}", project.scenes.iter().flat_map(|scene| &scene.sprites).flat_map(|sprite| &sprite.scripts).flat_map(|script| &script.bricks).filter(|brick| brick.kind.contains("Physics") || brick.kind.contains("Velocity") || brick.kind.contains("Gravity")).map(|brick| brick.kind.as_str()).collect::<Vec<_>>());
    let mut milestones = Vec::new();
    let mut transitions = Vec::new();
    let report = StepRunner::seeded(42).run_observed(
        &project,
        Some("Survival"),
        100_000,
        240,
        |execution| {
            let snapshot = execution.frame_snapshot();
            let fade = &snapshot.report.states["Fade"];
            if transitions.last().is_none_or(|(_, transparency)| *transparency != fade.transparency) {
                transitions.push((snapshot.report.frames, fade.transparency));
            }
            if milestones.last().is_none_or(|(_, transparency)| *transparency != fade.transparency)
                && (fade.transparency == 0.0 || fade.transparency >= 98.0)
            {
                milestones.push((snapshot.report.frames, fade.transparency));
            }
            true
        },
    );
    println!("milestones do Fade: {milestones:?}; frames={}", report.frames);
    println!(
        "transições iniciais={:?}; finais={:?}",
        &transitions[..transitions.len().min(24)],
        &transitions[transitions.len().saturating_sub(24)..]
    );
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(milestones.iter().any(|(_, transparency)| *transparency >= 98.0));
    assert!(
        milestones.last().is_some_and(|(frame, transparency)| {
            *frame <= 175 && *transparency == 100.0
        }),
        "fade excedeu o tempo esperado: {milestones:?}"
    );
}

#[test]
fn pvz_fumaca_permanece_acima_dos_zumbis_clonados() {
    let Some(path) = external_path(
        "CATROID_PVZ_PROJECT",
        "C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat",
    ) else {
        eprintln!("PVZ externo ausente; defina CATROID_PVZ_PROJECT");
        return;
    };
    let project = load_catrobat(&path).expect("carregar PVZ externo");
    let mut zombie_frames = 0_usize;
    let mut violations = BTreeSet::new();
    let report = StepRunner::seeded(42).run_observed(
        &project,
        Some("1-8"),
        500_000,
        1_800,
        |execution| {
            let snapshot = execution.frame_snapshot();
            let Some(fog_z) = snapshot.report.states.get("fog").map(|state| state.z_index) else {
                return true;
            };
            let mut found = false;
            for instance in &snapshot.instances {
                if !instance.active || !instance.name.starts_with("zomb_hitbix-c") {
                    continue;
                }
                found = true;
                if let Some(state) = snapshot.report.states.get(&instance.name) {
                    if state.z_index >= fog_z {
                        violations.insert((snapshot.report.frames, instance.name.clone(), state.z_index, fog_z));
                    }
                }
            }
            if found {
                zombie_frames += 1;
            }
            true
        },
    );
    println!("frames com zumbis clonados: {zombie_frames}; violações: {violations:?}");
    assert!(zombie_frames > 0, "nenhum zumbi clonado apareceu: {report:#?}");
    assert!(violations.is_empty(), "zumbi acima da fumaça: {violations:?}");
}
