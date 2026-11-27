use catroid_project::{FrameSnapshot, Project, TextOverlayState};
use macroquad::prelude::*;

use crate::assets::Assets;

#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    pub scale: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub stage_width: f32,
    pub stage_height: f32,
}

impl Viewport {
    pub fn new(project: &Project) -> Self {
        Self::for_size(project, screen_width(), screen_height())
    }

    pub fn for_size(project: &Project, window_width: f32, window_height: f32) -> Self {
        let stage_width = project.screen_width as f32;
        let stage_height = project.screen_height as f32;
        let scale = (window_width / stage_width).min(window_height / stage_height);
        Self {
            scale,
            offset_x: (window_width - stage_width * scale) / 2.0,
            offset_y: (window_height - stage_height * scale) / 2.0,
            stage_width,
            stage_height,
        }
    }

    pub fn to_catroid(&self, point: Vec2) -> (f64, f64) {
        (
            ((point.x - self.offset_x) / self.scale - self.stage_width / 2.0) as f64,
            (self.stage_height / 2.0 - (point.y - self.offset_y) / self.scale) as f64,
        )
    }

    fn point(&self, x: f64, y: f64) -> Vec2 {
        vec2(
            self.offset_x + (x as f32 + self.stage_width / 2.0) * self.scale,
            self.offset_y + (self.stage_height / 2.0 - y as f32) * self.scale,
        )
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RenderStats {
    pub candidates: usize,
    pub sprites: usize,
    pub culled: usize,
    pub missing_textures: usize,
    pub background_drawn: bool,
}

pub fn draw_with_size(
    project: &Project,
    snapshot: &FrameSnapshot,
    assets: &mut Assets,
    window_width: f32,
    window_height: f32,
) -> RenderStats {
    let viewport = Viewport::for_size(project, window_width, window_height);
    clear_background(Color::from_hex(0x101014));
    draw_rectangle(
        viewport.offset_x,
        viewport.offset_y,
        viewport.stage_width * viewport.scale,
        viewport.stage_height * viewport.scale,
        BLACK,
    );
    let mut stats = RenderStats::default();
    let Some(scene_name) = snapshot.scene_name.as_deref() else {
        return stats;
    };
    let Some(scene) = project.scenes.iter().find(|scene| scene.name == scene_name) else {
        return stats;
    };
    let mut instances: Vec<_> = snapshot.instances.iter().collect();
    instances.sort_by_key(|instance| {
        snapshot
            .report
            .states
            .get(&instance.name)
            .map_or(0, |state| state.z_index)
    });
    for instance in instances {
        if !instance.active {
            continue;
        }
        let Some(state) = snapshot.report.states.get(&instance.name) else {
            continue;
        };
        if !state.visible || !state.look_visible || state.transparency >= 100.0 {
            continue;
        }
        stats.candidates += 1;
        let Some(definition) = scene.sprites.get(instance.definition_index) else {
            continue;
        };
        let Some(look) = state.look_index.and_then(|index| definition.looks.get(index)) else {
            continue;
        };
        let Some(texture) = assets.texture(scene_name, &look.file_name) else {
            stats.missing_textures += 1;
            continue;
        };
        let center = viewport.point(state.x, state.y);
        let scale = (state.size.max(0.0) / 100.0) as f32 * viewport.scale;
        let width = look.width.unwrap_or_else(|| texture.width() as u32) as f32 * scale;
        let height = look.height.unwrap_or_else(|| texture.height() as u32) as f32 * scale;
        if width <= 0.0 || height <= 0.0 {
            continue;
        }
        let alpha = (1.0 - state.transparency as f32 / 100.0).clamp(0.0, 1.0);
        let brightness = (state.brightness as f32 / 100.0).clamp(0.0, 1.0);
        let rotation = if state.rotation_style == 1 {
            (state.direction as f32 - 90.0).to_radians()
        } else {
            0.0
        };
        if !intersects_stage(&viewport, center, width, height, rotation) {
            stats.culled += 1;
            continue;
        }
        draw_texture_ex(
            &texture,
            center.x - width / 2.0,
            center.y - height / 2.0,
            Color::new(brightness, brightness, brightness, alpha),
            DrawTextureParams {
                dest_size: Some(vec2(width, height)),
                rotation,
                flip_x: state.rotation_style == 0 && state.direction < 0.0,
                ..Default::default()
            },
        );
        stats.sprites += 1;
        if instance.definition_index == 0 {
            stats.background_drawn = true;
        }
    }
    for overlay in &snapshot.report.text_overlays {
        draw_overlay(&viewport, overlay);
    }
    stats
}

fn intersects_stage(
    viewport: &Viewport,
    center: Vec2,
    width: f32,
    height: f32,
    rotation: f32,
) -> bool {
    let (sin, cos) = rotation.sin_cos();
    let extent_x = (cos.abs() * width + sin.abs() * height) * 0.5 + 1.0;
    let extent_y = (sin.abs() * width + cos.abs() * height) * 0.5 + 1.0;
    let left = viewport.offset_x;
    let top = viewport.offset_y;
    let right = left + viewport.stage_width * viewport.scale;
    let bottom = top + viewport.stage_height * viewport.scale;
    center.x + extent_x >= left
        && center.x - extent_x <= right
        && center.y + extent_y >= top
        && center.y - extent_y <= bottom
}

fn draw_overlay(viewport: &Viewport, overlay: &TextOverlayState) {
    if overlay.relative_size <= 0.0 || overlay.text.is_empty() {
        return;
    }
    let font_size = (32.0 * viewport.scale * overlay.relative_size as f32)
        .round()
        .clamp(1.0, u16::MAX as f32) as u16;
    let dimensions = measure_text(&overlay.text, None, font_size, 1.0);
    let point = viewport.point(overlay.x as f64, overlay.y as f64);
    let x = match overlay.alignment {
        0 => point.x,
        2 => point.x - dimensions.width,
        _ => point.x - dimensions.width / 2.0,
    };
    draw_text_ex(
        &overlay.text,
        x,
        point.y,
        TextParams {
            font_size,
            color: overlay.color.as_deref().and_then(parse_color).unwrap_or(WHITE),
            ..Default::default()
        },
    );
}

fn parse_color(text: &str) -> Option<Color> {
    let value = text.trim();
    let (digits, has_alpha) = if let Some(digits) = value.strip_prefix('#') {
        (digits, digits.len() == 8)
    } else if let Some(digits) = value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
        (digits, true)
    } else {
        let number = value.parse::<i32>().ok()? as u32;
        return Some(argb(number, true));
    };
    if digits.len() != 6 && digits.len() != 8 {
        return None;
    }
    let number = u32::from_str_radix(digits, 16).ok()?;
    Some(argb(number, has_alpha))
}

fn argb(value: u32, has_alpha: bool) -> Color {
    if has_alpha {
        Color::new(
            ((value >> 16) & 0xff) as f32 / 255.0,
            ((value >> 8) & 0xff) as f32 / 255.0,
            (value & 0xff) as f32 / 255.0,
            ((value >> 24) & 0xff) as f32 / 255.0,
        )
    } else {
        Color::new(
            ((value >> 16) & 0xff) as f32 / 255.0,
            ((value >> 8) & 0xff) as f32 / 255.0,
            (value & 0xff) as f32 / 255.0,
            1.0,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cores_hex_argb_e_inteiras_sao_convertidas() {
        assert_eq!(parse_color("#ff0000"), Some(Color::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(parse_color("#80ff0000"), Some(Color::new(1.0, 0.0, 0.0, 128.0 / 255.0)));
        assert_eq!(parse_color("0xff00ff00"), Some(Color::new(0.0, 1.0, 0.0, 1.0)));
        assert_eq!(parse_color("invalid"), None);
    }

    #[test]
    fn corte_conservador_preserva_bordas_e_rotacao() {
        let viewport = Viewport {
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            stage_width: 480.0,
            stage_height: 800.0,
        };
        assert!(intersects_stage(&viewport, vec2(240.0, 400.0), 100.0, 100.0, 0.0));
        assert!(intersects_stage(&viewport, vec2(-40.0, 400.0), 100.0, 100.0, 0.0));
        assert!(!intersects_stage(&viewport, vec2(-100.0, 400.0), 100.0, 100.0, 0.0));
        assert!(intersects_stage(
            &viewport,
            vec2(-40.0, 400.0),
            20.0,
            200.0,
            std::f32::consts::FRAC_PI_2,
        ));
        assert!(!intersects_stage(
            &viewport,
            vec2(-40.0, 400.0),
            200.0,
            20.0,
            std::f32::consts::FRAC_PI_2,
        ));
    }

    #[test]
    fn viewport_preserva_centro_e_inverte_y() {
        let viewport = Viewport {
            scale: 2.0,
            offset_x: 10.0,
            offset_y: 20.0,
            stage_width: 480.0,
            stage_height: 800.0,
        };
        let center = viewport.point(0.0, 0.0);
        assert_eq!(viewport.to_catroid(center), (0.0, 0.0));
        let top_right = viewport.point(240.0, 400.0);
        let (x, y) = viewport.to_catroid(top_right);
        assert!((x - 240.0).abs() < 1.0e-5);
        assert!((y - 400.0).abs() < 1.0e-5);
    }
}
