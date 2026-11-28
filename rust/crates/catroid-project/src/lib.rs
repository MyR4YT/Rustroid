//! Projetos `.catrobat` e execução headless incremental, sem dependências Android.

mod error;
mod events;
mod geometry;
mod model;
pub mod physics;
mod runner;
mod runtime;
mod scheduler;
mod xml;

pub use error::ProjectError;
pub use events::RuntimeEvent;
pub use model::{
    Brick, LookData, PhysicsObjectType, Project, Scene, Script, SoundData, Sprite,
    UserDataDeclarations, VariableBinding, VariableScope,
};
pub use runner::{
    AssertionResult, EditorUserDataSnapshot, Execution, FrameSnapshot, HeadlessRunner, RunReport,
    SoundEvent, SoundStopEvent, SpriteState, TextOverlayState, VisualInstance,
};
pub use scheduler::{StepRunner, DEFAULT_MAX_FRAMES, DEFAULT_MAX_STEPS};
pub use xml::{load_catrobat, load_project, load_project_directory, parse_project};
