use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use catroid_core::{equals_catrobat, EvaluationContext, Expr, Formula, Function, Value};

use crate::physics::PhysicsWorld;
use crate::runtime::RuntimeScene;
use crate::{PhysicsObjectType, Project, Scene, VariableBinding, VariableScope};

#[derive(Debug, Clone)]
pub struct VisualInstance {
    pub name: String,
    pub definition_index: usize,
    pub active: bool,
}

#[derive(Debug, Clone)]
pub struct FrameSnapshot {
    pub scene_name: Option<String>,
    pub instances: Vec<VisualInstance>,
    pub report: RunReport,
}

#[derive(Debug, Clone, Default)]
pub struct EditorUserDataSnapshot {
    pub global_variables: BTreeMap<String, Value>,
    pub global_lists: BTreeMap<String, Vec<Value>>,
    pub global_dictionaries: BTreeMap<String, BTreeMap<String, Value>>,
    pub scene_variables: BTreeMap<String, BTreeMap<String, BTreeMap<String, Value>>>,
    pub scene_lists: BTreeMap<String, BTreeMap<String, BTreeMap<String, Vec<Value>>>>,
    pub scene_dictionaries: BTreeMap<String, BTreeMap<String, BTreeMap<String, BTreeMap<String, Value>>>>,
}

#[derive(Debug, Clone)]
pub struct HeadlessRunner {
    seed: u64,
}

impl HeadlessRunner {
    pub fn new() -> Self {
        Self {
            seed: 0x43_41_54_52_4f_49_44,
        }
    }

    pub fn seeded(seed: u64) -> Self {
        Self { seed }
    }

    pub fn run(&self, project: &Project, scene_name: Option<&str>) -> RunReport {
        let scene = match scene_name {
            Some(name) => project.scenes.iter().find(|scene| scene.name == name),
            None => project.scenes.first(),
        }
        .cloned();
        let mut execution = Execution::new(project, scene, self.seed);
        execution.run();
        execution.report
    }
}

impl Default for HeadlessRunner {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpriteState {
    pub x: f64,
    pub y: f64,
    pub direction: f64,
    /// Look.ROTATION_STYLE_*: 0=left-right, 1=all-around, 2=none.
    pub rotation_style: i32,
    pub physics_type: PhysicsObjectType,
    pub size: f64,
    pub transparency: f64,
    pub brightness: f64,
    /// Matiz na escala 0–200 de Look, não uma cor RGB renderizada.
    pub color: f64,
    /// Actor.isVisible: controlado pelo alpha/transparência.
    pub visible: bool,
    /// Look.isLookVisible: controlado por ShowBrick/HideBrick.
    pub look_visible: bool,
    pub look_index: Option<usize>,
    /// 0=background; sprites reais começam em 3 após duas camadas virtuais.
    pub z_index: i32,
}

impl SpriteState {
    pub fn look_direction(&self) -> f64 {
        match self.rotation_style {
            0 => {
                if self.direction < 0.0 { -90.0 } else { 90.0 }
            }
            1 => self.direction,
            2 => 90.0,
            _ => 0.0,
        }
    }

    pub fn stage_rotation(&self) -> f64 {
        if self.rotation_style == 1 {
            90.0 - self.direction
        } else {
            0.0
        }
    }
}

impl Default for SpriteState {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            direction: 90.0,
            rotation_style: 1,
            physics_type: PhysicsObjectType::None,
            size: 100.0,
            transparency: 0.0,
            brightness: 100.0,
            color: 0.0,
            visible: true,
            look_visible: true,
            look_index: None,
            z_index: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AssertionResult {
    pub sprite: String,
    pub actual: Value,
    pub expected: Value,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextOverlayState {
    pub sprite: String,
    pub variable: VariableBinding,
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub relative_size: f64,
    pub color: Option<String>,
    pub alignment: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoundEvent {
    pub sprite: String,
    pub sound: String,
    pub file_name: String,
    pub duration_seconds: Option<f64>,
    pub wait_for_completion: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundStopEvent {
    pub sprite: String,
    pub sound: String,
    pub file_name: String,
}

#[derive(Debug, Clone, Default)]
pub struct RunReport {
    pub assertions: Vec<AssertionResult>,
    pub states: BTreeMap<String, SpriteState>,
    pub global_variables: BTreeMap<String, Value>,
    pub global_lists: BTreeMap<String, Vec<Value>>,
    pub global_dictionaries: BTreeMap<String, BTreeMap<String, Value>>,
    pub sprite_variables: BTreeMap<String, BTreeMap<String, Value>>,
    pub sprite_lists: BTreeMap<String, BTreeMap<String, Vec<Value>>>,
    pub text_overlays: Vec<TextOverlayState>,
    pub sound_events: Vec<SoundEvent>,
    pub sound_stop_events: Vec<SoundStopEvent>,
    pub physics_bodies: usize,
    pub physics_steps: u64,
    pub physics_gravity: (f64, f64),
    pub physics_velocities: BTreeMap<String, (f64, f64)>,
    pub physics_contacts: Vec<crate::physics::PhysicsContactEvent>,
    pub physics_sprite_contacts: Vec<crate::physics::SpriteContactEvent>,
    pub unsupported_bricks: Vec<String>,
    pub errors: Vec<String>,
    pub executed_bricks: usize,
    pub steps: usize,
    pub frames: usize,
    pub active_scripts: usize,
    pub stopped_on_limit: bool,
    pub bounce_events: usize,
    pub collision_evaluations: usize,
    pub collision_hits: usize,
    pub broadcasts_sent: usize,
    pub event_scripts_started: usize,
    pub condition_evaluations: usize,
    pub clones_created: usize,
    pub clone_scripts_started: usize,
    pub clones_deleted: usize,
    pub active_clones: usize,
    pub peak_clones: usize,
    pub tap_events: usize,
    pub pointer_taps: usize,
    pub pointer_hits: usize,
    pub pointer_targets: Vec<String>,
    pub pointer_position: Option<(f64, f64)>,
    pub current_touches: usize,
    pub last_touch_index: usize,
    pub current_scene: Option<String>,
    pub scene_transitions: Vec<String>,
    pub scene_starts: usize,
    pub scene_resumes: usize,
    pub finished: bool,
}

impl RunReport {
    pub fn succeeded(&self) -> bool {
        self.errors.is_empty()
            && self.unsupported_bricks.is_empty()
            && !self.stopped_on_limit
            && self.assertions.iter().all(|assertion| assertion.passed)
    }
}

pub(crate) type SharedLists = BTreeMap<String, Rc<Vec<Value>>>;
pub(crate) type LocalLists = BTreeMap<String, SharedLists>;
pub(crate) type SharedDictionaries = BTreeMap<String, Rc<BTreeMap<String, Value>>>;
pub(crate) type LocalDictionaries = BTreeMap<String, SharedDictionaries>;

pub(crate) struct SceneExecutionSnapshot {
    pub(crate) scene: Option<RuntimeScene>,
    pub(crate) states: BTreeMap<String, SpriteState>,
    pub(crate) physics_body_types: BTreeMap<String, PhysicsObjectType>,
    pub(crate) physics_velocities: BTreeMap<String, (f64, f64, f64)>,
    pub(crate) physics_materials: BTreeMap<String, (f64, f64, f64)>,
    pub(crate) physics_joints: Vec<crate::physics::JointDefinition>,
    pub(crate) physics_glides: BTreeMap<String, crate::physics::GlideBackup>,
    pub(crate) physics_hangups: BTreeMap<String, crate::physics::GlideBackup>,
    pub(crate) glide_velocities: BTreeMap<String, (f64, f64)>,
    pub(crate) moved_by_steps: BTreeSet<String>,
    pub(crate) physics_gravity: (f64, f64),
    pub(crate) locals: BTreeMap<String, BTreeMap<String, Value>>,
    pub(crate) local_lists: LocalLists,
    pub(crate) local_dictionaries: LocalDictionaries,
    pub(crate) pending_events: Vec<crate::events::RuntimeEvent>,
    pub(crate) broadcast_waiters: BTreeMap<u64, usize>,
    pub(crate) dirty_variables: BTreeSet<String>,
    pub(crate) dirty_lists: BTreeSet<String>,
    pub(crate) active_tasks: BTreeSet<usize>,
    pub(crate) text_overlays: BTreeMap<(String, String), TextOverlayState>,
    pub(crate) finished: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CollisionCacheKey {
    scene_revision: u64,
    look_index: usize,
    x: u64,
    y: u64,
    direction: u64,
    size: u64,
    rotation_style: i32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TouchPoint {
    x: f64,
    y: f64,
    active: bool,
}

pub struct Execution {
    project: Project,
    pub(crate) scene: Option<RuntimeScene>,
    pub(crate) physics: PhysicsWorld,
    pub(crate) physics_temporal_scheduling: bool,
    context: EvaluationContext,
    pub(crate) globals: BTreeMap<String, Value>,
    pub(crate) global_lists: SharedLists,
    pub(crate) global_dictionaries: SharedDictionaries,
    pub(crate) locals: BTreeMap<String, BTreeMap<String, Value>>,
    pub(crate) local_lists: LocalLists,
    pub(crate) local_dictionaries: LocalDictionaries,
    pub(crate) injected_sensors: BTreeMap<String, Value>,
    pub(crate) active_user_defined_inputs: Option<Rc<BTreeMap<String, Value>>>,
    pub(crate) glide_velocities: BTreeMap<String, (f64, f64)>,
    pub(crate) moved_by_steps: BTreeSet<String>,
    pub(crate) touch_positions: Vec<TouchPoint>,
    pub(crate) active_pointers: BTreeMap<u32, usize>,
    pub(crate) input_revision: u64,
    pub(crate) elapsed_seconds: f64,
    pub(crate) timer_reset_seconds: f64,
    pub(crate) pending_events: Vec<crate::events::RuntimeEvent>,
    pub(crate) pending_input_events: Vec<crate::events::RuntimeEvent>,
    pub(crate) scheduled_input_events: BTreeMap<usize, Vec<crate::events::RuntimeEvent>>,
    pub(crate) next_broadcast_id: u64,
    pub(crate) broadcast_waiters: BTreeMap<u64, usize>,
    pub(crate) dirty_variables: BTreeSet<String>,
    pub(crate) dirty_lists: BTreeSet<String>,
    pub(crate) active_tasks: BTreeSet<usize>,
    scene_local_backups: BTreeMap<
        String,
        (
            BTreeMap<String, BTreeMap<String, Value>>,
            LocalLists,
            LocalDictionaries,
        ),
    >,
    text_overlays: BTreeMap<(String, String), TextOverlayState>,
    collision_polygon_cache: HashMap<
        usize,
        (CollisionCacheKey, Rc<Vec<crate::geometry::CollisionPolygon>>),
    >,
    collision_scene_revision: u64,
    pub(crate) report: RunReport,
}

impl Execution {
    pub(crate) fn new(project: &Project, scene: Option<Scene>, seed: u64) -> Self {
        let project = project.clone();
        let scene_name = scene
            .as_ref()
            .map(|scene| scene.name.clone())
            .or_else(|| project.scenes.first().map(|scene| scene.name.clone()));
        let scene = match &scene_name {
            Some(name) => project.scenes.iter().find(|scene| &scene.name == name).cloned(),
            None => project.scenes.first().cloned(),
        };
        let current_scene = scene.as_ref().map(|scene| scene.name.clone());
        let (screen_width, screen_height) = (project.screen_width, project.screen_height);
        let mut execution = Self {
            project,
            scene: scene.map(RuntimeScene::new),
            physics: PhysicsWorld::new(),
            physics_temporal_scheduling: false,
            context: EvaluationContext::catrobat_seeded(seed),
            globals: BTreeMap::new(),
            global_lists: BTreeMap::new(),
            global_dictionaries: BTreeMap::new(),
            locals: BTreeMap::new(),
            local_lists: BTreeMap::new(),
            local_dictionaries: BTreeMap::new(),
            injected_sensors: BTreeMap::new(),
            active_user_defined_inputs: None,
            glide_velocities: BTreeMap::new(),
            moved_by_steps: BTreeSet::new(),
            touch_positions: Vec::new(),
            active_pointers: BTreeMap::new(),
            input_revision: 0,
            elapsed_seconds: 0.0,
            timer_reset_seconds: 0.0,
            pending_events: Vec::new(),
            pending_input_events: Vec::new(),
            scheduled_input_events: BTreeMap::new(),
            next_broadcast_id: 1,
            broadcast_waiters: BTreeMap::new(),
            dirty_variables: BTreeSet::new(),
            dirty_lists: BTreeSet::new(),
            active_tasks: BTreeSet::new(),
            scene_local_backups: BTreeMap::new(),
            text_overlays: BTreeMap::new(),
            collision_polygon_cache: HashMap::new(),
            collision_scene_revision: 0,
            report: RunReport {
                current_scene,
                ..RunReport::default()
            },
        };
        execution
            .physics
            .set_stage_size(screen_width as f64, screen_height as f64);
        execution.initialize_data();
        execution.sync_physics_report();
        execution
    }

    fn initialize_data(&mut self) {
        for name in &self.project.user_data.global_variables {
            self.globals.entry(name.clone()).or_insert(Value::Number(0.0));
        }
        for name in &self.project.user_data.global_lists {
            self.global_lists.entry(name.clone()).or_default();
        }
        for name in &self.project.user_data.global_dictionaries {
            self.global_dictionaries.entry(name.clone()).or_default();
        }
        for scene in &self.project.scenes {
            for sprite in &scene.sprites {
                for script in &sprite.scripts {
                    for brick in &script.bricks {
                        if let Some(variable) = &brick.variable {
                            if variable.scope == VariableScope::Global {
                                initialize_variable(
                                    &mut self.globals,
                                    &mut self.locals,
                                    &sprite.name,
                                    variable,
                                );
                            }
                        }
                        if let Some(list) = &brick.list {
                            if list.scope == VariableScope::Global {
                                initialize_list(
                                    &mut self.global_lists,
                                    &mut self.local_lists,
                                    &sprite.name,
                                    list,
                                );
                            }
                        }
                        if let Some(dictionary) = &brick.dictionary {
                            if dictionary.scope == VariableScope::Global {
                                initialize_dictionary(
                                    &mut self.global_dictionaries,
                                    &mut self.local_dictionaries,
                                    &sprite.name,
                                    dictionary,
                                );
                            }
                        }
                        for list in brick.list_bindings.values() {
                            if list.scope == VariableScope::Global {
                                initialize_list(
                                    &mut self.global_lists,
                                    &mut self.local_lists,
                                    &sprite.name,
                                    list,
                                );
                            }
                        }
                    }
                }
            }
        }
        if let Some(scene) = self.scene.clone() {
            let scene_name = self.current_scene_name().unwrap_or_default().to_owned();
            self.initialize_scene_locals(&scene, &scene_name);
        }
    }

    fn initialize_scene_locals(&mut self, scene: &RuntimeScene, scene_name: &str) {
        for sprite in &scene.sprites {
            let key = (scene_name.to_owned(), sprite.name.clone());
            if let Some(names) = self.project.user_data.sprite_variables.get(&key) {
                for name in names {
                    self.locals
                        .entry(sprite.name.clone())
                        .or_default()
                        .entry(name.clone())
                        .or_insert(Value::Number(0.0));
                }
            }
            if let Some(names) = self.project.user_data.sprite_lists.get(&key) {
                for name in names {
                    self.local_lists
                        .entry(sprite.name.clone())
                        .or_default()
                        .entry(name.clone())
                        .or_default();
                }
            }
            if let Some(names) = self.project.user_data.sprite_dictionaries.get(&key) {
                for name in names {
                    self.local_dictionaries
                        .entry(sprite.name.clone())
                        .or_default()
                        .entry(name.clone())
                        .or_default();
                }
            }
            for script in &sprite.scripts {
                for brick in &script.bricks {
                    if let Some(variable) = &brick.variable {
                        if variable.scope == VariableScope::Sprite {
                            initialize_variable(
                                &mut self.globals,
                                &mut self.locals,
                                &sprite.name,
                                variable,
                            );
                        }
                    }
                    if let Some(list) = &brick.list {
                        if list.scope == VariableScope::Sprite {
                            initialize_list(
                                &mut self.global_lists,
                                &mut self.local_lists,
                                &sprite.name,
                                list,
                            );
                        }
                    }
                    if let Some(dictionary) = &brick.dictionary {
                        if dictionary.scope == VariableScope::Sprite {
                            initialize_dictionary(
                                &mut self.global_dictionaries,
                                &mut self.local_dictionaries,
                                &sprite.name,
                                dictionary,
                            );
                        }
                    }
                    for list in brick.list_bindings.values() {
                        if list.scope == VariableScope::Sprite {
                            initialize_list(
                                &mut self.global_lists,
                                &mut self.local_lists,
                                &sprite.name,
                                list,
                            );
                        }
                    }
                }
            }
        }
    }

    pub fn frame_snapshot(&mut self) -> FrameSnapshot {
        self.deduplicate_visual_report();
        let report = self.report.clone();
        self.snapshot_with_report(report)
    }

    /// Snapshot da ponte visual: não copia variáveis/listas nem o mundo físico
    /// completo, que não são consumidos pelo renderer Android.
    pub fn visual_frame_snapshot(&mut self) -> FrameSnapshot {
        self.deduplicate_visual_report();
        let report = RunReport {
            assertions: self.report.assertions.clone(),
            states: self.report.states.clone(),
            text_overlays: self.report.text_overlays.clone(),
            unsupported_bricks: self.report.unsupported_bricks.clone(),
            errors: self.report.errors.clone(),
            executed_bricks: self.report.executed_bricks,
            steps: self.report.steps,
            frames: self.report.frames,
            stopped_on_limit: self.report.stopped_on_limit,
            finished: self.report.finished,
            ..RunReport::default()
        };
        self.snapshot_with_report(report)
    }

    fn deduplicate_visual_report(&mut self) {
        let mut errors = BTreeSet::new();
        self.report.errors.retain(|error| errors.insert(error.clone()));
        let mut unsupported = BTreeSet::new();
        self.report
            .unsupported_bricks
            .retain(|brick| unsupported.insert(brick.clone()));
    }

    fn snapshot_with_report(&self, report: RunReport) -> FrameSnapshot {
        FrameSnapshot {
            scene_name: self.current_scene_name().map(str::to_owned),
            instances: self
                .scene
                .as_ref()
                .map(|scene| {
                    scene
                        .sprites
                        .iter()
                        .filter(|sprite| sprite.active)
                        .map(|sprite| VisualInstance {
                            name: sprite.name.clone(),
                            definition_index: sprite.definition_index,
                            active: sprite.active,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            report,
        }
    }

    pub fn take_sound_events(&mut self) -> Vec<SoundEvent> {
        std::mem::take(&mut self.report.sound_events)
    }

    pub fn take_sound_stop_events(&mut self) -> Vec<SoundStopEvent> {
        std::mem::take(&mut self.report.sound_stop_events)
    }

    pub fn clear_transient_history(&mut self) {
        self.report.physics_contacts.clear();
        self.report.physics_sprite_contacts.clear();
        self.report.pointer_targets.clear();
    }

    pub fn queue_input(&mut self, event: crate::events::RuntimeEvent) {
        self.pending_input_events.push(event);
    }

    pub fn editor_user_data_snapshot(&self) -> EditorUserDataSnapshot {
        let mut scene_variables = BTreeMap::new();
        let mut scene_lists = BTreeMap::new();
        let mut scene_dictionaries = BTreeMap::new();
        for (scene, (variables, lists, dictionaries)) in &self.scene_local_backups {
            scene_variables.insert(scene.clone(), variables.clone());
            scene_lists.insert(scene.clone(), owned_local_lists(lists));
            scene_dictionaries.insert(scene.clone(), owned_local_dictionaries(dictionaries));
        }
        if let Some(scene) = self.current_scene_name() {
            let (variables, lists, dictionaries) = self.persistent_locals();
            scene_variables.insert(scene.to_owned(), variables);
            scene_lists.insert(scene.to_owned(), owned_local_lists(&lists));
            scene_dictionaries.insert(scene.to_owned(), owned_local_dictionaries(&dictionaries));
        }
        EditorUserDataSnapshot {
            global_variables: self.globals.clone(),
            global_lists: owned_lists(&self.global_lists),
            global_dictionaries: owned_dictionaries(&self.global_dictionaries),
            scene_variables,
            scene_lists,
            scene_dictionaries,
        }
    }

    pub fn is_finished(&self) -> bool {
        self.report.finished
    }

    pub fn finish(&mut self) {
        self.report.finished = true;
    }

    pub(crate) fn scene_exists(&self, name: &str) -> bool {
        self.project.scenes.iter().any(|scene| scene.name == name)
    }

    pub(crate) fn current_scene_name(&self) -> Option<&str> {
        self.report.current_scene.as_deref()
    }

    fn persistent_locals(
        &self,
    ) -> (
        BTreeMap<String, BTreeMap<String, Value>>,
        LocalLists,
        LocalDictionaries,
    ) {
        let mut locals = self.locals.clone();
        let mut lists = self.local_lists.clone();
        let mut dictionaries = self.local_dictionaries.clone();
        if let Some(scene) = &self.scene {
            for clone in scene.sprites.iter().filter(|sprite| sprite.is_clone) {
                locals.remove(&clone.name);
                lists.remove(&clone.name);
                dictionaries.remove(&clone.name);
            }
        }
        (locals, lists, dictionaries)
    }

    fn remember_current_scene_locals(&mut self) {
        if let Some(name) = self.current_scene_name().map(str::to_owned) {
            self.scene_local_backups.insert(name, self.persistent_locals());
        }
    }

    pub(crate) fn capture_scene_snapshot(&mut self) -> SceneExecutionSnapshot {
        self.remember_current_scene_locals();
        SceneExecutionSnapshot {
            scene: self.scene.clone(),
            states: self.report.states.clone(),
            physics_body_types: self.physics.capture_body_types(),
            physics_velocities: self.physics.capture_velocities(),
            physics_materials: self.physics.capture_materials(),
            physics_joints: self.physics.capture_joints(),
            physics_glides: self.physics.capture_glide_backups(),
            physics_hangups: self.physics.capture_hangup_backups(),
            glide_velocities: self.glide_velocities.clone(),
            moved_by_steps: self.moved_by_steps.clone(),
            physics_gravity: self.physics.gravity(),
            locals: self.locals.clone(),
            local_lists: self.local_lists.clone(),
            local_dictionaries: self.local_dictionaries.clone(),
            pending_events: self.pending_events.clone(),
            broadcast_waiters: self.broadcast_waiters.clone(),
            dirty_variables: self.dirty_variables.clone(),
            dirty_lists: self.dirty_lists.clone(),
            active_tasks: self.active_tasks.clone(),
            text_overlays: self.text_overlays.clone(),
            finished: self.report.finished,
        }
    }

    pub(crate) fn restore_scene_snapshot(&mut self, name: &str, snapshot: SceneExecutionSnapshot) {
        self.scene = snapshot.scene;
        self.collision_scene_revision += 1;
        self.locals = snapshot.locals;
        self.local_lists = snapshot.local_lists;
        self.local_dictionaries = snapshot.local_dictionaries;
        self.pending_events = snapshot.pending_events;
        self.broadcast_waiters = snapshot.broadcast_waiters;
        self.dirty_variables = snapshot.dirty_variables;
        self.dirty_lists = snapshot.dirty_lists;
        self.active_tasks = snapshot.active_tasks;
        self.text_overlays = snapshot.text_overlays;
        let overlay_bindings: Vec<(String, crate::VariableBinding)> = self
            .text_overlays
            .values()
            .map(|overlay| (overlay.sprite.clone(), overlay.variable.clone()))
            .collect();
        for (sprite, binding) in overlay_bindings {
            self.update_text_overlays_for_variable(&sprite, &binding);
        }
        self.pending_input_events.clear();
        self.clear_pointer();
        self.report.states = snapshot.states;
        self.rebuild_physics();
        for (name, kind) in &snapshot.physics_body_types {
            if self.physics.body_type(name).is_none() {
                self.register_physics_sprite(name, *kind);
            }
        }
        self.physics.set_gravity(snapshot.physics_gravity.0, snapshot.physics_gravity.1);
        self.physics.restore_materials(&snapshot.physics_materials);
        self.physics.restore_joints(&snapshot.physics_joints);
        self.physics.restore_velocities(&snapshot.physics_velocities);
        self.physics.restore_hangup_backups(&snapshot.physics_hangups);
        self.physics.restore_glide_backups(&snapshot.physics_glides);
        self.glide_velocities = snapshot.glide_velocities;
        self.moved_by_steps = snapshot.moved_by_steps;
        self.sync_physics_report();
        self.report.active_clones = self
            .scene
            .as_ref()
            .map(|scene| scene.sprites.iter().filter(|sprite| sprite.is_clone && sprite.active).count())
            .unwrap_or(0);
        self.report.active_scripts = self.active_tasks.len();
        self.report.finished = snapshot.finished;
        self.report.current_scene = Some(name.to_owned());
        self.report.scene_transitions.push(name.to_owned());
        self.report.scene_resumes += 1;
        self.remember_current_scene_locals();
    }

    pub(crate) fn start_scene(&mut self, name: &str) -> bool {
        let Some(scene) = self.project.scenes.iter().find(|scene| scene.name == name).cloned() else {
            return false;
        };
        if let Some(current) = &self.scene {
            for clone in current.sprites.iter().filter(|sprite| sprite.is_clone) {
                self.locals.remove(&clone.name);
                self.local_lists.remove(&clone.name);
                self.local_dictionaries.remove(&clone.name);
            }
        }
        if let Some(current_name) = self.report.current_scene.clone() {
            self.scene_local_backups.insert(
                current_name,
                (self.locals.clone(), self.local_lists.clone(), self.local_dictionaries.clone()),
            );
        }

        self.scene = Some(RuntimeScene::new(scene));
        self.collision_scene_revision += 1;
        if let Some((locals, lists, dictionaries)) = self.scene_local_backups.get(name).cloned() {
            self.locals = locals;
            self.local_lists = lists;
            self.local_dictionaries = dictionaries;
        } else {
            self.locals.clear();
            self.local_lists.clear();
            self.local_dictionaries.clear();
            if let Some(scene) = self.scene.clone() {
                self.initialize_scene_locals(&scene, name);
            }
        }

        self.active_tasks.clear();
        self.pending_events.clear();
        self.pending_input_events.clear();
        self.clear_pointer();
        self.broadcast_waiters.clear();
        self.dirty_variables.clear();
        self.dirty_lists.clear();
        self.text_overlays.clear();
        self.glide_velocities.clear();
        self.moved_by_steps.clear();
        self.sync_text_overlays_report();
        self.report.states = self
            .scene
            .as_ref()
            .map(initial_scene_states)
            .unwrap_or_default();
        self.reset_physics();
        self.report.active_clones = 0;
        self.report.active_scripts = 0;
        self.report.current_scene = Some(name.to_owned());
        self.report.scene_transitions.push(name.to_owned());
        self.report.scene_starts += 1;
        true
    }

    fn run(&mut self) {
        let Some(scene) = self.scene.clone() else {
            self.report.errors.push("cena inicial ausente".into());
            return;
        };
        self.report.states = initial_scene_states(&scene);
        self.rebuild_physics();

        'scripts: for sprite in &scene.sprites {
            for script in &sprite.scripts {
                if script.kind != "StartScript" || script.commented_out {
                    continue;
                }
                for brick in &script.bricks {
                    if brick.commented_out {
                        continue;
                    }
                    if !is_supported(&brick.kind) {
                        self.report
                            .unsupported_bricks
                            .push(format!("{}::{}", sprite.name, brick.kind));
                        continue;
                    }
                    self.report.executed_bricks += 1;
                    match self.execute_brick(&sprite.name, brick) {
                        Control::Continue => {}
                        Control::Finish => {
                            self.report.finished = true;
                            break 'scripts;
                        }
                        Control::StopTask => break,
                    }
                }
            }
        }
        self.report.global_variables = self.globals.clone();
        self.report.global_lists = owned_lists(&self.global_lists);
        self.report.global_dictionaries = owned_dictionaries(&self.global_dictionaries);
        self.report.sprite_variables = self.locals.clone();
        self.report.sprite_lists = owned_local_lists(&self.local_lists);
    }

    pub(crate) fn execute_brick(&mut self, sprite: &str, brick: &crate::Brick) -> Control {
        match brick.kind.as_str() {
            "SetGravityBrick" => {
                let x = self.eval_optional(sprite, brick.formulas.get("PHYSICS_GRAVITY_X"));
                let y = self.eval_optional(sprite, brick.formulas.get("PHYSICS_GRAVITY_Y"));
                match (x, y) {
                    (Ok(x), Ok(y)) if !x.number().is_nan() && !y.number().is_nan() => {
                        self.physics.set_gravity(x.number(), y.number());
                        self.sync_physics_report();
                    }
                    (x, y) => self.record_formula_errors(sprite, x, y),
                }
            }
            "SetPhysicsObjectTypeBrick" => {
                self.register_physics_sprite(sprite, brick.physics_type);
            }
            "SetVelocityBrick" => {
                self.ensure_physics_sprite(sprite);
                let x = self.eval_optional(sprite, brick.formulas.get("PHYSICS_VELOCITY_X"));
                let y = self.eval_optional(sprite, brick.formulas.get("PHYSICS_VELOCITY_Y"));
                match (x, y) {
                    (Ok(x), Ok(y)) if !x.number().is_nan() && !y.number().is_nan() => {
                        self.physics.set_velocity(sprite, x.number(), y.number());
                    }
                    (x, y) => self.record_formula_errors(sprite, x, y),
                }
            }
            "TurnLeftSpeedBrick" | "TurnRightSpeedBrick" => {
                self.ensure_physics_sprite(sprite);
                let category = if brick.kind == "TurnLeftSpeedBrick" {
                    "PHYSICS_TURN_LEFT_SPEED"
                } else {
                    "PHYSICS_TURN_RIGHT_SPEED"
                };
                match self.eval_optional(sprite, brick.formulas.get(category)) {
                    Ok(value) if value.number().is_finite() => {
                        let speed = value.number();
                        let signed_speed = if brick.kind == "TurnLeftSpeedBrick" { speed } else { -speed };
                        self.physics.set_angular_velocity(sprite, signed_speed);
                    }
                    Ok(_) => {}
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "SetMassBrick" => {
                self.ensure_physics_sprite(sprite);
                match self.eval_optional(sprite, brick.formulas.get("PHYSICS_MASS")) {
                    Ok(value) => self.physics.set_mass(sprite, value.number()),
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "SetBounceBrick" => {
                self.ensure_physics_sprite(sprite);
                match self.eval_optional(sprite, brick.formulas.get("PHYSICS_BOUNCE_FACTOR")) {
                    Ok(value) => self.physics.set_restitution(sprite, value.number() / 100.0),
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "SetFrictionBrick" => {
                self.ensure_physics_sprite(sprite);
                match self.eval_optional(sprite, brick.formulas.get("PHYSICS_FRICTION")) {
                    Ok(value) => self.physics.set_friction(sprite, value.number() / 100.0),
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "SetVariableBrick" => {
                let Some(binding) = brick.variable.clone() else {
                    self.report.errors.push(format!("{sprite}: SetVariableBrick sem variável"));
                    return Control::Continue;
                };
                match self.eval_optional(sprite, brick.formulas.get("VARIABLE")) {
                    Ok(value) => {
                        let preserve_text = brick
                            .formulas
                            .get("VARIABLE")
                            .is_some_and(|formula| matches!(formula.root(), Expr::String(_)));
                        let value = convert_set_variable(value, preserve_text);
                        self.set_variable(sprite, &binding, value);
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "ChangeVariableBrick" => {
                let Some(binding) = brick.variable.clone() else {
                    self.report.errors.push(format!("{sprite}: ChangeVariableBrick sem variável"));
                    return Control::Continue;
                };
                let Some(original) = self.get_variable(sprite, &binding).cloned() else {
                    return Control::Continue;
                };
                let Value::Number(original) = original else {
                    return Control::Continue;
                };
                match self.eval_optional(sprite, brick.formulas.get("VARIABLE_CHANGE")) {
                    Ok(value) => {
                        let delta = match value {
                            Value::Number(value) => Some(value),
                            Value::Text(value) => value.trim().parse::<f64>().ok(),
                            Value::List(_) => None,
                        };
                        if let Some(delta) = delta {
                            let original = if original.is_nan() { 0.0 } else { original };
                            let delta = if delta.is_nan() { 0.0 } else { delta };
                            self.set_variable(sprite, &binding, Value::Number(original + delta));
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "AssertEqualsBrick" => {
                let actual = self.eval_optional(
                    sprite,
                    brick.formulas.get("ASSERT_EQUALS_ACTUAL"),
                );
                let expected = self.eval_optional(
                    sprite,
                    brick.formulas.get("ASSERT_EQUALS_EXPECTED"),
                );
                match (actual, expected) {
                    (Ok(actual), Ok(expected)) => {
                        let passed = equals_catrobat(&actual, &expected);
                        self.report.assertions.push(AssertionResult {
                            sprite: sprite.to_owned(),
                            actual,
                            expected,
                            passed,
                        });
                    }
                    (actual, expected) => {
                        if let Err(error) = actual {
                            self.report.errors.push(format!("{sprite}: {error}"));
                        }
                        if let Err(error) = expected {
                            self.report.errors.push(format!("{sprite}: {error}"));
                        }
                    }
                }
            }
            "AssertUserListsBrick" => {
                let actual = brick
                    .list_bindings
                    .get("ASSERT_LISTS_ACTUAL")
                    .and_then(|binding| self.get_list(sprite, binding).cloned());
                let expected = brick
                    .list_bindings
                    .get("ASSERT_LISTS_EXPECTED")
                    .and_then(|binding| self.get_list(sprite, binding).cloned());
                let passed = match (&actual, &expected) {
                    (Some(actual), Some(expected)) => {
                        actual.len() == expected.len()
                            && actual
                                .iter()
                                .zip(expected)
                                .all(|(left, right)| equals_catrobat(left, right))
                    }
                    _ => false,
                };
                self.report.assertions.push(AssertionResult {
                    sprite: sprite.to_owned(),
                    actual: actual.map_or(Value::Text("null".into()), Value::List),
                    expected: expected.map_or(Value::Text("null".into()), Value::List),
                    passed,
                });
            }
            "SetDictionaryValueBrick" => {
                let key = self.eval_optional(sprite, brick.formulas.get("DICTIONARY_KEY"));
                let value = self.eval_optional(sprite, brick.formulas.get("DICTIONARY_VALUE"));
                match (key, value) {
                    (Ok(key), Ok(value)) => {
                        if let Some(binding) = &brick.dictionary {
                            self.mutate_dictionary(sprite, binding, |dictionary| {
                                dictionary.insert(key.to_display_string(), value);
                                true
                            });
                        }
                    }
                    (key, value) => self.record_formula_errors(sprite, key, value),
                }
            }
            "DeleteDictionaryKeyBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("DICTIONARY_KEY")) {
                    Ok(key) => {
                        if let Some(binding) = &brick.dictionary {
                            self.mutate_dictionary(sprite, binding, |dictionary| {
                                dictionary.remove(&key.to_display_string()).is_some()
                            });
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "ClearDictionaryBrick" => {
                if let Some(binding) = &brick.dictionary {
                    self.mutate_dictionary(sprite, binding, |dictionary| {
                        dictionary.clear();
                        true
                    });
                }
            }
            "AddItemToUserListBrick" => {
                let value = self.eval_optional(sprite, brick.formulas.get("LIST_ADD_ITEM"));
                match value {
                    Ok(value) => {
                        let value = if formula_is_boolean(brick.formulas.get("LIST_ADD_ITEM")) {
                            Value::Text((value.number() != 0.0).to_string())
                        } else {
                            value
                        };
                        if let Some(binding) = &brick.list {
                            self.mutate_list(sprite, binding, |list| {
                                list.push(value);
                                true
                            });
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "StoreCSVIntoUserListBrick" => {
                let Some(binding) = brick.list.clone() else {
                    return Control::Continue;
                };
                // O upstream limpa antes de avaliar: a própria fórmula pode ler a lista alvo.
                self.mutate_list(sprite, &binding, |list| {
                    list.clear();
                    true
                });
                let csv = match self.eval_optional(
                    sprite,
                    brick.formulas.get("STORE_CSV_INTO_USERLIST_CSV"),
                ) {
                    Ok(value) => value.to_display_string(),
                    Err(error) => {
                        self.report.errors.push(format!("{sprite}: {error}"));
                        return Control::Continue;
                    }
                };
                let column = match self.eval_optional(
                    sprite,
                    brick.formulas.get("STORE_CSV_INTO_USERLIST_COLUMN"),
                ) {
                    Ok(value) => value.number() as i32 - 1,
                    Err(error) => {
                        self.report.errors.push(format!("{sprite}: {error}"));
                        return Control::Continue;
                    }
                };
                let values = if column >= 0 {
                    extract_csv_column(&csv, column as usize).unwrap_or_default()
                } else {
                    Vec::new()
                };
                self.mutate_list(sprite, &binding, |list| {
                    *list = values;
                    true
                });
            }
            "DeleteItemOfUserListBrick" => {
                let not_empty = brick
                    .list
                    .as_ref()
                    .and_then(|binding| self.get_list(sprite, binding))
                    .is_some_and(|list| !list.is_empty());
                if not_empty {
                    let index = self.list_index(
                        sprite,
                        brick.formulas.get("LIST_DELETE_ITEM"),
                        -1,
                    );
                    if let Some(binding) = &brick.list {
                        self.mutate_list(sprite, binding, |list| {
                            if index >= 0 && (index as usize) < list.len() {
                                list.remove(index as usize);
                                true
                            } else {
                                false
                            }
                        });
                    }
                }
            }
            "InsertItemIntoUserListBrick" => {
                let value = self.eval_optional(
                    sprite,
                    brick.formulas.get("INSERT_ITEM_INTO_USERLIST_VALUE"),
                );
                match value {
                    Ok(value) => {
                        let index = self.list_index(
                            sprite,
                            brick.formulas.get("INSERT_ITEM_INTO_USERLIST_INDEX"),
                            0,
                        );
                        if let Some(binding) = &brick.list {
                            self.mutate_list(sprite, binding, |list| {
                                if index >= 0 && (index as usize) <= list.len() {
                                    list.insert(index as usize, value);
                                    true
                                } else {
                                    false
                                }
                            });
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "ReplaceItemInUserListBrick" => {
                let value = self.eval_optional(
                    sprite,
                    brick.formulas.get("REPLACE_ITEM_IN_USERLIST_VALUE"),
                );
                match value {
                    Ok(value) => {
                        let index = self.list_index(
                            sprite,
                            brick.formulas.get("REPLACE_ITEM_IN_USERLIST_INDEX"),
                            0,
                        );
                        if let Some(binding) = &brick.list {
                            self.mutate_list(sprite, binding, |list| {
                                if index >= 0 && (index as usize) < list.len() {
                                    list[index as usize] = value;
                                    true
                                } else {
                                    false
                                }
                            });
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "ClearUserListBrick" => {
                if let Some(binding) = &brick.list {
                    self.mutate_list(sprite, binding, |list| {
                        list.clear();
                        true
                    });
                }
            }
            "GoNStepsBackBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("STEPS")) {
                    Ok(value) => {
                        let steps = value.number();
                        if !steps.is_nan() {
                            self.go_n_steps_back(sprite, steps as i32);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "GoToBrick" => match brick.spinner_selection {
                80 => {
                    let (x, y) = self
                        .touch_positions
                        .last()
                        .map_or((0.0, 0.0), |point| (point.x, point.y));
                    self.set_x(sprite, x);
                    self.set_y(sprite, y);
                }
                81 => {
                    let x = random_stage_coordinate(
                        self.context.next_random(),
                        self.project.screen_width,
                    );
                    let y = random_stage_coordinate(
                        self.context.next_random(),
                        self.project.screen_height,
                    );
                    self.set_x(sprite, x);
                    self.set_y(sprite, y);
                }
                82 => {
                    if let Some((x, y)) = self.motion_target_position(brick.motion_target.as_deref()) {
                        self.set_x(sprite, x);
                        self.set_y(sprite, y);
                    }
                }
                selection => self.report.errors.push(format!(
                    "{sprite}: GoToBrick com spinnerSelection inválido: {selection}"
                )),
            },
            "PointToBrick" => {
                if let Some((target_x, target_y)) =
                    self.motion_target_position(brick.motion_target.as_deref())
                {
                    let state = self.state(sprite);
                    let direction = if state.x == target_x && state.y == target_y {
                        90.0
                    } else if state.x == target_x {
                        if state.y < target_y { 0.0 } else { 180.0 }
                    } else if state.y == target_y {
                        if state.x < target_x { 90.0 } else { -90.0 }
                    } else {
                        90.0 - (target_y - state.y).atan2(target_x - state.x).to_degrees()
                    };
                    self.state_mut(sprite).direction =
                        normalize_direction(direction as f32 as f64);
                }
            }
            "PlaceAtBrick" => {
                let x = self.eval_optional(sprite, brick.formulas.get("X_POSITION"));
                let y = self.eval_optional(sprite, brick.formulas.get("Y_POSITION"));
                match (x, y) {
                    (Ok(x), Ok(y)) => {
                        self.set_x(sprite, x.number());
                        self.set_y(sprite, y.number());
                    }
                    (x, y) => self.record_formula_errors(sprite, x, y),
                }
            }
            "TapAtBrick" => {
                let x = self.eval_optional(sprite, brick.formulas.get("X_POSITION"));
                let y = self.eval_optional(sprite, brick.formulas.get("Y_POSITION"));
                match (x, y) {
                    (Ok(x), Ok(y)) => {
                        let pointer = (0_u32..)
                            .find(|pointer| !self.active_pointers.contains_key(pointer))
                            .unwrap_or(u32::MAX);
                        self.pending_events.push(crate::events::RuntimeEvent::PointerDown {
                            pointer,
                            x: x.number() as f32 as f64,
                            y: y.number() as f32 as f64,
                        });
                        self.pending_events
                            .push(crate::events::RuntimeEvent::PointerUpWithIndex { pointer });
                    }
                    (x, y) => self.record_formula_errors(sprite, x, y),
                }
            }
            "SetXBrick" => match self.eval_optional(sprite, brick.formulas.get("X_POSITION")) {
                Ok(value) => self.set_x(sprite, value.number()),
                Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
            },
            "SetYBrick" => match self.eval_optional(sprite, brick.formulas.get("Y_POSITION")) {
                Ok(value) => self.set_y(sprite, value.number()),
                Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
            },
            "ChangeXByNBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("X_POSITION_CHANGE")) {
                    Ok(value) => self.change_x(sprite, value.number()),
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "ChangeYByNBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("Y_POSITION_CHANGE")) {
                    Ok(value) => self.change_y(sprite, value.number()),
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "SetRotationStyleBrick" => {
                if (0..=2).contains(&brick.spinner_selection) {
                    self.state_mut(sprite).rotation_style = brick.spinner_selection;
                } else {
                    self.report.errors.push(format!(
                        "{sprite}: SetRotationStyleBrick com selection inválido: {}",
                        brick.spinner_selection
                    ));
                }
            }
            "PointInDirectionBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("DEGREES")) {
                    Ok(value) => {
                        let direction = value.number();
                        if !direction.is_nan() {
                            self.state_mut(sprite).direction = normalize_direction(direction);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "MoveNStepsBrick" => match self.eval_optional(sprite, brick.formulas.get("STEPS")) {
                Ok(value) => {
                    let steps = value.number();
                    if !steps.is_nan() {
                        let radians = self.state(sprite).direction.to_radians();
                        let x = steps * radians.sin();
                        let y = steps * radians.cos();
                        self.change_x(sprite, x);
                        self.change_y(sprite, y);
                        self.moved_by_steps.insert(sprite.to_owned());
                    }
                }
                Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
            },
            "ShowBrick" => self.state_mut(sprite).look_visible = true,
            "HideBrick" => self.state_mut(sprite).look_visible = false,
            "SetSizeToBrick" => match self.eval_optional(sprite, brick.formulas.get("SIZE")) {
                Ok(value) => {
                    let size = value.number();
                    if !size.is_nan() {
                        self.state_mut(sprite).size = size.max(0.0);
                    }
                }
                Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
            },
            "ChangeSizeByNBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("SIZE_CHANGE")) {
                    Ok(value) => {
                        let delta = value.number();
                        if !delta.is_nan() {
                            let size = self.state(sprite).size + delta;
                            self.state_mut(sprite).size = size.max(0.0);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "SetColorBrick" => match self.eval_optional(sprite, brick.formulas.get("COLOR")) {
                Ok(value) => self.set_color(sprite, value.number()),
                Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
            },
            "ChangeColorByNBrick" => {
                let value = match brick.formulas.get("COLOR_CHANGE") {
                    Some(formula) => self.eval(sprite, formula),
                    None => Ok(Value::Number(25.0)),
                };
                match value {
                    Ok(value) => {
                        let delta = value.number();
                        if !delta.is_nan() {
                            let color = (self.state(sprite).color as f32 + delta as f32) as f64;
                            self.set_color(sprite, color);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "SetTransparencyBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("TRANSPARENCY")) {
                    Ok(value) => {
                        let transparency = value.number();
                        if !transparency.is_nan() {
                            self.set_transparency(sprite, transparency);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "ChangeTransparencyByNBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("TRANSPARENCY_CHANGE")) {
                    Ok(value) => {
                        let delta = value.number();
                        if !delta.is_nan() {
                            let transparency = self.state(sprite).transparency + delta;
                            self.set_transparency(sprite, transparency);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "SetBrightnessBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("BRIGHTNESS")) {
                    Ok(value) => {
                        let brightness = value.number();
                        if !brightness.is_nan() {
                            self.set_brightness(sprite, brightness);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "ChangeBrightnessByNBrick" => {
                match self.eval_optional(sprite, brick.formulas.get("BRIGHTNESS_CHANGE")) {
                    Ok(value) => {
                        let delta = value.number();
                        if !delta.is_nan() {
                            let brightness = self.state(sprite).brightness + delta;
                            self.set_brightness(sprite, brightness);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "ClearGraphicEffectBrick" => {
                self.set_transparency(sprite, 0.0);
                self.set_brightness(sprite, 100.0);
                self.set_color(sprite, 0.0);
            }
            "TurnLeftBrick" | "TurnRightBrick" => {
                let formula = brick
                    .formulas
                    .get("DEGREES")
                    .or_else(|| brick.formulas.get("TURN_LEFT_DEGREES"))
                    .or_else(|| brick.formulas.get("TURN_RIGHT_DEGREES"));
                match self.eval_optional(sprite, formula) {
                    Ok(value) => {
                        let mut degrees = value.number();
                        if !degrees.is_nan() {
                            if brick.kind == "TurnLeftBrick" {
                                degrees = -degrees;
                            }
                            let direction = self.state(sprite).direction + degrees;
                            self.state_mut(sprite).direction = normalize_direction(direction);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "SetLookBrick" | "SetBackgroundBrick" => {
                if let Some(look_name) = &brick.look_name {
                    if let Some(index) = self.looks_for(sprite).iter().position(|look| look.name == *look_name) {
                        self.state_mut(sprite).look_index = Some(index);
                    }
                }
            }
            "SetLookByIndexBrick" | "SetBackgroundByIndexBrick" => {
                match self.eval_optional(
                    sprite,
                    brick
                        .formulas
                        .get("LOOK_INDEX")
                        .or_else(|| brick.formulas.get("BACKGROUND_INDEX")),
                ) {
                    Ok(value) => {
                        let index = value.number() as i32;
                        if index > 0 && (index as usize) <= self.looks_for(sprite).len() {
                            self.state_mut(sprite).look_index = Some(index as usize - 1);
                        }
                    }
                    Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
                }
            }
            "NextLookBrick" | "NextBackgroundBrick" => self.step_look(sprite, 1),
            "PreviousLookBrick" | "PreviousBackgroundBrick" => self.step_look(sprite, -1),
            "IfOnEdgeBounceBrick" => {
                if self.sprite_uses_physics(sprite) {
                    self.ensure_physics_sprite(sprite);
                    self.physics.set_bounce_on_edge(sprite, true);
                    return Control::Continue;
                }
                let (width, height) = self.look_dimensions(sprite);
                let mut state = self.state(sprite);
                let bounce_count = crate::geometry::bounce_on_edge(
                    &mut state,
                    self.project.screen_width,
                    self.project.screen_height,
                    width,
                    height,
                );
                self.report.bounce_events += bounce_count;
                self.pending_events.extend((0..bounce_count).map(|_| {
                    crate::events::RuntimeEvent::BounceOffEdge {
                        bouncing_sprite: sprite.to_owned(),
                    }
                }));
                self.report.states.insert(sprite.to_owned(), state);
            }
            "BroadcastBrick" => {
                if let Some(message) = &brick.broadcast_message {
                    self.report.broadcasts_sent += 1;
                    self.pending_events.push(crate::events::RuntimeEvent::Broadcast(message.clone()));
                }
            }
            "ShowTextBrick" | "ShowTextColorSizeAlignmentBrick" => {
                let rich = brick.kind == "ShowTextColorSizeAlignmentBrick";
                if let Err(error) = self.show_text(sprite, brick, rich) {
                    self.report.errors.push(format!("{sprite}: {error}"));
                }
            }
            "StopSoundBrick" => {
                if let Err(error) = self.request_sound_stop(sprite, brick) {
                    self.report.errors.push(format!("{sprite}: {error}"));
                }
            }
            "PlaySoundBrick" => {
                if let Err(error) = self.request_sound(sprite, brick, false) {
                    self.report.errors.push(format!("{sprite}: {error}"));
                }
            }
            "PlaySoundAndWaitBrick" => match self.request_sound(sprite, brick, true) {
                Ok(Some(duration)) => self.elapsed_seconds += duration,
                Ok(None) => {}
                Err(error) => self.report.errors.push(format!("{sprite}: {error}")),
            },
            "OpenUrlBrick" => {
                if let Err(error) = self.eval_optional(sprite, brick.formulas.get("OPEN_URL")) {
                    self.report.errors.push(format!("{sprite}: {error}"));
                }
            }
            "ResetTimerBrick" => self.timer_reset_seconds = self.elapsed_seconds,
            "NoteBrick" => {}
            "StopScriptBrick" => return Control::StopTask,
            "FinishStageBrick" => return Control::Finish,
            other => self
                .report
                .unsupported_bricks
                .push(format!("{sprite}::{other}")),
        }
        Control::Continue
    }

    fn show_text(&mut self, sprite: &str, brick: &crate::Brick, rich: bool) -> Result<(), String> {
        let binding = brick.variable.clone().ok_or_else(|| format!("{} sem variável", brick.kind))?;
        let x = self.eval_optional(sprite, brick.formulas.get("X_POSITION"))?.number() as i32;
        let y = self.eval_optional(sprite, brick.formulas.get("Y_POSITION"))?.number() as i32;
        let (relative_size, color, alignment) = if rich {
            (
                self.eval_optional(sprite, brick.formulas.get("SIZE"))?.number() / 100.0,
                Some(self.eval_optional(sprite, brick.formulas.get("COLOR"))?.to_display_string()),
                brick.text_alignment,
            )
        } else {
            (1.0, None, 1)
        };
        let key = (sprite.to_owned(), binding.name.clone());
        if relative_size <= 0.0 {
            self.text_overlays.remove(&key);
            self.sync_text_overlays_report();
            return Ok(());
        }
        let text = self
            .get_variable(sprite, &binding)
            .map(Value::to_display_string)
            .unwrap_or_default();
        self.text_overlays.insert(
            key,
            TextOverlayState {
                sprite: sprite.to_owned(),
                variable: binding,
                text,
                x,
                y,
                relative_size,
                color,
                alignment,
            },
        );
        self.sync_text_overlays_report();
        Ok(())
    }

    pub(crate) fn request_sound_stop(
        &mut self,
        sprite: &str,
        brick: &crate::Brick,
    ) -> Result<(), String> {
        let Some(name) = brick.sound_name.as_deref() else {
            return Ok(());
        };
        let Some(sound) = self.sound_for(sprite, name) else {
            return Ok(());
        };
        if sound.file_name.is_empty() {
            return Ok(());
        }
        self.report.sound_stop_events.push(SoundStopEvent {
            sprite: sprite.to_owned(),
            sound: sound.name,
            file_name: sound.file_name,
        });
        Ok(())
    }

    pub(crate) fn request_sound(
        &mut self,
        sprite: &str,
        brick: &crate::Brick,
        wait_for_completion: bool,
    ) -> Result<Option<f64>, String> {
        let Some(name) = brick.sound_name.as_deref() else {
            return Ok(None);
        };
        let Some(sound) = self.sound_for(sprite, name) else {
            return Ok(None);
        };
        if sound.file_name.is_empty() {
            return Ok(None);
        }
        if wait_for_completion && sound.duration_seconds.is_none() {
            return Err(format!("duração indisponível para o som {name}"));
        }
        self.report.sound_events.push(SoundEvent {
            sprite: sprite.to_owned(),
            sound: sound.name.clone(),
            file_name: sound.file_name.clone(),
            duration_seconds: sound.duration_seconds,
            wait_for_completion,
        });
        Ok(sound.duration_seconds)
    }

    pub(crate) fn set_pointer(&mut self, pointer: u32, x: f64, y: f64) -> bool {
        if self.active_pointers.contains_key(&pointer) {
            return false;
        }
        let index = self.touch_positions.len();
        self.touch_positions.push(TouchPoint { x, y, active: true });
        self.active_pointers.insert(pointer, index);
        self.input_revision += 1;
        self.sync_pointer_report();
        true
    }

    pub(crate) fn move_pointer(&mut self, pointer: u32, x: f64, y: f64) -> bool {
        let Some(index) = self.active_pointers.get(&pointer).copied() else {
            return false;
        };
        let point = &mut self.touch_positions[index];
        point.x = x;
        point.y = y;
        self.input_revision += 1;
        self.sync_pointer_report();
        true
    }

    pub(crate) fn release_pointer(&mut self, pointer: u32) -> bool {
        let Some(index) = self.active_pointers.remove(&pointer) else {
            return false;
        };
        self.touch_positions[index].active = false;
        self.input_revision += 1;
        self.sync_pointer_report();
        true
    }

    pub(crate) fn clear_pointer(&mut self) {
        if self.active_pointers.is_empty() {
            return;
        }
        for index in self.active_pointers.values() {
            self.touch_positions[*index].active = false;
        }
        self.active_pointers.clear();
        self.input_revision += 1;
        self.sync_pointer_report();
    }

    fn sync_pointer_report(&mut self) {
        self.report.current_touches = self.active_pointers.len();
        self.report.last_touch_index = self.touch_positions.len();
        self.report.pointer_position = self
            .active_pointers
            .values()
            .max()
            .and_then(|index| self.touch_positions.get(*index))
            .map(|point| (point.x, point.y));
    }

    pub(crate) fn sprite_at_point(&self, x: f64, y: f64) -> Option<String> {
        let scene = self.scene.as_ref()?;
        scene
            .sprites
            .iter()
            .enumerate()
            .filter(|(_, sprite)| {
                sprite
                    .scripts
                    .iter()
                    .any(|script| script.kind == "WhenScript" && !script.commented_out)
            })
            .filter(|(index, _)| {
                self.collision_aabb(*index)
                    .is_some_and(|hitbox| hitbox.contains(x, y, 0.0))
            })
            .max_by_key(|(index, sprite)| {
                let z_index = self
                    .report
                    .states
                    .get(&sprite.name)
                    .map_or(0, |state| state.z_index);
                (z_index, *index)
            })
            .map(|(_, sprite)| sprite.name.clone())
    }

    fn collides_with_finger(&self, sprite_name: &str) -> bool {
        if self.active_pointers.is_empty() {
            return false;
        }
        let Some(index) = self
            .scene
            .as_ref()
            .and_then(|scene| scene.sprites.iter().position(|sprite| sprite.name == sprite_name))
        else {
            return false;
        };
        self.active_pointers.values().any(|touch_index| {
            let point = self.touch_positions[*touch_index];
            self.collision_aabb(index)
                .is_some_and(|hitbox| hitbox.contains(point.x, point.y, 50.0))
        })
    }

    fn sound_for(&self, sprite: &str, name: &str) -> Option<crate::SoundData> {
        self.scene
            .as_ref()?
            .sprites
            .iter()
            .find(|candidate| candidate.name == sprite)?
            .sounds
            .iter()
            .find(|sound| sound.name == name)
            .cloned()
    }

    fn sync_text_overlays_report(&mut self) {
        self.report.text_overlays = self.text_overlays.values().cloned().collect();
    }

    pub(crate) fn remove_text_for_sprite(&mut self, sprite: &str) {
        self.text_overlays.retain(|(owner, _), _| owner != sprite);
        self.sync_text_overlays_report();
    }

    fn update_text_overlays_for_variable(&mut self, sprite: &str, binding: &VariableBinding) {
        let text = self
            .get_variable(sprite, binding)
            .map(Value::to_display_string)
            .unwrap_or_default();
        match binding.scope {
            VariableScope::Global => {
                for ((_, name), overlay) in &mut self.text_overlays {
                    if *name == binding.name && overlay.variable.scope == VariableScope::Global {
                        overlay.text = text.clone();
                    }
                }
            }
            VariableScope::Sprite => {
                if let Some(overlay) = self.text_overlays.get_mut(&(sprite.to_owned(), binding.name.clone())) {
                    overlay.text = text;
                }
            }
        }
        self.sync_text_overlays_report();
    }

    pub(crate) fn eval_optional(&mut self, sprite: &str, formula: Option<&Formula>) -> Result<Value, String> {
        match formula {
            Some(formula) => self.eval(sprite, formula),
            None => Ok(Value::Number(0.0)),
        }
    }

    pub(crate) fn eval(&mut self, sprite: &str, formula: &Formula) -> Result<Value, String> {
        self.context.clear_variables();
        self.context.clear_user_defined_inputs();
        self.context.clear_lists();
        self.context.clear_dictionaries();
        self.context.clear_sensors();
        self.context.clear_collisions();
        let mut user_defined_input_names = BTreeSet::new();
        collect_user_defined_input_names(formula.root(), &mut user_defined_input_names);
        for name in user_defined_input_names {
            let value = self
                .active_user_defined_inputs
                .as_ref()
                .and_then(|inputs| inputs.get(&name))
                .cloned()
                .unwrap_or(Value::Number(0.0));
            self.context.set_user_defined_input(name, value);
        }
        let mut variable_names = BTreeSet::new();
        collect_variable_names(formula.root(), &mut variable_names);
        for name in variable_names {
            let value = self
                .locals
                .get(sprite)
                .and_then(|variables| variables.get(&name))
                .or_else(|| self.globals.get(&name))
                .cloned()
                .unwrap_or(Value::Number(0.0));
            self.context.set_variable(name, value);
        }
        let mut list_names = BTreeSet::new();
        collect_list_names(formula.root(), &mut list_names);
        for name in list_names {
            let values = self
                .local_lists
                .get(sprite)
                .and_then(|lists| lists.get(&name))
                .or_else(|| self.global_lists.get(&name));
            if let Some(values) = values {
                self.context.set_list_shared(name, values);
            }
        }
        let mut dictionary_names = BTreeSet::new();
        let mut all_dictionaries = false;
        collect_dictionary_names(formula.root(), &mut dictionary_names, &mut all_dictionaries);
        let mut visible_dictionaries = BTreeMap::new();
        if all_dictionaries {
            visible_dictionaries.extend(self.global_dictionaries.iter().map(|(name, values)| (name.clone(), Rc::clone(values))));
            if let Some(local) = self.local_dictionaries.get(sprite) {
                visible_dictionaries.extend(local.iter().map(|(name, values)| (name.clone(), Rc::clone(values))));
            }
        } else {
            for name in dictionary_names {
                let values = self
                    .local_dictionaries
                    .get(sprite)
                    .and_then(|dictionaries| dictionaries.get(&name))
                    .or_else(|| self.global_dictionaries.get(&name));
                if let Some(values) = values {
                    visible_dictionaries.insert(name, Rc::clone(values));
                }
            }
        }
        for (name, values) in visible_dictionaries {
            self.context.set_dictionary_shared(name, &values);
        }
        let state = self.state(sprite);
        let physics_velocity = self.physics.velocity(sprite).unwrap_or((0.0, 0.0));
        let (velocity_x, velocity_y) = self
            .glide_velocities
            .get(sprite)
            .copied()
            .unwrap_or(physics_velocity);
        let motion_direction = if physics_velocity.0 != 0.0 || physics_velocity.1 != 0.0 {
            normalize_direction(90.0 - physics_velocity.1.atan2(physics_velocity.0).to_degrees())
        } else {
            state.direction
        };
        self.context.set_sensor("OBJECT_X_VELOCITY", velocity_x);
        self.context.set_sensor("OBJECT_Y_VELOCITY", velocity_y);
        self.context.set_sensor(
            "OBJECT_ANGULAR_VELOCITY",
            self.physics.angular_velocity(sprite).unwrap_or(0.0),
        );
        self.context.set_sensor("OBJECT_X", state.x);
        self.context.set_sensor("OBJECT_Y", state.y);
        self.context.set_sensor("MOTION_DIRECTION", motion_direction);
        self.context.set_sensor("OBJECT_ROTATION", state.direction);
        self.context.set_sensor("LOOK_DIRECTION", state.look_direction());
        self.context.set_sensor("OBJECT_SIZE", state.size);
        self.context.set_sensor("OBJECT_TRANSPARENCY", state.transparency);
        self.context.set_sensor("OBJECT_BRIGHTNESS", state.brightness);
        self.context.set_sensor("OBJECT_COLOR", state.color);
        let (look_number, look_name, looks_count) = {
            let looks = self.looks_for(sprite);
            let look_number = state.look_index.map_or(1.0, |index| index as f64 + 1.0);
            let look_name = state
                .look_index
                .and_then(|index| looks.get(index))
                .map(|look| look.name.clone())
                .unwrap_or_default();
            (look_number, look_name, looks.len())
        };
        self.context.set_sensor("OBJECT_LOOK_NUMBER", look_number);
        self.context.set_sensor("OBJECT_BACKGROUND_NUMBER", look_number);
        self.context.set_sensor("OBJECT_NUMBER_OF_LOOKS", looks_count as f64);
        self.context.set_sensor("OBJECT_LOOK_NAME", look_name.clone());
        self.context.set_sensor("OBJECT_BACKGROUND_NAME", look_name);
        self.context.set_sensor("STAGE_WIDTH", self.project.screen_width as f64);
        self.context.set_sensor("STAGE_HEIGHT", self.project.screen_height as f64);
        self.context.set_sensor(
            "TIMER",
            (self.elapsed_seconds - self.timer_reset_seconds).max(0.0),
        );
        self.context.set_sensor("X_INCLINATION", 0.0);
        self.context.set_sensor("Y_INCLINATION", 0.0);
        self.context.set_touch_state(
            self.touch_positions
                .iter()
                .map(|point| (point.x, point.y, point.active))
                .collect(),
            self.active_pointers.values().map(|index| index + 1).collect(),
        );
        let (finger_x, finger_y) = self
            .touch_positions
            .last()
            .map(|point| (point.x, point.y))
            .unwrap_or((0.0, 0.0));
        self.context.set_sensor("FINGER_X", finger_x);
        self.context.set_sensor("FINGER_Y", finger_y);
        self.context.set_sensor("FINGER_TOUCHED", if self.active_pointers.is_empty() { 0.0 } else { 1.0 });
        self.context.set_sensor("NUMBER_CURRENT_TOUCHES", self.active_pointers.len() as f64);
        self.context.set_sensor("LAST_FINGER_INDEX", self.touch_positions.len() as f64);
        self.context.set_sensor(
            "COLLIDES_WITH_FINGER",
            if self.collides_with_finger(sprite) { 1.0 } else { 0.0 },
        );
        for (name, value) in &self.injected_sensors {
            self.context.set_sensor(name.clone(), value.clone());
        }
        let mut collision_targets = BTreeSet::new();
        collect_collision_targets(formula.root(), &mut collision_targets);
        for target in collision_targets {
            let collides = self.collides_with(sprite, &target);
            self.report.collision_evaluations += 1;
            if collides {
                self.report.collision_hits += 1;
            }
            self.context.set_collision(target, collides);
        }
        formula.eval(&mut self.context).map_err(|error| error.to_string())
    }

    pub(crate) fn sync_physics_report(&mut self) {
        self.report.physics_bodies = self.physics.body_count();
        self.report.physics_steps = self.physics.steps();
        self.report.physics_gravity = self.physics.gravity();
        if self.physics.body_count() == 0 {
            self.report.physics_velocities.clear();
            return;
        }
        self.report.physics_velocities = self
            .report
            .states
            .keys()
            .filter_map(|name| self.physics.velocity(name).map(|velocity| (name.clone(), velocity)))
            .collect();
    }

    pub(crate) fn sprite_uses_physics(&self, sprite: &str) -> bool {
        self.scene
            .as_ref()
            .and_then(|scene| scene.sprites.iter().find(|candidate| candidate.name == sprite))
            .is_some_and(|sprite| {
                sprite.scripts.iter().any(|script| {
                    script.kind == "WhenBounceOffScript"
                        || script.bricks.iter().any(|brick| {
                            matches!(
                                brick.kind.as_str(),
                                "SetBounceBrick"
                                    | "SetGravityBrick"
                                    | "SetFrictionBrick"
                                    | "TurnRightSpeedBrick"
                                    | "TurnLeftSpeedBrick"
                                    | "SetVelocityBrick"
                                    | "SetPhysicsObjectTypeBrick"
                                    | "SetMassBrick"
                            )
                        })
                })
            })
    }

    pub(crate) fn ensure_physics_sprite(&mut self, sprite: &str) {
        if self.physics.body_type(sprite).is_none() {
            let kind = self.state(sprite).physics_type;
            self.register_physics_sprite(sprite, kind);
        }
    }

    pub(crate) fn start_glide(&mut self, sprite: &str, velocity_x: f64, velocity_y: f64) {
        if self.sprite_uses_physics(sprite) {
            self.ensure_physics_sprite(sprite);
            self.physics.set_gliding(sprite, true);
        }
        self.glide_velocities.insert(sprite.to_owned(), (velocity_x, velocity_y));
    }

    pub(crate) fn finish_glide(&mut self, sprite: &str) {
        self.glide_velocities.remove(sprite);
        self.physics.set_gliding(sprite, false);
    }

    pub(crate) fn register_physics_sprite(&mut self, sprite: &str, kind: PhysicsObjectType) {
        self.state_mut(sprite).physics_type = kind;
        let state = self.state(sprite);
        let (width, height) = self.look_dimensions(sprite);
        self.physics
            .set_body_type(sprite.to_owned(), &state, width, height, kind);
        let (polygon, rectangles, polygon_width, polygon_height) = self.look_collision_shape(sprite);
        self.physics.set_collision_shape(
            sprite,
            polygon.as_deref(),
            rectangles.as_deref(),
            polygon_width,
            polygon_height,
        );
        self.sync_physics_report();
    }

    pub(crate) fn remove_physics_sprite(&mut self, sprite: &str) {
        self.glide_velocities.remove(sprite);
        self.physics.remove(sprite);
        self.sync_physics_report();
    }

    pub(crate) fn reset_physics(&mut self) {
        self.glide_velocities.clear();
        self.physics.reset();
        self.sync_physics_report();
    }

    pub(crate) fn rebuild_physics(&mut self) {
        self.physics.reset();
        let records = self
            .scene
            .as_ref()
            .map(|scene| {
                scene
                    .sprites
                    .iter()
                    .filter(|sprite| sprite.active)
                    .map(|sprite| {
                        let state = self.state(&sprite.name);
                        let (width, height) = self.look_dimensions(&sprite.name);
                        (sprite.name.clone(), state, width, height)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for (name, state, width, height) in records {
            if self.sprite_uses_physics(&name) {
                let (polygon, rectangles, polygon_width, polygon_height) = self.look_collision_shape(&name);
                self.physics.set_body_type(
                    name.clone(),
                    &state,
                    width,
                    height,
                    state.physics_type,
                );
                self.physics.set_collision_shape(
                    &name,
                    polygon.as_deref(),
                    rectangles.as_deref(),
                    polygon_width,
                    polygon_height,
                );
            }
        }
        self.sync_physics_report();
    }

    pub(crate) fn step_physics(&mut self) {
        if self.physics.body_count() == 0 {
            self.sync_physics_report();
            return;
        }
        let records = self
            .scene
            .as_ref()
            .map(|scene| {
                scene
                    .sprites
                    .iter()
                    .filter(|sprite| sprite.active)
                    .map(|sprite| {
                        let state = self.state(&sprite.name);
                        let (width, height) = self.look_dimensions(&sprite.name);
                        (sprite.name.clone(), state, width, height)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for (name, state, width, height) in records {
            let (polygon, rectangles, polygon_width, polygon_height) = self.look_collision_shape(&name);
            self.physics.set_collision_shape(
                &name,
                polygon.as_deref(),
            rectangles.as_deref(),
                polygon_width,
                polygon_height,
            );
            self.physics.sync_sprite(&name, &state, width, height);
        }
        for name in self.physics.edge_bounce_sprites() {
            let moved_by_steps = self.moved_by_steps.contains(&name);
            if let Some((state, events)) = self.physics.update_edge_bounce(&name, moved_by_steps) {
                self.moved_by_steps.remove(&name);
                self.report.states.insert(name.clone(), state);
                self.report.bounce_events += events;
                self.pending_events.extend((0..events).map(|_| {
                    crate::events::RuntimeEvent::BounceOffEdge {
                        bouncing_sprite: name.clone(),
                    }
                }));
            }
        }
        self.physics.step();
        self.physics.write_states(&mut self.report.states);
        for contact in self.physics.drain_contact_events() {
            self.report.physics_contacts.push(contact.clone());
            self.report.bounce_events += 1;
            self.pending_events.push(crate::events::RuntimeEvent::BounceOffEdge {
                bouncing_sprite: contact.sprite,
            });
        }
        for contact in self.physics.take_sprite_contact_events() {
            self.report.physics_sprite_contacts.push(contact.clone());
            self.queue_sprite_bounce_direction(contact.first.clone(), contact.second.clone());
            self.queue_sprite_bounce_direction(contact.second, contact.first);
        }
        self.sync_physics_report();
    }

    fn sprite_definition_name(&self, instance_name: &str) -> String {
        self.scene
            .as_ref()
            .and_then(|scene| {
                let instance = scene.sprites.iter().find(|sprite| sprite.name == instance_name)?;
                scene.sprites.get(instance.definition_index)
            })
            .map(|definition| definition.name.clone())
            .unwrap_or_else(|| instance_name.to_owned())
    }

    fn queue_sprite_bounce_direction(&mut self, bouncing_sprite: String, other_sprite: String) {
        let bouncing_definition = self.sprite_definition_name(&bouncing_sprite);
        let other_definition = self.sprite_definition_name(&other_sprite);
        let mut events = Vec::new();
        if bouncing_definition != bouncing_sprite {
            events.push((bouncing_definition, other_sprite.clone()));
        }
        if other_definition != other_sprite {
            events.push((bouncing_sprite.clone(), other_definition));
        }
        events.push((bouncing_sprite, other_sprite));
        for (bouncing_sprite, other_sprite) in events {
            self.report.bounce_events += 1;
            self.pending_events.push(crate::events::RuntimeEvent::BounceOffSprite {
                bouncing_sprite,
                other_sprite,
            });
        }
    }

    fn record_formula_errors(&mut self, sprite: &str, left: Result<Value, String>, right: Result<Value, String>) {
        if let Err(error) = left {
            self.report.errors.push(format!("{sprite}: {error}"));
        }
        if let Err(error) = right {
            self.report.errors.push(format!("{sprite}: {error}"));
        }
    }

    fn go_n_steps_back(&mut self, sprite: &str, steps: i32) {
        const FIRST_SPRITE_Z: i32 = 3;
        let Some(current) = self.report.states.get(sprite).map(|state| state.z_index) else {
            return;
        };
        let max_z = self
            .report
            .states
            .values()
            .map(|state| state.z_index)
            .max()
            .unwrap_or(FIRST_SPRITE_Z)
            .max(FIRST_SPRITE_Z);
        let shifted = current.wrapping_sub(steps);
        let target = if steps > 0 && shifted < FIRST_SPRITE_Z {
            FIRST_SPRITE_Z
        } else if steps < 0 && shifted < current {
            max_z
        } else {
            shifted.clamp(FIRST_SPRITE_Z, max_z)
        };
        self.set_sprite_z_index(sprite, target);
    }

    fn set_sprite_z_index(&mut self, sprite: &str, target: i32) {
        const FIRST_SPRITE_Z: i32 = 3;
        let max_z = self
            .report
            .states
            .values()
            .map(|state| state.z_index)
            .max()
            .unwrap_or(FIRST_SPRITE_Z)
            .max(FIRST_SPRITE_Z);
        let target = target.clamp(FIRST_SPRITE_Z, max_z);
        let Some(current) = self.report.states.get(sprite).map(|state| state.z_index) else {
            return;
        };
        if target == current {
            return;
        }
        for (name, state) in &mut self.report.states {
            if name == sprite {
                continue;
            }
            if target < current && state.z_index >= target && state.z_index < current {
                state.z_index += 1;
            } else if target > current && state.z_index > current && state.z_index <= target {
                state.z_index -= 1;
            }
        }
        self.state_mut(sprite).z_index = target;
    }

    fn motion_target_position(&self, target: Option<&str>) -> Option<(f64, f64)> {
        let target = target?;
        let scene = self.scene.as_ref()?;
        let target = scene
            .sprites
            .iter()
            .find(|sprite| sprite.active && sprite.name == target)?;
        self.report
            .states
            .get(&target.name)
            .map(|state| (state.x, state.y))
    }

    fn state(&self, sprite: &str) -> SpriteState {
        self.report.states.get(sprite).cloned().unwrap_or_default()
    }

    pub(crate) fn looks_for(&self, sprite: &str) -> &[crate::LookData] {
        self.scene
            .as_ref()
            .and_then(|scene| scene.sprites.iter().find(|candidate| candidate.name == sprite))
            .map(|sprite| sprite.looks.as_slice())
            .unwrap_or(&[])
    }

    fn step_look(&mut self, sprite: &str, delta: i32) {
        let count = self.looks_for(sprite).len();
        if count == 0 {
            return;
        }
        let current = self.state(sprite).look_index.unwrap_or(0) as i32;
        let next = (current + delta).rem_euclid(count as i32) as usize;
        self.state_mut(sprite).look_index = Some(next);
    }

    fn look_dimensions(&self, sprite: &str) -> (f64, f64) {
        let state = self.state(sprite);
        let scale = state.size.max(0.0) / 100.0;
        state
            .look_index
            .and_then(|index| self.looks_for(sprite).get(index))
            .map(|look| {
                (
                    look.width.unwrap_or(0) as f64 * scale,
                    look.height.unwrap_or(0) as f64 * scale,
                )
            })
            .unwrap_or((0.0, 0.0))
    }

    fn look_collision_shape(
        &self,
        sprite: &str,
    ) -> (
        Option<Vec<(f32, f32)>>,
        Option<Vec<(f32, f32, f32, f32)>>,
        f64,
        f64,
    ) {
        let state = self.state(sprite);
        state
            .look_index
            .and_then(|index| self.looks_for(sprite).get(index))
            .map(|look| {
                (
                    look.collision_polygon.clone(),
                    look.collision_rectangles.clone(),
                    look.width.unwrap_or(0) as f64,
                    look.height.unwrap_or(0) as f64,
                )
            })
            .unwrap_or((None, None, 0.0, 0.0))
    }

    fn collides_with(&mut self, sprite_name: &str, target_name: &str) -> bool {
        let (current_index, candidates) = {
            let Some(scene) = self.scene.as_ref() else {
                return false;
            };
            let Some(current_index) = scene
                .sprites
                .iter()
                .position(|sprite| sprite.name == sprite_name)
            else {
                return false;
            };
            let candidates = scene
                .sprites
                .iter()
                .enumerate()
                .filter(|(candidate_index, candidate)| {
                    *candidate_index != current_index
                        && candidate.active
                        && scene
                            .sprites
                            .get(candidate.definition_index)
                            .is_some_and(|definition| definition.name == target_name)
                })
                .map(|(candidate_index, _)| candidate_index)
                .collect::<Vec<_>>();
            (current_index, candidates)
        };
        let Some(first) = self.collision_aabb(current_index) else {
            return false;
        };
        let mut first_polygons = None;
        candidates.into_iter().any(|candidate_index| {
            let Some(second) = self.collision_aabb(candidate_index) else {
                return false;
            };
            if !first.overlaps(second) {
                return false;
            }
            let first_polygons = first_polygons
                .get_or_insert_with(|| self.collision_polygons(current_index));
            let second_polygons = self.collision_polygons(candidate_index);
            crate::geometry::polygons_overlap(
                first_polygons.as_slice(),
                second_polygons.as_slice(),
            )
        })
    }

    fn collision_polygons(
        &mut self,
        instance_index: usize,
    ) -> Rc<Vec<crate::geometry::CollisionPolygon>> {
        let Some(sprite) = self
            .scene
            .as_ref()
            .and_then(|scene| scene.sprites.get(instance_index))
            .cloned()
        else {
            return Rc::default();
        };
        if !sprite.active {
            return Rc::default();
        }
        let Some(state) = self.report.states.get(&sprite.name).cloned() else {
            return Rc::default();
        };
        if !state.visible || !state.look_visible {
            return Rc::default();
        }
        let Some(look_index) = state.look_index else {
            return Rc::default();
        };
        let key = CollisionCacheKey {
            scene_revision: self.collision_scene_revision,
            look_index,
            x: state.x.to_bits(),
            y: state.y.to_bits(),
            direction: state.direction.to_bits(),
            size: state.size.to_bits(),
            rotation_style: state.rotation_style,
        };
        if let Some((cached_key, polygons)) = self.collision_polygon_cache.get(&instance_index) {
            if *cached_key == key {
                return Rc::clone(polygons);
            }
        }
        let Some(look) = sprite.looks.get(look_index) else {
            return Rc::default();
        };
        let Some(scene_name) = self.current_scene_name().map(str::to_owned) else {
            return Rc::default();
        };
        let Some(definition_name) = self
            .scene
            .as_ref()
            .and_then(|scene| scene.sprites.get(sprite.definition_index))
            .map(|definition| definition.name.clone())
        else {
            return Rc::default();
        };
        if look.collision_polygon.is_none() && look.collision_rectangles.is_none() {
            if let Err(error) = crate::xml::hydrate_collision_asset(
                &self.project,
                &scene_name,
                &definition_name,
                look_index,
            ) {
                self.report.errors.push(format!("{}: {error}", sprite.name));
            }
        }
        let visual_asset = self
            .project
            .visual_collision_cache
            .lock()
            .expect("cache visual envenenado")
            .get(&(scene_name, definition_name, look_index))
            .cloned();
        let rectangles = if visual_asset.is_some() {
            visual_asset
                .as_ref()
                .and_then(|asset| asset.rectangles.as_deref())
        } else {
            look.collision_rectangles.as_deref()
        };
        let polygon = if visual_asset.is_some() {
            visual_asset
                .as_ref()
                .map(|asset| asset.polygon.as_slice())
        } else {
            look.collision_polygon.as_deref()
        };
        let polygons = Rc::new(crate::geometry::collision_polygons_from_parts(
            &state,
            look.width,
            look.height,
            rectangles,
            polygon,
        ));
        self.collision_polygon_cache
            .insert(instance_index, (key, Rc::clone(&polygons)));
        polygons
    }

    fn collision_aabb(&self, instance_index: usize) -> Option<crate::geometry::Aabb> {
        let sprite = self.scene.as_ref()?.sprites.get(instance_index)?;
        if !sprite.active {
            return None;
        }
        let state = self.report.states.get(&sprite.name)?;
        if !state.visible || !state.look_visible {
            return None;
        }
        let scale = state.size.max(0.0) / 100.0;
        let (width, height) = state
            .look_index
            .and_then(|index| sprite.looks.get(index))
            .map(|look| {
                (
                    look.width.unwrap_or(0) as f64 * scale,
                    look.height.unwrap_or(0) as f64 * scale,
                )
            })
            .unwrap_or((0.0, 0.0));
        crate::geometry::look_hitbox(state, width, height)
    }

    fn state_mut(&mut self, sprite: &str) -> &mut SpriteState {
        self.report.states.entry(sprite.to_owned()).or_default()
    }

    pub(crate) fn set_position(&mut self, sprite: &str, x: f64, y: f64) {
        self.set_x(sprite, x);
        self.set_y(sprite, y);
    }

    fn set_x(&mut self, sprite: &str, value: f64) {
        if !value.is_nan() {
            self.state_mut(sprite).x = value;
        }
    }

    fn set_y(&mut self, sprite: &str, value: f64) {
        if !value.is_nan() {
            self.state_mut(sprite).y = value;
        }
    }

    fn change_x(&mut self, sprite: &str, value: f64) {
        if !value.is_nan() {
            self.state_mut(sprite).x += value;
        }
    }

    fn change_y(&mut self, sprite: &str, value: f64) {
        if !value.is_nan() {
            self.state_mut(sprite).y += value;
        }
    }

    fn set_color(&mut self, sprite: &str, value: f64) {
        if value.is_nan() {
            return;
        }
        let mut color = (value as f32) % 200.0;
        if color < 0.0 {
            color = 200.0 + color;
        }
        self.state_mut(sprite).color = color as f64;
    }

    fn set_transparency(&mut self, sprite: &str, value: f64) {
        let percent = value.clamp(0.0, 100.0);
        let state = self.state_mut(sprite);
        state.transparency = percent;
        state.visible = percent < 100.0;
    }

    fn set_brightness(&mut self, sprite: &str, value: f64) {
        self.state_mut(sprite).brightness = value.clamp(0.0, 200.0);
    }

    fn get_list(&self, sprite: &str, binding: &VariableBinding) -> Option<&Vec<Value>> {
        match binding.scope {
            VariableScope::Global => self.global_lists.get(&binding.name).map(|list| list.as_ref()),
            VariableScope::Sprite => self.local_lists.get(sprite)?.get(&binding.name).map(|list| list.as_ref()),
        }
    }

    fn mutate_list(
        &mut self,
        sprite: &str,
        binding: &VariableBinding,
        operation: impl FnOnce(&mut Vec<Value>) -> bool,
    ) -> bool {
        let list = match binding.scope {
            VariableScope::Global => self.global_lists.get_mut(&binding.name),
            VariableScope::Sprite => match self.local_lists.get_mut(sprite) {
                Some(lists) => lists.get_mut(&binding.name),
                None => None,
            },
        };
        let Some(list) = list else {
            return false;
        };
        let changed = operation(Rc::make_mut(list));
        if changed {
            self.dirty_lists.insert(binding.name.clone());
        }
        changed
    }

    fn mutate_dictionary(
        &mut self,
        sprite: &str,
        binding: &VariableBinding,
        operation: impl FnOnce(&mut BTreeMap<String, Value>) -> bool,
    ) -> bool {
        let dictionary = match binding.scope {
            VariableScope::Global => self.global_dictionaries.get_mut(&binding.name),
            VariableScope::Sprite => match self.local_dictionaries.get_mut(sprite) {
                Some(dictionaries) => dictionaries.get_mut(&binding.name),
                None => None,
            },
        };
        dictionary.is_some_and(|dictionary| operation(Rc::make_mut(dictionary)))
    }

    fn list_index(
        &mut self,
        sprite: &str,
        formula: Option<&Formula>,
        invalid: i32,
    ) -> i32 {
        let Some(formula) = formula else {
            return 0;
        };
        match self.eval(sprite, formula) {
            Ok(value) if !value.number().is_nan() => value.number() as i32 - 1,
            _ => invalid,
        }
    }

    fn get_variable(&self, sprite: &str, binding: &VariableBinding) -> Option<&Value> {
        match binding.scope {
            VariableScope::Global => self.globals.get(&binding.name),
            VariableScope::Sprite => self.locals.get(sprite)?.get(&binding.name),
        }
    }

    fn set_variable(&mut self, sprite: &str, binding: &VariableBinding, value: Value) {
        if crate::scheduler::trace_sprite_for_runner(sprite) {
            eprintln!("TRACE set {} {:?} = {:?}", sprite, binding, value);
        }
        self.dirty_variables.insert(binding.name.clone());
        match binding.scope {
            VariableScope::Global => {
                self.globals.insert(binding.name.clone(), value);
            }
            VariableScope::Sprite => {
                self.locals
                    .entry(sprite.to_owned())
                    .or_default()
                    .insert(binding.name.clone(), value);
            }
        }
        self.update_text_overlays_for_variable(sprite, binding);
    }
}

pub(crate) fn owned_lists(lists: &SharedLists) -> BTreeMap<String, Vec<Value>> {
    lists
        .iter()
        .map(|(name, values)| (name.clone(), values.as_ref().clone()))
        .collect()
}

pub(crate) fn owned_local_lists(lists: &LocalLists) -> BTreeMap<String, BTreeMap<String, Vec<Value>>> {
    lists
        .iter()
        .map(|(sprite, values)| (sprite.clone(), owned_lists(values)))
        .collect()
}

pub(crate) fn owned_dictionaries(
    dictionaries: &SharedDictionaries,
) -> BTreeMap<String, BTreeMap<String, Value>> {
    dictionaries
        .iter()
        .map(|(name, values)| (name.clone(), values.as_ref().clone()))
        .collect()
}

pub(crate) fn owned_local_dictionaries(
    dictionaries: &LocalDictionaries,
) -> BTreeMap<String, BTreeMap<String, BTreeMap<String, Value>>> {
    dictionaries
        .iter()
        .map(|(sprite, values)| (sprite.clone(), owned_dictionaries(values)))
        .collect()
}

pub(crate) fn initial_scene_states(scene: &RuntimeScene) -> BTreeMap<String, SpriteState> {
    scene
        .sprites
        .iter()
        .enumerate()
        .map(|(index, sprite)| {
            let mut state = initial_sprite_state(sprite);
            state.z_index = if index == 0 { 0 } else { index as i32 + 2 };
            (sprite.name.clone(), state)
        })
        .collect()
}

pub(crate) fn initial_sprite_state(sprite: &crate::Sprite) -> SpriteState {
    SpriteState {
        look_index: if sprite.looks.is_empty() { None } else { Some(0) },
        ..SpriteState::default()
    }
}

fn initialize_variable(
    globals: &mut BTreeMap<String, Value>,
    locals: &mut BTreeMap<String, BTreeMap<String, Value>>,
    sprite: &str,
    binding: &VariableBinding,
) {
    match binding.scope {
        VariableScope::Global => {
            globals.entry(binding.name.clone()).or_insert(Value::Number(0.0));
        }
        VariableScope::Sprite => {
            locals
                .entry(sprite.to_owned())
                .or_default()
                .entry(binding.name.clone())
                .or_insert(Value::Number(0.0));
        }
    }
}

fn initialize_list(
    globals: &mut SharedLists,
    locals: &mut LocalLists,
    sprite: &str,
    binding: &VariableBinding,
) {
    match binding.scope {
        VariableScope::Global => {
            globals.entry(binding.name.clone()).or_default();
        }
        VariableScope::Sprite => {
            locals
                .entry(sprite.to_owned())
                .or_default()
                .entry(binding.name.clone())
                .or_default();
        }
    }
}

fn initialize_dictionary(
    globals: &mut SharedDictionaries,
    locals: &mut LocalDictionaries,
    sprite: &str,
    binding: &VariableBinding,
) {
    match binding.scope {
        VariableScope::Global => {
            globals.entry(binding.name.clone()).or_default();
        }
        VariableScope::Sprite => {
            locals
                .entry(sprite.to_owned())
                .or_default()
                .entry(binding.name.clone())
                .or_default();
        }
    }
}

fn convert_set_variable(value: Value, preserve_text: bool) -> Value {
    if preserve_text {
        return value;
    }
    match value {
        Value::Text(text) => {
            let numeric = text.trim().parse::<f64>();
            match numeric {
                Ok(number) => Value::Number(number),
                Err(_) if text.trim() == "NaN" => Value::Number(f64::NAN),
                Err(_) => Value::Text(text),
            }
        }
        other => other,
    }
}

fn formula_is_boolean(formula: Option<&Formula>) -> bool {
    formula.is_some_and(|formula| formula.root().is_boolean())
}

fn random_stage_coordinate(sample: f64, extent: u32) -> f64 {
    ((sample as f32) * (extent + 1) as f32 - (extent / 2) as f32) as f64
}

pub(crate) fn normalize_direction(value: f64) -> f64 {
    let mut normalized = value % 360.0;
    if normalized > 180.0 {
        normalized -= 360.0;
    } else if normalized <= -180.0 {
        normalized += 360.0;
    }
    normalized
}

fn collect_user_defined_input_names(expr: &Expr, output: &mut BTreeSet<String>) {
    match expr {
        Expr::UserDefinedInput(name) => {
            output.insert(name.clone());
        }
        Expr::Unary { expression, .. } => collect_user_defined_input_names(expression, output),
        Expr::Binary { left, right, .. } => {
            collect_user_defined_input_names(left, output);
            collect_user_defined_input_names(right, output);
        }
        Expr::Function { arguments, .. } => {
            for argument in arguments {
                collect_user_defined_input_names(argument, output);
            }
        }
        _ => {}
    }
}

fn collect_variable_names(expr: &Expr, output: &mut BTreeSet<String>) {
    match expr {
        Expr::Variable(name) => {
            output.insert(name.clone());
        }
        Expr::Unary { expression, .. } => collect_variable_names(expression, output),
        Expr::Binary { left, right, .. } => {
            collect_variable_names(left, output);
            collect_variable_names(right, output);
        }
        Expr::Function { arguments, .. } => {
            for argument in arguments {
                collect_variable_names(argument, output);
            }
        }
        _ => {}
    }
}

fn collect_dictionary_names(
    expr: &Expr,
    output: &mut BTreeSet<String>,
    all: &mut bool,
) {
    if let Expr::Function { function, arguments } = expr {
        if matches!(
            function,
            Function::DictionaryValue | Function::DictionaryContains | Function::DictionarySize
        ) {
            match arguments.first() {
                Some(Expr::String(name)) => {
                    output.insert(name.clone());
                }
                Some(Expr::Literal(Value::Text(name))) => {
                    output.insert(name.clone());
                }
                _ => *all = true,
            }
        }
    }
    match expr {
        Expr::Unary { expression, .. } => collect_dictionary_names(expression, output, all),
        Expr::Binary { left, right, .. } => {
            collect_dictionary_names(left, output, all);
            collect_dictionary_names(right, output, all);
        }
        Expr::Function { arguments, .. } => {
            for argument in arguments {
                collect_dictionary_names(argument, output, all);
            }
        }
        _ => {}
    }
}

fn collect_list_names(expr: &Expr, output: &mut BTreeSet<String>) {
    match expr {
        Expr::List(name) => {
            output.insert(name.clone());
        }
        Expr::Unary { expression, .. } => collect_list_names(expression, output),
        Expr::Binary { left, right, .. } => {
            collect_list_names(left, output);
            collect_list_names(right, output);
        }
        Expr::Function { arguments, .. } => {
            for argument in arguments {
                collect_list_names(argument, output);
            }
        }
        _ => {}
    }
}

fn collect_collision_targets(expr: &Expr, output: &mut BTreeSet<String>) {
    match expr {
        Expr::Collision(name) => {
            output.insert(name.clone());
        }
        Expr::Unary { expression, .. } => collect_collision_targets(expression, output),
        Expr::Binary { left, right, .. } => {
            collect_collision_targets(left, output);
            collect_collision_targets(right, output);
        }
        Expr::Function { arguments, .. } => {
            for argument in arguments {
                collect_collision_targets(argument, output);
            }
        }
        _ => {}
    }
}

fn csv_separator(data: &str) -> char {
    let mut quoted = false;
    for character in data.chars() {
        match character {
            '"' => quoted = !quoted,
            ',' | ';' if !quoted => return character,
            '\r' | '\n' if !quoted => break,
            _ => {}
        }
    }
    ','
}

/// Extrai apenas uma coluna em O(n), sem materializar a tabela ou os outros campos.
/// `None` representa CSV inválido (por exemplo, aspas não terminadas), que deixa a lista vazia.
fn extract_csv_column(data: &str, column: usize) -> Option<Vec<Value>> {
    let separator = csv_separator(data);
    let mut characters = data.chars().peekable();
    let mut output = Vec::new();
    let mut field = String::new();
    let mut selected = String::new();
    let mut field_index = 0_usize;
    let mut field_started = false;
    let mut found_in_row = false;
    let mut found_any = false;
    let mut in_quotes = false;
    let mut at_row_start = true;

    macro_rules! capture_field {
        () => {{
            if field_index == column {
                selected = std::mem::take(&mut field);
                found_in_row = true;
            } else {
                field.clear();
            }
        }};
    }
    macro_rules! finish_field {
        () => {{
            capture_field!();
            field_index += 1;
            field_started = false;
        }};
    }
    macro_rules! push_row {
        () => {{
            if found_in_row {
                output.push(Value::Text(std::mem::take(&mut selected)));
                found_any = true;
            } else {
                output.push(Value::Text(String::new()));
            }
        }};
    }
    macro_rules! finish_row {
        () => {{
            capture_field!();
            push_row!();
            field_index = 0;
            field_started = false;
            found_in_row = false;
            at_row_start = true;
        }};
    }

    while let Some(character) = characters.next() {
        at_row_start = false;
        if in_quotes {
            if character == '"' {
                if characters.peek() == Some(&'"') {
                    characters.next();
                    if field_index == column {
                        field.push('"');
                    }
                } else {
                    in_quotes = false;
                }
            } else if field_index == column {
                field.push(character);
            }
            continue;
        }
        if character == '"' && !field_started && field.is_empty() {
            in_quotes = true;
            field_started = true;
        } else if character == separator {
            finish_field!();
        } else if character == '\r' || character == '\n' {
            if character == '\r' && characters.peek() == Some(&'\n') {
                characters.next();
            }
            finish_row!();
        } else {
            field_started = true;
            if field_index == column {
                field.push(character);
            }
        }
    }
    if in_quotes {
        return None;
    }
    if !at_row_start {
        capture_field!();
        push_row!();
    }
    if found_any { Some(output) } else { Some(Vec::new()) }
}

pub(crate) fn is_supported(kind: &str) -> bool {
    matches!(
        kind,
        "SetGravityBrick"
            | "SetPhysicsObjectTypeBrick"
            | "SetVelocityBrick"
            | "TurnLeftSpeedBrick"
            | "TurnRightSpeedBrick"
            | "SetMassBrick"
            | "SetBounceBrick"
            | "SetFrictionBrick"
            | "SetVariableBrick"
            | "ChangeVariableBrick"
            | "AssertEqualsBrick"
            | "AssertUserListsBrick"
            | "AddItemToUserListBrick"
            | "StoreCSVIntoUserListBrick"
            | "DeleteItemOfUserListBrick"
            | "InsertItemIntoUserListBrick"
            | "ReplaceItemInUserListBrick"
            | "ClearUserListBrick"
            | "SetDictionaryValueBrick"
            | "DeleteDictionaryKeyBrick"
            | "ClearDictionaryBrick"
            | "GoNStepsBackBrick"
            | "GoToBrick"
            | "PointToBrick"
            | "PlaceAtBrick"
            | "TapAtBrick"
            | "SetXBrick"
            | "SetYBrick"
            | "ChangeXByNBrick"
            | "ChangeYByNBrick"
            | "SetRotationStyleBrick"
            | "PointInDirectionBrick"
            | "MoveNStepsBrick"
            | "ShowBrick"
            | "HideBrick"
            | "SetSizeToBrick"
            | "ChangeSizeByNBrick"
            | "SetColorBrick"
            | "ChangeColorByNBrick"
            | "SetTransparencyBrick"
            | "ChangeTransparencyByNBrick"
            | "SetBrightnessBrick"
            | "ChangeBrightnessByNBrick"
            | "ClearGraphicEffectBrick"
            | "SetLookBrick"
            | "SetBackgroundBrick"
            | "SetLookByIndexBrick"
            | "SetBackgroundByIndexBrick"
            | "NextLookBrick"
            | "NextBackgroundBrick"
            | "PreviousLookBrick"
            | "PreviousBackgroundBrick"
            | "IfOnEdgeBounceBrick"
            | "TurnLeftBrick"
            | "TurnRightBrick"
            | "ShowTextBrick"
            | "ShowTextColorSizeAlignmentBrick"
            | "StopSoundBrick"
            | "PlaySoundBrick"
            | "PlaySoundAndWaitBrick"
            | "OpenUrlBrick"
            | "ResetTimerBrick"
            | "NoteBrick"
            | "StopScriptBrick"
            | "FinishStageBrick"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Control {
    Continue,
    StopTask,
    Finish,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_stage_coordinate_usa_float_e_divisao_inteira() {
        assert_eq!(random_stage_coordinate(0.0, 480), -240.0);
        assert_eq!(random_stage_coordinate(0.5, 480), 0.5);
        assert_eq!(random_stage_coordinate(1.0, 480), 241.0);
        let rounds_to_half = 0.5 + f64::EPSILON;
        assert_eq!(random_stage_coordinate(rounds_to_half, 480), 0.5);
    }

    #[test]
    fn direcao_normaliza_sem_perder_o_sentido() {
        assert_eq!(normalize_direction(90.0), 90.0);
        assert_eq!(normalize_direction(270.0), -90.0);
        assert_eq!(normalize_direction(-90.0), -90.0);
        assert_eq!(normalize_direction(180.0), 180.0);
        assert_eq!(normalize_direction(-180.0), 180.0);
    }

    #[test]
    fn set_variable_converte_numero_mas_preserva_string_literal() {
        assert_eq!(convert_set_variable(Value::from("1.0"), false).number(), 1.0);
        assert_eq!(convert_set_variable(Value::from("1.0"), true), Value::from("1.0"));
    }

    fn csv_strings(data: &str, column: usize) -> Vec<String> {
        extract_csv_column(data, column)
            .unwrap_or_default()
            .into_iter()
            .map(|value| value.to_display_string())
            .collect()
    }

    #[test]
    fn csv_extrai_apenas_a_coluna_com_aspas_e_separadores() {
        let data = "nome,observacao\n\"gato,miau\",\"dorme \"\"bastante\"\"\"\ncachorro,late";
        assert_eq!(csv_strings(data, 1), vec!["observacao", "dorme \"bastante\"", "late"]);
        assert_eq!(csv_strings("gato;miau\r\ncachorro;au", 1), vec!["miau", "au"]);
        assert_eq!(csv_strings("a\nb,c", 1), vec!["", "c"]);
        assert!(csv_strings("a\nb", 1).is_empty());
        assert!(extract_csv_column("\"incompleto", 0).is_none());
        assert!(csv_strings("", 0).is_empty());
    }

    #[test]
    fn csv_extrai_coluna_de_entrada_grande_sem_materializar_a_tabela() {
        let mut data = String::with_capacity(3_000_000);
        for row in 0..20_000 {
            data.push_str(&format!("a{row},b{row},c{row},d{row},e{row},f{row},value{row},z{row}\n"));
        }
        let started = std::time::Instant::now();
        let values = extract_csv_column(&data, 6).unwrap();
        let elapsed = started.elapsed();
        println!("CSV_SCALE rows=20000 columns=8 bytes={} elapsed_ms={:.3}", data.len(), elapsed.as_secs_f64() * 1000.0);
        assert_eq!(values.len(), 20_000);
        assert_eq!(values.first().unwrap().to_display_string(), "value0");
        assert_eq!(values.last().unwrap().to_display_string(), "value19999");
    }

    #[test]
    fn scene_snapshot_restores_materials_joints_and_velocities() {
        let sprite = |name: &str| crate::Sprite {
            name: name.to_owned(),
            looks: vec![crate::LookData {
                name: "look".into(),
                file_name: "look.png".into(),
                width: Some(100),
                height: Some(100),
                collision_polygon: None,
                collision_rectangles: None,
            }],
            sounds: Vec::new(),
            scripts: Vec::new(),
        };
        let scene = Scene {
            name: "Scene".into(),
            sprites: vec![sprite("anchor"), sprite("body")],
        };
        let project = Project {
            name: "snapshot".into(),
            language_version: 1.0,
            screen_width: 480,
            screen_height: 800,
            legacy_format: false,
            scenes: vec![scene.clone()],
            user_data: crate::UserDataDeclarations::default(),
            source_path: None,
                visual_collision_cache: Default::default(),
        };
        let mut execution = Execution::new(&project, Some(scene), 7);
        execution.report.states = initial_scene_states(execution.scene.as_ref().unwrap());
        execution.state_mut("body").x = 100.0;
        execution.register_physics_sprite("anchor", PhysicsObjectType::Fixed);
        execution.register_physics_sprite("body", PhysicsObjectType::Dynamic);
        execution.physics.set_gravity(0.0, -10.0);
        execution.physics.set_mass("body", 4.0);
        execution.physics.set_friction("body", 0.35);
        execution.physics.set_restitution("body", 0.65);
        execution.physics.set_velocity("body", 12.0, -34.0);
        execution.physics.set_angular_velocity("body", 45.0);
        let joint = execution.physics.create_fixed_joint("anchor", "body", 0.0, 0.0).unwrap();
        let snapshot = execution.capture_scene_snapshot();
        let expected_joints = snapshot.physics_joints.clone();

        assert!(execution.physics.remove_joint(joint));
        execution.physics.set_mass("body", 99.0);
        execution.physics.set_friction("body", 0.9);
        execution.physics.set_restitution("body", 0.1);
        execution.physics.set_velocity("body", 0.0, 0.0);
        execution.physics.set_angular_velocity("body", 0.0);
        execution.restore_scene_snapshot("Scene", snapshot);

        let material = execution.physics.material("body").unwrap();
        assert!((material.0 - 4.0).abs() < 1.0e-5, "{material:?}");
        assert!((material.1 - 0.35).abs() < 1.0e-5, "{material:?}");
        assert!((material.2 - 0.65).abs() < 1.0e-5, "{material:?}");
        assert_eq!(execution.physics.capture_joints(), expected_joints);
        assert_eq!(execution.physics.joint_count(), 1);
        let (x, y) = execution.physics.velocity("body").unwrap();
        assert!((x - 12.0).abs() < 1.0e-5, "{x}");
        assert!((y + 34.0).abs() < 1.0e-5, "{y}");
        assert!((execution.physics.angular_velocity("body").unwrap() - 45.0).abs() < 1.0e-4);
        assert_eq!(execution.report.physics_gravity, (0.0, -10.0));
    }
}
