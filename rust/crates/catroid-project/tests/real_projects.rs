use std::path::PathBuf;

use catroid_core::Value;
use catroid_project::{load_catrobat, HeadlessRunner, StepRunner};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[test]
fn projeto_real_set_add_var_executa_nove_assercoes() {
    let project = load_catrobat(fixture("testSetAddVar.catrobat")).expect("carregar projeto real");
    assert_eq!(project.name, "testSetAddVar");
    assert_eq!(project.scenes.len(), 1);
    assert!(project.brick_count() >= 18);

    let report = HeadlessRunner::seeded(42).run(&project, None);
    assert_eq!(report.assertions.len(), 9, "relatório: {report:#?}");
    assert!(report.assertions.iter().all(|assertion| assertion.passed), "{report:#?}");
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(report.finished);
    assert!(report.succeeded());
    assert_eq!(report.global_variables.get("tesVar1"), Some(&Value::from(0.0)));
    assert_eq!(report.global_variables.get("testVar2"), Some(&Value::from(0.0)));
    assert_eq!(report.global_variables.get("testVarString"), Some(&Value::from("test")));
}

#[test]
fn all_bricks_eh_carregado_sem_descartar_elementos_desconhecidos() {
    let project = load_catrobat(fixture("All_Bricks.catrobat")).expect("carregar All_Bricks");
    assert_eq!(project.name, "All Bricks");
    assert!(project.sprite_count() > 0);
    assert!(project.script_count() > 0);
    assert!(project.legacy_format);
    assert_eq!(project.brick_count(), 47);
}

#[test]
fn decimal128_faz_o_projeto_real_de_ponto_flutuante_passar() {
    let project = load_catrobat(fixture("testFloatingPointArithmetic.catrobat"))
        .expect("carregar projeto de aritmética");
    let report = HeadlessRunner::seeded(42).run(&project, None);
    assert_eq!(report.assertions.len(), 4);
    assert!(report.assertions.iter().all(|assertion| assertion.passed), "{report:#?}");
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
    assert!(report.succeeded());
}

#[test]
fn step_runner_preserva_os_projetos_reais_com_sucesso() {
    for (fixture_name, expected_assertions) in [
        ("testSetAddVar.catrobat", 9),
        ("testFloatingPointArithmetic.catrobat", 4),
        ("testIfElse.catrobat", 6),
        ("testRepeat.catrobat", 1),
        ("testRepeatUntil.catrobat", 1),
        ("testWait.catrobat", 1),
    ] {
        let project = load_catrobat(fixture(fixture_name)).expect("carregar projeto real");
        let report = StepRunner::seeded(42).run(&project, None, 1_000, 1_000);
        assert_eq!(report.assertions.len(), expected_assertions, "{report:#?}");
        assert!(report.succeeded(), "{fixture_name}: {report:#?}");
        assert!(report.finished);
        assert_eq!(report.active_scripts, 0);
    }
}

#[test]
fn pong_starter_legado_vira_uma_cena_com_tres_sprites() {
    let project = load_catrobat(fixture("Pong_Starter.catrobat")).expect("carregar Pong legado");
    assert_eq!(project.name, "Pong Starter");
    assert!(project.legacy_format);
    assert_eq!(project.scenes.len(), 1);
    assert_eq!(project.sprite_count(), 3);
    assert!(project.script_count() >= 6);
    assert!(project.brick_count() > 20);
}

#[test]
fn pong_executa_looks_e_bordas_sem_erros_nem_bricks_ausentes() {
    let project = load_catrobat(fixture("Pong_Starter.catrobat")).expect("carregar Pong legado");
    let looks: Vec<_> = project
        .scenes
        .iter()
        .flat_map(|scene| &scene.sprites)
        .flat_map(|sprite| &sprite.looks)
        .collect();
    assert_eq!(looks.len(), 3);
    assert!(looks.iter().all(|look| look.width.unwrap_or(0) > 0));
    assert!(looks.iter().all(|look| look.height.unwrap_or(0) > 0));

    let report = StepRunner::seeded(42).run(&project, None, 100_000, 1_000);
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
    assert!(report.stopped_on_limit);
    assert_eq!(report.frames, 1_000);
    // O lote dentro dos loops executa mais bricks por frame, sem alterar o limite de 1.000 frames.
    assert_eq!(report.executed_bricks, 16_080, "{report:#?}");
    assert_eq!(report.steps, 16_082, "{report:#?}");
    assert!(report.bounce_events > 0, "{report:#?}");
    assert!(report.states.values().all(|state| state.look_index.is_some()));
    assert!(report.states.values().all(|state| {
        state.x.is_finite() && state.y.is_finite() && state.direction.is_finite()
    }));
}

#[test]
fn broadcast_real_dispara_receptor_e_termina_o_stage() {
    let project = load_catrobat(fixture("testBroadcastBrickStage.catrobat"))
        .expect("carregar projeto real de broadcast");
    assert_eq!(project.script_count(), 2);
    assert!(project.scenes[0].sprites[0].scripts.iter().any(|script| {
        script.kind == "BroadcastScript" && script.broadcast_message.as_deref() == Some("testBroadcast")
    }));

    let report = StepRunner::seeded(42).run(&project, None, 100, 100);
    assert!(report.succeeded(), "{report:#?}");
    assert_eq!(report.assertions.len(), 1);
    assert!(report.assertions[0].passed);
    assert_eq!(report.broadcasts_sent, 1);
    assert_eq!(report.event_scripts_started, 1);
    assert!(report.finished);
}

#[test]
fn formula_map_de_condicoes_reais_e_preservado() {
    let project = load_catrobat(fixture("testBroadcastSpeed.catrobat"))
        .expect("carregar projeto real com condições");
    let conditions: Vec<_> = project
        .scenes
        .iter()
        .flat_map(|scene| &scene.sprites)
        .flat_map(|sprite| &sprite.scripts)
        .filter(|script| script.kind == "WhenConditionScript")
        .collect();
    assert_eq!(conditions.len(), 2);
    assert!(conditions.iter().all(|script| script.condition.is_some()));
}

#[test]
fn broadcast_wait_real_espera_todos_os_receptores() {
    let project = load_catrobat(fixture("testMultipleBroadcastReceivers.catrobat"))
        .expect("carregar projeto real de broadcast e espera");
    let report = StepRunner::seeded(42).run(&project, None, 1_000, 1_000);
    assert!(report.succeeded(), "{report:#?}");
    assert_eq!(report.assertions.len(), 2);
    assert!(report.assertions.iter().all(|assertion| assertion.passed));
    // WaitUntil satisfeito continua no mesmo frame; não cobra mais um atraso artificial.
    assert_eq!(report.executed_bricks, 68);
    assert_eq!(report.steps, 100);
    assert_eq!(report.frames, 28);
    assert_eq!(report.broadcasts_sent, 2);
    assert_eq!(report.event_scripts_started, 6);
    assert!(report.finished);
}

#[test]
fn regressao_real_de_bounce_unico_e_sensor_legado_passa() {
    let project = load_catrobat(fixture("testIfOnEdgeBounceOnceRegression.catrobat"))
        .expect("carregar regression real de bounce");
    let report = StepRunner::seeded(42).run(&project, None, 100, 100);
    assert!(report.succeeded(), "{report:#?}");
    assert_eq!(report.assertions.len(), 1);
    assert!(report.assertions[0].passed);
    assert_eq!(report.bounce_events, 1);
    assert_eq!(report.event_scripts_started, 0);
    assert!(report.finished);
}

#[test]
fn clone_real_executa_when_cloned_uma_vez() {
    let project = load_catrobat(fixture("testWhenStartAsCloneSingle.catrobat"))
        .expect("carregar projeto real de WhenClonedScript");
    let report = StepRunner::seeded(42).run(&project, None, 100, 100);
    assert!(report.succeeded(), "{report:#?}");
    assert_eq!(report.assertions.len(), 1);
    assert!(report.assertions[0].passed);
    assert_eq!(report.clones_created, 1);
    assert_eq!(report.clone_scripts_started, 1);
    assert_eq!(report.active_clones, 1);
    assert_eq!(report.peak_clones, 1);
    assert!(report.states.contains_key("My actor or object-c1"));
}

#[test]
fn delete_clone_no_original_e_noop_e_clone_recebe_broadcast() {
    let project = load_catrobat(fixture("testDeleteCloneInParentSpriteDoesNothing.catrobat"))
        .expect("carregar projeto real de delete no original");
    let report = StepRunner::seeded(42).run(&project, None, 100, 100);
    assert!(report.succeeded(), "{report:#?}");
    assert_eq!(report.assertions.len(), 1);
    assert!(report.assertions[0].passed);
    assert_eq!(report.clones_created, 1);
    assert_eq!(report.clones_deleted, 0);
    assert_eq!(report.active_clones, 1);
    assert_eq!(report.event_scripts_started, 2);
    assert!(report.states.contains_key("My actor or object"));
    assert!(report.states.contains_key("My actor or object-c1"));
}

#[test]
fn colisao_aabb_cobre_outro_clone_e_borda_transparente() {
    let project = load_catrobat(fixture("testCloneTouchesOtherCloneOfSameObject.catrobat"))
        .expect("carregar projeto real de colisão AABB entre clones");
    let report = StepRunner::seeded(42).run(&project, None, 1_000, 1_000);
    assert!(report.succeeded(), "{report:#?}");
    assert_eq!(report.assertions.len(), 1, "{report:#?}");
    assert!(report.assertions[0].passed, "{report:#?}");
    assert!(report.collision_evaluations > 0, "{report:#?}");
    assert!(report.collision_hits > 0, "{report:#?}");
    assert_eq!(report.clones_created, 2, "{report:#?}");
    assert_eq!(report.active_clones, 2, "{report:#?}");
    assert_eq!(report.broadcasts_sent, 2, "{report:#?}");
    assert_eq!(report.event_scripts_started, 6, "{report:#?}");
    assert!(report.finished, "{report:#?}");
}

#[test]
fn pvz_menu_real_abre_fases_com_toques_por_coordenadas() {
    let path = std::env::var_os("CATROID_PVZ_PROJECT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat"));
    if !path.exists() {
        eprintln!("PVZ externo ausente; defina CATROID_PVZ_PROJECT para executar esta integração");
        return;
    }
    let project = load_catrobat(&path).expect("carregar PVZ externo");
    for (level, button, x, y, overlays) in [
        ("1-1", "button", -960.0, 255.0, 2),
        ("1-8", "button (9)", -306.0, 45.0, 1),
    ] {
        let report = StepRunner::seeded(42)
            .with_tap_at_position(20, -446.0, 124.0)
            .with_pointer_up(25)
            .with_tap_at_position(30, x, y)
            .run(&project, Some("menu"), 100_000, 1_000);
        assert_eq!(report.current_scene.as_deref(), Some(level), "{report:#?}");
        assert_eq!(report.scene_transitions, vec![level.to_owned()]);
        assert_eq!(report.pointer_taps, 2);
        assert_eq!(report.pointer_hits, 2);
        assert_eq!(
            report.pointer_targets,
            vec!["levels".to_owned(), button.to_owned()]
        );
        assert_eq!(report.pointer_position, None);
        assert!(report.errors.is_empty(), "{report:#?}");
        assert!(report.unsupported_bricks.is_empty(), "{report:#?}");
        assert!(report.stopped_on_limit);
        assert_eq!(report.text_overlays.len(), overlays);
        assert_eq!(report.sound_events.iter().filter(|event| event.wait_for_completion).count(), 1);
    }
}

#[test]
fn physics_real_gravity_and_velocity_execute_rapier() {
    let gravity_project = load_catrobat(fixture("testSetGravityForAllActorsAndObjects.catrobat"))
        .expect("carregar fixture real de gravidade");
    let report = StepRunner::seeded(42).run(&gravity_project, None, 10_000, 1_000);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert_eq!(report.assertions.len(), 4, "{report:#?}");
    assert!(report.assertions.iter().all(|assertion| assertion.passed));
    assert_eq!(report.physics_bodies, 3);
    assert!(report.physics_steps > 0);

    let velocity_project = load_catrobat(fixture("testXYVelocityWithGravity.catrobat"))
        .expect("carregar fixture real de velocidade");
    let report = StepRunner::seeded(42).run(&velocity_project, None, 10_000, 1_000);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert_eq!(report.assertions.len(), 1, "{report:#?}");
    assert!(report.assertions.iter().all(|assertion| assertion.passed));
    let state = report.states.get("coin-silver").unwrap();
    assert_eq!((state.x.round(), state.y.round()), (-6.0, 1.0), "{state:#?}");
    assert_eq!(report.physics_bodies, 1);
    assert!((report.physics_gravity.0 - 3.16).abs() < 1.0e-5);
    assert!((report.physics_gravity.1 + 3.0).abs() < 1.0e-5);
}

#[test]
fn physics_real_mass_and_stage_boundaries_fire_bounce_listeners() {
    let project = load_catrobat(fixture("testSetMassAndBounceOfObject.catrobat"))
        .expect("carregar fixture real de massa e borda");
    let runner = project.scenes[0]
        .sprites
        .iter()
        .find(|sprite| sprite.name == "Runner1")
        .unwrap();
    let polygon = runner.looks[0].collision_polygon.as_ref().unwrap();
    assert!(polygon.len() >= 3, "hull não carregado: {polygon:?}");
    let width = polygon.iter().map(|point| point.0).fold(f32::NEG_INFINITY, f32::max)
        - polygon.iter().map(|point| point.0).fold(f32::INFINITY, f32::min);
    let height = polygon.iter().map(|point| point.1).fold(f32::NEG_INFINITY, f32::max)
        - polygon.iter().map(|point| point.1).fold(f32::INFINITY, f32::min);
    assert!(width > 0.0 && width < 100.0, "largura alfa: {width}");
    assert!(height > 0.0 && height < 100.0, "altura alfa: {height}");
    let report = StepRunner::seeded(42).run(&project, None, 20_000, 2_000);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert_eq!(report.assertions.len(), 1, "{report:#?}");
    assert!(report.assertions.iter().all(|assertion| assertion.passed));
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
    assert_eq!(report.physics_bodies, 10);
    assert!(report.physics_steps > 0);
    assert!(report.bounce_events >= 3, "{report:#?}");
}

#[test]
fn physics_real_sprite_contacts_fire_targeted_and_generic_listeners() {
    let project = load_catrobat(fixture("testWhenYouBounceOff.catrobat"))
        .expect("carregar fixture real de contatos entre sprites");
    let report = StepRunner::seeded(42).run(&project, None, 20_000, 2_000);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert_eq!(report.assertions.len(), 7, "{report:#?}");
    assert!(report.assertions.iter().all(|assertion| assertion.passed));
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
    assert!(report.physics_sprite_contacts.len() >= 2, "{report:#?}");
    assert!(report.bounce_events >= 4, "{report:#?}");
    assert_eq!(report.global_variables.get("bounceOffNoPhysics"), Some(&Value::from(0.0)));
    assert_eq!(report.global_variables.get("noPhysicsBouncedOff"), Some(&Value::from(0.0)));
}

#[test]
fn physics_real_clone_contacts_cover_original_and_clone_targets() {
    let project = load_catrobat(fixture("testWhenYouBounceOffAClone.catrobat"))
        .expect("carregar fixture real de contatos com clones");
    let report = StepRunner::seeded(42).run(&project, None, 20_000, 2_000);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert_eq!(report.assertions.len(), 1, "{report:#?}");
    assert!(report.assertions[0].passed, "{report:#?}");
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
    assert_eq!(report.clones_created, 3, "{report:#?}");
    assert_eq!(report.active_clones, 3, "{report:#?}");
    assert!(!report.physics_sprite_contacts.is_empty(), "{report:#?}");
}

fn assert_physics_fixture_succeeds(name: &str) {
    let project = load_catrobat(fixture(name)).expect("carregar fixture físico real");
    let report = StepRunner::seeded(42).run(&project, None, 20_000, 2_000);
    assert!(report.succeeded(), "{name}: {report:#?}");
    assert!(report.finished, "{name}: {report:#?}");
    assert!(!report.assertions.is_empty(), "{name}: sem asserções");
    assert!(report.assertions.iter().all(|assertion| assertion.passed), "{name}: {report:#?}");
    assert!(report.unsupported_bricks.is_empty(), "{name}: {report:#?}");
}

#[test]
fn physics_real_glide_collision() {
    let project = load_catrobat(fixture("testCollisionWithGlideToBrick.catrobat")).unwrap();
    let during = StepRunner::seeded(42).run(&project, None, 20_000, 30);
    assert_eq!(during.states["collisionObject"].x, 0.0);
    assert_physics_fixture_succeeds("testCollisionWithGlideToBrick.catrobat");
}

#[test]
fn physics_real_glide_speed_range() {
    assert_physics_fixture_succeeds("testGlideToSpeedRangeAndDuration.catrobat");
}

#[test]
fn physics_real_glide_physical_bounce() {
    assert_physics_fixture_succeeds("testGlidingInPhysicalBouncingObject.catrobat");
}

#[test]
fn physics_real_glide_gravity() {
    assert_physics_fixture_succeeds("testGravityAndGliding.catrobat");
}

#[test]
fn physics_real_glide_synchronous() {
    assert_physics_fixture_succeeds("testSynchronousGlideToBricks.catrobat");
}

#[test]
fn physics_real_glide_velocity_sensor() {
    assert_physics_fixture_succeeds("testVelocityWhileGliding.catrobat");
}

#[test]
fn physics_real_glide_xy_velocity_without_type() {
    assert_physics_fixture_succeeds("testXYVelocity.catrobat");
}

#[test]
fn physics_real_touches_actor_with_rotation() {
    assert_physics_fixture_succeeds("testTouchesActorOrObjectWithRotation.catrobat");
}

#[test]
fn physics_real_rotation_styles_follow_bounce_script() {
    let project = load_catrobat(fixture("testRotationStyles.catrobat"))
        .expect("carregar fixture real de rotation styles físicos");
    let report = StepRunner::seeded(42).run(&project, None, 10_000, 1_000);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert!(report.assertions.len() >= 9, "{report:#?}");
    assert!(report.assertions.iter().all(|assertion| assertion.passed), "{report:#?}");
    assert!(report.unsupported_bricks.is_empty(), "{report:#?}");
    assert_eq!(report.physics_bodies, 2);
    assert!(report.physics_steps > 0);
    assert_eq!(report.global_variables.get("bounces dont rotate"), Some(&Value::from(5.0)));
    assert_eq!(report.states["ObjektLeftRightRotation"].rotation_style, 0);
    assert_eq!(report.states["ObjektDontRotateAndAllAround"].rotation_style, 1);
}

#[test]
fn physics_real_direction_follows_velocity_and_rotation_styles() {
    for name in [
        "testPhysicalDirectionWithRotation.catrobat",
        "testPhysicalDirectionNoRotation.catrobat",
        "testPhysicalDirectionLeftRightRotation.catrobat",
    ] {
        let project = load_catrobat(fixture(name)).expect("carregar fixture real de PhysicsLook");
        let report = StepRunner::seeded(42).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{name}: {report:#?}");
        assert!(report.finished, "{name}: {report:#?}");
        assert_eq!(report.assertions.len(), 2, "{name}: {report:#?}");
        assert!(report.assertions.iter().all(|assertion| assertion.passed), "{name}: {report:#?}");
    }
}

#[test]
fn rotation_styles_reais_separam_motion_e_look_direction() {
    for (name, motion, look, style) in [
        ("testDirectionLeftRightRotation.catrobat", -45.0, -90.0, 0),
        ("testDirectionNoRotation.catrobat", 45.0, 90.0, 2),
        ("testDirectionWithRotation.catrobat", 45.0, 45.0, 1),
    ] {
        let project = load_catrobat(fixture(name)).expect("carregar fixture real de rotation style");
        let report = StepRunner::seeded(42).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{name}: {report:#?}");
        assert!(report.finished, "{name}: {report:#?}");
        assert_eq!(report.assertions.len(), 2, "{name}: {report:#?}");
        assert!(report.assertions.iter().all(|assertion| assertion.passed), "{name}: {report:#?}");
        let state = report.states.get("Racoon-2").unwrap();
        assert_eq!(state.direction, motion, "{name}");
        assert_eq!(state.look_direction(), look, "{name}");
        assert_eq!(state.rotation_style, style, "{name}");
    }
}

#[test]
fn point_in_direction_real_valida_graus_absolutos() {
    let project = load_catrobat(fixture("testPointInDirectionDegrees.catrobat"))
        .expect("carregar fixture real de PointInDirection");
    let report = StepRunner::seeded(42).run(&project, None, 100, 100);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert_eq!(report.assertions.len(), 2, "{report:#?}");
    assert!(report.assertions.iter().all(|assertion| assertion.passed));
    assert_eq!(report.states.get("asteroid").unwrap().direction, 45.0);
}

#[test]
fn user_defined_brick_real_recebe_inputs_e_soma_todas_as_chamadas() {
    let project = load_catrobat(fixture("testInputValuesInUserDefinedBricks.catrobat"))
        .expect("carregar fixture real de Meus Blocos");
    let report = StepRunner::seeded(42).run(&project, None, 100_000, 1_000);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert_eq!(report.assertions.len(), 1, "{report:#?}");
    assert!(report.assertions[0].passed, "{report:#?}");
    assert_eq!(report.global_variables.get("counter"), Some(&Value::from(6.0)));
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
}

#[test]
fn project_defined_brick_real_compartilha_corpo_entre_dois_sprites() {
    let project = load_catrobat(fixture("testProjectDefinedBrick.catrobat"))
        .expect("carregar fixture de bloco global");
    assert_eq!(project.scenes[0].sprites.len(), 2);
    for sprite in &project.scenes[0].sprites {
        assert!(sprite.scripts.iter().any(|script| {
            script.kind == "UserDefinedScript"
                && script.user_defined_brick_id.as_deref()
                    == Some("9b79bf28-f063-417f-84b9-b8bb0f3b9b50")
        }), "{} não recebeu o corpo global", sprite.name);
    }
    let report = StepRunner::seeded(42).run(&project, None, 100_000, 1_000);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert_eq!(report.assertions.len(), 1, "{report:#?}");
    assert!(report.assertions[0].passed, "{report:#?}");
    assert_eq!(report.global_variables.get("counter"), Some(&Value::from(12.0)));
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
}

#[test]
fn user_defined_brick_real_recursao_passa() {
    let project = load_catrobat(fixture("testUserDefinedBrick.catrobat"))
        .expect("carregar fixture recursivo de Meus Blocos");
    let report = StepRunner::seeded(42).run(&project, None, 100_000, 2_000);
    assert!(report.succeeded(), "{report:#?}");
    assert!(report.finished, "{report:#?}");
    assert!(!report.assertions.is_empty(), "sem asserções");
    assert!(report.assertions.iter().all(|assertion| assertion.passed), "{report:#?}");
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
}

#[test]
fn fast_user_defined_brick_real_remove_o_atraso_do_loop() {
    let project = load_catrobat(fixture("testFastUserDefinedBrick.catrobat"))
        .expect("carregar calibração real de Meus Blocos");
    // Este projeto é uma calibração contínua, sem assertions nem FinishStage.
    let report = StepRunner::seeded(42).run(&project, None, 100_000, 2_000);
    let fast = match report.global_variables.get("fast counter 1") {
        Some(Value::Number(value)) => *value,
        other => panic!("fast counter 1 ausente: {other:?}"),
    };
    let slow = match report.global_variables.get("slow counter 1") {
        Some(Value::Number(value)) => *value,
        other => panic!("slow counter 1 ausente: {other:?}"),
    };
    assert!(fast > slow, "fast={fast}, slow={slow}; {report:#?}");
    assert!(report.stopped_on_limit, "{report:#?}");
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
}

#[test]
fn fixtures_reais_de_mutacao_de_listas_passam_com_assercoes_internas() {
    for (name, expected_assertions) in [
        ("testInsertIntoList.catrobat", 28),
        ("testDeleteItemOfUserList.catrobat", 9),
        ("testReplaceItemInList.catrobat", 1),
        ("testDeleteAllElementsFromList.catrobat", 2),
    ] {
        let project = load_catrobat(fixture(name)).expect("carregar fixture real de listas");
        let report = StepRunner::seeded(42).run(&project, None, 100_000, 1_000);
        assert!(report.succeeded(), "{name}: {report:#?}");
        assert!(report.finished, "{name}: {report:#?}");
        assert_eq!(report.assertions.len(), expected_assertions, "{name}: {report:#?}");
        assert!(report.assertions.iter().all(|assertion| assertion.passed), "{name}: {report:#?}");
        assert!(report.errors.is_empty(), "{name}: {report:#?}");
        assert!(report.unsupported_bricks.is_empty(), "{name}: {report:#?}");
    }
}

#[test]
fn pvz_real_arrasta_carta_e_planta_no_gramado() {
    let path = std::env::var_os("CATROID_PVZ_PROJECT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:/Users/Gilvania/Downloads/pvz picnic demo.catrobat"));
    if !path.exists() {
        eprintln!("PVZ externo ausente; defina CATROID_PVZ_PROJECT para executar esta integração");
        return;
    }
    let project = load_catrobat(&path).expect("carregar PVZ externo");
    let scene = project.scenes.iter().find(|scene| scene.name == "1-1").unwrap();
    let seed = scene.sprites.iter().find(|sprite| sprite.name == "seed").unwrap();
    let targets: Vec<_> = seed
        .scripts
        .iter()
        .flat_map(|script| &script.bricks)
        .filter(|brick| brick.kind == "CloneBrick")
        .map(|brick| brick.clone_target.clone())
        .collect();
    println!("clone targets da semente: {targets:?}");
    assert_eq!(targets, vec![Some("placing_plant".to_owned())]);
    let report = StepRunner::seeded(42)
        .with_pointer_down_at(90, 0, -940.0, 238.0)
        .with_pointer_move_at(95, 0, 0.0, 0.0)
        .with_pointer_up_at(100, 0)
        .run(&project, Some("1-1"), 200_000, 120);
    println!(
        "plant clones: {:?}",
        report
            .states
            .keys()
            .filter(|name| name.starts_with("plant_"))
            .collect::<Vec<_>>()
    );
    println!("seed locals: {:?}", report.sprite_variables.get("seed"));
    println!("plant global: {:?}", report.global_variables.get("plant"));
    assert!(report.errors.is_empty(), "{report:#?}");
    assert!(report.unsupported_bricks.is_empty(), "{report:#?}");
    assert!(
        report.states.keys().any(|name| name.starts_with("plant_01-c")),
        "nenhuma planta criada: {report:#?}"
    );
}

#[test]
fn spinyard_survival_nao_repente_erro_de_variavel_nem_background_pendente() {
    let path = std::env::var_os("CATROID_SPINYARD_PROJECT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from("C:/Users/Gilvania/Downloads/Spinyard/Project_ Double 2.5.catrobat")
        });
    if !path.exists() {
        eprintln!("Spinyard externo ausente; defina CATROID_SPINYARD_PROJECT para esta integração");
        return;
    }
    let project = load_catrobat(&path).expect("carregar Spinyard externo");
    let report = StepRunner::seeded(42).run(&project, Some("Survival"), 100_000, 240);
    assert_eq!(report.current_scene.as_deref(), Some("Survival"));
    assert_eq!(report.frames, 240);
    assert!(report.errors.is_empty(), "{:#?}", report.errors);
    assert!(report.unsupported_bricks.is_empty(), "{:#?}", report.unsupported_bricks);
    // Controlando pode ser criado quando os scripts avançam; o que não pode
    // acontecer é erro de variável ausente durante a avaliação.
    let scenario = report
        .global_variables
        .get("Cenário")
        .and_then(|value| match value {
            Value::Number(number) => Some(*number as i32),
            _ => None,
        })
        .expect("Cenário não inicializado");
    assert!(scenario >= 1);
    assert_eq!(
        report.states["Fundo"].look_index,
        Some((scenario - 1) as usize)
    );
}

#[test]
fn duststorm_real_pausa_e_retoma_capitulo_por_backup() {
    let path = std::env::var_os("CATROID_DUSTSTORM_PROJECT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from("C:/Users/Gilvania/Downloads/Duststorm v1.1.9_build3 (cap2test).newtrobat (1).zip")
        });
    if !path.exists() {
        eprintln!(
            "Duststorm externo ausente; defina CATROID_DUSTSTORM_PROJECT para executar esta integração"
        );
        return;
    }
    let project = load_catrobat(&path).expect("carregar Duststorm externo");
    assert!(project.user_data.global_variables.contains("Tem agua"));
    let report = StepRunner::new()
        .with_tap_at_position(10, 0.0, 292.0)
        .with_pointer_up(12)
        .with_tap_at(20, "botoes (1)")
        .run(&project, Some("Capítulo 1-1"), 100_000, 30);
    assert_eq!(report.current_scene.as_deref(), Some("Capítulo 1-1"), "{report:#?}");
    assert_eq!(
        report.scene_transitions,
        vec!["pause".to_owned(), "Capítulo 1-1".to_owned()]
    );
    assert_eq!(report.scene_starts, 1);
    assert_eq!(report.scene_resumes, 1);
    assert_eq!(report.tap_events, 1);
    assert_eq!(report.pointer_taps, 1);
    assert_eq!(report.pointer_position, None);
    assert_eq!(report.global_variables.get("MapaAtual"), Some(&Value::from(0.5)));
    assert_eq!(report.frames, 30);
    assert!(report.stopped_on_limit);
    assert!(!report.errors.iter().any(|error| error.contains("MULTI_FINGER")), "{report:#?}");
    assert!(!report.errors.iter().any(|error| error.contains("Tem agua")), "{report:#?}");
    assert!(!report
        .unsupported_bricks
        .iter()
        .any(|brick| brick.ends_with("SceneStartBrick") || brick.ends_with("SceneTransitionBrick")));
}

#[test]
fn projetos_reais_de_clones_com_alvo_e_listeners_passam() {
    for (name, clone_scripts, deleted, active, events) in [
        ("testCloneBroadcastListenerSameSprite.catrobat", 0, 0, 1, 2),
        ("testCloneSameLookAsClonerRegression.catrobat", 1, 0, 1, 0),
        ("testCloneBroadcastListenerOtherSprite.catrobat", 0, 0, 1, 2),
    ] {
        let project = load_catrobat(fixture(name)).expect("carregar projeto real de clone");
        let report = StepRunner::seeded(42).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{name}: {report:#?}");
        assert_eq!(report.assertions.len(), 1, "{name}: {report:#?}");
        assert!(report.assertions[0].passed, "{name}: {report:#?}");
        assert_eq!(report.clones_created, 1, "{name}: {report:#?}");
        assert_eq!(report.clone_scripts_started, clone_scripts, "{name}: {report:#?}");
        assert_eq!(report.clones_deleted, deleted, "{name}: {report:#?}");
        assert_eq!(report.active_clones, active, "{name}: {report:#?}");
        assert_eq!(report.peak_clones, 1, "{name}: {report:#?}");
        assert_eq!(report.event_scripts_started, events, "{name}: {report:#?}");
        assert!(report.finished, "{name}: {report:#?}");
    }
}
