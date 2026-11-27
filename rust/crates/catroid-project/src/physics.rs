//! Física rígida 2D com Rapier, isolada de Android e do scheduler.
//! 10 unidades de UI do Catroid correspondem a um metro no motor (PhysicsWorld.RATIO).

use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{Receiver, channel};

use rapier2d::prelude::*;

use crate::{PhysicsObjectType, SpriteState};

pub const UI_UNITS_PER_METER: f64 = 10.0;
pub const DEFAULT_GRAVITY_X: f32 = 0.0;
pub const DEFAULT_GRAVITY_Y: f32 = -10.0;
pub const DEFAULT_FRICTION: f32 = 0.2;
pub const DEFAULT_RESTITUTION: f32 = 0.8;
pub const DEFAULT_MASS: f32 = 1.0;
pub const PHYSICS_TIMESTEP: f64 = 1.0 / 60.0;
pub const DEFAULT_STAGE_WIDTH: f64 = 480.0;
pub const DEFAULT_STAGE_HEIGHT: f64 = 800.0;

struct BodyRecord {
    handle: RigidBodyHandle,
    collider: Option<ColliderHandle>,
    kind: PhysicsObjectType,
    width: f64,
    height: f64,
    last_body_state: Option<(f64, f64, f64)>,
    fixed_rotation: bool,
    glide_backup: Option<GlideBackup>,
    hangup_backup: Option<GlideBackup>,
    non_colliding: bool,
    state: SpriteState,
    mass: f32,
    friction: f32,
    restitution: f32,
    bounce_on_edge: bool,
    bounce_vertical: bool,
    bounce_horizontal: bool,
    collision_polygon: Option<Vec<(f32, f32)>>,
    collision_rectangles: Option<Vec<(f32, f32, f32, f32)>>,
    polygon_width: f64,
    polygon_height: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StageBoundary {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhysicsContactEvent {
    pub sprite: String,
    pub boundary: StageBoundary,
    pub step: u64,
    pub velocity: (f64, f64),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpriteContactEvent {
    pub first: String,
    pub second: String,
    pub step: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JointKind {
    Revolute,
    Fixed,
}

/// Definição estável para backups; handles Rapier são recriados a cada mundo.
#[derive(Clone, Debug, PartialEq)]
pub struct JointDefinition {
    pub kind: JointKind,
    pub first: String,
    pub second: String,
    pub anchor_x: f64,
    pub anchor_y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlideBackup {
    pub kind: PhysicsObjectType,
    pub velocity: (f64, f64),
    pub angular_velocity: f64,
    pub gravity_scale: f64,
}

fn capture_body_backup(body: &RigidBody, kind: PhysicsObjectType) -> GlideBackup {
    let velocity = body.linvel();
    GlideBackup {
        kind,
        velocity: (
            velocity.x as f64 * UI_UNITS_PER_METER,
            velocity.y as f64 * UI_UNITS_PER_METER,
        ),
        angular_velocity: body.angvel().to_degrees() as f64,
        gravity_scale: body.gravity_scale() as f64,
    }
}

fn suspend_body(body: &mut RigidBody) {
    body.set_gravity_scale(0.0, true);
    body.set_linvel(Vector::new(0.0, 0.0), true);
    body.set_angvel(0.0, true);
}

fn restore_body_backup(body: &mut RigidBody, backup: GlideBackup) {
    body.set_gravity_scale(backup.gravity_scale as f32, true);
    body.set_linvel(
        Vector::new(
            (backup.velocity.0 / UI_UNITS_PER_METER) as f32,
            (backup.velocity.1 / UI_UNITS_PER_METER) as f32,
        ),
        true,
    );
    body.set_angvel(backup.angular_velocity.to_radians() as f32, true);
}

fn outside_active_area(record: &BodyRecord, stage_width: f64, stage_height: f64) -> bool {
    let circumference = (record.width + 1.0).hypot(record.height + 1.0) / 2.0;
    record.state.x.abs() - circumference > stage_width * 3.0 / 2.0
        || record.state.y.abs() - circumference > stage_height * 2.0 / 2.0
}

fn object_groups(kind: PhysicsObjectType, bounce_on_edge: bool) -> InteractionGroups {
    let filter = if bounce_on_edge {
        Group::ALL
    } else if kind == PhysicsObjectType::None {
        Group::NONE
    } else {
        Group::from_bits_retain(Group::ALL.bits() & !Group::GROUP_2.bits())
    };
    InteractionGroups::new(Group::GROUP_3, filter, InteractionTestMode::And)
}

/// Mundo reutilizável: uma pipeline e seus buffers permanecem entre frames.
pub struct PhysicsWorld {
    pipeline: PhysicsPipeline,
    islands: IslandManager,
    broad_phase: BroadPhaseBvh,
    narrow_phase: NarrowPhase,
    bodies: RigidBodySet,
    colliders: ColliderSet,
    impulse_joints: ImpulseJointSet,
    joint_definitions: Vec<(ImpulseJointHandle, JointDefinition)>,
    multibody_joints: MultibodyJointSet,
    soft_bodies: SoftBodySet,
    ccd_solver: CCDSolver,
    integration: IntegrationParameters,
    gravity: Vector,
    records: BTreeMap<String, BodyRecord>,
    boundary_colliders: HashMap<ColliderHandle, StageBoundary>,
    collider_sprites: HashMap<ColliderHandle, String>,
    pending_contacts: Vec<PhysicsContactEvent>,
    active_sprite_contacts: BTreeMap<(String, String), usize>,
    completed_sprite_contacts: Vec<SpriteContactEvent>,
    collision_collector: ChannelEventCollector,
    collision_receiver: Receiver<CollisionEvent>,
    _contact_force_receiver: Receiver<ContactForceEvent>,
    _soft_body_tear_receiver: Receiver<SoftBodyTearEvent>,
    boundary_body: Option<RigidBodyHandle>,
    stage_width: f64,
    stage_height: f64,
    steps: u64,
}

impl PhysicsWorld {
    pub fn new() -> Self {
        let mut integration = IntegrationParameters::default();
        integration.dt = PHYSICS_TIMESTEP as f32;
        integration.num_solver_iterations = 8;
        let (collision_sender, collision_receiver) = channel();
        let (contact_force_sender, contact_force_receiver) = channel();
        let (soft_body_tear_sender, soft_body_tear_receiver) = channel();
        let mut world = Self {
            pipeline: PhysicsPipeline::new(),
            islands: IslandManager::new(),
            broad_phase: BroadPhaseBvh::new(),
            narrow_phase: NarrowPhase::new(),
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            impulse_joints: ImpulseJointSet::new(),
            joint_definitions: Vec::new(),
            multibody_joints: MultibodyJointSet::new(),
            soft_bodies: SoftBodySet::new(),
            ccd_solver: CCDSolver::new(),
            integration,
            gravity: Vector::new(DEFAULT_GRAVITY_X, DEFAULT_GRAVITY_Y),
            records: BTreeMap::new(),
            boundary_colliders: HashMap::new(),
            collider_sprites: HashMap::new(),
            pending_contacts: Vec::new(),
            active_sprite_contacts: BTreeMap::new(),
            completed_sprite_contacts: Vec::new(),
            collision_collector: ChannelEventCollector::new(
                collision_sender,
                contact_force_sender,
                soft_body_tear_sender,
            ),
            collision_receiver,
            _contact_force_receiver: contact_force_receiver,
            _soft_body_tear_receiver: soft_body_tear_receiver,
            boundary_body: None,
            stage_width: DEFAULT_STAGE_WIDTH,
            stage_height: DEFAULT_STAGE_HEIGHT,
            steps: 0,
        };
        world.create_stage_boundaries();
        world
    }

    fn create_stage_boundaries(&mut self) {
        let body = self.bodies.insert(RigidBodyBuilder::fixed());
        self.boundary_body = Some(body);
        let half_width = (self.stage_width / (2.0 * UI_UNITS_PER_METER)) as f32;
        let half_height = (self.stage_height / (2.0 * UI_UNITS_PER_METER)) as f32;
        let half_frame = (5.0 / (2.0 * UI_UNITS_PER_METER)) as f32;
        let sides = [
            (StageBoundary::Top, 0.0, half_height + half_frame, half_width, half_frame),
            (StageBoundary::Bottom, 0.0, -half_height - half_frame, half_width, half_frame),
            (StageBoundary::Left, -half_width - half_frame, 0.0, half_frame, half_height),
            (StageBoundary::Right, half_width + half_frame, 0.0, half_frame, half_height),
        ];
        for (boundary, x, y, half_x, half_y) in sides {
            let collider = ColliderBuilder::cuboid(half_x, half_y)
                .translation(Vector::new(x, y))
                .collision_groups(InteractionGroups::new(
                    Group::GROUP_2,
                    Group::GROUP_3,
                    InteractionTestMode::And,
                ))
                .friction(DEFAULT_FRICTION)
                .friction_combine_rule(CoefficientCombineRule::GeometricMean)
                .restitution_combine_rule(CoefficientCombineRule::Max)
                .active_events(ActiveEvents::COLLISION_EVENTS);
            let handle = self.colliders.insert_with_parent(collider, body, &mut self.bodies);
            self.boundary_colliders.insert(handle, boundary);
        }
    }

    pub fn set_stage_size(&mut self, width: f64, height: f64) {
        if !width.is_finite()
            || !height.is_finite()
            || width <= 0.0
            || height <= 0.0
            || (self.stage_width == width && self.stage_height == height)
        {
            return;
        }
        if let Some(body) = self.boundary_body.take() {
            self.bodies.remove(
                body,
                &mut self.islands,
                &mut self.colliders,
                &mut self.impulse_joints,
                &mut self.multibody_joints,
                &mut self.soft_bodies,
                true,
            );
        }
        self.boundary_colliders.clear();
        self.stage_width = width;
        self.stage_height = height;
        self.create_stage_boundaries();
    }

    pub fn reset(&mut self) {
        let (width, height) = (self.stage_width, self.stage_height);
        *self = Self::new();
        self.set_stage_size(width, height);
    }

    fn local_anchor(body: &RigidBody, world_anchor: Vector) -> Vector {
        let delta = world_anchor - body.translation();
        let (sin, cos) = body.rotation().angle().sin_cos();
        Vector::new(
            cos * delta.x + sin * delta.y,
            -sin * delta.x + cos * delta.y,
        )
    }

    pub fn create_revolute_joint(
        &mut self,
        first: &str,
        second: &str,
        anchor_x: f64,
        anchor_y: f64,
    ) -> Option<ImpulseJointHandle> {
        self.create_joint(JointDefinition {
            kind: JointKind::Revolute,
            first: first.to_owned(),
            second: second.to_owned(),
            anchor_x,
            anchor_y,
        })
    }

    pub fn create_fixed_joint(
        &mut self,
        first: &str,
        second: &str,
        anchor_x: f64,
        anchor_y: f64,
    ) -> Option<ImpulseJointHandle> {
        self.create_joint(JointDefinition {
            kind: JointKind::Fixed,
            first: first.to_owned(),
            second: second.to_owned(),
            anchor_x,
            anchor_y,
        })
    }

    fn create_joint(&mut self, definition: JointDefinition) -> Option<ImpulseJointHandle> {
        if !definition.anchor_x.is_finite() || !definition.anchor_y.is_finite() {
            return None;
        }
        let first_record = self.records.get(&definition.first)?;
        let second_record = self.records.get(&definition.second)?;
        let anchor = Vector::new(
            (definition.anchor_x / UI_UNITS_PER_METER) as f32,
            (definition.anchor_y / UI_UNITS_PER_METER) as f32,
        );
        let local1 = Self::local_anchor(&self.bodies[first_record.handle], anchor);
        let local2 = Self::local_anchor(&self.bodies[second_record.handle], anchor);
        let handle = match definition.kind {
            JointKind::Revolute => self.impulse_joints.insert(
                first_record.handle,
                second_record.handle,
                RevoluteJointBuilder::new()
                    .local_anchor1(local1)
                    .local_anchor2(local2)
                    .contacts_enabled(false),
                true,
            ),
            JointKind::Fixed => self.impulse_joints.insert(
                first_record.handle,
                second_record.handle,
                FixedJointBuilder::new()
                    .local_anchor1(local1)
                    .local_anchor2(local2)
                    .contacts_enabled(false),
                true,
            ),
        };
        self.joint_definitions.push((handle, definition));
        Some(handle)
    }

    pub fn remove_joint(&mut self, handle: ImpulseJointHandle) -> bool {
        let removed = self.impulse_joints.remove(handle, true).is_some();
        if removed {
            self.joint_definitions.retain(|(candidate, _)| *candidate != handle);
        }
        removed
    }

    pub fn joint_count(&self) -> usize {
        self.impulse_joints.len()
    }

    pub fn capture_joints(&self) -> Vec<JointDefinition> {
        self.joint_definitions
            .iter()
            .map(|(_, definition)| definition.clone())
            .collect()
    }

    pub fn restore_joints(&mut self, snapshots: &[JointDefinition]) -> usize {
        let handles: Vec<_> = self.joint_definitions.iter().map(|(handle, _)| *handle).collect();
        for handle in handles {
            self.impulse_joints.remove(handle, true);
        }
        self.joint_definitions.clear();
        snapshots
            .iter()
            .filter(|definition| self.create_joint((*definition).clone()).is_some())
            .count()
    }

    fn refresh_collider_state(&mut self, sprite: &str) {
        let Some(record) = self.records.get(sprite) else {
            return;
        };
        let Some(collider) = record.collider else {
            return;
        };
        let groups = if record.non_colliding {
            InteractionGroups::new(Group::GROUP_3, Group::NONE, InteractionTestMode::And)
        } else {
            object_groups(record.kind, record.bounce_on_edge)
        };
        let sensor = record.glide_backup.is_some() || record.kind == PhysicsObjectType::None;
        let collider = &mut self.colliders[collider];
        collider.set_sensor(sensor);
        collider.set_collision_groups(groups);
    }

    fn update_object_state(&mut self, sprite: &str) {
        let Some(record) = self.records.get(sprite) else {
            return;
        };
        let external_hangup = !record.state.visible
            || !record.state.look_visible
            || record.state.transparency >= 100.0
            || outside_active_area(record, self.stage_width, self.stage_height);
        let gliding = record.glide_backup.is_some();
        let handle = record.handle;
        let kind = record.kind;
        let has_hangup = record.hangup_backup.is_some();
        if external_hangup && !gliding && !has_hangup {
            let backup = capture_body_backup(&self.bodies[handle], kind);
            let record = self.records.get_mut(sprite).expect("registro ainda existe");
            record.hangup_backup = Some(backup);
            suspend_body(&mut self.bodies[handle]);
            record.last_body_state = None;
        } else if !external_hangup && !gliding && has_hangup {
            let backup = self
                .records
                .get_mut(sprite)
                .and_then(|record| record.hangup_backup.take())
                .expect("backup confirmado acima");
            restore_body_backup(&mut self.bodies[handle], backup);
            self.records
                .get_mut(sprite)
                .expect("registro ainda existe")
                .last_body_state = None;
        }
        self.records
            .get_mut(sprite)
            .expect("registro ainda existe")
            .non_colliding = external_hangup;
        self.refresh_collider_state(sprite);
    }

    pub fn object_state_flags(&self, sprite: &str) -> Option<(bool, bool, bool)> {
        self.records.get(sprite).map(|record| {
            (
                record.glide_backup.is_some() || record.hangup_backup.is_some(),
                record.non_colliding,
                record.glide_backup.is_some(),
            )
        })
    }

    pub fn set_gliding(&mut self, sprite: &str, active: bool) {
        let Some(record) = self.records.get(sprite) else {
            return;
        };
        let handle = record.handle;
        if active {
            if record.glide_backup.is_some() {
                return;
            }
            let backup = capture_body_backup(&self.bodies[handle], record.kind);
            let record = self.records.get_mut(sprite).expect("registro ainda existe");
            record.glide_backup = Some(backup);
            record.kind = PhysicsObjectType::Fixed;
            let body = &mut self.bodies[handle];
            body.set_body_type(RigidBodyType::KinematicVelocityBased, true);
            suspend_body(body);
        } else {
            let Some(backup) = self
                .records
                .get_mut(sprite)
                .and_then(|record| record.glide_backup.take())
            else {
                return;
            };
            let record = self.records.get_mut(sprite).expect("registro ainda existe");
            record.kind = backup.kind;
            let rapier_type = if backup.kind == PhysicsObjectType::Dynamic {
                RigidBodyType::Dynamic
            } else {
                RigidBodyType::KinematicVelocityBased
            };
            self.bodies[handle].set_body_type(rapier_type, true);
            let external_hangup = !record.state.visible
                || !record.state.look_visible
                || record.state.transparency >= 100.0
                || outside_active_area(record, self.stage_width, self.stage_height);
            if external_hangup {
                if record.hangup_backup.is_none() {
                    record.hangup_backup = Some(backup);
                }
                suspend_body(&mut self.bodies[handle]);
            } else if let Some(hangup) = record.hangup_backup.take() {
                restore_body_backup(&mut self.bodies[handle], hangup);
            } else {
                restore_body_backup(&mut self.bodies[handle], backup);
            }
        }
        self.records
            .get_mut(sprite)
            .expect("registro ainda existe")
            .last_body_state = None;
        self.refresh_collider_state(sprite);
    }

    pub fn is_gliding(&self, sprite: &str) -> bool {
        self.records.get(sprite).is_some_and(|record| record.glide_backup.is_some())
    }

    pub fn capture_glide_backups(&self) -> BTreeMap<String, GlideBackup> {
        self.records
            .iter()
            .filter_map(|(name, record)| record.glide_backup.map(|backup| (name.clone(), backup)))
            .collect()
    }

    pub fn restore_glide_backups(&mut self, snapshots: &BTreeMap<String, GlideBackup>) {
        for (name, backup) in snapshots {
            let Some(record) = self.records.get_mut(name) else {
                continue;
            };
            record.glide_backup = Some(*backup);
            record.kind = PhysicsObjectType::Fixed;
            let body = &mut self.bodies[record.handle];
            body.set_body_type(RigidBodyType::KinematicVelocityBased, true);
            body.set_gravity_scale(0.0, true);
            body.set_linvel(Vector::new(0.0, 0.0), true);
            body.set_angvel(0.0, true);
            if let Some(collider) = record.collider {
                self.colliders[collider].set_sensor(true);
                self.colliders[collider]
                    .set_collision_groups(object_groups(record.kind, record.bounce_on_edge));
            }
        }
    }

    pub fn capture_hangup_backups(&self) -> BTreeMap<String, GlideBackup> {
        self.records
            .iter()
            .filter_map(|(name, record)| record.hangup_backup.map(|backup| (name.clone(), backup)))
            .collect()
    }

    pub fn restore_hangup_backups(&mut self, snapshots: &BTreeMap<String, GlideBackup>) {
        for (name, backup) in snapshots {
            let Some(record) = self.records.get_mut(name) else {
                continue;
            };
            record.hangup_backup = Some(*backup);
            suspend_body(&mut self.bodies[record.handle]);
            record.last_body_state = None;
            self.refresh_collider_state(name);
        }
    }

    pub fn set_gravity(&mut self, x: f64, y: f64) {
        self.gravity = Vector::new(x as f32, y as f32);
        for record in self.records.values() {
            if record.kind == PhysicsObjectType::Dynamic {
                self.bodies[record.handle].wake_up(true);
            }
        }
    }

    pub fn gravity(&self) -> (f64, f64) {
        (self.gravity.x as f64, self.gravity.y as f64)
    }

    pub fn capture_body_types(&self) -> BTreeMap<String, PhysicsObjectType> {
        self.records
            .iter()
            .map(|(name, record)| (name.clone(), record.kind))
            .collect()
    }

    pub fn body_count(&self) -> usize {
        self.records.len()
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    pub fn body_type(&self, sprite: &str) -> Option<PhysicsObjectType> {
        self.records.get(sprite).map(|record| record.kind)
    }

    pub fn has_collider(&self, sprite: &str) -> bool {
        self.records
            .get(sprite)
            .is_some_and(|record| record.collider.is_some())
    }

    pub fn collider_part_count(&self, sprite: &str) -> usize {
        self.records
            .get(sprite)
            .and_then(|record| record.collider)
            .and_then(|handle| self.colliders[handle].shape().as_compound())
            .map(|compound| compound.shapes().len())
            .unwrap_or(0)
    }

    pub fn is_sleeping(&self, sprite: &str) -> Option<bool> {
        self.records
            .get(sprite)
            .map(|record| self.bodies[record.handle].is_sleeping())
    }

    pub fn set_body_type(
        &mut self,
        sprite: impl Into<String>,
        state: &SpriteState,
        width: f64,
        height: f64,
        kind: PhysicsObjectType,
    ) {
        let sprite = sprite.into();
        let rapier_type = if kind == PhysicsObjectType::Dynamic {
            RigidBodyType::Dynamic
        } else {
            RigidBodyType::KinematicVelocityBased
        };
        if let Some(record) = self.records.get_mut(&sprite) {
            if let Some(backup) = record.glide_backup.as_mut() {
                backup.kind = kind;
            }
            if let Some(backup) = record.hangup_backup.as_mut() {
                backup.kind = kind;
            }
            let gliding = record.glide_backup.is_some();
            let suspended = gliding || record.hangup_backup.is_some();
            record.kind = if gliding { PhysicsObjectType::Fixed } else { kind };
            let effective_type = if record.kind == PhysicsObjectType::Dynamic {
                RigidBodyType::Dynamic
            } else {
                RigidBodyType::KinematicVelocityBased
            };
            let body = &mut self.bodies[record.handle];
            body.set_body_type(effective_type, true);
            body.enable_ccd(kind == PhysicsObjectType::Dynamic);
            if suspended {
                suspend_body(body);
            } else {
                body.set_gravity_scale(if kind == PhysicsObjectType::Dynamic { 1.0 } else { 0.0 }, true);
            }
            record.last_body_state = None;
            self.refresh_collider_state(&sprite);
            self.sync_sprite(&sprite, state, width, height);
            return;
        }

        let mut builder = RigidBodyBuilder::new(rapier_type)
            .translation(Vector::new(
                (state.x / UI_UNITS_PER_METER) as f32,
                (state.y / UI_UNITS_PER_METER) as f32,
            ))
            .rotation(state.stage_rotation().to_radians() as f32)
            .gravity_scale(if kind == PhysicsObjectType::Dynamic { 1.0 } else { 0.0 })
            .can_sleep(true)
            .ccd_enabled(kind == PhysicsObjectType::Dynamic);
        if kind == PhysicsObjectType::Dynamic {
            builder = builder.soft_ccd_prediction(0.1);
        }
        if state.rotation_style != 1 {
            builder = builder.lock_rotations();
        }
        let handle = self.bodies.insert(builder);
        let collider = self.create_collider(&sprite, handle, width, height, kind);
        self.records.insert(
            sprite,
            BodyRecord {
                handle,
                collider,
                kind,
                width,
                height,
                last_body_state: None,
                fixed_rotation: state.rotation_style != 1,
                glide_backup: None,
                hangup_backup: None,
                non_colliding: false,
                state: state.clone(),
                mass: DEFAULT_MASS,
                friction: DEFAULT_FRICTION,
                restitution: DEFAULT_RESTITUTION,
                bounce_on_edge: false,
                bounce_vertical: false,
                bounce_horizontal: false,
                collision_polygon: None,
                collision_rectangles: None,
                polygon_width: 0.0,
                polygon_height: 0.0,
            },
        );
    }

    fn create_collider(
        &mut self,
        sprite: &str,
        body: RigidBodyHandle,
        width: f64,
        height: f64,
        kind: PhysicsObjectType,
    ) -> Option<ColliderHandle> {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return None;
        }
        let (mass, friction, restitution, bounce_on_edge, polygon, rectangles, polygon_width, polygon_height) = self
            .records
            .get(sprite)
            .map(|record| {
                (
                    record.mass,
                    record.friction,
                    record.restitution,
                    record.bounce_on_edge,
                    record.collision_polygon.clone(),
                    record.collision_rectangles.clone(),
                    record.polygon_width,
                    record.polygon_height,
                )
            })
            .unwrap_or((DEFAULT_MASS, DEFAULT_FRICTION, DEFAULT_RESTITUTION, false, None, None, 0.0, 0.0));
        let cuboid = || {
            ColliderBuilder::cuboid(
                (width / (2.0 * UI_UNITS_PER_METER)) as f32,
                (height / (2.0 * UI_UNITS_PER_METER)) as f32,
            )
        };
        let scale_x = if polygon_width > 0.0 { width / polygon_width } else { 1.0 };
        let scale_y = if polygon_height > 0.0 { height / polygon_height } else { 1.0 };
        let mut builder = if let Some(rectangles) = rectangles {
            if rectangles.is_empty() {
                return None;
            }
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            for (center_x, center_y, half_width, half_height) in rectangles {
                let center_x = center_x as f64 * scale_x / UI_UNITS_PER_METER;
                let center_y = center_y as f64 * scale_y / UI_UNITS_PER_METER;
                let half_width = (half_width as f64 * scale_x / UI_UNITS_PER_METER).abs();
                let half_height = (half_height as f64 * scale_y / UI_UNITS_PER_METER).abs();
                if half_width <= 0.0 || half_height <= 0.0 {
                    continue;
                }
                let base = vertices.len() as u32;
                vertices.extend([
                    Vector::new((center_x - half_width) as f32, (center_y - half_height) as f32),
                    Vector::new((center_x + half_width) as f32, (center_y - half_height) as f32),
                    Vector::new((center_x + half_width) as f32, (center_y + half_height) as f32),
                    Vector::new((center_x - half_width) as f32, (center_y + half_height) as f32),
                ]);
                indices.extend([
                    [base, base + 1],
                    [base + 1, base + 2],
                    [base + 2, base + 3],
                    [base + 3, base],
                ]);
            }
            if vertices.is_empty() {
                return None;
            }
            ColliderBuilder::convex_decomposition(&vertices, &indices)
        } else if let Some(vertices) = polygon {
            if vertices.is_empty() {
                return None;
            }
            let points: Vec<Vector> = vertices
                .into_iter()
                .map(|(x, y)| {
                    Vector::new(
                        (x as f64 * scale_x / UI_UNITS_PER_METER) as f32,
                        (y as f64 * scale_y / UI_UNITS_PER_METER) as f32,
                    )
                })
                .collect();
            if points.len() >= 3 {
                ColliderBuilder::convex_hull(&points).unwrap_or_else(|| cuboid())
            } else {
                cuboid()
            }
        } else {
            cuboid()
        };
        builder = builder
        .friction(friction)
        .friction_combine_rule(CoefficientCombineRule::GeometricMean)
        .restitution(restitution)
        .restitution_combine_rule(CoefficientCombineRule::Max)
        .mass(mass)
        .collision_groups(object_groups(kind, bounce_on_edge))
        .active_events(ActiveEvents::COLLISION_EVENTS);
        if kind == PhysicsObjectType::None
            || self
                .records
                .get(sprite)
                .is_some_and(|record| record.glide_backup.is_some())
        {
            builder = builder.sensor(true);
        }
        let collider = self.colliders.insert_with_parent(builder, body, &mut self.bodies);
        self.collider_sprites.insert(collider, sprite.to_owned());
        Some(collider)
    }

    pub fn set_collision_polygon(
        &mut self,
        sprite: &str,
        polygon: Option<&[(f32, f32)]>,
        polygon_width: f64,
        polygon_height: f64,
    ) {
        self.set_collision_shape(sprite, polygon, None, polygon_width, polygon_height);
    }

    pub fn set_collision_shape(
        &mut self,
        sprite: &str,
        polygon: Option<&[(f32, f32)]>,
        rectangles: Option<&[(f32, f32, f32, f32)]>,
        polygon_width: f64,
        polygon_height: f64,
    ) {
        let Some((handle, kind, width, height, old, changed)) = self.records.get(sprite).map(|record| {
            (
                record.handle,
                record.kind,
                record.width,
                record.height,
                record.collider,
                record.collision_polygon.as_deref() != polygon
                    || record.collision_rectangles.as_deref() != rectangles
                    || ((polygon.is_some() || rectangles.is_some())
                        && (record.polygon_width != polygon_width
                            || record.polygon_height != polygon_height)),
            )
        }) else {
            return;
        };
        if !changed {
            return;
        }
        self.forget_sprite_contacts(sprite);
        if let Some(old) = old {
            self.collider_sprites.remove(&old);
            self.colliders.remove(
                old,
                &mut self.islands,
                &mut self.bodies,
                &mut self.soft_bodies,
                true,
            );
        }
        {
            let record = self.records.get_mut(sprite).expect("registro ainda existe");
            record.collision_polygon = polygon.map(|vertices| vertices.to_vec());
            record.collision_rectangles = rectangles.map(|parts| parts.to_vec());
            record.polygon_width = polygon_width;
            record.polygon_height = polygon_height;
        }
        let collider = self.create_collider(sprite, handle, width, height, kind);
        let record = self.records.get_mut(sprite).expect("registro ainda existe");
        record.collider = collider;
        self.bodies[record.handle].wake_up(true);
        self.refresh_collider_state(sprite);
    }

    pub fn sync_sprite(&mut self, sprite: &str, state: &SpriteState, width: f64, height: f64) {
        let Some((handle, kind, resize)) = self.records.get(sprite).map(|record| {
            (
                record.handle,
                record.kind,
                (record.width - width).abs() > 1.0e-6
                    || (record.height - height).abs() > 1.0e-6,
            )
        }) else {
            return;
        };
        if resize {
            self.forget_sprite_contacts(sprite);
            let old = self
                .records
                .get_mut(sprite)
                .and_then(|record| record.collider.take());
            if let Some(old) = old {
                self.collider_sprites.remove(&old);
                self.colliders.remove(
                    old,
                    &mut self.islands,
                    &mut self.bodies,
                    &mut self.soft_bodies,
                    true,
                );
            }
            let collider = self.create_collider(sprite, handle, width, height, kind);
            let record = self.records.get_mut(sprite).expect("registro ainda existe");
            record.collider = collider;
            record.width = width;
            record.height = height;
        }
        let record = self.records.get_mut(sprite).expect("registro ainda existe");
        let fixed_rotation = state.rotation_style != 1;
        if record.fixed_rotation != fixed_rotation {
            record.fixed_rotation = fixed_rotation;
            self.bodies[record.handle].lock_rotations(fixed_rotation, true);
        }
        let body = &mut self.bodies[record.handle];
        let translation = Vector::new(
            (state.x / UI_UNITS_PER_METER) as f32,
            (state.y / UI_UNITS_PER_METER) as f32,
        );
        let rotation = Rotation::new(state.stage_rotation().to_radians() as f32);
        let current = (state.x, state.y, state.direction);
        if record.last_body_state != Some(current) {
            body.set_translation(translation, true);
            body.set_rotation(rotation, true);
        }
        record.state = state.clone();
        self.update_object_state(sprite);
    }

    pub fn set_velocity(&mut self, sprite: &str, x: f64, y: f64) {
        let Some(record) = self.records.get(sprite) else {
            return;
        };
        self.bodies[record.handle].set_linvel(
            Vector::new(
                (x / UI_UNITS_PER_METER) as f32,
                (y / UI_UNITS_PER_METER) as f32,
            ),
            true,
        );
    }

    pub fn velocity(&self, sprite: &str) -> Option<(f64, f64)> {
        self.records.get(sprite).map(|record| {
            let velocity = self.bodies[record.handle].linvel();
            (
                velocity.x as f64 * UI_UNITS_PER_METER,
                velocity.y as f64 * UI_UNITS_PER_METER,
            )
        })
    }

    pub fn angular_velocity(&self, sprite: &str) -> Option<f64> {
        self.records.get(sprite).map(|record| {
            self.bodies[record.handle].angvel().to_degrees() as f64
        })
    }

    pub fn set_angular_velocity(&mut self, sprite: &str, degrees_per_second: f64) {
        if !degrees_per_second.is_finite() {
            return;
        }
        if let Some(record) = self.records.get(sprite) {
            self.bodies[record.handle]
                .set_angvel(degrees_per_second.to_radians() as f32, true);
        }
    }

    pub fn capture_velocities(&self) -> BTreeMap<String, (f64, f64, f64)> {
        self.records
            .keys()
            .map(|name| {
                let (x, y) = self.velocity(name).unwrap_or((0.0, 0.0));
                let angular = self.angular_velocity(name).unwrap_or(0.0);
                (name.clone(), (x, y, angular))
            })
            .collect()
    }

    pub fn restore_velocities(&mut self, snapshots: &BTreeMap<String, (f64, f64, f64)>) {
        for (name, (x, y, angular)) in snapshots {
            if self.records.contains_key(name) {
                self.set_velocity(name, *x, *y);
                self.set_angular_velocity(name, *angular);
            }
        }
    }

    pub fn set_mass(&mut self, sprite: &str, mass: f64) {
        if !mass.is_finite() {
            return;
        }
        let mass = mass.max(1.0e-6) as f32;
        if let Some(record) = self.records.get_mut(sprite) {
            record.mass = mass;
            if let Some(collider) = record.collider {
                self.colliders[collider].set_mass(mass);
            }
            self.bodies[record.handle].wake_up(true);
        }
    }

    pub fn set_restitution(&mut self, sprite: &str, restitution: f64) {
        if !restitution.is_finite() {
            return;
        }
        let restitution = restitution.max(0.0) as f32;
        if let Some(record) = self.records.get_mut(sprite) {
            record.restitution = restitution;
            if let Some(collider) = record.collider {
                self.colliders[collider].set_restitution(restitution);
            }
            self.bodies[record.handle].wake_up(true);
        }
    }

    pub fn set_friction(&mut self, sprite: &str, friction: f64) {
        if !friction.is_finite() {
            return;
        }
        let friction = friction.clamp(0.0, 1.0) as f32;
        if let Some(record) = self.records.get_mut(sprite) {
            record.friction = friction;
            if let Some(collider) = record.collider {
                self.colliders[collider].set_friction(friction);
            }
            self.bodies[record.handle].wake_up(true);
        }
    }

    pub fn material(&self, sprite: &str) -> Option<(f64, f64, f64)> {
        self.records.get(sprite).map(|record| {
            (
                record.mass as f64,
                record.friction as f64,
                record.restitution as f64,
            )
        })
    }

    pub fn capture_materials(&self) -> BTreeMap<String, (f64, f64, f64)> {
        self.records
            .keys()
            .filter_map(|name| self.material(name).map(|material| (name.clone(), material)))
            .collect()
    }

    pub fn restore_materials(&mut self, snapshots: &BTreeMap<String, (f64, f64, f64)>) {
        for (name, (mass, friction, restitution)) in snapshots {
            if self.records.contains_key(name) {
                self.set_mass(name, *mass);
                self.set_friction(name, *friction);
                self.set_restitution(name, *restitution);
            }
        }
    }

    pub fn set_bounce_on_edge(&mut self, sprite: &str, enabled: bool) {
        if let Some(record) = self.records.get_mut(sprite) {
            record.bounce_on_edge = enabled;
            if !enabled {
                record.bounce_vertical = false;
                record.bounce_horizontal = false;
            }
        }
        self.refresh_collider_state(sprite);
    }

    fn boundary_box(&self, sprite: &str) -> Option<(f64, f64, f64, f64)> {
        let record = self.records.get(sprite)?;
        let collider = record.collider?;
        let aabb = self.colliders[collider]
            .shape()
            .compute_aabb(self.bodies[record.handle].position());
        Some((
            aabb.mins.x as f64 * UI_UNITS_PER_METER,
            aabb.mins.y as f64 * UI_UNITS_PER_METER,
            aabb.maxs.x as f64 * UI_UNITS_PER_METER,
            aabb.maxs.y as f64 * UI_UNITS_PER_METER,
        ))
    }

    fn edge_reposition(
        &self,
        sprite: &str,
        horizontal: bool,
    ) -> Option<(StageBoundary, f64)> {
        let (lower_x, lower_y, upper_x, upper_y) = self.boundary_box(sprite)?;
        if horizontal {
            let width = upper_x - lower_x;
            let center = lower_x + width / 2.0;
            let left_inner = -self.stage_width / 2.0 + width / 2.0;
            let left_outer = left_inner - 0.9 * width;
            if left_outer < center && center < left_inner {
                return Some((StageBoundary::Left, (lower_x + self.stage_width / 2.0).abs()));
            }
            let right_inner = self.stage_width / 2.0 - width / 2.0;
            let right_outer = right_inner + 0.9 * width;
            if right_inner < center && center < right_outer {
                return Some((StageBoundary::Right, -(upper_x - self.stage_width / 2.0).abs()));
            }
        } else {
            let height = upper_y - lower_y;
            let center = lower_y + height / 2.0;
            let bottom_inner = -self.stage_height / 2.0 + height / 2.0;
            let bottom_outer = bottom_inner - 0.9 * height;
            if bottom_outer < center && center < bottom_inner {
                return Some((StageBoundary::Bottom, (lower_y + self.stage_height / 2.0).abs()));
            }
            let top_inner = self.stage_height / 2.0 - height / 2.0;
            let top_outer = top_inner + 0.9 * height;
            if top_inner < center && center < top_outer {
                return Some((StageBoundary::Top, -(upper_y - self.stage_height / 2.0).abs()));
            }
        }
        None
    }

    fn apply_edge_offset(&mut self, sprite: &str, horizontal: bool, offset: f64) {
        let Some(record) = self.records.get_mut(sprite) else {
            return;
        };
        if horizontal {
            record.state.x += offset;
        } else {
            record.state.y += offset;
        }
        let body = &mut self.bodies[record.handle];
        let mut translation = body.translation();
        if horizontal {
            translation.x += (offset / UI_UNITS_PER_METER) as f32;
        } else {
            translation.y += (offset / UI_UNITS_PER_METER) as f32;
        }
        body.set_translation(translation, true);
    }

    pub fn edge_bounce_sprites(&self) -> Vec<String> {
        self.records
            .iter()
            .filter(|(_, record)| record.bounce_on_edge)
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn edge_bounce_axes(&self, sprite: &str) -> Option<(bool, bool)> {
        self.records
            .get(sprite)
            .map(|record| (record.bounce_vertical, record.bounce_horizontal))
    }

    pub fn update_edge_bounce(
        &mut self,
        sprite: &str,
        moved_by_steps: bool,
    ) -> Option<(SpriteState, usize)> {
        if !self.records.get(sprite)?.bounce_on_edge {
            return None;
        }
        let mut events = 0;
        for horizontal in [true, false] {
            let Some((side, offset)) = self.edge_reposition(sprite, horizontal) else {
                continue;
            };
            let velocity = self.velocity(sprite).unwrap_or((0.0, 0.0));
            let high_velocity = match side {
                StageBoundary::Left => velocity.0 <= -10.0,
                StageBoundary::Right => velocity.0 >= 10.0,
                StageBoundary::Bottom => velocity.1 <= -10.0,
                StageBoundary::Top => velocity.1 >= 10.0,
            };
            let gravity_present = match side {
                StageBoundary::Left => self.gravity.x < 0.0,
                StageBoundary::Right => self.gravity.x > 0.0,
                StageBoundary::Bottom => self.gravity.y < 0.0,
                StageBoundary::Top => self.gravity.y > 0.0,
            };
            self.apply_edge_offset(sprite, horizontal, offset);
            let change_direction = {
                let record = self.records.get(sprite).expect("registro ainda existe");
                moved_by_steps || record.state.rotation_style != 1
            };
            if change_direction {
                let record = self.records.get_mut(sprite).expect("registro ainda existe");
                let direction = if horizontal {
                    -record.state.direction
                } else {
                    180.0 - record.state.direction
                };
                record.state.direction = crate::runner::normalize_direction(direction as f32 as f64);
                let rotation = record.state.stage_rotation().to_radians() as f32;
                self.bodies[record.handle].set_rotation(Rotation::new(rotation), true);
            }
            if moved_by_steps {
                if let Some((_, second_offset)) = self.edge_reposition(sprite, horizontal) {
                    self.apply_edge_offset(sprite, horizontal, second_offset);
                }
                events += 1;
            }
            if high_velocity || gravity_present {
                let record = self.records.get_mut(sprite).expect("registro ainda existe");
                if horizontal {
                    record.bounce_vertical = true;
                } else {
                    record.bounce_horizontal = true;
                }
            }
        }
        let record = self.records.get_mut(sprite).expect("registro ainda existe");
        record.last_body_state = Some((record.state.x, record.state.y, record.state.direction));
        Some((record.state.clone(), events))
    }

    fn forget_sprite_contacts(&mut self, sprite: &str) {
        self.active_sprite_contacts
            .retain(|(first, second), _| first != sprite && second != sprite);
    }

    pub fn drain_contact_events(&mut self) -> Vec<PhysicsContactEvent> {
        let mut ready = std::mem::take(&mut self.pending_contacts);
        for contact in &mut ready {
            contact.step = self.steps;
            contact.velocity = self.velocity(&contact.sprite).unwrap_or((0.0, 0.0));
            self.set_bounce_on_edge(&contact.sprite, false);
        }
        let raw: Vec<_> = self.collision_receiver.try_iter().collect();
        for event in raw {
            let (first, second, started) = match event {
                CollisionEvent::Started(first, second, _) => (first, second, true),
                CollisionEvent::Stopped(first, second, _) => (first, second, false),
            };
            let boundary_contact = if let Some(boundary) = self.boundary_colliders.get(&first) {
                self.collider_sprites
                    .get(&second)
                    .map(|sprite| (sprite.clone(), *boundary))
            } else if let Some(boundary) = self.boundary_colliders.get(&second) {
                self.collider_sprites
                    .get(&first)
                    .map(|sprite| (sprite.clone(), *boundary))
            } else {
                None
            };
            if let Some((sprite, boundary)) = boundary_contact {
                if started {
                    let active = self
                        .records
                        .get(&sprite)
                        .is_some_and(|record| {
                            record.bounce_on_edge
                                && record.kind == PhysicsObjectType::Dynamic
                                && match boundary {
                                    StageBoundary::Left | StageBoundary::Right => record.bounce_vertical,
                                    StageBoundary::Bottom | StageBoundary::Top => record.bounce_horizontal,
                                }
                        });
                    let already_pending = self
                        .pending_contacts
                        .iter()
                        .any(|contact| contact.sprite == sprite);
                    if active && !already_pending {
                        self.pending_contacts.push(PhysicsContactEvent {
                            sprite,
                            boundary,
                            step: self.steps,
                            velocity: (0.0, 0.0),
                        });
                    }
                }
                continue;
            }
            let (Some(first_sprite), Some(second_sprite)) = (
                self.collider_sprites.get(&first),
                self.collider_sprites.get(&second),
            ) else {
                continue;
            };
            let pair = if first_sprite <= second_sprite {
                (first_sprite.clone(), second_sprite.clone())
            } else {
                (second_sprite.clone(), first_sprite.clone())
            };
            if started {
                *self.active_sprite_contacts.entry(pair).or_default() += 1;
                continue;
            }
            let completed = self
                .active_sprite_contacts
                .get_mut(&pair)
                .is_some_and(|count| {
                    *count = count.saturating_sub(1);
                    *count == 0
                });
            if completed {
                self.active_sprite_contacts.remove(&pair);
                self.completed_sprite_contacts.push(SpriteContactEvent {
                    first: pair.0,
                    second: pair.1,
                    step: self.steps,
                });
            }
        }
        ready
    }

    pub fn take_sprite_contact_events(&mut self) -> Vec<SpriteContactEvent> {
        std::mem::take(&mut self.completed_sprite_contacts)
    }

    pub fn active_sprite_contact_count(&self) -> usize {
        self.active_sprite_contacts.values().sum()
    }

    pub fn remove(&mut self, sprite: &str) {
        self.forget_sprite_contacts(sprite);
        self.joint_definitions.retain(|(_, definition)| {
            definition.first != sprite && definition.second != sprite
        });
        if let Some(record) = self.records.remove(sprite) {
            if let Some(collider) = record.collider {
                self.collider_sprites.remove(&collider);
            }
            self.bodies.remove(
                record.handle,
                &mut self.islands,
                &mut self.colliders,
                &mut self.impulse_joints,
                &mut self.multibody_joints,
                &mut self.soft_bodies,
                true,
            );
        }
    }

    pub fn has_dynamic_work(&self) -> bool {
        self.records.values().any(|record| {
            if record.glide_backup.is_some() || record.hangup_backup.is_some() {
                return false;
            }
            if record.kind != PhysicsObjectType::Dynamic {
                return false;
            }
            let body = &self.bodies[record.handle];
            !body.is_sleeping()
                && (self.gravity.length_squared() > 0.0 || body.linvel().length_squared() > 1.0e-10)
        })
    }

    pub fn step(&mut self) {
        if self.records.is_empty() {
            return;
        }
        self.pipeline.step(
            self.gravity,
            &self.integration,
            &mut self.islands,
            &mut self.broad_phase,
            &mut self.narrow_phase,
            &mut self.bodies,
            &mut self.colliders,
            &mut self.impulse_joints,
            &mut self.multibody_joints,
            &mut self.soft_bodies,
            &mut self.ccd_solver,
            &(),
            &self.collision_collector,
        );
        self.steps += 1;
    }

    pub fn write_states(&mut self, states: &mut BTreeMap<String, SpriteState>) {
        for (name, record) in &mut self.records {
            let body = &self.bodies[record.handle];
            let translation = body.translation();
            let direction = crate::runner::normalize_direction(
                90.0 - body.rotation().angle().to_degrees() as f64,
            );
            let state = states.entry(name.clone()).or_default();
            state.x = (translation.x * UI_UNITS_PER_METER as f32) as f64;
            state.y = (translation.y * UI_UNITS_PER_METER as f32) as f64;
            if record.kind == PhysicsObjectType::Dynamic && state.rotation_style == 1 {
                state.direction = direction;
            }
            record.last_body_state = Some((state.x, state.y, state.direction));
        }
    }
}

impl Default for PhysicsWorld {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_at(y: f64) -> SpriteState {
        SpriteState {
            y,
            ..SpriteState::default()
        }
    }

    fn step_with_states(world: &mut PhysicsWorld, states: &mut BTreeMap<String, SpriteState>, count: usize) {
        for _ in 0..count {
            for (name, state) in states.iter() {
                world.sync_sprite(name, state, 100.0, 100.0);
            }
            world.step();
            world.write_states(states);
        }
    }

    #[test]
    fn gravity_moves_only_dynamic_bodies_and_is_deterministic() {
        let run = || {
            let mut world = PhysicsWorld::new();
            let mut states = BTreeMap::from([
                ("dynamic".into(), state_at(0.0)),
                ("fixed".into(), state_at(0.0)),
                ("none".into(), state_at(0.0)),
            ]);
            world.set_body_type("dynamic", &states["dynamic"], 100.0, 100.0, PhysicsObjectType::Dynamic);
            world.set_body_type("fixed", &states["fixed"], 100.0, 100.0, PhysicsObjectType::Fixed);
            world.set_body_type("none", &states["none"], 100.0, 100.0, PhysicsObjectType::None);
            step_with_states(&mut world, &mut states, 60);
            assert!(states["dynamic"].y < -40.0, "{states:#?}");
            assert_eq!(states["fixed"].y, 0.0);
            assert_eq!(states["none"].y, 0.0);
            assert!(world.velocity("dynamic").unwrap().1 < -90.0);
            assert_eq!(world.velocity("fixed").unwrap().1, 0.0);
            assert_eq!(world.velocity("none").unwrap().1, 0.0);
            assert_eq!(world.body_type("dynamic"), Some(PhysicsObjectType::Dynamic));
            assert_eq!(world.body_type("fixed"), Some(PhysicsObjectType::Fixed));
            assert_eq!(world.body_type("none"), Some(PhysicsObjectType::None));
            (states, world.velocity("dynamic").unwrap())
        };
        let first = run();
        let second = run();
        assert_eq!(first.0["dynamic"].x, second.0["dynamic"].x);
        assert_eq!(first.0["dynamic"].y, second.0["dynamic"].y);
        assert_eq!(first.1, second.1);
    }

    #[test]
    fn ccd_prevents_tunneling_and_dynamic_body_sleeps_on_fixed_floor() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -10.0);
        let dynamic = state_at(0.0);
        let floor = state_at(-200.0);
        world.set_body_type("bullet", &dynamic, 10.0, 10.0, PhysicsObjectType::Dynamic);
        world.set_body_type("floor", &floor, 400.0, 20.0, PhysicsObjectType::Fixed);
        world.set_velocity("bullet", 0.0, -2_000.0);
        let mut states = BTreeMap::from([("bullet".into(), dynamic), ("floor".into(), floor)]);
        world.sync_sprite("bullet", &states["bullet"], 10.0, 10.0);
        world.sync_sprite("floor", &states["floor"], 400.0, 20.0);
        world.step();
        world.write_states(&mut states);
        assert!(states["bullet"].y > -220.0, "tunneling: {states:#?}");
        assert!(states["bullet"].y.is_finite());

        world.set_velocity("bullet", 0.0, 0.0);
        let bullet = states.get_mut("bullet").unwrap();
        bullet.y = -180.0;
        bullet.direction = 90.0;
        for _ in 0..900 {
            world.sync_sprite("bullet", &states["bullet"], 10.0, 10.0);
            world.sync_sprite("floor", &states["floor"], 400.0, 20.0);
            world.step();
            world.write_states(&mut states);
            assert!(states["bullet"].y > -220.0, "atravessou o chão: {states:#?}");
            assert!(states["bullet"].y.is_finite());
        }
        assert!(world.is_sleeping("bullet").unwrap(), "{states:#?}");
        assert!(!world.has_dynamic_work());
        assert_eq!(states["floor"].y, -200.0);
    }

    #[test]
    fn material_survives_resize_and_type_changes() {
        let mut world = PhysicsWorld::new();
        let state = SpriteState::default();
        world.set_body_type("body", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_collision_polygon("body", Some(&[]), 100.0, 100.0);
        assert!(!world.has_collider("body"), "look transparente criou colisor");
        world.set_collision_polygon(
            "body",
            Some(&[(-25.0, -20.0), (20.0, -20.0), (30.0, 10.0), (-20.0, 30.0)]),
            100.0,
            100.0,
        );
        assert!(world.has_collider("body"));
        world.set_mass("body", 4.0);
        world.set_friction("body", 0.35);
        world.set_restitution("body", 0.65);
        world.set_bounce_on_edge("body", true);
        world.sync_sprite("body", &state, 200.0, 100.0);
        let material = world.material("body").unwrap();
        assert!((material.0 - 4.0).abs() < 1.0e-5, "{material:?}");
        assert!((material.1 - 0.35).abs() < 1.0e-5, "{material:?}");
        assert!((material.2 - 0.65).abs() < 1.0e-5, "{material:?}");
        world.set_body_type("body", &state, 200.0, 100.0, PhysicsObjectType::Fixed);
        assert_eq!(world.material("body"), Some(material));
        assert!(world.has_collider("body"));
    }

    #[test]
    fn stage_boundary_emits_one_contact_and_bounces_dynamic_body() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -10.0);
        let state = SpriteState::default();
        world.set_body_type("ball", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_bounce_on_edge("ball", true);
        let mut states = BTreeMap::from([("ball".to_owned(), state)]);
        let mut contacts = Vec::new();
        let mut bounce_velocities = Vec::new();
        for _ in 0..180 {
            world.sync_sprite("ball", &states["ball"], 100.0, 100.0);
            world.update_edge_bounce("ball", false);
            world.step();
            world.write_states(&mut states);
            let events = world.drain_contact_events();
            for _ in &events {
                bounce_velocities.push(world.velocity("ball").unwrap().1);
            }
            contacts.extend(events);
        }
        assert_eq!(contacts.len(), 1, "{contacts:#?} {states:#?}");
        assert_eq!(contacts[0].sprite, "ball");
        assert_eq!(contacts[0].boundary, StageBoundary::Bottom);
        assert!(bounce_velocities[0] > 0.0, "evento antes do impulso: {bounce_velocities:?}");
        assert!(states["ball"].y > -460.0, "atravessou o stage: {states:#?}");
        assert!(states["ball"].y.is_finite());
    }

    #[test]
    fn physics_edge_action_uses_threshold_reposition_and_steps() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, 0.0);
        let left = SpriteState {
            x: -225.0,
            direction: 90.0,
            rotation_style: 0,
            ..SpriteState::default()
        };
        world.set_body_type("left", &left, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_velocity("left", -20.0, 0.0);
        world.set_bounce_on_edge("left", true);
        let (left, events) = world.update_edge_bounce("left", false).unwrap();
        assert!((left.x + 190.0).abs() < 1.0e-4, "{left:?}");
        assert_eq!(left.direction, -90.0);
        assert_eq!(events, 0);
        assert_eq!(world.edge_bounce_axes("left"), Some((true, false)));

        let bottom = SpriteState {
            y: -385.0,
            direction: 90.0,
            rotation_style: 1,
            ..SpriteState::default()
        };
        world.set_body_type("bottom", &bottom, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_velocity("bottom", 0.0, -5.0);
        world.set_bounce_on_edge("bottom", true);
        let (bottom, events) = world.update_edge_bounce("bottom", false).unwrap();
        assert!((bottom.y + 350.0).abs() < 1.0e-4, "{bottom:?}");
        assert_eq!(bottom.direction, 90.0);
        assert_eq!(events, 0);
        assert_eq!(world.edge_bounce_axes("bottom"), Some((false, false)));

        let steps = SpriteState {
            x: -225.0,
            direction: 90.0,
            rotation_style: 1,
            ..SpriteState::default()
        };
        world.set_body_type("steps", &steps, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_bounce_on_edge("steps", true);
        let (steps, events) = world.update_edge_bounce("steps", true).unwrap();
        assert!((steps.x + 190.0).abs() < 1.0e-4, "{steps:?}");
        assert_eq!(steps.direction, -90.0);
        assert_eq!(events, 1);
        assert_eq!(world.edge_bounce_axes("steps"), Some((false, false)));
    }

    #[test]
    fn sprite_contact_completes_only_after_separation() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -10.0);
        let ball = SpriteState::default();
        let floor = state_at(-90.0);
        world.set_body_type("ball", &ball, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_body_type("floor", &floor, 100.0, 100.0, PhysicsObjectType::Fixed);
        let mut states = BTreeMap::from([("ball".to_owned(), ball), ("floor".to_owned(), floor)]);
        for (name, state) in &states {
            world.sync_sprite(name, state, 100.0, 100.0);
        }
        world.step();
        world.write_states(&mut states);
        world.drain_contact_events();
        assert!(world.take_sprite_contact_events().is_empty());
        world.set_gravity(0.0, 0.0);
        let mut completed = Vec::new();
        for frame in 0..90 {
            for (name, state) in &states {
                world.sync_sprite(name, state, 100.0, 100.0);
            }
            if frame == 5 {
                world.set_velocity("ball", 0.0, 200.0);
            }
            world.step();
            world.write_states(&mut states);
            world.drain_contact_events();
            completed.extend(world.take_sprite_contact_events());
        }
        assert_eq!(
            completed.len(),
            1,
            "ativos={} pares={:#?} {completed:#?} {states:#?}",
            world.active_sprite_contact_count(),
            world.active_sprite_contacts,
        );
        assert_eq!(completed[0].first, "ball");
        assert_eq!(completed[0].second, "floor");
        assert!(completed[0].step > 0);
    }

    #[test]
    fn concave_rectangles_form_compound_and_survive_resize() {
        let mut world = PhysicsWorld::new();
        let state = SpriteState::default();
        world.set_body_type("u", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_collision_shape(
            "u",
            Some(&[(-50.0, -40.0), (50.0, -40.0), (50.0, 40.0), (-50.0, 40.0)]),
            Some(&[(-40.0, 0.0, 10.0, 40.0), (40.0, 0.0, 10.0, 40.0), (0.0, -30.0, 30.0, 10.0)]),
            100.0,
            100.0,
        );
        assert!(world.has_collider("u"));
        assert!(world.collider_part_count("u") >= 2, "partes={}", world.collider_part_count("u"));
        world.set_mass("u", 2.0);
        world.sync_sprite("u", &state, 200.0, 100.0);
        assert!(world.collider_part_count("u") >= 2);
        assert_eq!(world.material("u").unwrap().0, 2.0);
    }

    #[test]
    fn revolute_and_fixed_joints_constrain_bodies_and_are_removed_safely() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -10.0);
        let anchor = SpriteState::default();
        let bob = SpriteState { x: 100.0, ..SpriteState::default() };
        let welded_anchor = SpriteState { x: 200.0, ..SpriteState::default() };
        let welded = welded_anchor.clone();
        let mut states = BTreeMap::from([
            ("anchor".to_owned(), anchor.clone()),
            ("bob".to_owned(), bob),
            ("welded_anchor".to_owned(), welded_anchor.clone()),
            ("welded".to_owned(), welded),
        ]);
        for (name, state) in &states {
            let kind = if name == "bob" || name == "welded" {
                PhysicsObjectType::Dynamic
            } else {
                PhysicsObjectType::Fixed
            };
            world.set_body_type(name, state, 10.0, 10.0, kind);
        }
        let revolute = world.create_revolute_joint("anchor", "bob", 0.0, 0.0).unwrap();
        world.create_fixed_joint("welded_anchor", "welded", 200.0, 0.0).unwrap();
        assert_eq!(world.joint_count(), 2);
        for _ in 0..120 {
            for (name, state) in &states {
                world.sync_sprite(name, state, 10.0, 10.0);
            }
            world.step();
            world.write_states(&mut states);
        }
        let bob = &states["bob"];
        let radius = bob.x.hypot(bob.y);
        assert!((radius - 100.0).abs() < 5.0, "raio={radius} {bob:#?}");
        assert!(bob.y < -50.0, "pêndulo não oscilou: {bob:#?}");
        let welded = &states["welded"];
        assert!((welded.x - 200.0).abs() < 2.0, "{welded:#?}");
        assert!(welded.y.abs() < 2.0, "{welded:#?}");
        assert!(world.remove_joint(revolute));
        assert_eq!(world.joint_count(), 1);
        world.remove("welded_anchor");
        assert_eq!(world.joint_count(), 0);
    }

    #[test]
    fn joint_snapshot_recreates_constraint_after_world_reset() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -10.0);
        let anchor = SpriteState::default();
        let bob = SpriteState { x: 100.0, ..SpriteState::default() };
        world.set_body_type("anchor", &anchor, 10.0, 10.0, PhysicsObjectType::Fixed);
        world.set_body_type("bob", &bob, 10.0, 10.0, PhysicsObjectType::Dynamic);
        world.create_revolute_joint("anchor", "bob", 0.0, 0.0).unwrap();
        let snapshot = world.capture_joints();

        world.reset();
        world.set_body_type("anchor", &anchor, 10.0, 10.0, PhysicsObjectType::Fixed);
        world.set_body_type("bob", &bob, 10.0, 10.0, PhysicsObjectType::Dynamic);
        assert_eq!(world.restore_joints(&snapshot), 1);
        assert_eq!(world.capture_joints(), snapshot);

        let mut states = BTreeMap::from([
            ("anchor".to_owned(), anchor),
            ("bob".to_owned(), bob),
        ]);
        for _ in 0..120 {
            for (name, state) in &states {
                world.sync_sprite(name, state, 10.0, 10.0);
            }
            world.step();
            world.write_states(&mut states);
        }
        let bob = &states["bob"];
        let radius = bob.x.hypot(bob.y);
        assert!((radius - 100.0).abs() < 5.0, "raio={radius} {bob:#?}");
        assert!(bob.y < -50.0, "joint não foi restaurada: {bob:#?}");
        world.remove("anchor");
        assert_eq!(world.joint_count(), 0);
        assert!(world.capture_joints().is_empty());
    }

    #[test]
    fn glide_sensor_preserves_contacts_without_solver_impulse() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, 0.0);
        let dynamic = SpriteState::default();
        let mut glider = SpriteState { x: 150.0, ..SpriteState::default() };
        world.set_body_type("dynamic", &dynamic, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_body_type("glider", &glider, 100.0, 100.0, PhysicsObjectType::None);
        world.set_gliding("glider", true);
        let mut states = BTreeMap::from([
            ("dynamic".to_owned(), dynamic),
            ("glider".to_owned(), glider.clone()),
        ]);
        for x in [100.0, 75.0, 50.0, 25.0, 0.0] {
            glider.x = x;
            states.insert("glider".to_owned(), glider.clone());
            for (name, state) in &states {
                world.sync_sprite(name, state, 100.0, 100.0);
            }
            world.step();
            world.write_states(&mut states);
            world.drain_contact_events();
        }
        assert!(world.active_sprite_contact_count() > 0, "sensor não emitiu contato");
        assert_eq!(states["dynamic"].x, 0.0, "sensor aplicou impulso");
        glider.x = 300.0;
        states.insert("glider".to_owned(), glider);
        world.sync_sprite("glider", &states["glider"], 100.0, 100.0);
        world.step();
        world.write_states(&mut states);
        world.drain_contact_events();
        let completed = world.take_sprite_contact_events();
        assert_eq!(completed.len(), 1, "separação não emitiu evento: {completed:#?}");
        assert_eq!(completed[0].first, "dynamic");
        assert_eq!(completed[0].second, "glider");
    }

    #[test]
    fn glide_suspends_and_restores_body_and_snapshot() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -10.0);
        let state = SpriteState::default();
        world.set_body_type("body", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_velocity("body", 20.0, 40.0);
        world.set_angular_velocity("body", 45.0);
        world.set_gliding("body", true);
        assert!(world.is_gliding("body"));
        assert_eq!(world.body_type("body"), Some(PhysicsObjectType::Fixed));
        assert_eq!(world.velocity("body"), Some((0.0, 0.0)));
        assert_eq!(world.angular_velocity("body"), Some(0.0));

        let snapshot = world.capture_glide_backups();
        let mut states = BTreeMap::from([("body".to_owned(), state.clone())]);
        step_with_states(&mut world, &mut states, 60);
        assert_eq!((states["body"].x, states["body"].y), (0.0, 0.0));

        world.reset();
        world.set_body_type("body", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.restore_glide_backups(&snapshot);
        assert!(world.is_gliding("body"));
        assert_eq!(world.velocity("body"), Some((0.0, 0.0)));
        world.set_gliding("body", false);
        assert_eq!(world.body_type("body"), Some(PhysicsObjectType::Dynamic));
        let (x, y) = world.velocity("body").unwrap();
        assert!((x - 20.0).abs() < 1.0e-5, "{x}");
        assert!((y - 40.0).abs() < 1.0e-5, "{y}");
        assert!((world.angular_velocity("body").unwrap() - 45.0).abs() < 1.0e-4);
        world.set_gravity(0.0, -10.0);
        step_with_states(&mut world, &mut states, 1);
        assert!(world.velocity("body").unwrap().1 < 40.0);
    }

    #[test]
    fn visibility_active_area_and_glide_share_hangup_state() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -10.0);
        let mut state = SpriteState::default();
        world.set_body_type("body", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_velocity("body", 20.0, 40.0);
        world.set_angular_velocity("body", 45.0);
        world.sync_sprite("body", &state, 100.0, 100.0);
        assert_eq!(world.object_state_flags("body"), Some((false, false, false)));

        state.look_visible = false;
        world.sync_sprite("body", &state, 100.0, 100.0);
        assert_eq!(world.object_state_flags("body"), Some((true, true, false)));
        assert_eq!(world.velocity("body"), Some((0.0, 0.0)));
        assert_eq!(world.angular_velocity("body"), Some(0.0));
        assert!(!world.has_dynamic_work());

        state.look_visible = true;
        world.sync_sprite("body", &state, 100.0, 100.0);
        assert_eq!(world.object_state_flags("body"), Some((false, false, false)));
        let velocity = world.velocity("body").unwrap();
        assert!((velocity.0 - 20.0).abs() < 1.0e-5, "{velocity:?}");
        assert!((velocity.1 - 40.0).abs() < 1.0e-5, "{velocity:?}");

        state.x = 10.0 + DEFAULT_STAGE_WIDTH * 3.0;
        world.sync_sprite("body", &state, 100.0, 100.0);
        assert_eq!(world.object_state_flags("body"), Some((true, true, false)));
        state.x = 0.0;
        world.sync_sprite("body", &state, 100.0, 100.0);
        assert_eq!(world.object_state_flags("body"), Some((false, false, false)));

        world.set_gliding("body", true);
        assert_eq!(world.object_state_flags("body"), Some((true, false, true)));
        state.look_visible = false;
        world.sync_sprite("body", &state, 100.0, 100.0);
        assert_eq!(world.object_state_flags("body"), Some((true, true, true)));
        world.set_gliding("body", false);
        assert_eq!(world.object_state_flags("body"), Some((true, true, false)));
        assert_eq!(world.velocity("body"), Some((0.0, 0.0)));
        state.look_visible = true;
        world.sync_sprite("body", &state, 100.0, 100.0);
        assert_eq!(world.object_state_flags("body"), Some((false, false, false)));
        let velocity = world.velocity("body").unwrap();
        assert!((velocity.0 - 20.0).abs() < 1.0e-5, "{velocity:?}");
        assert!((velocity.1 - 40.0).abs() < 1.0e-5, "{velocity:?}");
        assert!((world.angular_velocity("body").unwrap() - 45.0).abs() < 1.0e-4);
    }

    #[test]
    fn hangup_snapshot_keeps_body_suspended_until_visible() {
        let mut world = PhysicsWorld::new();
        let mut state = SpriteState {
            look_visible: false,
            ..SpriteState::default()
        };
        world.set_body_type("body", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_velocity("body", 12.0, -34.0);
        world.set_angular_velocity("body", 45.0);
        world.sync_sprite("body", &state, 100.0, 100.0);
        let snapshot = world.capture_hangup_backups();
        assert_eq!(snapshot.len(), 1);

        world.reset();
        world.set_body_type("body", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_velocity("body", 12.0, -34.0);
        world.set_angular_velocity("body", 45.0);
        world.restore_hangup_backups(&snapshot);
        assert_eq!(world.velocity("body"), Some((0.0, 0.0)));
        state.look_visible = true;
        world.sync_sprite("body", &state, 100.0, 100.0);
        let velocity = world.velocity("body").unwrap();
        assert!((velocity.0 - 12.0).abs() < 1.0e-5, "{velocity:?}");
        assert!((velocity.1 + 34.0).abs() < 1.0e-5, "{velocity:?}");
        assert!((world.angular_velocity("body").unwrap() - 45.0).abs() < 1.0e-4);
    }

    #[test]
    fn velocity_snapshot_restores_linear_and_angular_components() {
        let mut world = PhysicsWorld::new();
        let state = SpriteState::default();
        world.set_body_type("body", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.set_velocity("body", 12.0, -34.0);
        world.set_angular_velocity("body", 45.0);
        let snapshot = world.capture_velocities();
        world.reset();
        world.set_body_type("body", &state, 100.0, 100.0, PhysicsObjectType::Dynamic);
        world.restore_velocities(&snapshot);
        let (x, y) = world.velocity("body").unwrap();
        assert!((x - 12.0).abs() < 1.0e-5, "{x}");
        assert!((y + 34.0).abs() < 1.0e-5, "{y}");
        assert!((world.angular_velocity("body").unwrap() - 45.0).abs() < 1.0e-4);
    }
}
