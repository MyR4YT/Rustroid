use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use catroid_core::{Expr, Formula, Value};

use crate::runner::{Control, Execution, SceneExecutionSnapshot};
use crate::runner::initial_sprite_state;
use crate::runtime::{RuntimeScene, RuntimeSprite};
use crate::{Brick, Project, RunReport};

pub const DEFAULT_MAX_STEPS: usize = 100_000;
pub const DEFAULT_MAX_FRAMES: usize = 1_000;
const FRAME_SECONDS: f64 = 1.0 / 60.0;

/// Scheduler cooperativo: cada script StartScript recebe uma vez por frame.
#[derive(Debug, Clone)]
pub struct StepRunner {
    seed: u64,
    sensors: BTreeMap<String, Value>,
    inputs: Vec<(usize, crate::events::RuntimeEvent)>,
}

impl StepRunner {
    pub fn new() -> Self {
        Self {
            seed: 0x43_41_54_52_4f_49_44,
            sensors: BTreeMap::new(),
            inputs: Vec::new(),
        }
    }

    pub fn seeded(seed: u64) -> Self {
        Self {
            seed,
            sensors: BTreeMap::new(),
            inputs: Vec::new(),
        }
    }

    pub fn with_sensor(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.sensors.insert(name.into(), value.into());
        self
    }

    pub fn with_tap(self, sprite_name: impl Into<String>) -> Self {
        self.with_tap_at(1, sprite_name)
    }

    pub fn with_tap_at(mut self, frame: usize, sprite_name: impl Into<String>) -> Self {
        self.inputs.push((
            frame,
            crate::events::RuntimeEvent::Tap {
                sprite_name: sprite_name.into(),
            },
        ));
        self
    }

    pub fn with_tap_at_position(mut self, frame: usize, x: f64, y: f64) -> Self {
        self.inputs.push((frame, crate::events::RuntimeEvent::TapAt { x, y }));
        self
    }

    pub fn with_pointer_up(mut self, frame: usize) -> Self {
        self.inputs.push((frame, crate::events::RuntimeEvent::PointerUp));
        self
    }

    pub fn with_pointer_down_at(mut self, frame: usize, pointer: u32, x: f64, y: f64) -> Self {
        self.inputs.push((
            frame,
            crate::events::RuntimeEvent::PointerDown { pointer, x, y },
        ));
        self
    }

    pub fn with_pointer_move_at(mut self, frame: usize, pointer: u32, x: f64, y: f64) -> Self {
        self.inputs.push((
            frame,
            crate::events::RuntimeEvent::PointerMove { pointer, x, y },
        ));
        self
    }

    pub fn with_pointer_up_at(mut self, frame: usize, pointer: u32) -> Self {
        self.inputs.push((
            frame,
            crate::events::RuntimeEvent::PointerUpWithIndex { pointer },
        ));
        self
    }

    pub fn run(
        &self,
        project: &Project,
        scene_name: Option<&str>,
        max_steps: usize,
        max_frames: usize,
    ) -> RunReport {
        let scene = match scene_name {
            Some(name) => project.scenes.iter().find(|scene| scene.name == name),
            None => project.scenes.first(),
        }
        .cloned();
        let mut execution = Execution::new(project, scene, self.seed);
        execution.physics_temporal_scheduling = project_uses_physics(project);
        execution.injected_sensors = self.sensors.clone();
        for (frame, event) in &self.inputs {
            execution
                .scheduled_input_events
                .entry(*frame)
                .or_default()
                .push(event.clone());
        }
        run_scheduler(&mut execution, max_steps, max_frames);
        execution.report
    }

    pub fn run_observed<F>(
        &self,
        project: &Project,
        scene_name: Option<&str>,
        max_steps: usize,
        max_frames: usize,
        mut observer: F,
    ) -> RunReport
    where
        F: FnMut(&mut Execution) -> bool,
    {
        let scene = match scene_name {
            Some(name) => project.scenes.iter().find(|scene| scene.name == name),
            None => project.scenes.first(),
        }
        .cloned();
        let mut execution = Execution::new(project, scene, self.seed);
        execution.physics_temporal_scheduling = project_uses_physics(project);
        execution.injected_sensors = self.sensors.clone();
        for (frame, event) in &self.inputs {
            execution
                .scheduled_input_events
                .entry(*frame)
                .or_default()
                .push(event.clone());
        }
        run_scheduler_observed(&mut execution, max_steps, max_frames, &mut observer);
        execution.report
    }

    pub fn run_default(&self, project: &Project, scene_name: Option<&str>) -> RunReport {
        self.run(project, scene_name, DEFAULT_MAX_STEPS, DEFAULT_MAX_FRAMES)
    }
}

impl Default for StepRunner {
    fn default() -> Self {
        Self::new()
    }
}

fn project_uses_physics(project: &Project) -> bool {
    project
        .scenes
        .iter()
        .flat_map(|scene| &scene.sprites)
        .flat_map(|sprite| &sprite.scripts)
        .flat_map(|script| &script.bricks)
        .any(|brick| {
            matches!(
                brick.kind.as_str(),
                "GlideToBrick"
                    | "SetPhysicsObjectTypeBrick"
                    | "SetVelocityBrick"
                    | "SetGravityBrick"
                    | "TurnLeftSpeedBrick"
                    | "TurnRightSpeedBrick"
                    | "SetMassBrick"
                    | "SetBounceBrick"
                    | "SetFrictionBrick"
            )
        })
}

#[derive(Debug, Clone, Default)]
struct JumpTable {
    if_else: BTreeMap<usize, usize>,
    if_end: BTreeMap<usize, usize>,
    loop_end: BTreeMap<usize, usize>,
    loop_start: BTreeMap<usize, usize>,
}

impl JumpTable {
    fn new(bricks: &[Brick]) -> Self {
        let mut table = Self::default();
        let mut if_stack = Vec::new();
        let mut loop_stack = Vec::new();
        for (index, brick) in bricks.iter().enumerate() {
            match brick.kind.as_str() {
                "IfLogicBeginBrick" | "IfThenLogicBeginBrick" => if_stack.push(index),
                "IfLogicElseBrick" => {
                    if let Some(begin) = if_stack.last().copied() {
                        table.if_else.insert(begin, index);
                    }
                }
                "IfLogicEndBrick" | "IfThenLogicEndBrick" => {
                    if let Some(begin) = if_stack.pop() {
                        table.if_end.insert(begin, index);
                        if let Some(else_index) = table.if_else.get(&begin).copied() {
                            table.if_end.insert(else_index, index);
                        }
                    }
                }
                "RepeatBrick" | "RepeatUntilBrick" | "ForeverBrick" => loop_stack.push(index),
                "LoopEndBrick" | "LoopEndlessBrick" => {
                    if let Some(begin) = loop_stack.pop() {
                        table.loop_end.insert(begin, index);
                        table.loop_start.insert(index, begin);
                    }
                }
                _ => {}
            }
        }
        table
    }
}

#[derive(Debug, Clone, Copy)]
struct LoopState {
    target: usize,
    completed: usize,
}

#[derive(Debug, Clone)]
struct GlideState {
    start_x: f64,
    start_y: f64,
    current_x: f64,
    current_y: f64,
    end_x: f64,
    end_y: f64,
    duration: f64,
    elapsed: f64,
}

#[derive(Debug, Clone)]
struct Task {
    sprite_index: usize,
    script_index: usize,
    pc: usize,
    stopped: bool,
    deleted: bool,
    wait_seconds: Option<f64>,
    glide: Option<GlideState>,
    waiting_for_broadcast: Option<u64>,
    user_defined_inputs: Option<Rc<BTreeMap<String, Value>>>,
    user_defined_parent: Option<usize>,
    user_defined_child: Option<usize>,
    user_defined_invocation: bool,
    user_defined_screen_refresh: bool,
    broadcast_waits: BTreeSet<u64>,
    loops: BTreeMap<usize, LoopState>,
    actions_executed: u64,
    loop_action_revisions: BTreeMap<usize, u64>,
    jumps: Rc<JumpTable>,
}

impl Task {
    fn new(sprite_index: usize, script_index: usize, jumps: Rc<JumpTable>) -> Self {
        Self {
            sprite_index,
            script_index,
            pc: 0,
            stopped: false,
            deleted: false,
            wait_seconds: None,
            glide: None,
            waiting_for_broadcast: None,
            user_defined_inputs: None,
            user_defined_parent: None,
            user_defined_child: None,
            user_defined_invocation: false,
            user_defined_screen_refresh: true,
            broadcast_waits: BTreeSet::new(),
            loops: BTreeMap::new(),
            actions_executed: 0,
            loop_action_revisions: BTreeMap::new(),
            jumps,
        }
    }

    fn restart(&mut self) {
        self.pc = 0;
        self.stopped = false;
        self.wait_seconds = None;
        self.glide = None;
        self.waiting_for_broadcast = None;
        self.user_defined_inputs = None;
        self.user_defined_parent = None;
        self.user_defined_child = None;
        self.user_defined_invocation = false;
        self.user_defined_screen_refresh = true;
        self.broadcast_waits.clear();
        self.loops.clear();
        self.actions_executed = 0;
        self.loop_action_revisions.clear();
    }
}

#[derive(Debug, Clone, PartialEq)]
enum StepOutcome {
    Continue,
    StopTask,
    FinishStage,
    Clone(usize),
    DeleteClone(usize),
    CallUserDefined {
        definition_id: String,
        arguments: Vec<(String, Value)>,
    },
    StartScene(String),
    TransitionScene(String),
}

#[derive(Debug, Clone, Default)]
struct EventSubscriptions {
    broadcasts: BTreeMap<String, Vec<usize>>,
    generic_bounces: BTreeMap<String, Vec<usize>>,
    targeted_bounces: BTreeMap<(String, String), Vec<usize>>,
    taps: BTreeMap<String, Vec<usize>>,
    touch_downs: Vec<usize>,
}

impl EventSubscriptions {
    fn new(scene: &RuntimeScene, task_by_script: &BTreeMap<(usize, usize), usize>) -> Self {
        let mut subscriptions = Self::default();
        for (sprite_index, sprite) in scene.sprites.iter().enumerate() {
            for (script_index, script) in sprite.scripts.iter().enumerate() {
                if script.commented_out {
                    continue;
                }
                let Some(task_index) = task_by_script
                    .get(&(sprite_index, script_index))
                    .copied()
                else {
                    continue;
                };
                match script.kind.as_str() {
                    "BroadcastScript" => {
                        if let Some(message) = &script.broadcast_message {
                            subscriptions
                                .broadcasts
                                .entry(message.clone())
                                .or_default()
                                .push(task_index);
                        }
                    }
                    "WhenBounceOffScript" => {
                        if let Some(target) = &script.bounce_target {
                            subscriptions
                                .targeted_bounces
                                .entry((sprite.name.clone(), target.clone()))
                                .or_default()
                                .push(task_index);
                        } else {
                            subscriptions
                                .generic_bounces
                                .entry(sprite.name.clone())
                                .or_default()
                                .push(task_index);
                        }
                    }
                    "WhenScript" => {
                        subscriptions
                            .taps
                            .entry(sprite.name.clone())
                            .or_default()
                            .push(task_index);
                    }
                    "WhenTouchDownScript" => subscriptions.touch_downs.push(task_index),
                    _ => {}
                }
            }
        }
        subscriptions
    }

    fn register(&mut self, sprite: &RuntimeSprite, first_task_index: usize) {
        for (script_index, script) in sprite.scripts.iter().enumerate() {
            if script.commented_out {
                continue;
            }
            let task_index = first_task_index + script_index;
            match script.kind.as_str() {
                "BroadcastScript" => {
                    if let Some(message) = &script.broadcast_message {
                        self.broadcasts
                            .entry(message.clone())
                            .or_default()
                            .push(task_index);
                    }
                }
                "WhenBounceOffScript" => {
                    if let Some(target) = &script.bounce_target {
                        self.targeted_bounces
                            .entry((sprite.name.clone(), target.clone()))
                            .or_default()
                            .push(task_index);
                    } else {
                        self.generic_bounces
                            .entry(sprite.name.clone())
                            .or_default()
                            .push(task_index);
                    }
                }
                "WhenScript" => {
                    self.taps
                        .entry(sprite.name.clone())
                        .or_default()
                        .push(task_index);
                }
                "WhenTouchDownScript" => self.touch_downs.push(task_index),
                _ => {}
            }
        }
    }

    fn remove_tasks(&mut self, deleted: &BTreeSet<usize>) {
        for tasks in self.broadcasts.values_mut() {
            tasks.retain(|index| !deleted.contains(index));
        }
        for tasks in self.generic_bounces.values_mut() {
            tasks.retain(|index| !deleted.contains(index));
        }
        for tasks in self.targeted_bounces.values_mut() {
            tasks.retain(|index| !deleted.contains(index));
        }
        for tasks in self.taps.values_mut() {
            tasks.retain(|index| !deleted.contains(index));
        }
        self.touch_downs.retain(|index| !deleted.contains(index));
        self.broadcasts.retain(|_, tasks| !tasks.is_empty());
        self.generic_bounces.retain(|_, tasks| !tasks.is_empty());
        self.targeted_bounces.retain(|_, tasks| !tasks.is_empty());
        self.taps.retain(|_, tasks| !tasks.is_empty());
    }
}

#[derive(Debug, Clone, Default)]
struct ConditionDependencies {
    variables: BTreeSet<String>,
    lists: BTreeSet<String>,
    volatile: bool,
    input_driven: bool,
}

impl ConditionDependencies {
    fn from_formula(formula: &Formula) -> Self {
        fn visit(expr: &Expr, dependencies: &mut ConditionDependencies) {
            match expr {
                Expr::Number(_) | Expr::String(_) | Expr::Literal(_) => {}
                Expr::Variable(name) => {
                    dependencies.variables.insert(name.clone());
                }
                Expr::List(name) => {
                    dependencies.lists.insert(name.clone());
                }
                Expr::UserDefinedInput(_) => dependencies.volatile = true,
                Expr::Sensor(name) => match name.as_str() {
                    "COLLIDES_WITH_FINGER"
                    | "FINGER_X"
                    | "FINGER_Y"
                    | "FINGER_TOUCHED"
                    | "NUMBER_CURRENT_TOUCHES"
                    | "LAST_FINGER_INDEX" => {
                        dependencies.input_driven = true;
                    }
                    "X_INCLINATION" | "Y_INCLINATION" | "STAGE_WIDTH" | "STAGE_HEIGHT" => {}
                    _ => dependencies.volatile = true,
                }
                Expr::Collision(_) | Expr::Unsupported { .. } => {
                    dependencies.volatile = true;
                }
                Expr::Unary { expression, .. } => visit(expression, dependencies),
                Expr::Binary { left, right, .. } => {
                    visit(left, dependencies);
                    visit(right, dependencies);
                }
                Expr::Function { function, arguments } => {
                    if matches!(
                        function,
                        catroid_core::Function::MultiFingerX
                            | catroid_core::Function::MultiFingerY
                            | catroid_core::Function::MultiFingerTouched
                            | catroid_core::Function::IndexCurrentTouch
                    ) {
                        dependencies.input_driven = true;
                    } else if !function.is_deterministic() {
                        dependencies.volatile = true;
                    }
                    for argument in arguments {
                        visit(argument, dependencies);
                    }
                }
            }
        }

        let mut dependencies = Self::default();
        visit(formula.root(), &mut dependencies);
        dependencies
    }
}

#[derive(Debug, Clone)]
struct ConditionTrigger {
    task_index: usize,
    sprite_name: String,
    formula: Formula,
    dependencies: ConditionDependencies,
    armed: bool,
    pending: bool,
    delay_remaining: f64,
    skip_first_evaluation: bool,
    input_revision: u64,
}

impl ConditionTrigger {
    fn new(task_index: usize, sprite_name: String, formula: Formula, input_revision: u64) -> Self {
        let delay_remaining = if matches!(formula.root(), Expr::Collision(_)) {
            0.2
        } else {
            0.0
        };
        Self {
            task_index,
            sprite_name,
            dependencies: ConditionDependencies::from_formula(&formula),
            formula,
            armed: true,
            pending: true,
            delay_remaining,
            skip_first_evaluation: false,
            input_revision,
        }
    }

    fn needs_evaluation(&self, execution: &Execution) -> bool {
        self.delay_remaining > 0.0
            || self.pending
            || self.dependencies.volatile
            || (self.dependencies.input_driven && self.input_revision != execution.input_revision)
            || self
                .dependencies
                .variables
                .intersection(&execution.dirty_variables)
                .next()
                .is_some()
            || self
                .dependencies
                .lists
                .intersection(&execution.dirty_lists)
                .next()
                .is_some()
    }
}

fn build_condition_triggers(
    scene: &RuntimeScene,
    task_by_script: &BTreeMap<(usize, usize), usize>,
    input_revision: u64,
) -> Vec<ConditionTrigger> {
    let mut triggers = Vec::new();
    for (sprite_index, sprite) in scene.sprites.iter().enumerate() {
        for (script_index, script) in sprite.scripts.iter().enumerate() {
            if script.kind != "WhenConditionScript" || script.commented_out {
                continue;
            }
            let Some(formula) = &script.condition else {
                continue;
            };
            if let Some(task_index) = task_by_script
                .get(&(sprite_index, script_index))
                .copied()
            {
                triggers.push(ConditionTrigger::new(
                    task_index,
                    sprite.name.clone(),
                    formula.clone(),
                    input_revision,
                ));
            }
        }
    }
    triggers
}

struct SchedulerState {
    tasks: Vec<Task>,
    subscriptions: EventSubscriptions,
    condition_triggers: Vec<ConditionTrigger>,
    jump_tables: BTreeMap<(usize, usize), Rc<JumpTable>>,
}

struct PausedScene {
    execution: SceneExecutionSnapshot,
    scheduler: SchedulerState,
}

impl SchedulerState {
    fn new(execution: &mut Execution) -> Self {
        let scene = execution.scene.as_ref().expect("SchedulerState exige uma cena ativa");
        let mut tasks = Vec::new();
        let mut task_by_script = BTreeMap::new();
        let mut jump_tables = BTreeMap::new();
        for (sprite_index, sprite) in scene.sprites.iter().enumerate() {
            for (script_index, script) in sprite.scripts.iter().enumerate() {
                let jump_key = (sprite.definition_index, script_index);
                let jumps = jump_tables
                    .entry(jump_key)
                    .or_insert_with(|| Rc::new(JumpTable::new(&script.bricks)))
                    .clone();
                let mut task = Task::new(sprite_index, script_index, jumps);
                task.stopped = script.kind != "StartScript" || script.commented_out;
                task_by_script.insert((sprite_index, script_index), tasks.len());
                tasks.push(task);
            }
        }

        let subscriptions = EventSubscriptions::new(scene, &task_by_script);
        let condition_triggers = build_condition_triggers(scene, &task_by_script, execution.input_revision);
        execution.active_tasks = tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| !task.stopped)
            .map(|(index, _)| index)
            .collect();
        Self {
            tasks,
            subscriptions,
            condition_triggers,
            jump_tables,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn switch_scene(
    execution: &mut Execution,
    paused_scenes: &mut BTreeMap<String, PausedScene>,
    name: &str,
    resume_backup: bool,
    tasks: &mut Vec<Task>,
    subscriptions: &mut EventSubscriptions,
    condition_triggers: &mut Vec<ConditionTrigger>,
    jump_tables: &mut BTreeMap<(usize, usize), Rc<JumpTable>>,
) -> Option<SchedulerState> {
    if !execution.scene_exists(name)
        || (resume_backup && execution.current_scene_name() == Some(name))
    {
        if !execution.scene_exists(name) {
            execution.clear_pointer();
        }
        return None;
    }
    let current_name = execution.current_scene_name()?.to_owned();
    let execution_snapshot = execution.capture_scene_snapshot();
    let scheduler = SchedulerState {
        tasks: std::mem::take(tasks),
        subscriptions: std::mem::take(subscriptions),
        condition_triggers: std::mem::take(condition_triggers),
        jump_tables: std::mem::take(jump_tables),
    };
    paused_scenes.insert(
        current_name,
        PausedScene {
            execution: execution_snapshot,
            scheduler,
        },
    );

    if !resume_backup {
        paused_scenes.remove(name);
    } else if let Some(destination) = paused_scenes.remove(name) {
        execution.restore_scene_snapshot(name, destination.execution);
        let mut scheduler = destination.scheduler;
        for trigger in &mut scheduler.condition_triggers {
            trigger.pending = true;
        }
        return Some(scheduler);
    }

    if execution.start_scene(name) {
        Some(SchedulerState::new(execution))
    } else {
        None
    }
}

fn has_scheduler_work(
    execution: &Execution,
    tasks: &[Task],
    condition_triggers: &[ConditionTrigger],
) -> bool {
    !execution.pending_events.is_empty()
        || execution.physics.has_dynamic_work()
        || !execution.pending_input_events.is_empty()
        || !execution.scheduled_input_events.is_empty()
        || !execution.active_tasks.is_empty()
        || condition_triggers.iter().any(|trigger| {
            !tasks.get(trigger.task_index).is_some_and(|task| task.deleted)
                && trigger.needs_evaluation(execution)
        })
}

fn run_scheduler(execution: &mut Execution, max_steps: usize, max_frames: usize) {
    run_scheduler_observed(execution, max_steps, max_frames, &mut |_| false);
}

fn run_scheduler_observed(
    execution: &mut Execution,
    max_steps: usize,
    max_frames: usize,
    observer: &mut dyn FnMut(&mut Execution) -> bool,
) {
    let Some(scene) = execution.scene.as_ref() else {
        execution.report.errors.push("cena inicial ausente".into());
        return;
    };
    execution.report.states = crate::runner::initial_scene_states(&scene);
    execution.rebuild_physics();
    let SchedulerState {
        mut tasks,
        mut subscriptions,
        mut condition_triggers,
        mut jump_tables,
    } = SchedulerState::new(execution);
    let mut paused_scenes = BTreeMap::new();
    let mut skip_observer = true;

    loop {
        let keep_alive = if skip_observer {
            skip_observer = false;
            false
        } else {
            observer(execution)
        };
        if (!has_scheduler_work(execution, &tasks, &condition_triggers) && !keep_alive)
            || execution.report.finished
        {
            break;
        }
        if max_steps == 0 || max_frames == 0 {
            execution.report.stopped_on_limit = true;
            break;
        }
        let mut step_limit = false;
        let mut scene_changed = false;
        let mut scene_resumed = false;
        let frame_task_count = tasks.len();
        let mut next_task_index = 0;
        while let Some(task_index) = execution
            .active_tasks
            .range(next_task_index..)
            .next()
            .copied()
        {
            if task_index >= frame_task_count {
                break;
            }
            next_task_index = task_index + 1;
            if tasks[task_index].stopped || tasks[task_index].deleted {
                execution.active_tasks.remove(&task_index);
                continue;
            }
            if tasks[task_index].user_defined_child.is_some() {
                continue;
            }
            if execution.report.steps >= max_steps {
                step_limit = true;
                break;
            }
            let waiting_user_defined = execution
                .active_tasks
                .iter()
                .filter(|index| {
                    tasks
                        .get(**index)
                        .is_some_and(|task| task.user_defined_child.is_some())
                })
                .count();
            let others_idle = execution.active_tasks.len().saturating_sub(waiting_user_defined) == 1;
            let Some(sprite) = execution
                .scene
                .as_ref()
                .and_then(|scene| scene.sprites.get(tasks[task_index].sprite_index))
                .cloned()
            else {
                execution.active_tasks.remove(&task_index);
                let task = &mut tasks[task_index];
                task.stopped = true;
                finish_task_waits(execution, task);
                continue;
            };
            execution.report.steps += 1;
            execution.active_user_defined_inputs = tasks[task_index].user_defined_inputs.clone();
            let (outcome, task_step_limit) = step_task_frame(
                execution,
                &sprite,
                &mut tasks[task_index],
                others_idle,
                max_steps,
            );
            execution.active_user_defined_inputs = None;
            step_limit |= task_step_limit;
            match outcome {
                StepOutcome::Continue => {}
                StepOutcome::StopTask => {
                    execution.active_tasks.remove(&task_index);
                    let task = &mut tasks[task_index];
                    task.stopped = true;
                    finish_task_waits(execution, task);
                    release_user_defined_parent(&mut tasks, task_index);
                }
                StepOutcome::FinishStage => {
                    execution.active_tasks.remove(&task_index);
                    finish_task_waits(execution, &mut tasks[task_index]);
                    execution.report.finished = true;
                }
                StepOutcome::Clone(source_index) => create_clone(
                    execution,
                    source_index,
                    &mut tasks,
                    &mut subscriptions,
                    &mut condition_triggers,
                    &mut jump_tables,
                ),
                StepOutcome::DeleteClone(source_index) => delete_clone(
                    execution,
                    &mut tasks,
                    source_index,
                    &mut subscriptions,
                    &mut condition_triggers,
                ),
                StepOutcome::CallUserDefined {
                    definition_id,
                    arguments,
                } => call_user_defined(
                    execution,
                    &sprite,
                    task_index,
                    &definition_id,
                    arguments,
                    &mut tasks,
                    &mut jump_tables,
                ),
                StepOutcome::StartScene(scene_name) => {
                    if let Some(state) = switch_scene(
                        execution,
                        &mut paused_scenes,
                        &scene_name,
                        false,
                        &mut tasks,
                        &mut subscriptions,
                        &mut condition_triggers,
                        &mut jump_tables,
                    ) {
                        tasks = state.tasks;
                        subscriptions = state.subscriptions;
                        condition_triggers = state.condition_triggers;
                        jump_tables = state.jump_tables;
                        scene_changed = true;
                    }
                }
                StepOutcome::TransitionScene(scene_name) => {
                    let resumes_before = execution.report.scene_resumes;
                    if let Some(state) = switch_scene(
                        execution,
                        &mut paused_scenes,
                        &scene_name,
                        true,
                        &mut tasks,
                        &mut subscriptions,
                        &mut condition_triggers,
                        &mut jump_tables,
                    ) {
                        tasks = state.tasks;
                        subscriptions = state.subscriptions;
                        condition_triggers = state.condition_triggers;
                        jump_tables = state.jump_tables;
                        scene_changed = true;
                        scene_resumed = execution.report.scene_resumes > resumes_before;
                    }
                }
            }
            if scene_changed {
                break;
            }
            dispatch_pending_events(execution, &subscriptions, &mut tasks);
        }
        if execution.report.finished {
            // FinishStage também precisa entregar o estado terminal para uma
            // sessão live; sem este callback, o worker fecha antes do último snapshot.
            observer(execution);
            break;
        }
        if step_limit {
            execution.report.stopped_on_limit = true;
            break;
        }
        dispatch_scheduled_input(execution, &subscriptions, &mut tasks);
        if scene_changed {
            if scene_resumed {
                evaluate_condition_triggers(execution, &mut tasks, &mut condition_triggers);
            }
            execution.step_physics();
            dispatch_pending_events(execution, &subscriptions, &mut tasks);
            execution.report.frames += 1;
            execution.elapsed_seconds += FRAME_SECONDS;
            if execution.report.frames >= max_frames
                && (has_scheduler_work(execution, &tasks, &condition_triggers) || keep_alive)
            {
                execution.report.stopped_on_limit = true;
                break;
            }
            // Não apresente o estado recém-criado antes do primeiro passo da
            // cena: looks/tamanhos/overlays ainda podem estar no default.
            skip_observer = true;
            continue;
        }
        evaluate_condition_triggers(execution, &mut tasks, &mut condition_triggers);
        execution.step_physics();
        dispatch_pending_events(execution, &subscriptions, &mut tasks);
        execution.report.frames += 1;
        execution.elapsed_seconds += FRAME_SECONDS;
        if execution.report.frames >= max_frames
            && (has_scheduler_work(execution, &tasks, &condition_triggers) || keep_alive)
        {
            execution.report.stopped_on_limit = true;
            break;
        }
    }

    if execution.report.finished {
        for task in &mut tasks {
            task.stopped = true;
        }
    }
    if execution.report.finished {
        execution.active_tasks.clear();
    }
    execution.report.active_scripts = execution.active_tasks.len();
    execution.report.global_variables = execution.globals.clone();
    execution.report.global_lists = crate::runner::owned_lists(&execution.global_lists);
    execution.report.global_dictionaries = crate::runner::owned_dictionaries(&execution.global_dictionaries);
    execution.report.sprite_variables = execution.locals.clone();
    execution.report.sprite_lists = crate::runner::owned_local_lists(&execution.local_lists);
    execution.sync_physics_report();
    deduplicate_report(&mut execution.report);
}

fn dispatch_scheduled_input(
    execution: &mut Execution,
    subscriptions: &EventSubscriptions,
    tasks: &mut [Task],
) {
    let next_frame = execution.report.frames + 1;
    if let Some(events) = execution.scheduled_input_events.remove(&next_frame) {
        execution.pending_input_events.extend(events);
    }
    if !execution.pending_input_events.is_empty() {
        execution
            .pending_events
            .append(&mut execution.pending_input_events);
        dispatch_pending_events(execution, subscriptions, tasks);
    }
}

fn dispatch_pending_events(
    execution: &mut Execution,
    subscriptions: &EventSubscriptions,
    tasks: &mut [Task],
) {
    for event in std::mem::take(&mut execution.pending_events) {
        match event {
            crate::events::RuntimeEvent::Broadcast(message) => {
                restart_receivers(
                    execution,
                    tasks,
                    subscriptions.broadcasts.get(&message),
                    None,
                );
            }
            crate::events::RuntimeEvent::BroadcastWait { id, message } => {
                restart_receivers(
                    execution,
                    tasks,
                    subscriptions.broadcasts.get(&message),
                    Some(id),
                );
            }
            crate::events::RuntimeEvent::BounceOffEdge { bouncing_sprite } => {
                restart_receivers(
                    execution,
                    tasks,
                    subscriptions.generic_bounces.get(&bouncing_sprite),
                    None,
                );
            }
            crate::events::RuntimeEvent::BounceOffSprite {
                bouncing_sprite,
                other_sprite,
            } => {
                restart_receivers(
                    execution,
                    tasks,
                    subscriptions
                        .targeted_bounces
                        .get(&(bouncing_sprite.clone(), other_sprite)),
                    None,
                );
                restart_receivers(
                    execution,
                    tasks,
                    subscriptions.generic_bounces.get(&bouncing_sprite),
                    None,
                );
            }
            crate::events::RuntimeEvent::Tap { sprite_name } => {
                execution.report.tap_events += 1;
                restart_receivers(
                    execution,
                    tasks,
                    subscriptions.taps.get(&sprite_name),
                    None,
                );
            }
            crate::events::RuntimeEvent::TapAt { x, y } => {
                dispatch_pointer_down(execution, subscriptions, tasks, 0, x, y);
            }
            crate::events::RuntimeEvent::PointerDown { pointer, x, y } => {
                dispatch_pointer_down(execution, subscriptions, tasks, pointer, x, y);
            }
            crate::events::RuntimeEvent::PointerMove { pointer, x, y } => {
                execution.move_pointer(pointer, x, y);
            }
            crate::events::RuntimeEvent::PointerUp => {
                execution.release_pointer(0);
            }
            crate::events::RuntimeEvent::PointerUpWithIndex { pointer } => {
                execution.release_pointer(pointer);
            }
        }
    }
}

fn dispatch_pointer_down(
    execution: &mut Execution,
    subscriptions: &EventSubscriptions,
    tasks: &mut [Task],
    pointer: u32,
    x: f64,
    y: f64,
) {
    if !execution.set_pointer(pointer, x, y) {
        return;
    }
    execution.report.pointer_taps += 1;
    restart_receivers(
        execution,
        tasks,
        Some(&subscriptions.touch_downs),
        None,
    );
    if let Some(sprite_name) = execution.sprite_at_point(x, y) {
        execution.report.pointer_hits += 1;
        execution.report.pointer_targets.push(sprite_name.clone());
        restart_receivers(
            execution,
            tasks,
            subscriptions.taps.get(&sprite_name),
            None,
        );
    }
}

fn restart_receivers(
    execution: &mut Execution,
    tasks: &mut [Task],
    receivers: Option<&Vec<usize>>,
    wait_id: Option<u64>,
) {
    let Some(receivers) = receivers else {
        return;
    };
    for task_index in receivers {
        restart_task(execution, tasks, *task_index, wait_id);
    }
}

fn restart_task(
    execution: &mut Execution,
    tasks: &mut [Task],
    task_index: usize,
    wait_id: Option<u64>,
) {
    cancel_user_defined_child(execution, tasks, task_index);
    let Some(task) = tasks.get_mut(task_index) else {
        return;
    };
    if task.deleted {
        return;
    }
    finish_task_waits(execution, task);
    task.restart();
    execution.active_tasks.insert(task_index);
    if let Some(id) = wait_id {
        task.broadcast_waits.insert(id);
        *execution.broadcast_waiters.entry(id).or_insert(0) += 1;
    }
    execution.report.event_scripts_started += 1;
}

fn finish_task_waits(execution: &mut Execution, task: &mut Task) {
    for id in std::mem::take(&mut task.broadcast_waits) {
        let finished = if let Some(remaining) = execution.broadcast_waiters.get_mut(&id) {
            *remaining = remaining.saturating_sub(1);
            *remaining == 0
        } else {
            false
        };
        if finished {
            execution.broadcast_waiters.remove(&id);
        }
    }
}

fn cancel_user_defined_child(execution: &mut Execution, tasks: &mut [Task], parent_index: usize) {
    let Some(child_index) = tasks
        .get_mut(parent_index)
        .and_then(|parent| parent.user_defined_child.take())
    else {
        return;
    };
    let mut pending = vec![child_index];
    while let Some(index) = pending.pop() {
        if let Some(task) = tasks.get_mut(index) {
            pending.extend(task.user_defined_child.take());
            task.user_defined_parent = None;
            task.stopped = true;
            finish_task_waits(execution, task);
            execution.active_tasks.remove(&index);
        }
    }
}

fn call_user_defined(
    execution: &mut Execution,
    sprite: &RuntimeSprite,
    parent_index: usize,
    definition_id: &str,
    arguments: Vec<(String, Value)>,
    tasks: &mut Vec<Task>,
    jump_tables: &mut BTreeMap<(usize, usize), Rc<JumpTable>>,
) {
    let Some((script_index, script)) = sprite.scripts.iter().enumerate().find(|(_, script)| {
        script.kind == "UserDefinedScript"
            && script.user_defined_brick_id.as_deref() == Some(definition_id)
            && !script.commented_out
    }) else {
        execution.report.errors.push(format!(
            "{}: UserDefinedScript não encontrado para ID {definition_id}",
            sprite.name
        ));
        return;
    };
    let input_names = script.user_defined_inputs.clone();
    let screen_refresh = script.user_defined_screen_refresh;
    let mut inputs = BTreeMap::new();
    for (index, name) in input_names.iter().enumerate() {
        let value = arguments
            .iter()
            .find(|(argument_name, _)| argument_name == name)
            .map(|(_, value)| value.clone())
            .or_else(|| arguments.get(index).map(|(_, value)| value.clone()))
            .unwrap_or(Value::Number(0.0));
        inputs.insert(name.clone(), value);
    }
    let jumps = jump_tables
        .entry((sprite.definition_index, script_index))
        .or_insert_with(|| Rc::new(JumpTable::new(&script.bricks)))
        .clone();
    let mut child = Task::new(tasks[parent_index].sprite_index, script_index, jumps);
    child.user_defined_inputs = Some(Rc::new(inputs));
    child.user_defined_parent = Some(parent_index);
    child.user_defined_invocation = true;
    child.user_defined_screen_refresh = screen_refresh;
    let child_index = tasks.len();
    tasks.push(child);
    execution.active_tasks.insert(child_index);
    tasks[parent_index].user_defined_child = Some(child_index);
}

fn release_user_defined_parent(tasks: &mut [Task], child_index: usize) {
    let Some(parent_index) = tasks
        .get_mut(child_index)
        .and_then(|child| child.user_defined_parent.take())
    else {
        return;
    };
    if let Some(parent) = tasks.get_mut(parent_index) {
        if parent.user_defined_child == Some(child_index) {
            parent.user_defined_child = None;
        }
    }
}

fn create_clone(
    execution: &mut Execution,
    source_index: usize,
    tasks: &mut Vec<Task>,
    subscriptions: &mut EventSubscriptions,
    condition_triggers: &mut Vec<ConditionTrigger>,
    jump_tables: &mut BTreeMap<(usize, usize), Rc<JumpTable>>,
) {
    let Some(source) = execution
        .scene
        .as_ref()
        .and_then(|scene| scene.sprites.get(source_index))
        .cloned()
    else {
        return;
    };
    let Some((instance_index, instance_name)) = execution
        .scene
        .as_mut()
        .and_then(|scene| scene.clone_instance(source_index))
    else {
        return;
    };
    let instance = execution
        .scene
        .as_ref()
        .and_then(|scene| scene.sprites.get(instance_index))
        .cloned()
        .expect("a instância recém-criada deve existir");

    let mut state = execution
        .report
        .states
        .get(&source.name)
        .cloned()
        .unwrap_or_else(|| initial_sprite_state(&instance));
    let source_z = execution
        .report
        .states
        .get(&source.name)
        .map_or(3, |state| state.z_index);
    for other in execution.report.states.values_mut() {
        if other.z_index >= source_z {
            other.z_index += 1;
        }
    }
    state.z_index = source_z;
    let source_kind = execution.physics.body_type(&source.name);
    let source_material = execution.physics.material(&source.name);
    let source_velocity = execution.physics.velocity(&source.name);
    let source_angular_velocity = execution.physics.angular_velocity(&source.name);
    execution.report.states.insert(instance_name.clone(), state);
    if let Some(kind) = source_kind {
        execution.register_physics_sprite(&instance_name, kind);
        if let Some((mass, friction, restitution)) = source_material {
            execution.physics.set_mass(&instance_name, mass);
            execution.physics.set_friction(&instance_name, friction);
            execution.physics.set_restitution(&instance_name, restitution);
        }
        if let Some((x, y)) = source_velocity {
            execution.physics.set_velocity(&instance_name, x, y);
        }
        if let Some(angular) = source_angular_velocity {
            execution.physics.set_angular_velocity(&instance_name, angular);
        }
    }
    let variables = execution.locals.get(&source.name).cloned().unwrap_or_default();
    execution.locals.insert(instance_name.clone(), variables);
    let lists = execution.local_lists.get(&source.name).cloned().unwrap_or_default();
    execution.local_lists.insert(instance_name.clone(), lists);
    let dictionaries = execution.local_dictionaries.get(&source.name).cloned().unwrap_or_default();
    execution.local_dictionaries.insert(instance_name.clone(), dictionaries);

    let first_task_index = tasks.len();
    for (script_index, script) in instance.scripts.iter().enumerate() {
        let jump_key = (instance.definition_index, script_index);
        let jumps = jump_tables
            .entry(jump_key)
            .or_insert_with(|| Rc::new(JumpTable::new(&script.bricks)))
            .clone();
        let mut task = Task::new(instance_index, script_index, jumps);
        task.stopped = script.kind != "WhenClonedScript" || script.commented_out;
        if !task.stopped {
            execution.active_tasks.insert(first_task_index + script_index);
            execution.report.clone_scripts_started += 1;
        }
        tasks.push(task);
    }
    subscriptions.register(&instance, first_task_index);

    for (script_index, script) in instance.scripts.iter().enumerate() {
        if script.kind != "WhenConditionScript" || script.commented_out {
            continue;
        }
        if let Some(formula) = &script.condition {
            let mut trigger = ConditionTrigger::new(
                first_task_index + script_index,
                instance_name.clone(),
                formula.clone(),
                execution.input_revision,
            );
            trigger.skip_first_evaluation = true;
            condition_triggers.push(trigger);
        }
    }

    execution.report.clones_created += 1;
    execution.report.active_clones += 1;
    execution.report.peak_clones = execution.report.peak_clones.max(execution.report.active_clones);
}

fn delete_clone(
    execution: &mut Execution,
    tasks: &mut [Task],
    instance_index: usize,
    subscriptions: &mut EventSubscriptions,
    condition_triggers: &mut Vec<ConditionTrigger>,
) {
    let Some(instance) = execution
        .scene
        .as_ref()
        .and_then(|scene| scene.sprites.get(instance_index))
        .cloned()
    else {
        return;
    };
    if !instance.is_clone || !instance.active {
        return;
    }

    for (task_index, task) in tasks
        .iter_mut()
        .enumerate()
        .filter(|(_, task)| task.sprite_index == instance_index)
    {
        execution.active_tasks.remove(&task_index);
        finish_task_waits(execution, task);
        task.deleted = true;
        task.stopped = true;
    }
    let deleted_tasks: BTreeSet<usize> = tasks
        .iter()
        .enumerate()
        .filter(|(_, task)| task.sprite_index == instance_index && task.deleted)
        .map(|(index, _)| index)
        .collect();
    subscriptions.remove_tasks(&deleted_tasks);
    condition_triggers.retain(|trigger| !deleted_tasks.contains(&trigger.task_index));
    if execution
        .scene
        .as_mut()
        .is_some_and(|scene| scene.delete_instance(instance_index))
    {
        execution.report.clones_deleted += 1;
        execution.report.active_clones = execution.report.active_clones.saturating_sub(1);
        execution.remove_physics_sprite(&instance.name);
        let removed_z = execution
            .report
            .states
            .remove(&instance.name)
            .map(|state| state.z_index);
        if let Some(removed_z) = removed_z {
            for state in execution.report.states.values_mut() {
                if state.z_index > removed_z {
                    state.z_index -= 1;
                }
            }
        }
        execution.locals.remove(&instance.name);
        execution.local_lists.remove(&instance.name);
        execution.remove_text_for_sprite(&instance.name);
    }
}

fn evaluate_condition_triggers(
    execution: &mut Execution,
    tasks: &mut [Task],
    condition_triggers: &mut [ConditionTrigger],
) {
    for trigger in condition_triggers.iter_mut() {
        if trigger.skip_first_evaluation {
            trigger.skip_first_evaluation = false;
            continue;
        }
        if tasks.get(trigger.task_index).is_some_and(|task| task.deleted) {
            continue;
        }
        if !trigger.needs_evaluation(execution) {
            continue;
        }
        if trigger.delay_remaining > 0.0 {
            trigger.delay_remaining -= FRAME_SECONDS;
            if trigger.delay_remaining > 0.0 {
                continue;
            }
        }
        trigger.pending = false;
        trigger.input_revision = execution.input_revision;
        execution.report.condition_evaluations += 1;
        match execution.eval(&trigger.sprite_name, &trigger.formula) {
            Ok(value) => {
                if trace_sprite(&trigger.sprite_name) {
                    eprintln!(
                        "TRACE gatilho {} => {:?}; locais={:?}",
                        trigger.sprite_name,
                        value,
                        execution.locals.get(&trigger.sprite_name)
                    );
                }
                let number = value.number();
                if number.is_nan() {
                    continue;
                }
                if number as i32 != 0 {
                    if trigger.armed {
                        restart_task(execution, tasks, trigger.task_index, None);
                        trigger.armed = false;
                    }
                } else {
                    trigger.armed = true;
                }
            }
            Err(error) => {
                execution.report.errors.push(format!(
                    "{}: condição: {error}",
                    trigger.sprite_name
                ));
            }
        }
    }
    execution.dirty_variables.clear();
    execution.dirty_lists.clear();
}

fn advance_glide(execution: &mut Execution, sprite_name: &str, task: &mut Task) -> bool {
    let Some(glide) = task.glide.as_mut() else {
        return true;
    };
    let actual = execution.report.states.get(sprite_name).cloned().unwrap_or_default();
    if (actual.x - glide.current_x).abs() > 0.1 || (actual.y - glide.current_y).abs() > 0.1 {
        let remaining = (glide.duration - glide.elapsed).max(0.0);
        if remaining <= 0.0 {
            execution.finish_glide(sprite_name);
            return true;
        }
        glide.start_x = actual.x;
        glide.start_y = actual.y;
        glide.duration = remaining;
        glide.elapsed = 0.0;
        execution.start_glide(
            sprite_name,
            (glide.end_x - glide.start_x) / remaining,
            (glide.end_y - glide.start_y) / remaining,
        );
    }

    glide.elapsed += FRAME_SECONDS;
    let percent = (glide.elapsed / glide.duration).clamp(0.0, 1.0);
    let x = glide.start_x + (glide.end_x - glide.start_x) * percent;
    let y = glide.start_y + (glide.end_y - glide.start_y) * percent;
    execution.set_position(sprite_name, x, y);
    glide.current_x = x;
    glide.current_y = y;
    if percent >= 1.0 {
        execution.finish_glide(sprite_name);
        true
    } else {
        false
    }
}

pub(crate) fn trace_sprite_for_runner(sprite: &str) -> bool {
    trace_sprite(sprite)
}

fn trace_sprite(sprite: &str) -> bool {
    static TRACE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let Some(trace) = TRACE
        .get_or_init(|| std::env::var_os("CATROID_TRACE_SPRITE").map(|name| name.to_string_lossy().into_owned()))
        .as_deref()
    else {
        return false;
    };
    sprite == trace
        || sprite
            .strip_prefix(trace)
            .is_some_and(|suffix| suffix.starts_with("-c"))
}

fn sprite_uses_temporal_physics(execution: &Execution, sprite: &RuntimeSprite) -> bool {
    if !execution.physics_temporal_scheduling {
        return false;
    }
    execution.sprite_uses_physics(&sprite.name)
        || execution
            .physics
            .body_type(&sprite.name)
            .is_some_and(|kind| kind != crate::PhysicsObjectType::None)
        || sprite.scripts.iter().any(|script| {
            script
                .bricks
                .iter()
                .any(|brick| brick.kind == "GlideToBrick")
        })
}

fn task_in_loop_body(task: &Task, pc: usize) -> bool {
    task.jumps
        .loop_start
        .iter()
        .any(|(end, start)| pc > *start && pc < *end)
}

fn step_task_frame(
    execution: &mut Execution,
    sprite: &RuntimeSprite,
    task: &mut Task,
    others_idle: bool,
    max_steps: usize,
) -> (StepOutcome, bool) {
    let temporal_physics = sprite_uses_temporal_physics(execution, sprite);
    loop {
        let Some(script) = sprite.scripts.get(task.script_index) else {
            return (StepOutcome::StopTask, false);
        };
        let before_pc = task.pc;
        let before_kind = script.bricks.get(before_pc).map(|brick| brick.kind.as_str());
        let loop_body = task_in_loop_body(task, before_pc);
        let before_executed = execution.report.executed_bricks;
        let outcome = step_task(execution, sprite, task, others_idle, temporal_physics);
        if outcome != StepOutcome::Continue {
            return (outcome, false);
        }
        let structural = matches!(
            before_kind,
            Some(
                "IfLogicBeginBrick"
                    | "IfThenLogicBeginBrick"
                    | "IfLogicElseBrick"
                    | "IfLogicEndBrick"
                    | "IfThenLogicEndBrick"
                    | "RepeatBrick"
                    | "RepeatUntilBrick"
                    | "ForeverBrick"
                    | "LoopEndBrick"
                    | "LoopEndlessBrick"
            )
        ) || (before_kind == Some("WaitUntilBrick") && task.pc == before_pc + 1);
        if !structural && execution.report.executed_bricks > before_executed {
            task.actions_executed += 1;
        }
        if matches!(before_kind, Some("RepeatBrick" | "RepeatUntilBrick" | "ForeverBrick")) {
            if task.pc == before_pc + 1 {
                task.loop_action_revisions.insert(before_pc, task.actions_executed);
            } else {
                task.loop_action_revisions.remove(&before_pc);
            }
        }
        let empty_loop = if matches!(before_kind, Some("LoopEndBrick" | "LoopEndlessBrick")) {
            let start = task.jumps.loop_start.get(&before_pc).copied();
            if task.pc != before_pc + 1 {
                let previous = start.and_then(|start| task.loop_action_revisions.get(&start).copied());
                let had_action = previous.is_some_and(|revision| task.actions_executed > revision);
                if let (Some(start), Some(_)) = (start, previous) {
                    task.loop_action_revisions.insert(start, task.actions_executed);
                }
                !had_action
            } else {
                if let Some(start) = start {
                    task.loop_action_revisions.remove(&start);
                }
                false
            }
        } else {
            false
        };
        let loop_iteration = matches!(before_kind, Some("LoopEndBrick" | "LoopEndlessBrick"))
            && task.pc != before_pc + 1;
        let waiting_for_condition = matches!(before_kind, Some("WaitUntilBrick" | "WaitTillIdleBrick"))
            && task.pc == before_pc;
        let blocked = task.wait_seconds.is_some()
            || task.waiting_for_broadcast.is_some()
            || task.glide.is_some()
            || waiting_for_condition;
        let dispatch_event = before_kind == Some("BroadcastBrick");
        let yields = if task.user_defined_invocation && !task.user_defined_screen_refresh {
            blocked || dispatch_event
        } else {
            // No corpo do loop, a sequência instantânea avança no mesmo update.
            // Fora dele, SequenceAction continua cedendo uma ação comum por frame.
            loop_iteration || empty_loop || blocked || dispatch_event || (!loop_body && !structural)
        };
        if trace_sprite(&sprite.name) && matches!(before_kind, Some("LoopEndBrick" | "LoopEndlessBrick")) {
            eprintln!(
                "TRACE LOOP frame={} sprite={} pc={} actions={} revisões={:?} empty={} yields={}",
                execution.report.frames,
                sprite.name,
                before_pc,
                task.actions_executed,
                task.loop_action_revisions,
                empty_loop,
                yields
            );
        }
        if yields {
            return (StepOutcome::Continue, false);
        }
        if execution.report.steps >= max_steps {
            return (StepOutcome::Continue, true);
        }
        execution.report.steps += 1;
    }
}

fn step_task(
    execution: &mut Execution,
    sprite: &RuntimeSprite,
    task: &mut Task,
    others_idle: bool,
    temporal_physics: bool,
) -> StepOutcome {
    if let Some(id) = task.waiting_for_broadcast {
        if execution.broadcast_waiters.get(&id).copied().unwrap_or(0) > 0 {
            return StepOutcome::Continue;
        }
        task.waiting_for_broadcast = None;
        task.pc += 1;
        return StepOutcome::Continue;
    }
    if task.glide.is_some() {
        if advance_glide(execution, &sprite.name, task) {
            task.glide = None;
            task.pc += 1;
            if temporal_physics && !task_in_loop_body(task, task.pc - 1) {
                return step_task(execution, sprite, task, others_idle, temporal_physics);
            }
        }
        return StepOutcome::Continue;
    }
    if let Some(remaining) = task.wait_seconds.as_mut() {
        *remaining -= FRAME_SECONDS;
        if *remaining > 0.0 {
            return StepOutcome::Continue;
        }
        task.wait_seconds = None;
        task.pc += 1;
        if temporal_physics && !task_in_loop_body(task, task.pc - 1) {
            return step_task(execution, sprite, task, others_idle, temporal_physics);
        }
        return StepOutcome::Continue;
    }

    let Some(script) = sprite.scripts.get(task.script_index) else {
        task.stopped = true;
        return StepOutcome::StopTask;
    };
    let Some(brick) = script.bricks.get(task.pc).cloned() else {
        task.stopped = true;
        return StepOutcome::StopTask;
    };
    let sprite_name = sprite.name.clone();
    if brick.commented_out {
        task.pc += 1;
        return StepOutcome::Continue;
    }
    if !is_step_supported(&brick.kind) {
        execution
            .report
            .unsupported_bricks
            .push(format!("{sprite_name}::{}", brick.kind));
        task.pc += 1;
        return StepOutcome::Continue;
    }
    execution.report.executed_bricks += 1;
    if trace_sprite(&sprite_name) {
        eprintln!(
            "TRACE frame={} sprite={} script={} pc={} brick={}",
            execution.report.frames, sprite_name, task.script_index, task.pc, brick.kind
        );
    }

    match brick.kind.as_str() {
        "IfLogicBeginBrick" | "IfThenLogicBeginBrick" => {
            match eval_if_condition(execution, &sprite_name, &brick) {
                Some(true) => task.pc += 1,
                Some(false) => {
                    if let Some(else_index) = task.jumps.if_else.get(&task.pc).copied() {
                        task.pc = else_index + 1;
                    } else if let Some(end_index) = task.jumps.if_end.get(&task.pc).copied() {
                        task.pc = end_index + 1;
                    } else {
                        execution.report.errors.push(format!(
                            "{sprite_name}: {} sem fechamento",
                            brick.kind
                        ));
                        task.pc += 1;
                    }
                }
                None => {
                    // IfLogicAction termina sem executar qualquer ramo quando
                    // interpretDouble falha ou retorna NaN.
                    task.pc = task
                        .jumps
                        .if_end
                        .get(&task.pc)
                        .map_or(task.pc + 1, |end| end + 1);
                }
            }
            StepOutcome::Continue
        }
        "IfLogicElseBrick" => {
            task.pc = task
                .jumps
                .if_end
                .get(&task.pc)
                .map_or(task.pc + 1, |end| end + 1);
            StepOutcome::Continue
        }
        "IfLogicEndBrick" | "IfThenLogicEndBrick" => {
            task.pc += 1;
            StepOutcome::Continue
        }
        "RepeatBrick" => {
            let target = match execution.eval_optional(
                &sprite_name,
                brick.formulas.get("TIMES_TO_REPEAT"),
            ) {
                Ok(value) => (value.number() as i32).max(0) as usize,
                Err(error) => {
                    execution.report.errors.push(format!("{sprite_name}: {error}"));
                    0
                }
            };
            let start = task.pc;
            task.loops.insert(start, LoopState { target, completed: 0 });
            if target == 0 {
                task.pc = task
                    .jumps
                    .loop_end
                    .get(&start)
                    .map_or(start + 1, |end| end + 1);
            } else {
                task.pc += 1;
            }
            StepOutcome::Continue
        }
        "RepeatUntilBrick" => {
            if eval_condition(execution, &sprite_name, &brick, "REPEAT_UNTIL_CONDITION", true) {
                task.pc = task
                    .jumps
                    .loop_end
                    .get(&task.pc)
                    .map_or(task.pc + 1, |end| end + 1);
            } else {
                task.pc += 1;
            }
            StepOutcome::Continue
        }
        "ForeverBrick" => {
            task.pc += 1;
            StepOutcome::Continue
        }
        "LoopEndBrick" | "LoopEndlessBrick" => {
            let end = task.pc;
            let Some(start) = task.jumps.loop_start.get(&end).copied() else {
                execution.report.errors.push(format!(
                    "{sprite_name}: {} sem início de loop",
                    brick.kind
                ));
                task.pc += 1;
                return StepOutcome::Continue;
            };
            match script.bricks[start].kind.as_str() {
                "ForeverBrick" => task.pc = start + 1,
                "RepeatBrick" => {
                    if let Some(state) = task.loops.get_mut(&start) {
                        state.completed += 1;
                        if state.completed < state.target {
                            task.pc = start + 1;
                        } else {
                            task.loops.remove(&start);
                            task.pc += 1;
                        }
                    } else {
                        task.pc += 1;
                    }
                }
                "RepeatUntilBrick" => {
                    if eval_condition(
                        execution,
                        &sprite_name,
                        &script.bricks[start],
                        "REPEAT_UNTIL_CONDITION",
                        true,
                    ) {
                        task.pc += 1;
                    } else {
                        task.pc = start + 1;
                    }
                }
                _ => task.pc += 1,
            }
            StepOutcome::Continue
        }
        "GlideToBrick" => {
            let duration = execution.eval_optional(
                &sprite_name,
                brick.formulas.get("DURATION_IN_SECONDS"),
            );
            let end_x = execution.eval_optional(&sprite_name, brick.formulas.get("X_DESTINATION"));
            let end_y = execution.eval_optional(&sprite_name, brick.formulas.get("Y_DESTINATION"));
            match (duration, end_x, end_y) {
                (Ok(duration), Ok(end_x), Ok(end_y)) => {
                    let duration = duration.number();
                    let end_x = end_x.number();
                    let end_y = end_y.number();
                    let start = execution.report.states.get(&sprite_name).cloned().unwrap_or_default();
                    if !duration.is_finite() || duration <= 0.0 || !end_x.is_finite() || !end_y.is_finite() {
                        execution.set_position(&sprite_name, end_x, end_y);
                        task.pc += 1;
                    } else if start.x == end_x && start.y == end_y {
                        task.pc += 1;
                    } else {
                        task.glide = Some(GlideState {
                            start_x: start.x,
                            start_y: start.y,
                            current_x: start.x,
                            current_y: start.y,
                            end_x,
                            end_y,
                            duration,
                            elapsed: 0.0,
                        });
                        execution.start_glide(
                            &sprite_name,
                            (end_x - start.x) / duration,
                            (end_y - start.y) / duration,
                        );
                    }
                }
                (duration, end_x, end_y) => {
                    for result in [duration, end_x, end_y] {
                        if let Err(error) = result {
                            execution.report.errors.push(format!("{sprite_name}: {error}"));
                        }
                    }
                    task.pc += 1;
                }
            }
            StepOutcome::Continue
        }
        "WaitBrick" => {
            match execution.eval_optional(
                &sprite_name,
                brick.formulas.get("TIME_TO_WAIT_IN_SECONDS"),
            ) {
                Ok(value) => {
                    let seconds = value.number();
                    if seconds.is_nan() || seconds <= 0.0 {
                        task.pc += 1;
                        if temporal_physics && !task_in_loop_body(task, task.pc - 1) {
                            return step_task(execution, sprite, task, others_idle, temporal_physics);
                        }
                    } else {
                        task.wait_seconds = Some(if temporal_physics {
                            (seconds - FRAME_SECONDS).max(0.0)
                        } else {
                            seconds
                        });
                    }
                }
                Err(error) => {
                    execution.report.errors.push(format!("{sprite_name}: {error}"));
                    task.pc += 1;
                }
            }
            StepOutcome::Continue
        }
        "WaitUntilBrick" => {
            if eval_if_condition(execution, &sprite_name, &brick).unwrap_or(false) {
                task.pc += 1;
            }
            StepOutcome::Continue
        }
        "WaitTillIdleBrick" => {
            if others_idle {
                task.pc += 1;
            }
            StepOutcome::Continue
        }
        "CloneBrick" => {
            task.pc += 1;
            let template = match brick.clone_target.as_deref() {
                Some(target) => execution.scene.as_ref().and_then(|scene| {
                    scene.sprites.iter().position(|sprite| !sprite.is_clone && sprite.name == target)
                }),
                None => Some(task.sprite_index),
            };
            match template {
                Some(template_index) => StepOutcome::Clone(template_index),
                None => {
                    execution.report.errors.push(format!(
                        "{sprite_name}: CloneBrick sem objetoToClone válido: {}",
                        brick.clone_target.unwrap_or_default()
                    ));
                    StepOutcome::Continue
                }
            }
        }
        "DeleteThisCloneBrick" => {
            task.pc += 1;
            if sprite.is_clone {
                StepOutcome::DeleteClone(task.sprite_index)
            } else {
                StepOutcome::Continue
            }
        }
        "UserDefinedBrick" => {
            task.pc += 1;
            let mut arguments = Vec::with_capacity(brick.user_defined_arguments.len());
            for (name, formula) in &brick.user_defined_arguments {
                let value = match execution.eval(&sprite_name, formula) {
                    Ok(value) => value,
                    Err(error) => {
                        execution.report.errors.push(format!("{sprite_name}: {error}"));
                        Value::Number(0.0)
                    }
                };
                arguments.push((name.clone(), value));
            }
            StepOutcome::CallUserDefined {
                definition_id: brick.user_defined_brick_id.clone().unwrap_or_default(),
                arguments,
            }
        }
        "SceneStartBrick" | "SceneTransitionBrick" => {
            task.pc += 1;
            match brick.scene_name.clone() {
                Some(scene_name) if brick.kind == "SceneStartBrick" => {
                    StepOutcome::StartScene(scene_name)
                }
                Some(scene_name) => StepOutcome::TransitionScene(scene_name),
                None => StepOutcome::Continue,
            }
        }
        "PlaySoundAndWaitBrick" => {
            match execution.request_sound(&sprite_name, &brick, true) {
                Ok(Some(duration)) if duration > 0.0 => {
                    task.wait_seconds = Some(duration);
                }
                Ok(_) => task.pc += 1,
                Err(error) => {
                    execution.report.errors.push(format!("{sprite_name}: {error}"));
                    task.pc += 1;
                }
            }
            StepOutcome::Continue
        }
        "BroadcastWaitBrick" => {
            let Some(message) = brick.broadcast_message.clone() else {
                task.pc += 1;
                return StepOutcome::Continue;
            };
            let id = execution.next_broadcast_id;
            execution.next_broadcast_id += 1;
            execution.broadcast_waiters.insert(id, 0);
            execution.report.broadcasts_sent += 1;
            execution.pending_events.push(
                crate::events::RuntimeEvent::BroadcastWait { id, message },
            );
            task.waiting_for_broadcast = Some(id);
            StepOutcome::Continue
        }
        _ => match execution.execute_brick(&sprite_name, &brick) {
            Control::Continue => {
                task.pc += 1;
                if temporal_physics
                    && !task_in_loop_body(task, task.pc - 1)
                    && matches!(
                        brick.kind.as_str(),
                        "SetGravityBrick"
                            | "SetPhysicsObjectTypeBrick"
                            | "ResetTimerBrick"
                            | "BroadcastBrick"
                    )
                {
                    return step_task(execution, sprite, task, others_idle, temporal_physics);
                }
                StepOutcome::Continue
            }
            Control::StopTask => StepOutcome::StopTask,
            Control::Finish => StepOutcome::FinishStage,
        },
    }
}

fn eval_if_condition(
    execution: &mut Execution,
    sprite: &str,
    brick: &Brick,
) -> Option<bool> {
    match execution.eval_optional(sprite, brick.formulas.get("IF_CONDITION").or_else(|| brick.formulas.get("WAIT_CONDITION"))) {
        Ok(value) => {
            let number = value.number();
            if trace_sprite(sprite) {
                eprintln!("TRACE condição {} => {:?}", brick.kind, value);
            }
            if number.is_nan() {
                None
            } else {
                Some(number as i32 != 0)
            }
        }
        Err(error) => {
            execution.report.errors.push(format!("{sprite}: {error}"));
            None
        }
    }
}

fn eval_condition(
    execution: &mut Execution,
    sprite: &str,
    brick: &Brick,
    category: &str,
    nan_result: bool,
) -> bool {
    match execution.eval_optional(sprite, brick.formulas.get(category)) {
        Ok(value) => {
            let number = value.number();
            if number.is_nan() {
                nan_result
            } else {
                number != 0.0
            }
        }
        Err(error) => {
            execution.report.errors.push(format!("{sprite}: {error}"));
            nan_result
        }
    }
}

fn is_step_supported(kind: &str) -> bool {
    crate::runner::is_supported(kind)
        || matches!(
            kind,
            "IfLogicBeginBrick"
                | "IfThenLogicBeginBrick"
                | "IfLogicElseBrick"
                | "IfLogicEndBrick"
                | "IfThenLogicEndBrick"
                | "RepeatBrick"
                | "RepeatUntilBrick"
                | "ForeverBrick"
                | "LoopEndBrick"
                | "LoopEndlessBrick"
                | "GlideToBrick"
                | "OpenUrlBrick"
                | "WaitBrick"
                | "WaitUntilBrick"
                | "BroadcastBrick"
                | "BroadcastWaitBrick"
                | "WaitTillIdleBrick"
                | "CloneBrick"
                | "DeleteThisCloneBrick"
                | "SceneStartBrick"
                | "SceneTransitionBrick"
                | "UserDefinedBrick"
        )
}

fn deduplicate_report(report: &mut RunReport) {
    let mut errors = BTreeSet::new();
    report.errors.retain(|error| errors.insert(error.clone()));
    let mut unsupported = BTreeSet::new();
    report
        .unsupported_bricks
        .retain(|brick| unsupported.insert(brick.clone()));
}

#[cfg(test)]
mod tests {
    use catroid_core::{Expr, Formula, Function, Operator};

    use crate::{
        LookData, PhysicsObjectType, Scene, Script, SoundData, Sprite, VariableBinding, VariableScope,
    };

    use super::*;

    fn formula(expression: Expr) -> Formula {
        Formula::from_expr_optimized(expression)
    }

    fn number(value: f64) -> Formula {
        formula(Expr::Number(value.to_string()))
    }

    fn variable(name: &str) -> Formula {
        formula(Expr::Variable(name.to_owned()))
    }

    fn brick(kind: &str) -> Brick {
        Brick {
            kind: kind.to_owned(),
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

    fn go_n_steps_back(steps: Formula) -> Brick {
        with_formula(brick("GoNStepsBackBrick"), "STEPS", steps)
    }

    fn rotation_style(selection: i32) -> Brick {
        Brick {
            spinner_selection: selection,
            ..brick("SetRotationStyleBrick")
        }
    }

    fn go_to(selection: i32, target: Option<&str>) -> Brick {
        Brick {
            motion_target: target.map(str::to_owned),
            spinner_selection: selection,
            ..brick("GoToBrick")
        }
    }

    fn point_to(target: Option<&str>) -> Brick {
        Brick {
            motion_target: target.map(str::to_owned),
            ..brick("PointToBrick")
        }
    }

    fn place_at(x: f64, y: f64) -> Brick {
        let mut brick = with_formula(brick("PlaceAtBrick"), "X_POSITION", number(x));
        brick = with_formula(brick, "Y_POSITION", number(y));
        brick
    }

    fn broadcast(message: &str) -> Brick {
        Brick {
            broadcast_message: Some(message.to_owned()),
            ..brick("BroadcastBrick")
        }
    }

    fn broadcast_wait(message: &str) -> Brick {
        Brick {
            broadcast_message: Some(message.to_owned()),
            ..brick("BroadcastWaitBrick")
        }
    }

    fn event_script(
        kind: &str,
        broadcast_message: Option<&str>,
        bounce_target: Option<&str>,
        bricks: Vec<Brick>,
    ) -> Script {
        Script {
            kind: kind.to_owned(),
            commented_out: false,
            bricks,
            condition: None,
            broadcast_message: broadcast_message.map(str::to_owned),
            bounce_target: bounce_target.map(str::to_owned),
            ..Script::default()
        }
    }

    fn with_formula(mut brick: Brick, category: &str, formula: Formula) -> Brick {
        brick.formulas.insert(category.to_owned(), formula);
        brick
    }

    fn set_global(name: &str, value: Formula) -> Brick {
        let mut brick = with_formula(brick("SetVariableBrick"), "VARIABLE", value);
        brick.variable = Some(VariableBinding {
            name: name.to_owned(),
            scope: VariableScope::Global,
        });
        brick
    }

    fn set_local(name: &str, value: Formula) -> Brick {
        let mut brick = with_formula(brick("SetVariableBrick"), "VARIABLE", value);
        brick.variable = Some(VariableBinding {
            name: name.to_owned(),
            scope: VariableScope::Sprite,
        });
        brick
    }

    fn assert_local(name: &str, expected: Formula) -> Brick {
        let mut brick = with_formula(brick("AssertEqualsBrick"), "ASSERT_EQUALS_ACTUAL", variable(name));
        brick = with_formula(brick, "ASSERT_EQUALS_EXPECTED", expected);
        brick
    }

    fn change_global(name: &str, value: Formula) -> Brick {
        let mut brick = with_formula(brick("ChangeVariableBrick"), "VARIABLE_CHANGE", value);
        brick.variable = Some(VariableBinding {
            name: name.to_owned(),
            scope: VariableScope::Global,
        });
        brick
    }

    fn text_brick(kind: &str, variable_name: &str, x: f64, y: f64) -> Brick {
        let mut brick = with_formula(brick(kind), "X_POSITION", number(x));
        brick = with_formula(brick, "Y_POSITION", number(y));
        brick.variable = Some(VariableBinding {
            name: variable_name.to_owned(),
            scope: VariableScope::Global,
        });
        brick
    }

    fn scene_start(name: &str) -> Brick {
        Brick {
            scene_name: Some(name.to_owned()),
            ..brick("SceneStartBrick")
        }
    }

    fn scene_transition(name: &str) -> Brick {
        Brick {
            scene_name: Some(name.to_owned()),
            ..brick("SceneTransitionBrick")
        }
    }

    fn sound_brick(kind: &str, name: &str) -> Brick {
        Brick {
            sound_name: Some(name.to_owned()),
            ..brick(kind)
        }
    }

    fn assert_global(name: &str, expected: Formula) -> Brick {
        let mut brick = with_formula(brick("AssertEqualsBrick"), "ASSERT_EQUALS_ACTUAL", variable(name));
        brick = with_formula(brick, "ASSERT_EQUALS_EXPECTED", expected);
        brick
    }

    fn assert_collision(name: &str, expected: bool) -> Brick {
        let mut brick = with_formula(
            brick("AssertEqualsBrick"),
            "ASSERT_EQUALS_ACTUAL",
            formula(Expr::Collision(name.to_owned())),
        );
        brick = with_formula(brick, "ASSERT_EQUALS_EXPECTED", number(if expected { 1.0 } else { 0.0 }));
        brick
    }

    fn assert_touch_function(function: Function, index: f64, expected: f64) -> Brick {
        let actual = formula(Expr::Function {
            function,
            arguments: vec![Expr::Number(index.to_string())],
        });
        let mut brick = with_formula(brick("AssertEqualsBrick"), "ASSERT_EQUALS_ACTUAL", actual);
        brick = with_formula(brick, "ASSERT_EQUALS_EXPECTED", number(expected));
        brick
    }

    fn list_operation(
        kind: &str,
        name: &str,
        formulas: Vec<(&str, Formula)>,
    ) -> Brick {
        let mut brick = brick(kind);
        brick.list = Some(VariableBinding {
            name: name.to_owned(),
            scope: VariableScope::Global,
        });
        for (category, formula) in formulas {
            brick.formulas.insert(category.to_owned(), formula);
        }
        brick
    }

    fn assert_list_length(name: &str, expected: f64) -> Brick {
        let actual = formula(Expr::Function {
            function: Function::NumberOfItems,
            arguments: vec![Expr::List(name.to_owned())],
        });
        let mut brick = with_formula(brick("AssertEqualsBrick"), "ASSERT_EQUALS_ACTUAL", actual);
        brick = with_formula(brick, "ASSERT_EQUALS_EXPECTED", number(expected));
        brick
    }

    fn assert_sensor(name: &str, expected: Formula) -> Brick {
        let mut brick = with_formula(
            brick("AssertEqualsBrick"),
            "ASSERT_EQUALS_ACTUAL",
            formula(Expr::Sensor(name.to_owned())),
        );
        brick = with_formula(brick, "ASSERT_EQUALS_EXPECTED", expected);
        brick
    }

    fn project_with_scripts(scripts: Vec<(&str, Vec<Brick>)>) -> Project {
        Project {
            name: "scheduler-test".into(),
            language_version: 1.12,
            screen_width: 480,
            screen_height: 800,
            legacy_format: false,
            user_data: Default::default(),
            source_path: None,
                visual_collision_cache: Default::default(),
            scenes: vec![Scene {
                name: "Scene".into(),
                sprites: scripts
                    .into_iter()
                    .map(|(name, bricks)| Sprite {
                        name: name.to_owned(),
                        looks: Vec::new(),
                        sounds: Vec::new(),
                        scripts: vec![Script {
                            kind: "StartScript".into(),
                            commented_out: false,
                            bricks,
                            condition: None,
                            broadcast_message: None,
                            bounce_target: None,
                            ..Script::default()
                        }],
                    })
                    .collect(),
            }],
        }
    }

    fn project(bricks: Vec<Brick>) -> Project {
        project_with_scripts(vec![("sprite", bricks)])
    }

    fn binary(operator: Operator, left: Expr, right: Expr) -> Formula {
        formula(Expr::Binary {
            operator,
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    #[test]
    fn go_n_steps_back_normaliza_ordem_e_limites() {
        let nan = formula(Expr::Function {
            function: Function::Sqrt,
            arguments: vec![Expr::Number("-1".into())],
        });
        for (steps, expected) in [
            (number(1.0), [0, 4, 3, 5]),
            (number(1.9), [0, 4, 3, 5]),
            (number(-1.0), [0, 3, 5, 4]),
            (number(-1.9), [0, 3, 5, 4]),
            (number(i32::MAX as f64), [0, 4, 3, 5]),
            (number(i32::MIN as f64), [0, 3, 5, 4]),
            (formula(Expr::String("invalid".into())), [0, 3, 4, 5]),
            (nan, [0, 3, 4, 5]),
        ] {
            let project = project_with_scripts(vec![
                ("background", Vec::new()),
                ("first", Vec::new()),
                ("mover", vec![go_n_steps_back(steps), brick("FinishStageBrick")]),
                ("last", Vec::new()),
            ]);
            let report = StepRunner::seeded(1).run(&project, None, 100, 100);
            assert!(report.succeeded(), "{report:#?}");
            let actual = [
                report.states.get("background").unwrap().z_index,
                report.states.get("first").unwrap().z_index,
                report.states.get("mover").unwrap().z_index,
                report.states.get("last").unwrap().z_index,
            ];
            assert_eq!(actual, expected);
        }

        let missing = project_with_scripts(vec![
            ("background", Vec::new()),
            ("first", Vec::new()),
            ("mover", vec![brick("GoNStepsBackBrick"), brick("FinishStageBrick")]),
            ("last", Vec::new()),
        ]);
        let report = StepRunner::seeded(1).run(&missing, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.states.get("mover").unwrap().z_index, 4);
    }

    #[test]
    fn go_n_steps_back_altera_o_sprite_superior_no_toque() {
        let mut project = project_with_scripts(vec![
            ("background", Vec::new()),
            ("back", Vec::new()),
            (
                "front",
                vec![brick("NoteBrick"), go_n_steps_back(number(1.0))],
            ),
        ]);
        for sprite in &mut project.scenes[0].sprites[1..] {
            sprite.looks.push(LookData {
                name: "square".into(),
                file_name: "square.png".into(),
                width: Some(100),
                height: Some(100),
                collision_polygon: None,
            collision_rectangles: None,
            });
            sprite.scripts.push(event_script("WhenScript", None, None, Vec::new()));
        }
        let report = StepRunner::seeded(1)
            .with_tap_at_position(1, 0.0, 0.0)
            .with_pointer_up(2)
            .with_tap_at_position(3, 0.0, 0.0)
            .run(&project, None, 100, 3);
        assert_eq!(report.pointer_targets, vec!["front", "back"]);
        assert_eq!(report.pointer_hits, 2);
        assert!(report.errors.is_empty(), "{report:#?}");
        assert!(report.unsupported_bricks.is_empty(), "{report:#?}");
        assert_eq!(report.states.get("front").unwrap().z_index, 3);
        assert_eq!(report.states.get("back").unwrap().z_index, 4);
    }

    #[test]
    fn cor_absoluta_incremental_e_reset_seguem_o_look() {
        let nan = formula(Expr::Function {
            function: Function::Sqrt,
            arguments: vec![Expr::Number("-1".into())],
        });
        let project = project(vec![
            assert_sensor("OBJECT_COLOR", number(0.0)),
            with_formula(brick("SetColorBrick"), "COLOR", number(100.0)),
            assert_sensor("OBJECT_COLOR", number(100.0)),
            with_formula(brick("SetColorBrick"), "COLOR", number(1000.0)),
            assert_sensor("OBJECT_COLOR", number(0.0)),
            with_formula(brick("SetColorBrick"), "COLOR", number(-1.0)),
            assert_sensor("OBJECT_COLOR", number(199.0)),
            with_formula(brick("ChangeColorByNBrick"), "COLOR_CHANGE", number(1.0)),
            assert_sensor("OBJECT_COLOR", number(0.0)),
            with_formula(brick("ChangeColorByNBrick"), "COLOR_CHANGE", number(-1.0)),
            assert_sensor("OBJECT_COLOR", number(199.0)),
            with_formula(brick("SetColorBrick"), "COLOR", formula(Expr::String("color".into()))),
            assert_sensor("OBJECT_COLOR", number(199.0)),
            with_formula(
                brick("ChangeColorByNBrick"),
                "COLOR_CHANGE",
                formula(Expr::String("color".into())),
            ),
            assert_sensor("OBJECT_COLOR", number(199.0)),
            with_formula(brick("SetColorBrick"), "COLOR", number(75.0)),
            assert_sensor("OBJECT_COLOR", number(75.0)),
            with_formula(brick("ChangeColorByNBrick"), "COLOR_CHANGE", nan),
            assert_sensor("OBJECT_COLOR", number(75.0)),
            brick("SetColorBrick"),
            assert_sensor("OBJECT_COLOR", number(0.0)),
            brick("ChangeColorByNBrick"),
            assert_sensor("OBJECT_COLOR", number(25.0)),
            brick("ClearGraphicEffectBrick"),
            assert_sensor("OBJECT_COLOR", number(0.0)),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.assertions.len(), 13);
        assert!(report.assertions.iter().all(|assertion| assertion.passed));
        assert_eq!(report.states.get("sprite").unwrap().color, 0.0);
    }

    #[test]
    fn rotation_style_altera_somente_look_direction() {
        let project = project(vec![
            rotation_style(0),
            with_formula(brick("PointInDirectionBrick"), "DEGREES", number(45.0)),
            assert_sensor("MOTION_DIRECTION", number(45.0)),
            assert_sensor("LOOK_DIRECTION", number(90.0)),
            with_formula(brick("PointInDirectionBrick"), "DEGREES", number(-45.0)),
            assert_sensor("MOTION_DIRECTION", number(-45.0)),
            assert_sensor("LOOK_DIRECTION", number(-90.0)),
            rotation_style(2),
            assert_sensor("MOTION_DIRECTION", number(-45.0)),
            assert_sensor("LOOK_DIRECTION", number(90.0)),
            rotation_style(1),
            assert_sensor("LOOK_DIRECTION", number(-45.0)),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.assertions.len(), 7);
        assert!(report.assertions.iter().all(|assertion| assertion.passed));
        let state = report.states.get("sprite").unwrap();
        assert_eq!(state.direction, -45.0);
        assert_eq!(state.look_direction(), -45.0);
        assert_eq!(state.rotation_style, 1);
    }

    #[test]
    fn goto_usa_toque_historico_e_posicao_de_outro_sprite() {
        let touch_project = project(vec![
            with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(0.02)),
            go_to(80, None),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1)
            .with_pointer_down_at(1, 0, 20.0, 25.0)
            .with_pointer_up(2)
            .run(&touch_project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        let state = report.states.get("sprite").unwrap();
        assert_eq!((state.x, state.y), (20.0, 25.0));
        assert_eq!(report.current_touches, 0);
        assert_eq!(report.last_touch_index, 1);

        let target_project = project_with_scripts(vec![
            ("target", vec![place_at(150.0, 300.0)]),
            (
                "actor",
                vec![go_to(82, Some("target")), brick("FinishStageBrick")],
            ),
        ]);
        let report = StepRunner::seeded(1).run(&target_project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        let state = report.states.get("actor").unwrap();
        assert_eq!((state.x, state.y), (150.0, 300.0));

        let missing_project = project(vec![
            place_at(1.0, 2.0),
            go_to(82, Some("missing")),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&missing_project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        let state = report.states.get("sprite").unwrap();
        assert_eq!((state.x, state.y), (1.0, 2.0));
    }

    #[test]
    fn goto_random_eh_reproduzivel_e_respeita_os_limites_float() {
        let project = project(vec![go_to(81, None), brick("FinishStageBrick")]);
        let first = StepRunner::seeded(42).run(&project, None, 100, 100);
        let second = StepRunner::seeded(42).run(&project, None, 100, 100);
        assert!(first.succeeded(), "{first:#?}");
        assert!(second.succeeded(), "{second:#?}");
        let first_state = first.states.get("sprite").unwrap();
        let second_state = second.states.get("sprite").unwrap();
        assert_eq!((first_state.x, first_state.y), (second_state.x, second_state.y));
        assert!((-240.0..=241.0).contains(&first_state.x));
        assert!((-400.0..=401.0).contains(&first_state.y));
        assert_ne!((first_state.x, first_state.y), (0.0, 0.0));
    }

    #[test]
    fn pointto_reproduz_direcoes_e_noop_de_alvo_ausente() {
        for (x, y, expected) in [
            (200.0, 0.0, 90.0),
            (200.0, 200.0, 45.0),
            (0.0, 200.0, 0.0),
            (-200.0, 200.0, -45.0),
            (-200.0, 0.0, -90.0),
            (-200.0, -200.0, -135.0),
            (0.0, -200.0, 180.0),
            (200.0, -200.0, 135.0),
            (0.0, 0.0, 90.0),
        ] {
            let project = project_with_scripts(vec![
                ("target", vec![place_at(x, y)]),
                (
                    "actor",
                    vec![
                        point_to(Some("target")),
                        assert_sensor("MOTION_DIRECTION", number(expected)),
                        brick("FinishStageBrick"),
                    ],
                ),
            ]);
            let report = StepRunner::seeded(1).run(&project, None, 100, 100);
            assert!(report.succeeded(), "target=({x},{y}): {report:#?}");
            assert_eq!(report.states.get("actor").unwrap().direction, expected);
        }

        for target in [None, Some("missing")] {
            let project = project(vec![
                with_formula(brick("PointInDirectionBrick"), "DEGREES", number(33.0)),
                point_to(target),
                assert_sensor("MOTION_DIRECTION", number(33.0)),
                brick("FinishStageBrick"),
            ]);
            let report = StepRunner::seeded(1).run(&project, None, 100, 100);
            assert!(report.succeeded(), "target={target:?}: {report:#?}");
            assert_eq!(report.states.get("sprite").unwrap().direction, 33.0);
        }
    }

    #[test]
    fn repeat_e_if_executam_o_caminho_correto() {
        let project = project(vec![
            set_global("x", number(0.0)),
            with_formula(brick("RepeatBrick"), "TIMES_TO_REPEAT", number(3.0)),
            change_global("x", number(2.0)),
            brick("LoopEndBrick"),
            with_formula(
                brick("IfLogicBeginBrick"),
                "IF_CONDITION",
                binary(Operator::Equal, Expr::Variable("x".into()), Expr::Number("6".into())),
            ),
            set_global("result", formula(Expr::String("yes".into()))),
            brick("IfLogicElseBrick"),
            set_global("result", formula(Expr::String("no".into()))),
            brick("IfLogicEndBrick"),
            assert_global("result", formula(Expr::String("yes".into()))),
            assert_global("x", number(6.0)),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.global_variables.get("x"), Some(&Value::from(6.0)));
        assert_eq!(report.global_variables.get("result"), Some(&Value::from("yes")));
        assert!(report.finished);
    }

    #[test]
    fn repeat_until_e_repeat_zero_respeitam_as_condicoes() {
        let project = project(vec![
            set_global("i", number(0.0)),
            with_formula(
                brick("RepeatUntilBrick"),
                "REPEAT_UNTIL_CONDITION",
                binary(Operator::GreaterOrEqual, Expr::Variable("i".into()), Expr::Number("3".into())),
            ),
            change_global("i", number(1.0)),
            brick("LoopEndBrick"),
            with_formula(brick("RepeatBrick"), "TIMES_TO_REPEAT", number(0.0)),
            change_global("i", number(100.0)),
            brick("LoopEndBrick"),
            assert_global("i", number(3.0)),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.global_variables.get("i"), Some(&Value::from(3.0)));
    }

    #[test]
    fn loop_infinito_para_no_limite_sem_travar() {
        let project = project(vec![brick("ForeverBrick"), brick("NoteBrick"), brick("LoopEndlessBrick")]);
        let report = StepRunner::seeded(1).run(&project, None, 7, 100);
        assert!(report.stopped_on_limit);
        assert_eq!(report.steps, 7);
        assert!(report.frames <= 7);
        assert!(!report.succeeded());
    }

    #[test]
    fn temporal_physics_encadeia_estrutura_e_preserva_acoes_e_esperas() {
        fn movement_project(with_wait: bool, with_point: bool) -> Project {
            let mut bricks = vec![
                brick("ForeverBrick"),
                with_formula(brick("IfThenLogicBeginBrick"), "IF_CONDITION", number(1.0)),
            ];
            if with_wait {
                bricks.push(with_formula(brick("WaitUntilBrick"), "WAIT_CONDITION", number(1.0)));
            }
            if with_point {
                bricks.push(with_formula(brick("PointInDirectionBrick"), "DEGREES", number(90.0)));
            }
            bricks.extend([
                with_formula(brick("MoveNStepsBrick"), "STEPS", number(10.0)),
                brick("IfThenLogicEndBrick"),
                brick("LoopEndlessBrick"),
            ]);
            let mut project = project(bricks);
            project.scenes[0].sprites[0].scripts.push(event_script(
                "WhenConditionScript",
                None,
                None,
                vec![brick("GlideToBrick")],
            ));
            project
        }

        let movement = StepRunner::seeded(1).run(&movement_project(false, false), None, 1_000, 6);
        assert_eq!(movement.states["sprite"].x, 60.0, "{movement:#?}");
        let pointed = StepRunner::seeded(1).run(&movement_project(false, true), None, 1_000, 6);
        assert_eq!(pointed.states["sprite"].x, 60.0, "{pointed:#?}");
        let waiting = StepRunner::seeded(1).run(&movement_project(true, true), None, 1_000, 6);
        assert_eq!(waiting.states["sprite"].x, 60.0, "{waiting:#?}");
        assert!(movement.errors.is_empty() && pointed.errors.is_empty() && waiting.errors.is_empty());
    }

    #[test]
    fn wait_until_e_stop_script_encerram_sem_limite() {
        let project = project_with_scripts(vec![
            (
                "waiting",
                vec![
                    set_global("x", number(0.0)),
                    with_formula(
                        brick("WaitUntilBrick"),
                        "WAIT_CONDITION",
                        binary(Operator::GreaterOrEqual, Expr::Variable("x".into()), Expr::Number("3".into())),
                    ),
                    brick("StopScriptBrick"),
                ],
            ),
            (
                "increment",
                vec![
                    with_formula(brick("RepeatBrick"), "TIMES_TO_REPEAT", number(3.0)),
                    change_global("x", number(1.0)),
                    brick("LoopEndBrick"),
                ],
            ),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.global_variables.get("x"), Some(&Value::from(3.0)));
        assert_eq!(report.active_scripts, 0);
    }

    #[test]
    fn espera_nao_bloqueia_o_outro_script() {
        let project = project_with_scripts(vec![
            (
                "waiting",
                vec![
                    with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(0.02)),
                    with_formula(brick("SetXBrick"), "X_POSITION", number(10.0)),
                    brick("FinishStageBrick"),
                ],
            ),
            (
                "independent",
                vec![with_formula(brick("SetXBrick"), "X_POSITION", number(5.0))],
            ),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.states.get("waiting").unwrap().x, 10.0);
        assert_eq!(report.states.get("independent").unwrap().x, 5.0);
        assert!(report.frames >= 3);
    }

    #[test]
    fn broadcast_entrega_a_todos_os_receptores_da_mensagem_certa() {
        let mut project = project(vec![broadcast("go")]);
        let scripts = &mut project.scenes[0].sprites[0].scripts;
        scripts.push(event_script(
            "BroadcastScript",
            Some("go"),
            None,
            vec![set_global("a", number(1.0))],
        ));
        scripts.push(event_script(
            "BroadcastScript",
            Some("go"),
            None,
            vec![
                set_global("b", number(2.0)),
                assert_global("a", number(1.0)),
                assert_global("b", number(2.0)),
                brick("FinishStageBrick"),
            ],
        ));
        scripts.push(event_script(
            "BroadcastScript",
            Some("other"),
            None,
            vec![set_global("wrong", number(1.0))],
        ));

        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.broadcasts_sent, 1);
        assert_eq!(report.event_scripts_started, 2);
        assert_eq!(report.global_variables.get("wrong"), Some(&Value::from(0.0)));
    }

    #[test]
    fn autorreinicio_de_broadcast_nao_continua_o_script_antigo() {
        let mut project = project(vec![broadcast("loop")]);
        project.scenes[0].sprites[0].scripts.push(event_script(
            "BroadcastScript",
            Some("loop"),
            None,
            vec![
                change_global("x", number(1.0)),
                broadcast("loop"),
                set_global("unreachable", number(1.0)),
            ],
        ));

        let report = StepRunner::seeded(1).run(&project, None, 20, 20);
        assert!(report.stopped_on_limit);
        assert!(report.errors.is_empty(), "{:#?}", report.errors);
        assert!(report.unsupported_bricks.is_empty());
        assert!(report.global_variables.get("x").unwrap().number() >= 5.0);
        assert_eq!(report.global_variables.get("unreachable"), Some(&Value::from(0.0)));
        assert_eq!(report.broadcasts_sent, report.event_scripts_started);
        assert!(report.broadcasts_sent >= 5);
    }

    #[test]
    fn tap_at_dispara_touch_down_e_libera_o_ponteiro() {
        let mut project = project(vec![with_formula(
            with_formula(brick("TapAtBrick"), "X_POSITION", number(-100.0)),
            "Y_POSITION",
            number(-200.0),
        )]);
        project.scenes[0].sprites[0].scripts.push(event_script(
            "WhenTouchDownScript",
            None,
            None,
            vec![set_global("fired", number(1.0)), brick("FinishStageBrick")],
        ));
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.global_variables.get("fired"), Some(&Value::from(1.0)));
        assert_eq!(report.pointer_taps, 1);
        assert_eq!(report.current_touches, 0);
        assert_eq!(report.pointer_position, None);
        assert_eq!(report.last_touch_index, 1);
        assert_eq!(report.event_scripts_started, 1);
        assert!(report.unsupported_bricks.is_empty());
    }

    #[test]
    fn broadcast_wait_sem_receptores_nao_bloqueia() {
        let project = project(vec![
            broadcast_wait("nobody"),
            set_global("resumed", number(1.0)),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.broadcasts_sent, 1);
        assert_eq!(report.event_scripts_started, 0);
        assert_eq!(report.global_variables.get("resumed"), Some(&Value::from(1.0)));
    }

    #[test]
    fn reiniciar_receptor_libera_broadcast_wait_antigo() {
        let mut project = project_with_scripts(vec![
            (
                "sender",
                vec![
                    broadcast_wait("go"),
                    set_global("resumed", number(1.0)),
                    brick("FinishStageBrick"),
                ],
            ),
            ("receiver", Vec::new()),
            (
                "restarter",
                vec![
                    with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(0.02)),
                    broadcast("go"),
                ],
            ),
        ]);
        project.scenes[0].sprites[1].scripts.push(event_script(
            "BroadcastScript",
            Some("go"),
            None,
            vec![
                with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(1.0)),
                set_global("receiver_done", number(1.0)),
            ],
        ));

        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.broadcasts_sent, 2);
        assert_eq!(report.event_scripts_started, 2);
        assert_eq!(report.global_variables.get("resumed"), Some(&Value::from(1.0)));
        assert_eq!(report.global_variables.get("receiver_done"), Some(&Value::from(0.0)));
    }

    #[test]
    fn condicao_dispara_na_subida_rearma_e_evita_avaliacoes_desnecessarias() {
        let mut project = project(vec![
            set_global("flag", number(0.0)),
            set_global("flag", number(1.0)),
            with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(0.02)),
            set_global("flag", number(0.0)),
            with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(0.02)),
            set_global("flag", number(1.0)),
            with_formula(
                brick("WaitUntilBrick"),
                "WAIT_CONDITION",
                binary(
                    Operator::GreaterOrEqual,
                    Expr::Variable("count".into()),
                    Expr::Number("2".into()),
                ),
            ),
            assert_global("count", number(2.0)),
            brick("FinishStageBrick"),
        ]);
        let mut trigger = event_script(
            "WhenConditionScript",
            None,
            None,
            vec![change_global("count", number(1.0))],
        );
        trigger.condition = Some(variable("flag"));
        project.scenes[0].sprites[0].scripts.push(trigger);

        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.global_variables.get("count"), Some(&Value::from(2.0)));
        assert_eq!(report.event_scripts_started, 2);
        assert_eq!(report.condition_evaluations, 4);
    }

    #[test]
    fn condicao_constante_verdadeira_e_avaliada_uma_unica_vez() {
        let mut project = project(Vec::new());
        let mut trigger = event_script(
            "WhenConditionScript",
            None,
            None,
            vec![change_global("count", number(1.0))],
        );
        trigger.condition = Some(number(1.0));
        project.scenes[0].sprites[0].scripts.push(trigger);

        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.global_variables.get("count"), Some(&Value::from(1.0)));
        assert_eq!(report.event_scripts_started, 1);
        assert_eq!(report.condition_evaluations, 1);
        assert!(!report.stopped_on_limit);
    }

    #[test]
    fn condicao_com_sensor_volatil_continua_sendo_avaliada_sem_tarefas() {
        let mut project = project(Vec::new());
        let mut trigger = event_script(
            "WhenConditionScript",
            None,
            None,
            vec![set_global("fired", number(1.0))],
        );
        trigger.condition = Some(formula(Expr::Sensor("TIMER".into())));
        project.scenes[0].sprites[0].scripts.push(trigger);

        let report = StepRunner::seeded(1).run(&project, None, 1_000, 65);
        assert!(report.stopped_on_limit);
        assert_eq!(report.global_variables.get("fired"), Some(&Value::from(1.0)));
        assert_eq!(report.event_scripts_started, 1);
        assert_eq!(report.condition_evaluations, 65);
    }

    #[test]
    fn brilho_e_transparencia_seguem_os_limites_do_look() {
        let clamped = project(vec![
            with_formula(brick("SetBrightnessBrick"), "BRIGHTNESS", number(250.0)),
            with_formula(brick("ChangeBrightnessByNBrick"), "BRIGHTNESS_CHANGE", number(-250.0)),
            assert_sensor("OBJECT_BRIGHTNESS", number(0.0)),
            with_formula(brick("SetTransparencyBrick"), "TRANSPARENCY", number(-20.0)),
            with_formula(brick("ChangeTransparencyByNBrick"), "TRANSPARENCY_CHANGE", number(200.0)),
            assert_sensor("OBJECT_TRANSPARENCY", number(100.0)),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&clamped, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        let state = report.states.get("sprite").unwrap();
        assert_eq!(state.brightness, 0.0);
        assert_eq!(state.transparency, 100.0);
        assert!(!state.visible);

        let cleared = project(vec![
            with_formula(brick("SetBrightnessBrick"), "BRIGHTNESS", number(250.0)),
            with_formula(brick("ChangeTransparencyByNBrick"), "TRANSPARENCY_CHANGE", number(20.0)),
            brick("ClearGraphicEffectBrick"),
            assert_sensor("OBJECT_BRIGHTNESS", number(100.0)),
            assert_sensor("OBJECT_TRANSPARENCY", number(0.0)),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&cleared, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        let state = report.states.get("sprite").unwrap();
        assert_eq!(state.brightness, 100.0);
        assert_eq!(state.transparency, 0.0);
        assert!(state.visible);
    }

    #[test]
    fn colisao_aabb_respeita_visibilidade_e_nao_colide_consigo_mesmo() {
        let build = |hide: bool| {
            let target_bricks = if hide {
                vec![
                    brick("HideBrick"),
                    with_formula(brick("SetTransparencyBrick"), "TRANSPARENCY", number(0.0)),
                ]
            } else {
                vec![with_formula(brick("SetTransparencyBrick"), "TRANSPARENCY", number(100.0))]
            };
            let mut project = project_with_scripts(vec![
                (
                    "sprite",
                    vec![
                        assert_collision("target", true),
                        assert_collision("sprite", false),
                        assert_collision("missing", false),
                        with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(0.02)),
                        assert_collision("target", false),
                        brick("FinishStageBrick"),
                    ],
                ),
                ("target", target_bricks),
            ]);
            for sprite in &mut project.scenes[0].sprites {
                sprite.looks.push(LookData {
                    name: "box".into(),
                    file_name: String::new(),
                    width: Some(100),
                    height: Some(100),
                collision_polygon: None,
            collision_rectangles: None,
                });
            }
            project
        };

        let hidden = StepRunner::seeded(1).run(&build(true), None, 100, 100);
        assert!(hidden.succeeded(), "{hidden:#?}");
        assert_eq!(hidden.assertions.len(), 4);
        let target = hidden.states.get("target").unwrap();
        assert!(target.visible);
        assert!(!target.look_visible);

        let transparent = StepRunner::seeded(1).run(&build(false), None, 100, 100);
        assert!(transparent.succeeded(), "{transparent:#?}");
        assert_eq!(transparent.assertions.len(), 4);
        let target = transparent.states.get("target").unwrap();
        assert!(!target.visible);
        assert!(target.look_visible);
    }

    #[test]
    fn texto_atualiza_substitui_e_some_com_tamanho_invalido() {
        let basic = project(vec![
            set_global("message", formula(Expr::String("hello".into()))),
            text_brick("ShowTextBrick", "message", 10.0, 20.0),
            set_global("message", formula(Expr::String("world".into()))),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&basic, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.text_overlays.len(), 1);
        let overlay = &report.text_overlays[0];
        assert_eq!(overlay.text, "world");
        assert_eq!((overlay.x, overlay.y), (10, 20));
        assert_eq!(overlay.relative_size, 1.0);
        assert_eq!(overlay.color, None);
        assert_eq!(overlay.alignment, 1);

        let mut rich = text_brick("ShowTextColorSizeAlignmentBrick", "message", 30.0, 40.0);
        rich = with_formula(rich, "SIZE", number(150.0));
        rich = with_formula(rich, "COLOR", formula(Expr::String("#FF00AA".into())));
        rich.text_alignment = 0;
        let rich_project = project(vec![
            set_global("message", formula(Expr::String("hello".into()))),
            rich,
            set_global("message", number(42.0)),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&rich_project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        let overlay = &report.text_overlays[0];
        assert_eq!(overlay.text, "42");
        assert_eq!((overlay.x, overlay.y), (30, 40));
        assert_eq!(overlay.relative_size, 1.5);
        assert_eq!(overlay.color.as_deref(), Some("#FF00AA"));
        assert_eq!(overlay.alignment, 0);

        let mut invisible = text_brick("ShowTextColorSizeAlignmentBrick", "message", 0.0, 0.0);
        invisible = with_formula(invisible, "SIZE", number(0.0));
        invisible = with_formula(invisible, "COLOR", formula(Expr::String("#FFFFFF".into())));
        let removed = project(vec![
            set_global("message", formula(Expr::String("hello".into()))),
            text_brick("ShowTextBrick", "message", 10.0, 20.0),
            invisible,
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&removed, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert!(report.text_overlays.is_empty(), "{report:#?}");
    }

    #[test]
    fn stop_sound_registra_apenas_o_arquivo_escolhido() {
        let mut project = project(vec![
            sound_brick("PlaySoundBrick", "first"),
            sound_brick("PlaySoundBrick", "second"),
            sound_brick("StopSoundBrick", "first"),
            sound_brick("StopSoundBrick", "missing"),
            brick("FinishStageBrick"),
        ]);
        project.scenes[0].sprites[0].sounds = vec![
            SoundData {
                name: "first".into(),
                file_name: "first.mp3".into(),
                duration_seconds: Some(1.0),
            },
            SoundData {
                name: "second".into(),
                file_name: "second.ogg".into(),
                duration_seconds: None,
            },
        ];
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.sound_events.len(), 2);
        assert_eq!(report.sound_stop_events.len(), 1);
        let stop = &report.sound_stop_events[0];
        assert_eq!(stop.sprite, "sprite");
        assert_eq!(stop.sound, "first");
        assert_eq!(stop.file_name, "first.mp3");
    }

    #[test]
    fn sons_registram_eventos_e_espera_usa_duracao_do_asset() {
        let build = project;
        let mut project = build(vec![
            sound_brick("PlaySoundBrick", "effect"),
            sound_brick("PlaySoundAndWaitBrick", "music"),
            set_global("done", number(1.0)),
            brick("FinishStageBrick"),
        ]);
        project.scenes[0].sprites[0].sounds = vec![
            SoundData {
                name: "effect".into(),
                file_name: "effect.ogg".into(),
                duration_seconds: None,
            },
            SoundData {
                name: "music".into(),
                file_name: "music.mp3".into(),
                duration_seconds: Some(0.05),
            },
        ];
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.sound_events.len(), 2);
        assert!(!report.sound_events[0].wait_for_completion);
        assert_eq!(report.sound_events[0].duration_seconds, None);
        assert!(report.sound_events[1].wait_for_completion);
        assert_eq!(report.sound_events[1].duration_seconds, Some(0.05));
        assert!(report.frames >= 4, "{report:#?}");
        assert_eq!(report.global_variables.get("done"), Some(&Value::from(1.0)));

        let mut missing_duration = build(vec![
            sound_brick("PlaySoundAndWaitBrick", "effect"),
            brick("FinishStageBrick"),
        ]);
        missing_duration.scenes[0].sprites[0].sounds = vec![SoundData {
            name: "effect".into(),
            file_name: "effect.ogg".into(),
            duration_seconds: None,
        }];
        let report = StepRunner::seeded(1).run(&missing_duration, None, 100, 100);
        assert!(!report.succeeded());
        assert!(report.errors.iter().any(|error| error.contains("duração indisponível")));
        assert!(report.sound_events.is_empty());
    }

    #[test]
    fn mutacoes_de_lista_convertem_booleanos_e_respeitam_indices_invalidos() {
        let project = project(vec![
            list_operation(
                "AddItemToUserListBrick",
                "items",
                vec![("LIST_ADD_ITEM", formula(Expr::Function {
                    function: Function::True,
                    arguments: Vec::new(),
                }))],
            ),
            list_operation(
                "AddItemToUserListBrick",
                "items",
                vec![("LIST_ADD_ITEM", formula(Expr::Function {
                    function: Function::False,
                    arguments: Vec::new(),
                }))],
            ),
            list_operation(
                "AddItemToUserListBrick",
                "items",
                vec![("LIST_ADD_ITEM", formula(Expr::String("plain".into())))],
            ),
            list_operation(
                "DeleteItemOfUserListBrick",
                "items",
                vec![("LIST_DELETE_ITEM", formula(Expr::String("abc".into())))],
            ),
            list_operation(
                "InsertItemIntoUserListBrick",
                "items",
                vec![
                    ("INSERT_ITEM_INTO_USERLIST_INDEX", formula(Expr::String("abc".into()))),
                    ("INSERT_ITEM_INTO_USERLIST_VALUE", formula(Expr::String("first".into()))),
                ],
            ),
            list_operation(
                "ReplaceItemInUserListBrick",
                "items",
                vec![
                    ("REPLACE_ITEM_IN_USERLIST_INDEX", formula(Expr::String("abc".into()))),
                    ("REPLACE_ITEM_IN_USERLIST_VALUE", formula(Expr::String("replaced".into()))),
                ],
            ),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(
            report.global_lists.get("items"),
            Some(&vec![
                Value::from("replaced"),
                Value::from("true"),
                Value::from("false"),
                Value::from("plain"),
            ])
        );
    }

    #[test]
    fn declaracoes_inicializam_variaveis_e_listas_apenas_em_formulas() {
        let mut project = project(vec![
            assert_global("globalFormula", number(0.0)),
            assert_local("localFormula", number(0.0)),
            assert_list_length("globalList", 0.0),
            assert_list_length("localList", 0.0),
            brick("FinishStageBrick"),
        ]);
        project.user_data.global_variables.insert("globalFormula".into());
        project.user_data.global_lists.insert("globalList".into());
        project.user_data.sprite_variables.insert(
            ("Scene".into(), "sprite".into()),
            ["localFormula".into()].into_iter().collect(),
        );
        project.user_data.sprite_lists.insert(
            ("Scene".into(), "sprite".into()),
            ["localList".into()].into_iter().collect(),
        );
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.assertions.len(), 4);
        assert_eq!(report.global_variables.get("globalFormula"), Some(&Value::from(0.0)));
        assert_eq!(
            report.sprite_variables.get("sprite").unwrap().get("localFormula"),
            Some(&Value::from(0.0))
        );
    }

    #[test]
    fn tap_e_scene_start_separam_e_preservam_dados_por_cena() {
        let first_visit = with_formula(
            brick("IfLogicBeginBrick"),
            "IF_CONDITION",
            binary(Operator::Equal, Expr::Variable("visits".into()), Expr::Number("1".into())),
        );
        let second_visit = with_formula(
            brick("IfLogicBeginBrick"),
            "IF_CONDITION",
            binary(Operator::Equal, Expr::Variable("visits".into()), Expr::Number("2".into())),
        );
        let mut menu = project_with_scripts(vec![(
            "button",
            vec![
                change_global("visits", number(1.0)),
                set_global("message", formula(Expr::String("hello".into()))),
                first_visit,
                set_local("shared", number(7.0)),
                text_brick("ShowTextBrick", "message", 10.0, 20.0),
                brick("IfLogicEndBrick"),
                second_visit,
                assert_local("shared", number(7.0)),
                brick("FinishStageBrick"),
                brick("IfLogicEndBrick"),
            ],
        )]);
        menu.scenes[0].name = "menu".into();
        menu.scenes[0].sprites[0].scripts.push(event_script(
            "WhenScript",
            None,
            None,
            vec![scene_start("game")],
        ));

        let mut game = project_with_scripts(vec![(
            "button",
            vec![
                set_local("shared", number(0.0)),
                assert_local("shared", number(0.0)),
                scene_start("menu"),
            ],
        )]);
        game.scenes[0].name = "game".into();

        let mut project = project(Vec::new());
        project.scenes = vec![menu.scenes.remove(0), game.scenes.remove(0)];
        let report = StepRunner::seeded(1)
            .with_tap_at(20, "button")
            .run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.current_scene.as_deref(), Some("menu"));
        assert_eq!(report.scene_transitions, vec!["game".to_owned(), "menu".to_owned()]);
        assert_eq!(report.scene_starts, 2);
        assert_eq!(report.scene_resumes, 0);
        assert_eq!(report.tap_events, 1);
        assert_eq!(report.event_scripts_started, 1);
        assert_eq!(report.global_variables.get("visits"), Some(&Value::from(2.0)));
        assert_eq!(
            report.sprite_variables.get("button").and_then(|variables| variables.get("shared")),
            Some(&Value::from(7.0))
        );
        assert_eq!(report.assertions.len(), 2);
        assert!(report.text_overlays.is_empty(), "{report:#?}");
        assert!(report.states.contains_key("button"));
        assert!(report.finished);
    }

    #[test]
    fn scene_transition_retoma_visual_clones_e_pc_sem_reiniciar_start() {
        let mut first = project_with_scripts(vec![(
            "actor",
            vec![
                change_global("starts", number(1.0)),
                set_global("resume_flag", number(0.0)),
                set_local("shared", number(7.0)),
                set_global("message", formula(Expr::String("hello".into()))),
                text_brick("ShowTextBrick", "message", 10.0, 20.0),
                with_formula(brick("SetXBrick"), "X_POSITION", number(40.0)),
                with_formula(brick("SetSizeToBrick"), "SIZE", number(30.0)),
                with_formula(brick("SetLookByIndexBrick"), "LOOK_INDEX", number(2.0)),
                brick("CloneBrick"),
                with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(0.02)),
                scene_transition("second"),
                set_global("after_first", number(1.0)),
                assert_local("shared", number(7.0)),
                assert_sensor("OBJECT_LOOK_NUMBER", number(2.0)),
                assert_sensor("OBJECT_SIZE", number(30.0)),
                assert_sensor("OBJECT_X", number(40.0)),
                assert_global("starts", number(1.0)),
                brick("FinishStageBrick"),
            ],
        )]);
        first.scenes[0].name = "first".into();
        first.scenes[0].sprites[0].looks = vec![
            LookData {
                name: "one".into(),
                file_name: String::new(),
                width: Some(100),
                height: Some(100),
                collision_polygon: None,
            collision_rectangles: None,
            },
            LookData {
                name: "two".into(),
                file_name: String::new(),
                width: Some(200),
                height: Some(200),
                collision_polygon: None,
            collision_rectangles: None,
            },
        ];
        let mut resume_condition = event_script(
            "WhenConditionScript",
            None,
            None,
            vec![set_global("condition_after_resume", number(1.0))],
        );
        resume_condition.condition = Some(variable("resume_flag"));
        first.scenes[0].sprites[0].scripts.push(resume_condition);
        first.scenes[0].sprites[0].scripts.push(event_script(
            "WhenClonedScript",
            None,
            None,
            vec![
                set_global("cloned", number(1.0)),
                with_formula(brick("SetXBrick"), "X_POSITION", number(55.0)),
            ],
        ));

        let mut second = project_with_scripts(vec![(
            "actor",
            vec![
                set_local("shared", number(0.0)),
                assert_local("shared", number(0.0)),
                set_global("resume_flag", number(1.0)),
                set_global("message", formula(Expr::String("resumed".into()))),
                scene_transition("first"),
                set_global("unreachable_second", number(1.0)),
            ],
        )]);
        second.scenes[0].name = "second".into();
        let mut project = project(Vec::new());
        project.scenes = vec![first.scenes.remove(0), second.scenes.remove(0)];

        let report = StepRunner::seeded(1).run(&project, None, 200, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert!(report.finished);
        assert_eq!(report.current_scene.as_deref(), Some("first"));
        assert_eq!(report.scene_transitions, vec!["second".to_owned(), "first".to_owned()]);
        assert_eq!(report.scene_starts, 1);
        assert_eq!(report.scene_resumes, 1);
        assert_eq!(report.assertions.len(), 6, "{report:#?}");
        assert_eq!(report.global_variables.get("starts"), Some(&Value::from(1.0)));
        assert_eq!(report.global_variables.get("after_first"), Some(&Value::from(1.0)));
        assert_eq!(report.global_variables.get("cloned"), Some(&Value::from(1.0)));
        assert_eq!(report.global_variables.get("condition_after_resume"), Some(&Value::from(1.0)));
        assert_eq!(report.global_variables.get("unreachable_second"), Some(&Value::from(0.0)));
        assert_eq!(report.active_clones, 1);
        assert_eq!(report.clones_created, 1);
        assert_eq!(report.states.get("actor").unwrap().x, 40.0);
        assert_eq!(report.states.get("actor-c1").unwrap().x, 55.0);
        assert_eq!(report.sprite_variables.get("actor").unwrap().get("shared"), Some(&Value::from(7.0)));
        assert_eq!(report.sprite_variables.get("actor-c1").unwrap().get("shared"), Some(&Value::from(7.0)));
        assert_eq!(report.text_overlays.len(), 1);
        assert_eq!(report.text_overlays[0].text, "resumed");
    }

    #[test]
    fn coordenadas_escolhem_topmost_e_revisam_sensor_de_dedo() {
        let mut project = project_with_scripts(vec![
            ("bottom", Vec::new()),
            ("top", Vec::new()),
            ("decoration", Vec::new()),
        ]);
        for sprite in &mut project.scenes[0].sprites {
            sprite.looks.push(LookData {
                name: "box".into(),
                file_name: String::new(),
                width: Some(100),
                height: Some(100),
                collision_polygon: None,
            collision_rectangles: None,
            });
        }
        project.scenes[0].sprites[0].scripts.push(event_script(
            "WhenScript",
            None,
            None,
            vec![change_global("bottom", number(1.0))],
        ));
        project.scenes[0].sprites[1].scripts.push(event_script(
            "WhenScript",
            None,
            None,
            vec![change_global("top", number(1.0))],
        ));
        let mut touch_condition = event_script(
            "WhenConditionScript",
            None,
            None,
            vec![change_global("touched", number(1.0))],
        );
        touch_condition.condition = Some(formula(Expr::Sensor("COLLIDES_WITH_FINGER".into())));
        project.scenes[0].sprites[1].scripts.push(touch_condition);

        let report = StepRunner::seeded(1)
            .with_tap_at_position(3, 0.0, 0.0)
            .with_pointer_up(6)
            .with_tap_at_position(8, 0.0, 0.0)
            .run(&project, None, 100, 12);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.global_variables.get("bottom"), Some(&Value::from(0.0)));
        assert_eq!(report.global_variables.get("top"), Some(&Value::from(2.0)));
        assert_eq!(report.global_variables.get("touched"), Some(&Value::from(2.0)));
        assert_eq!(report.pointer_taps, 2);
        assert_eq!(report.pointer_hits, 2);
        assert_eq!(report.pointer_targets, vec!["top".to_owned(), "top".to_owned()]);
        assert_eq!(report.pointer_position, Some((0.0, 0.0)));
        assert_eq!(report.condition_evaluations, 4, "{report:#?}");
        assert_eq!(report.event_scripts_started, 4);
    }

    #[test]
    fn multitouch_drag_historico_e_sensores_seguem_touch_util() {
        let active_project = project(vec![
            with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(0.05)),
            assert_touch_function(Function::MultiFingerTouched, 1.0, 1.0),
            assert_touch_function(Function::MultiFingerTouched, 2.0, 0.0),
            assert_touch_function(Function::MultiFingerX, 1.0, -15.0),
            assert_touch_function(Function::MultiFingerY, 1.0, 25.0),
            assert_touch_function(Function::MultiFingerX, 2.0, 30.0),
            assert_touch_function(Function::MultiFingerY, 2.0, 40.0),
            assert_touch_function(Function::IndexCurrentTouch, 1.0, 1.0),
            assert_sensor("LAST_FINGER_INDEX", number(2.0)),
            assert_sensor("NUMBER_CURRENT_TOUCHES", number(1.0)),
            assert_sensor("FINGER_TOUCHED", number(1.0)),
            assert_sensor("FINGER_X", number(30.0)),
            assert_sensor("FINGER_Y", number(40.0)),
            assert_sensor("COLLIDES_WITH_FINGER", number(1.0)),
            brick("FinishStageBrick"),
        ]);
        let mut active_project = active_project;
        active_project.scenes[0].sprites[0].looks.push(LookData {
            name: "box".into(),
            file_name: String::new(),
            width: Some(100),
            height: Some(100),
            collision_polygon: None,
            collision_rectangles: None,
        });
        let active = StepRunner::seeded(1)
            .with_pointer_down_at(1, 0, 10.0, 20.0)
            .with_pointer_down_at(2, 1, 30.0, 40.0)
            .with_pointer_move_at(3, 0, -15.0, 25.0)
            .with_pointer_up_at(4, 1)
            .with_pointer_up_at(30, 0)
            .run(&active_project, None, 100, 40);
        assert!(active.succeeded(), "{active:#?}");
        assert_eq!(active.assertions.len(), 13);
        assert_eq!(active.pointer_taps, 2);
        assert_eq!(active.current_touches, 1);
        assert_eq!(active.last_touch_index, 2);
        assert_eq!(active.pointer_position, Some((-15.0, 25.0)));

        let mut released_project = project(vec![
            with_formula(brick("WaitBrick"), "TIME_TO_WAIT_IN_SECONDS", number(0.05)),
            assert_touch_function(Function::MultiFingerTouched, 1.0, 0.0),
            assert_touch_function(Function::MultiFingerTouched, 2.0, 0.0),
            assert_touch_function(Function::MultiFingerX, 1.0, 10.0),
            assert_touch_function(Function::MultiFingerY, 1.0, 20.0),
            assert_touch_function(Function::MultiFingerX, 2.0, 30.0),
            assert_touch_function(Function::MultiFingerY, 2.0, 40.0),
            assert_touch_function(Function::IndexCurrentTouch, 1.0, 0.0),
            assert_sensor("LAST_FINGER_INDEX", number(2.0)),
            assert_sensor("NUMBER_CURRENT_TOUCHES", number(0.0)),
            assert_sensor("FINGER_TOUCHED", number(0.0)),
            assert_sensor("FINGER_X", number(30.0)),
            assert_sensor("FINGER_Y", number(40.0)),
            assert_sensor("COLLIDES_WITH_FINGER", number(0.0)),
            brick("FinishStageBrick"),
        ]);
        released_project.scenes[0].sprites[0].looks.push(LookData {
            name: "box".into(),
            file_name: String::new(),
            width: Some(100),
            height: Some(100),
            collision_polygon: None,
            collision_rectangles: None,
        });
        let released = StepRunner::seeded(1)
            .with_pointer_down_at(1, 0, 10.0, 20.0)
            .with_pointer_down_at(2, 1, 30.0, 40.0)
            .with_pointer_up_at(3, 0)
            .with_pointer_up_at(4, 1)
            .run(&released_project, None, 100, 40);
        assert!(released.succeeded(), "{released:#?}");
        assert_eq!(released.assertions.len(), 13);
        assert_eq!(released.pointer_taps, 2);
        assert_eq!(released.current_touches, 0);
        assert_eq!(released.last_touch_index, 2);
        assert_eq!(released.pointer_position, None);
    }

    #[test]
    fn toque_headless_e_estatico_e_pode_ser_injetado() {
        let build = || {
            let mut project = project(Vec::new());
            let mut trigger = event_script(
                "WhenConditionScript",
                None,
                None,
                vec![set_global("fired", number(1.0))],
            );
            trigger.condition = Some(formula(Expr::Sensor("COLLIDES_WITH_FINGER".into())));
            project.scenes[0].sprites[0].scripts.push(trigger);
            project
        };

        let idle = StepRunner::seeded(1).run(&build(), None, 100, 65);
        assert!(idle.succeeded(), "{idle:#?}");
        assert_eq!(idle.condition_evaluations, 1);
        assert_eq!(idle.event_scripts_started, 0);
        assert!(idle.errors.is_empty());

        let touched = StepRunner::seeded(1)
            .with_sensor("COLLIDES_WITH_FINGER", 1.0)
            .run(&build(), None, 100, 65);
        assert!(touched.succeeded(), "{touched:#?}");
        assert_eq!(touched.condition_evaluations, 1);
        assert_eq!(touched.event_scripts_started, 1);
        assert_eq!(touched.global_variables.get("fired"), Some(&Value::from(1.0)));
    }

    #[test]
    fn scene_resume_restaura_velocidade_antes_do_proximo_passo() {
        let mut project = project(Vec::new());
        let sprite = &mut project.scenes[0].sprites[0];
        sprite.looks.push(LookData {
            name: "box".into(),
            file_name: String::new(),
            width: Some(100),
            height: Some(100),
            collision_polygon: None,
            collision_rectangles: None,
        });
        sprite.scripts[0].bricks = vec![
            brick("SetGravityBrick"),
            Brick {
                physics_type: PhysicsObjectType::Dynamic,
                ..brick("SetPhysicsObjectTypeBrick")
            },
            with_formula(brick("SetVelocityBrick"), "PHYSICS_VELOCITY_Y", number(100.0)),
            scene_transition("pause"),
            assert_sensor("OBJECT_Y_VELOCITY", number(100.0)),
            brick("FinishStageBrick"),
        ];
        project.scenes.push(Scene {
            name: "pause".into(),
            sprites: vec![Sprite {
                name: "pause".into(),
                looks: Vec::new(),
                sounds: Vec::new(),
                scripts: vec![Script {
                    kind: "StartScript".into(),
                    commented_out: false,
                    bricks: vec![scene_transition("Scene")],
                    condition: None,
                    broadcast_message: None,
                    bounce_target: None,
                    ..Script::default()
                }],
            }],
        });
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.scene_resumes, 1, "{report:#?}");
        assert_eq!(report.assertions.len(), 1, "{report:#?}");
        assert!(report.assertions[0].passed, "{report:#?}");
        assert_eq!(report.current_scene.as_deref(), Some("Scene"));
    }

    #[test]
    fn physics_speed_bricks_usam_sinais_e_ignoram_texto_invalido() {
        let dynamic = || Brick {
            physics_type: PhysicsObjectType::Dynamic,
            ..brick("SetPhysicsObjectTypeBrick")
        };
        let wait = with_formula(
            brick("WaitBrick"),
            "TIME_TO_WAIT_IN_SECONDS",
            number(5.0 / 60.0),
        );
        let project = project_with_scripts(vec![
            (
                "left",
                vec![
                    dynamic(),
                    brick("SetGravityBrick"),
                    with_formula(brick("TurnLeftSpeedBrick"), "PHYSICS_TURN_LEFT_SPEED", number(10.0)),
                    with_formula(
                        brick("TurnLeftSpeedBrick"),
                        "PHYSICS_TURN_LEFT_SPEED",
                        formula(Expr::String("not a numerical string".into())),
                    ),
                    wait.clone(),
                    brick("FinishStageBrick"),
                ],
            ),
            (
                "right",
                vec![
                    dynamic(),
                    brick("SetGravityBrick"),
                    with_formula(brick("TurnRightSpeedBrick"), "PHYSICS_TURN_RIGHT_SPEED", number(10.0)),
                    wait,
                    brick("FinishStageBrick"),
                ],
            ),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert!(report.physics_steps > 0, "{report:#?}");
        // Configurações imediatas são encadeadas; a velocidade já participa do primeiro passo.
        let active_steps = report.physics_steps;
        let delta = 10.0 * active_steps as f64 / 60.0;
        let left = report.states["left"].direction;
        let right = report.states["right"].direction;
        assert!((left - (90.0 - delta)).abs() < 0.02, "left={left} delta={delta} {report:#?}");
        assert!((right - (90.0 + delta)).abs() < 0.02, "right={right} delta={delta} {report:#?}");
    }

    #[test]
    fn bounce_na_borda_dispara_script_generico_mas_nao_seletor_de_sprite() {
        let mut project = project(vec![
            with_formula(
                with_formula(brick("PlaceAtBrick"), "X_POSITION", number(240.0)),
                "Y_POSITION",
                number(0.0),
            ),
            with_formula(brick("PointInDirectionBrick"), "DEGREES", number(90.0)),
            with_formula(brick("MoveNStepsBrick"), "STEPS", number(0.0)),
            brick("IfOnEdgeBounceBrick"),
        ]);
        let sprite = &mut project.scenes[0].sprites[0];
        sprite.looks.push(LookData {
            name: "look".into(),
            file_name: String::new(),
            width: Some(100),
            height: Some(100),
            collision_polygon: None,
            collision_rectangles: None,
        });
        sprite.scripts.push(event_script(
            "WhenBounceOffScript",
            None,
            None,
            vec![
                change_global("bounces", number(1.0)),
                assert_global("bounces", number(1.0)),
                brick("FinishStageBrick"),
            ],
        ));
        sprite.scripts.push(event_script(
            "WhenBounceOffScript",
            None,
            Some("Other"),
            vec![set_global("wrong", number(1.0))],
        ));

        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.bounce_events, 1);
        assert_eq!(report.event_scripts_started, 1);
        assert_eq!(report.global_variables.get("bounces"), Some(&Value::from(1.0)));
        assert_eq!(report.global_variables.get("wrong"), Some(&Value::from(0.0)));
    }

    #[test]
    fn clone_excluido_nao_recebe_broadcast_nem_mantem_estado() {
        let mut project = project(vec![
            brick("CloneBrick"),
            brick("WaitTillIdleBrick"),
            broadcast_wait("count"),
            assert_global("answers", number(1.0)),
            brick("FinishStageBrick"),
        ]);
        project.scenes[0].sprites[0].scripts.push(event_script(
            "WhenClonedScript",
            None,
            None,
            vec![change_global("created", number(1.0)), brick("DeleteThisCloneBrick")],
        ));
        project.scenes[0].sprites[0].scripts.push(event_script(
            "BroadcastScript",
            Some("count"),
            None,
            vec![change_global("answers", number(1.0))],
        ));

        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.clones_created, 1);
        assert_eq!(report.clone_scripts_started, 1);
        assert_eq!(report.clones_deleted, 1);
        assert_eq!(report.active_clones, 0);
        assert_eq!(report.peak_clones, 1);
        assert_eq!(report.global_variables.get("created"), Some(&Value::from(1.0)));
        assert_eq!(report.global_variables.get("answers"), Some(&Value::from(1.0)));
        assert_eq!(report.event_scripts_started, 1);
        assert_eq!(report.states.len(), 1);
        assert!(report.states.contains_key("sprite"));
    }

    #[test]
    fn clone_copia_material_tipo_e_velocidades_do_physics_look() {
        let project = project(vec![Brick {
            physics_type: PhysicsObjectType::Dynamic,
            ..brick("SetPhysicsObjectTypeBrick")
        }]);
        let scene = project.scenes.first().cloned();
        let mut execution = Execution::new(&project, scene, 1);
        execution.report.states = crate::runner::initial_scene_states(
            execution.scene.as_ref().unwrap(),
        );
        assert!(execution.sprite_uses_physics("sprite"));
        execution.register_physics_sprite("sprite", PhysicsObjectType::Dynamic);
        execution.physics.set_mass("sprite", 4.0);
        execution.physics.set_friction("sprite", 0.35);
        execution.physics.set_restitution("sprite", 0.65);
        execution.physics.set_velocity("sprite", 12.0, -34.0);
        execution.physics.set_angular_velocity("sprite", 45.0);
        let SchedulerState {
            mut tasks,
            mut subscriptions,
            mut condition_triggers,
            mut jump_tables,
        } = SchedulerState::new(&mut execution);
        create_clone(
            &mut execution,
            0,
            &mut tasks,
            &mut subscriptions,
            &mut condition_triggers,
            &mut jump_tables,
        );
        let clone = execution
            .scene
            .as_ref()
            .and_then(|scene| scene.sprites.last())
            .map(|sprite| sprite.name.clone())
            .unwrap();
        assert_ne!(clone, "sprite");
        assert_eq!(
            execution.physics.body_type(&clone),
            Some(PhysicsObjectType::Dynamic)
        );
        let material = execution.physics.material(&clone).unwrap();
        assert!((material.0 - 4.0).abs() < 1.0e-5, "{material:?}");
        assert!((material.1 - 0.35).abs() < 1.0e-5, "{material:?}");
        assert!((material.2 - 0.65).abs() < 1.0e-5, "{material:?}");
        let velocity = execution.physics.velocity(&clone).unwrap();
        assert!((velocity.0 - 12.0).abs() < 1.0e-5, "{velocity:?}");
        assert!((velocity.1 + 34.0).abs() < 1.0e-5, "{velocity:?}");
        assert!((execution.physics.angular_velocity(&clone).unwrap() - 45.0).abs() < 1.0e-4);
    }

    #[test]
    fn glide_em_um_sprite_nao_desativa_encadeamento_no_outro() {
        let project = project_with_scripts(vec![
            (
                "glider",
                vec![
                    with_formula(
                        with_formula(
                            with_formula(brick("GlideToBrick"), "DURATION_IN_SECONDS", number(1.0)),
                            "X_DESTINATION",
                            number(100.0),
                        ),
                        "Y_DESTINATION",
                        number(0.0),
                    ),
                ],
            ),
            (
                "mover",
                vec![
                    brick("ForeverBrick"),
                    with_formula(brick("IfLogicBeginBrick"), "IF_CONDITION", number(1.0)),
                    with_formula(brick("MoveNStepsBrick"), "STEPS", number(6.0)),
                    brick("IfLogicEndBrick"),
                    brick("LoopEndlessBrick"),
                ],
            ),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 4);
        assert!(report.errors.is_empty(), "{report:#?}");
        assert_eq!(report.frames, 4);
        assert_eq!(report.states["mover"].x, 24.0);
        assert!(report.states["glider"].x > 0.0);
    }

    #[test]
    fn loop_sem_acao_real_cede_um_frame_por_iteracao() {
        let project = project(vec![
            brick("ForeverBrick"),
            with_formula(brick("IfLogicBeginBrick"), "IF_CONDITION", number(0.0)),
            brick("IfLogicEndBrick"),
            brick("LoopEndlessBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 4);
        assert!(report.errors.is_empty(), "{report:#?}");
        assert_eq!(report.frames, 4);
        assert_eq!(report.executed_bricks, 9);
        assert!(report.stopped_on_limit);
    }

    #[test]
    fn acoes_imediatas_compartilham_frame_e_loop_repete_no_proximo() {
        let project = project(vec![
            brick("ForeverBrick"),
            with_formula(brick("IfLogicBeginBrick"), "IF_CONDITION", number(1.0)),
            with_formula(brick("MoveNStepsBrick"), "STEPS", number(6.0)),
            brick("IfLogicEndBrick"),
            brick("LoopEndlessBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 4);
        assert!(report.errors.is_empty(), "{report:#?}");
        assert_eq!(report.frames, 4);
        assert_eq!(report.states["sprite"].x, 24.0);
        assert_eq!(report.executed_bricks, 17);
    }

    #[test]
    fn background_por_indice_usa_categoria_propria() {
        let mut project = project(vec![
            with_formula(
                brick("SetBackgroundByIndexBrick"),
                "BACKGROUND_INDEX",
                number(2.0),
            ),
            brick("FinishStageBrick"),
        ]);
        project.scenes[0].sprites[0].looks = ["first", "second"]
            .into_iter()
            .map(|name| LookData {
                name: name.into(),
                file_name: String::new(),
                width: Some(100),
                height: Some(100),
                collision_polygon: None,
                collision_rectangles: None,
            })
            .collect();
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.states["sprite"].look_index, Some(1));
        assert!(report.unsupported_bricks.is_empty());
    }

    #[test]
    fn variavel_inexistente_avalia_como_false_sem_criar_declaracao() {
        let project = project(vec![
            assert_global("Controlando", number(0.0)),
            brick("FinishStageBrick"),
        ]);
        let report = StepRunner::seeded(1).run(&project, None, 100, 100);
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.assertions.len(), 1);
        assert!(report.assertions[0].passed);
        assert!(!report.global_variables.contains_key("Controlando"));
    }

    #[test]
    fn clones_entram_antes_do_original_e_compactam_z_ao_excluir() {
        let project = project_with_scripts(vec![
            ("background", Vec::new()),
            ("source", Vec::new()),
            ("fog", Vec::new()),
        ]);
        let scene = project.scenes.first().cloned();
        let mut execution = Execution::new(&project, scene, 1);
        execution.report.states = crate::runner::initial_scene_states(
            execution.scene.as_ref().unwrap(),
        );
        let SchedulerState {
            mut tasks,
            mut subscriptions,
            mut condition_triggers,
            mut jump_tables,
        } = SchedulerState::new(&mut execution);
        create_clone(
            &mut execution,
            1,
            &mut tasks,
            &mut subscriptions,
            &mut condition_triggers,
            &mut jump_tables,
        );
        assert_eq!(execution.report.states["source-c1"].z_index, 3);
        assert_eq!(execution.report.states["source"].z_index, 4);
        assert_eq!(execution.report.states["fog"].z_index, 5);
        create_clone(
            &mut execution,
            1,
            &mut tasks,
            &mut subscriptions,
            &mut condition_triggers,
            &mut jump_tables,
        );
        assert_eq!(execution.report.states["source-c1"].z_index, 3);
        assert_eq!(execution.report.states["source-c2"].z_index, 4);
        assert_eq!(execution.report.states["source"].z_index, 5);
        assert_eq!(execution.report.states["fog"].z_index, 6);
        delete_clone(
            &mut execution,
            &mut tasks,
            3,
            &mut subscriptions,
            &mut condition_triggers,
        );
        assert!(!execution.report.states.contains_key("source-c1"));
        let snapshot = execution.frame_snapshot();
        assert!(!snapshot.instances.iter().any(|instance| instance.name == "source-c1"));
        assert!(snapshot.instances.iter().any(|instance| instance.name == "source-c2"));
        assert_eq!(execution.report.states["source-c2"].z_index, 3);
        assert_eq!(execution.report.states["source"].z_index, 4);
        assert_eq!(execution.report.states["fog"].z_index, 5);
    }

    #[test]
    fn observador_nao_expoe_cena_nova_antes_do_primeiro_passo() {
        let mut project = project_with_scripts(vec![(
            "sprite",
            vec![scene_transition("second")],
        )]);
        project.scenes[0].name = "first".into();
        let mut second = project_with_scripts(vec![(
            "fade",
            vec![
                brick("HideBrick"),
                brick("ForeverBrick"),
                brick("NoteBrick"),
                brick("LoopEndlessBrick"),
            ],
        )]);
        second.scenes[0].name = "second".into();
        project.scenes.push(second.scenes.remove(0));
        let mut second_states = Vec::new();
        StepRunner::seeded(1).run_observed(
            &project,
            None,
            100,
            6,
            |execution| {
                let snapshot = execution.frame_snapshot();
                if snapshot.scene_name.as_deref() == Some("second") {
                    second_states.push(snapshot.report.states["fade"].look_visible);
                }
                true
            },
        );
        assert!(!second_states.is_empty());
        assert!(second_states.iter().all(|visible| !visible), "{second_states:?}");
    }

    #[test]
    fn observador_entrega_frames_e_injeta_pointer_events() {
        let mut project = project(Vec::new());
        project.scenes[0].sprites[0].scripts.push(event_script(
            "WhenTouchDownScript",
            None,
            None,
            vec![
                change_global("touched", number(1.0)),
                assert_global("touched", number(1.0)),
                brick("FinishStageBrick"),
            ],
        ));
        let mut snapshots = Vec::new();
        let report = StepRunner::seeded(1).run_observed(
            &project,
            None,
            100,
            100,
            |execution| {
                let snapshot = execution.frame_snapshot();
                snapshots.push((
                    snapshot.scene_name.clone(),
                    snapshot.instances.len(),
                    snapshot.report.frames,
                ));
                if snapshots.len() == 1 {
                    execution.queue_input(crate::RuntimeEvent::PointerDown {
                        pointer: 2,
                        x: 10.0,
                        y: 20.0,
                    });
                    execution.queue_input(crate::RuntimeEvent::PointerUpWithIndex { pointer: 2 });
                }
                true
            },
        );
        assert!(report.succeeded(), "{report:#?}");
        assert_eq!(report.pointer_taps, 1);
        assert_eq!(report.current_touches, 0);
        assert_eq!(report.global_variables.get("touched"), Some(&Value::from(1.0)));
        assert!(snapshots.len() >= 2, "{snapshots:?}");
        assert_eq!(snapshots[0].0.as_deref(), Some("Scene"));
        assert_eq!(snapshots[0].1, 1);
        assert_eq!(snapshots[0].2, 1);
    }
}
