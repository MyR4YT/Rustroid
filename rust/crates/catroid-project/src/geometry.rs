use crate::SpriteState;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Aabb {
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) bottom: f64,
    pub(crate) top: f64,
}

impl Aabb {
    /// Mesmo predicado estrito de com.badlogic.gdx.math.Rectangle.overlaps.
    pub(crate) fn overlaps(self, other: Self) -> bool {
        self.left < other.right
            && self.right > other.left
            && self.bottom < other.top
            && self.top > other.bottom
    }

    pub(crate) fn contains(self, x: f64, y: f64, margin: f64) -> bool {
        x >= self.left - margin
            && x <= self.right + margin
            && y >= self.bottom - margin
            && y <= self.top + margin
    }
}

/// Bounding rectangle de Look.getHitbox: escala já aplicada e giro em torno do centro.
pub(crate) fn look_hitbox(state: &SpriteState, look_width: f64, look_height: f64) -> Option<Aabb> {
    if !state.x.is_finite()
        || !state.y.is_finite()
        || !state.direction.is_finite()
        || !look_width.is_finite()
        || !look_height.is_finite()
        || look_width <= 0.0
        || look_height <= 0.0
    {
        return None;
    }
    let rotation = state.stage_rotation().to_radians();
    let cosine = rotation.cos().abs();
    let sine = rotation.sin().abs();
    let width = look_width * cosine + look_height * sine;
    let height = look_width * sine + look_height * cosine;
    Some(Aabb {
        left: state.x - width / 2.0,
        right: state.x + width / 2.0,
        bottom: state.y - height / 2.0,
        top: state.y + height / 2.0,
    })
}

pub(crate) type CollisionPolygon = Vec<(f64, f64)>;

fn polygon_bounds(polygon: &CollisionPolygon) -> Option<Aabb> {
    let (first_x, first_y) = *polygon.first()?;
    let mut bounds = Aabb {
        left: first_x,
        right: first_x,
        bottom: first_y,
        top: first_y,
    };
    for (x, y) in &polygon[1..] {
        bounds.left = bounds.left.min(*x);
        bounds.right = bounds.right.max(*x);
        bounds.bottom = bounds.bottom.min(*y);
        bounds.top = bounds.top.max(*y);
    }
    Some(bounds)
}

fn orientation(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> f64 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn point_on_segment(point: (f64, f64), a: (f64, f64), b: (f64, f64)) -> bool {
    orientation(a, b, point) == 0.0
        && point.0 >= a.0.min(b.0)
        && point.0 <= a.0.max(b.0)
        && point.1 >= a.1.min(b.1)
        && point.1 <= a.1.max(b.1)
}

fn segments_intersect(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> bool {
    let first = orientation(a, b, c);
    let second = orientation(a, b, d);
    let third = orientation(c, d, a);
    let fourth = orientation(c, d, b);
    ((first > 0.0) != (second > 0.0) && (third > 0.0) != (fourth > 0.0))
        || (first == 0.0 && point_on_segment(c, a, b))
        || (second == 0.0 && point_on_segment(d, a, b))
        || (third == 0.0 && point_on_segment(a, c, d))
        || (fourth == 0.0 && point_on_segment(b, c, d))
}

fn point_in_polygon(point: (f64, f64), polygon: &CollisionPolygon) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut previous = *polygon.last().expect("polígono não vazio");
    for current in polygon {
        if point_on_segment(point, previous, *current) {
            return true;
        }
        if (current.1 > point.1) != (previous.1 > point.1) {
            let crossing_x = previous.0
                + (current.0 - previous.0) * (point.1 - previous.1) / (current.1 - previous.1);
            if point.0 < crossing_x {
                inside = !inside;
            }
        }
        previous = *current;
    }
    inside
}

fn edges_intersect(first: &CollisionPolygon, second: &CollisionPolygon) -> bool {
    if first.len() < 2 || second.len() < 2 {
        return false;
    }
    for first_index in 0..first.len() {
        let a = first[first_index];
        let b = first[(first_index + 1) % first.len()];
        for second_index in 0..second.len() {
            let c = second[second_index];
            let d = second[(second_index + 1) % second.len()];
            if segments_intersect(a, b, c, d) {
                return true;
            }
        }
    }
    false
}

/// Mesma sequência de CollisionDetection: bounding boxes, arestas e contenção ímpar.
pub(crate) fn polygons_overlap(first: &[CollisionPolygon], second: &[CollisionPolygon]) -> bool {
    let first_boxes: Vec<_> = first.iter().map(polygon_bounds).collect();
    let second_boxes: Vec<_> = second.iter().map(polygon_bounds).collect();
    for (first_index, first_polygon) in first.iter().enumerate() {
        for (second_index, second_polygon) in second.iter().enumerate() {
            let (Some(first_box), Some(second_box)) =
                (first_boxes[first_index], second_boxes[second_index])
            else {
                continue;
            };
            if first_box.overlaps(second_box) && edges_intersect(first_polygon, second_polygon) {
                return true;
            }
        }
    }
    for polygon in first {
        let Some(point) = polygon.first().copied() else {
            continue;
        };
        if second
            .iter()
            .filter(|candidate| point_in_polygon(point, candidate))
            .count()
            % 2
            == 1
        {
            return true;
        }
    }
    for polygon in second {
        let Some(point) = polygon.first().copied() else {
            continue;
        };
        if first
            .iter()
            .filter(|candidate| point_in_polygon(point, candidate))
            .count()
            % 2
            == 1
        {
            return true;
        }
    }
    false
}

/// Polígonos locais do look, escalados e rotacionados em torno do centro como Polygon em libGDX.
pub(crate) fn collision_polygons_from_parts(
    state: &SpriteState,
    width: Option<u32>,
    height: Option<u32>,
    rectangles: Option<&[(f32, f32, f32, f32)]>,
    polygon: Option<&[(f32, f32)]>,
) -> Vec<CollisionPolygon> {
    let scale = state.size.max(0.0) / 100.0;
    let rotation = state.stage_rotation().to_radians();
    let (sin, cos) = rotation.sin_cos();
    let transform = move |(x, y): (f64, f64)| {
        let x = x * scale;
        let y = y * scale;
        (state.x + x * cos - y * sin, state.y + x * sin + y * cos)
    };
    if let Some(rectangles) = rectangles {
        return rectangles
            .iter()
            .map(|(center_x, center_y, half_width, half_height)| {
                let (cx, cy, hw, hh) = (
                    *center_x as f64,
                    *center_y as f64,
                    *half_width as f64,
                    *half_height as f64,
                );
                vec![
                    (cx - hw, cy - hh),
                    (cx + hw, cy - hh),
                    (cx + hw, cy + hh),
                    (cx - hw, cy + hh),
                ]
                .into_iter()
                .map(transform)
                .collect()
            })
            .collect();
    }
    if let Some(polygon) = polygon {
        if polygon.is_empty() {
            return Vec::new();
        }
        return vec![
            polygon
                .iter()
                .map(|(x, y)| transform((*x as f64, *y as f64)))
                .collect(),
        ];
    }
    let half_width = width.unwrap_or(0) as f64 / 2.0;
    let half_height = height.unwrap_or(0) as f64 / 2.0;
    if half_width <= 0.0 || half_height <= 0.0 {
        return Vec::new();
    }
    vec![
        vec![
            (-half_width, -half_height),
            (half_width, -half_height),
            (half_width, half_height),
            (-half_width, half_height),
        ]
        .into_iter()
        .map(transform)
        .collect(),
    ]
}

/// Implementação equivalente a IfOnEdgeBounceAction, sem dependências de palco.
pub(crate) fn bounce_on_edge(
    state: &mut SpriteState,
    screen_width: u32,
    screen_height: u32,
    look_width: f64,
    look_height: f64,
) -> usize {
    let half_width = (screen_width / 2) as f64;
    let half_height = (screen_height / 2) as f64;
    let mut direction = state.direction;
    let mut events = 0;

    if state.x < -half_width + look_width / 2.0 {
        if direction > -180.0 && direction < 0.0 {
            direction = -direction;
            events += 1;
        }
        state.x = -half_width + look_width / 2.0;
    } else if state.x > half_width - look_width / 2.0 {
        if direction > 0.0 && direction < 180.0 {
            direction = -direction;
            events += 1;
        }
        state.x = half_width - look_width / 2.0;
    }

    if state.y < -half_height + look_height / 2.0 {
        if direction > 90.0 || direction < -90.0 {
            direction = 180.0 - direction;
            events += 1;
        }
        state.y = -half_height + look_height / 2.0;
    } else if state.y > half_height - look_height / 2.0 {
        if direction > -90.0 && direction < 90.0 {
            direction = 180.0 - direction;
            events += 1;
        }
        state.y = half_height - look_height / 2.0;
    }

    state.direction = crate::runner::normalize_direction(direction);
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(x: f64, y: f64, direction: f64) -> SpriteState {
        SpriteState {
            x,
            y,
            direction,
            ..SpriteState::default()
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1.0e-9, "{actual} != {expected}");
    }

    fn expected_direction(initial: i32, in_bounce_range: bool, axis: i32) -> f64 {
        if !in_bounce_range {
            initial as f64
        } else if initial >= 0 {
            (axis - initial) as f64
        } else {
            (-axis - initial) as f64
        }
    }

    #[test]
    fn hitbox_aplica_rotacao_e_overlaps_eh_estrito() {
        let right = look_hitbox(&state(0.0, 0.0, 90.0), 100.0, 50.0).unwrap();
        assert_close(right.left, -50.0);
        assert_close(right.right, 50.0);
        assert_close(right.bottom, -25.0);
        assert_close(right.top, 25.0);

        let up = look_hitbox(&state(10.0, 20.0, 0.0), 100.0, 50.0).unwrap();
        assert_close(up.left, -15.0);
        assert_close(up.right, 35.0);
        assert_close(up.bottom, -30.0);
        assert_close(up.top, 70.0);

        let diagonal = look_hitbox(&state(0.0, 0.0, 45.0), 100.0, 50.0).unwrap();
        let diagonal_size = 150.0 / 2.0_f64.sqrt();
        assert_close(diagonal.right - diagonal.left, diagonal_size);
        assert_close(diagonal.top - diagonal.bottom, diagonal_size);
        assert!(look_hitbox(&state(0.0, 0.0, 90.0), 0.0, 50.0).is_none());

        let first = Aabb { left: 0.0, right: 10.0, bottom: 0.0, top: 10.0 };
        let touching = Aabb { left: 10.0, right: 20.0, bottom: 0.0, top: 10.0 };
        let overlapping = Aabb { left: 9.0, right: 20.0, bottom: 0.0, top: 10.0 };
        assert!(!first.overlaps(touching));
        assert!(first.overlaps(overlapping));
        assert!(first.contains(0.0, 0.0, 0.0));
        assert!(first.contains(10.0, 10.0, 0.0));
        assert!(!first.contains(10.1, 10.0, 0.0));
        assert!(first.contains(10.1, 10.0, 0.2));
        assert!(!first.contains(60.1, 0.0, 50.0));
        assert!(first.contains(60.0, 0.0, 50.0));
        assert!(first.contains(59.0, 0.0, 50.0));
    }

    #[test]
    fn rotation_style_controla_hitbox_sem_alterar_motion_direction() {
        let diagonal = look_hitbox(&state(0.0, 0.0, 45.0), 100.0, 50.0).unwrap();
        let diagonal_size = 150.0 / 2.0_f64.sqrt();
        assert_close(diagonal.right - diagonal.left, diagonal_size);
        assert_close(diagonal.top - diagonal.bottom, diagonal_size);

        for rotation_style in [0, 2] {
            let mut unrotated = state(0.0, 0.0, 45.0);
            unrotated.rotation_style = rotation_style;
            let hitbox = look_hitbox(&unrotated, 100.0, 50.0).unwrap();
            assert_eq!(unrotated.direction, 45.0);
            assert_close(hitbox.right - hitbox.left, 100.0);
            assert_close(hitbox.top - hitbox.bottom, 50.0);
        }

        let mut left_right = state(0.0, 0.0, 45.0);
        left_right.rotation_style = 0;
        assert_eq!(left_right.look_direction(), 90.0);
        left_right.direction = -45.0;
        assert_eq!(left_right.look_direction(), -90.0);
        left_right.rotation_style = 2;
        assert_eq!(left_right.look_direction(), 90.0);
        left_right.rotation_style = 1;
        assert_eq!(left_right.look_direction(), -45.0);
    }

    fn rectangle(center_x: f64, center_y: f64, half_width: f64, half_height: f64) -> CollisionPolygon {
        vec![
            (center_x - half_width, center_y - half_height),
            (center_x + half_width, center_y - half_height),
            (center_x + half_width, center_y + half_height),
            (center_x - half_width, center_y + half_height),
        ]
    }

    #[test]
    fn polygons_rejeitam_falso_positivo_do_aabb() {
        let first = vec![vec![(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)]];
        let second = vec![vec![(10.0, 10.0), (10.0, 5.0), (5.0, 10.0)]];
        assert!(polygon_bounds(&first[0]).unwrap().overlaps(polygon_bounds(&second[0]).unwrap()));
        assert!(!polygons_overlap(&first, &second));
        assert!(!polygons_overlap(&[], &second));
        assert!(!polygons_overlap(&[Vec::new()], &second));
    }

    #[test]
    fn polygons_detectam_aresta_e_contencao_impar() {
        let square = vec![rectangle(0.0, 0.0, 10.0, 10.0)];
        let touching = vec![rectangle(15.0, 0.0, 5.0, 5.0)];
        let contained = vec![rectangle(0.0, 0.0, 2.0, 2.0)];
        let disjoint = vec![rectangle(30.0, 30.0, 2.0, 2.0)];
        assert!(polygons_overlap(&square, &touching));
        assert!(polygons_overlap(&square, &contained));
        assert!(polygons_overlap(&contained, &square));
        assert!(!polygons_overlap(&square, &disjoint));
    }

    #[test]
    fn polygons_preservam_o_buraco_de_formas_concavas() {
        let u = vec![
            rectangle(-4.0, 0.0, 1.0, 5.0),
            rectangle(4.0, 0.0, 1.0, 5.0),
            rectangle(0.0, -4.0, 4.0, 1.0),
        ];
        let hole = vec![rectangle(0.0, 0.0, 1.0, 1.0)];
        let arm = vec![rectangle(-4.0, 0.0, 1.0, 1.0)];
        assert!(!polygons_overlap(&u, &hole));
        assert!(polygons_overlap(&u, &arm));
    }

    #[test]
    fn matriz_original_de_bordas_cobre_todos_os_angulos() {
        for direction in -179..=180 {
            let mut top = state(0.0, 400.0, direction as f64);
            let top_bounces = bounce_on_edge(&mut top, 480, 800, 100.0, 100.0);
            assert_close(top.x, 0.0);
            assert_close(top.y, 350.0);
            let direction_range = (-90..=89).contains(&direction);
            assert_close(top.direction, expected_direction(direction, direction_range, 180));
            assert_eq!(top_bounces, usize::from(direction > -90 && direction < 90));

            let mut bottom = state(0.0, -400.0, direction as f64);
            let bottom_bounces = bounce_on_edge(&mut bottom, 480, 800, 100.0, 100.0);
            assert_close(bottom.x, 0.0);
            assert_close(bottom.y, -350.0);
            let direction_range = direction < -90 || direction >= 90;
            assert_close(bottom.direction, expected_direction(direction, direction_range, 180));
            assert_eq!(bottom_bounces, usize::from(direction < -90 || direction > 90));

            let mut left = state(-240.0, 0.0, direction as f64);
            let left_bounces = bounce_on_edge(&mut left, 480, 800, 100.0, 100.0);
            assert_close(left.x, -190.0);
            assert_close(left.y, 0.0);
            let in_range = direction < 0;
            assert_close(left.direction, expected_direction(direction, in_range, 0));
            assert_eq!(left_bounces, usize::from(in_range));

            let mut right = state(240.0, 0.0, direction as f64);
            let right_bounces = bounce_on_edge(&mut right, 480, 800, 100.0, 100.0);
            assert_close(right.x, 190.0);
            assert_close(right.y, 0.0);
            let direction_range = (0..180).contains(&direction);
            assert_close(right.direction, expected_direction(direction, direction_range, 0));
            assert_eq!(right_bounces, usize::from(direction > 0 && direction < 180));

            let mut center = state(0.0, 0.0, direction as f64);
            let center_bounces = bounce_on_edge(&mut center, 480, 800, 100.0, 100.0);
            assert_close(center.x, 0.0);
            assert_close(center.y, 0.0);
            assert_close(center.direction, direction as f64);
            assert_eq!(center_bounces, 0);
        }
    }

    #[test]
    fn cantos_tem_a_mesma_sequencia_de_eventos_do_java() {
        let cases = [
            (-240.0, 400.0, -45.0, -190.0, 350.0, 135.0, 2),
            (-240.0, 400.0, 135.0, -190.0, 350.0, 135.0, 0),
            (240.0, 400.0, 45.0, 190.0, 350.0, -135.0, 2),
            (240.0, 400.0, -135.0, 190.0, 350.0, -135.0, 0),
            (-240.0, -400.0, -135.0, -190.0, -350.0, 45.0, 2),
            (-240.0, -400.0, 45.0, -190.0, -350.0, 45.0, 0),
            (240.0, -400.0, 135.0, 190.0, -350.0, -45.0, 2),
            (240.0, -400.0, -45.0, 190.0, -350.0, -45.0, 0),
        ];
        for (x, y, direction, expected_x, expected_y, expected_direction, events) in cases {
            let mut state = state(x, y, direction);
            assert_eq!(bounce_on_edge(&mut state, 480, 800, 100.0, 100.0), events);
            assert_close(state.x, expected_x);
            assert_close(state.y, expected_y);
            assert_close(state.direction, expected_direction);
        }
    }
}
