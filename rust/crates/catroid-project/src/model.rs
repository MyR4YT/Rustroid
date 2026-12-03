use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use catroid_core::Formula;

#[derive(Debug, Clone)]
pub struct Project {
    pub name: String,
    pub language_version: f64,
    pub screen_width: u32,
    pub screen_height: u32,
    pub legacy_format: bool,
    pub scenes: Vec<Scene>,
    pub user_data: UserDataDeclarations,
    pub source_path: Option<PathBuf>,
    pub visual_collision_cache: Arc<Mutex<BTreeMap<(String, String, usize), Arc<CollisionAsset>>>>,
}

#[derive(Clone, Debug)]
pub struct CollisionAsset {
    pub(crate) polygon: Vec<(f32, f32)>,
    pub(crate) rectangles: Option<Vec<(f32, f32, f32, f32)>>,
}

impl Project {
    pub fn brick_count(&self) -> usize {
        self.scenes
            .iter()
            .flat_map(|scene| &scene.sprites)
            .flat_map(|sprite| &sprite.scripts)
            .map(|script| script.bricks.len())
            .sum()
    }

    pub fn script_count(&self) -> usize {
        self.scenes
            .iter()
            .flat_map(|scene| &scene.sprites)
            .map(|sprite| sprite.scripts.len())
            .sum()
    }

    pub fn sprite_count(&self) -> usize {
        self.scenes.iter().map(|scene| scene.sprites.len()).sum()
    }
}

#[derive(Debug, Clone, Default)]
pub struct UserDataDeclarations {
    pub global_variables: BTreeSet<String>,
    pub global_lists: BTreeSet<String>,
    pub global_dictionaries: BTreeSet<String>,
    pub sprite_variables: BTreeMap<(String, String), BTreeSet<String>>,
    pub sprite_lists: BTreeMap<(String, String), BTreeSet<String>>,
    pub sprite_dictionaries: BTreeMap<(String, String), BTreeSet<String>>,
}

#[derive(Debug, Clone)]
pub struct Scene {
    pub name: String,
    pub sprites: Vec<Sprite>,
}

#[derive(Debug, Clone)]
pub struct Sprite {
    pub name: String,
    pub looks: Vec<LookData>,
    pub sounds: Vec<SoundData>,
    pub scripts: Vec<Script>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LookData {
    pub name: String,
    pub file_name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Polígono convexo em unidades de UI, centrado no look e com Y para cima.
    /// `None` usa o retângulo legado; `Some([])` representa imagem transparente.
    pub collision_polygon: Option<Vec<(f32, f32)>>,
    /// Retângulos `(centro_x, centro_y, meia_largura, meia_altura)` para V-HACD.
    /// Quando ausente, o hull convexo é usado como fallback.
    pub collision_rectangles: Option<Vec<(f32, f32, f32, f32)>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoundData {
    pub name: String,
    pub file_name: String,
    pub duration_seconds: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Script {
    pub kind: String,
    pub commented_out: bool,
    pub bricks: Vec<Brick>,
    pub condition: Option<Formula>,
    pub broadcast_message: Option<String>,
    pub bounce_target: Option<String>,
    pub user_defined_brick_id: Option<String>,
    pub user_defined_inputs: Vec<String>,
    pub user_defined_screen_refresh: bool,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            kind: String::new(),
            commented_out: false,
            bricks: Vec::new(),
            condition: None,
            broadcast_message: None,
            bounce_target: None,
            user_defined_brick_id: None,
            user_defined_inputs: Vec::new(),
            user_defined_screen_refresh: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhysicsObjectType {
    Dynamic,
    Fixed,
    #[default]
    None,
}

impl PhysicsObjectType {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "DYNAMIC" => Some(Self::Dynamic),
            "FIXED" => Some(Self::Fixed),
            "NONE" => Some(Self::None),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Brick {
    pub kind: String,
    pub commented_out: bool,
    pub formulas: BTreeMap<String, Formula>,
    pub variable: Option<VariableBinding>,
    pub list: Option<VariableBinding>,
    pub dictionary: Option<VariableBinding>,
    pub list_bindings: BTreeMap<String, VariableBinding>,
    pub look_name: Option<String>,
    pub broadcast_message: Option<String>,
    pub clone_target: Option<String>,
    pub motion_target: Option<String>,
    pub spinner_selection: i32,
    pub physics_type: PhysicsObjectType,
    pub sound_name: Option<String>,
    pub text_alignment: i32,
    pub scene_name: Option<String>,
    pub user_defined_brick_id: Option<String>,
    pub user_defined_arguments: Vec<(String, Formula)>,
}

impl Default for Brick {
    fn default() -> Self {
        Self {
            kind: String::new(),
            commented_out: false,
            formulas: BTreeMap::new(),
            variable: None,
            list: None,
            dictionary: None,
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
            user_defined_brick_id: None,
            user_defined_arguments: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableBinding {
    pub name: String,
    pub scope: VariableScope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariableScope {
    Global,
    Sprite,
}
