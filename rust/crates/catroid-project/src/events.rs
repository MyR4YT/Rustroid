#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeEvent {
    Broadcast(String),
    BroadcastWait { id: u64, message: String },
    BounceOffEdge { bouncing_sprite: String },
    BounceOffSprite { bouncing_sprite: String, other_sprite: String },
    Tap { sprite_name: String },
    TapAt { x: f64, y: f64 },
    PointerDown { pointer: u32, x: f64, y: f64 },
    PointerMove { pointer: u32, x: f64, y: f64 },
    PointerUp,
    PointerUpWithIndex { pointer: u32 },
}
