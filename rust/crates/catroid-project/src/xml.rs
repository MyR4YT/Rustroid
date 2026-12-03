use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use catroid_core::{Expr, Formula, Function, Operator};
use quick_xml::events::Event;
use quick_xml::Reader;
use zip::ZipArchive;

use crate::model::CollisionAsset;
use crate::{
    Brick, LookData, PhysicsObjectType, Project, ProjectError, Scene, Script, SoundData, Sprite,
    UserDataDeclarations, VariableBinding, VariableScope,
};

pub fn load_catrobat(path: impl AsRef<Path>) -> Result<Project, ProjectError> {
    let path = path.as_ref();
    let file = File::open(path).map_err(|error| ProjectError::Io(error.to_string()))?;
    let mut archive = ZipArchive::new(file).map_err(|error| ProjectError::Zip(error.to_string()))?;
    let mut xml = String::new();
    match archive.by_name("code.xml") {
        Ok(mut code) => {
            code.read_to_string(&mut xml)
                .map_err(|error| ProjectError::Io(error.to_string()))?;
        }
        Err(_) => return Err(ProjectError::MissingCodeXml),
    }
    let mut project = parse_project(&xml)?;
    project.source_path = Some(path.to_path_buf());
    hydrate_look_dimensions(&mut archive, &mut project);
    hydrate_sound_durations(&mut archive, &mut project);
    Ok(project)
}

pub fn load_project(path: impl AsRef<Path>) -> Result<Project, ProjectError> {
    let path = path.as_ref();
    if path.is_dir() {
        load_project_directory(path)
    } else {
        load_catrobat(path)
    }
}

pub fn load_project_directory(path: impl AsRef<Path>) -> Result<Project, ProjectError> {
    let path = path.as_ref();
    let code_path = path.join("code.xml");
    let xml = std::fs::read_to_string(&code_path).map_err(|error| ProjectError::Io(error.to_string()))?;
    let mut project = parse_project(&xml)?;
    project.source_path = Some(path.to_path_buf());
    hydrate_directory_assets(path, &mut project);
    hydrate_directory_sound_durations(path, &mut project);
    Ok(project)
}

fn hydrate_directory_assets(path: &Path, project: &mut Project) {
    let physics_sprites: BTreeSet<(String, String)> = project
        .scenes
        .iter()
        .flat_map(|scene| {
            scene.sprites.iter().filter_map(move |sprite| {
                sprite
                    .scripts
                    .iter()
                    .flat_map(|script| &script.bricks)
                    .any(|brick| brick.kind == "SetPhysicsObjectTypeBrick")
                    .then(|| (scene.name.clone(), sprite.name.clone()))
            })
        })
        .collect();
    for scene in &mut project.scenes {
        for sprite in &mut scene.sprites {
            let needs_polygon = physics_sprites.contains(&(scene.name.clone(), sprite.name.clone()));
            for look in &mut sprite.looks {
                if look.file_name.is_empty() {
                    continue;
                }
                for candidate in [
                    format!("{}/images/{}", scene.name, look.file_name),
                    format!("images/{}", look.file_name),
                ] {
                    let Ok(bytes) = std::fs::read(path.join(&candidate)) else {
                        continue;
                    };
                    if let Some((width, height)) = read_image_dimensions(&bytes) {
                        look.width = Some(width);
                        look.height = Some(height);
                    }
                    if needs_polygon {
                        if let Some(asset) = collision_shapes_from_image(&bytes) {
                            look.collision_polygon = Some(asset.polygon);
                            look.collision_rectangles = asset.rectangles;
                        }
                    }
                    if look.width.is_some() || look.collision_polygon.is_some() {
                        break;
                    }
                }
            }
        }
    }
}

fn hydrate_directory_sound_durations(path: &Path, project: &mut Project) {
    let mut cache = BTreeMap::new();
    for scene in &mut project.scenes {
        for sprite in &mut scene.sprites {
            for sound in &mut sprite.sounds {
                if !sound.file_name.to_ascii_lowercase().ends_with(".mp3") {
                    continue;
                }
                for candidate in [
                    format!("{}/sounds/{}", scene.name, sound.file_name),
                    format!("sounds/{}", sound.file_name),
                ] {
                    if let Some(duration) = cache.get(&candidate).copied().flatten() {
                        sound.duration_seconds = Some(duration);
                        break;
                    }
                    let Ok(mut file) = File::open(path.join(&candidate)) else {
                        continue;
                    };
                    let duration = mp3_duration::from_read(&mut file)
                        .ok()
                        .map(|duration| duration.as_secs_f64());
                    cache.insert(candidate.clone(), duration);
                    if let Some(duration) = duration {
                        sound.duration_seconds = Some(duration);
                        break;
                    }
                }
            }
        }
    }
}

fn read_image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|reader| reader.into_dimensions().ok())
}

#[derive(Clone, Copy, Debug)]
struct RasterRect {
    min_x: u32,
    max_x: u32,
    min_y: u32,
    max_y: u32,
}

fn decompose_alpha_runs(mask: &[bool], width: u32, height: u32) -> Vec<RasterRect> {
    let mut completed = Vec::new();
    let mut active: BTreeMap<(u32, u32), RasterRect> = BTreeMap::new();
    for y in 0..height {
        let mut runs = Vec::new();
        let mut x = 0;
        while x < width {
            while x < width && !mask[(y * width + x) as usize] {
                x += 1;
            }
            if x == width {
                break;
            }
            let start = x;
            while x < width && mask[(y * width + x) as usize] {
                x += 1;
            }
            runs.push((start, x));
        }
        let mut next = BTreeMap::new();
        for (start, end) in runs {
            let rectangle = active
                .remove(&(start, end))
                .map(|mut rectangle| {
                    rectangle.max_y = y + 1;
                    rectangle
                })
                .unwrap_or(RasterRect {
                    min_x: start,
                    max_x: end,
                    min_y: y,
                    max_y: y + 1,
                });
            next.insert((start, end), rectangle);
        }
        completed.extend(active.into_values());
        active = next;
    }
    completed.extend(active.into_values());
    completed
}

/// Gera hull convexo e uma decomposição raster para o V-HACD, com a mesma
/// redução máxima de 512 usada pelo PhysicsShapeBuilder.
fn collision_shapes_from_image(bytes: &[u8]) -> Option<CollisionAsset> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (original_width, original_height) = image.dimensions();
    if original_width == 0 || original_height == 0 {
        return Some(CollisionAsset {
            polygon: Vec::new(),
            rectangles: Some(Vec::new()),
        });
    }
    let reduction = (512.0 / original_width.max(original_height) as f64).min(1.0);
    let width = ((original_width as f64 * reduction).round() as u32).max(1);
    let height = ((original_height as f64 * reduction).round() as u32).max(1);
    let mut points = Vec::new();
    let mut mask = vec![false; (width * height) as usize];
    for y in 0..height {
        let source_y = ((y as u64 * original_height as u64) / height as u64) as u32;
        for x in 0..width {
            let source_x = ((x as u64 * original_width as u64) / width as u64) as u32;
            if image.get_pixel(source_x, source_y).0[3] > 0 {
                points.push((x as f64 + 0.5, y as f64 + 0.5));
                mask[(y * width + x) as usize] = true;
            }
        }
    }
    if points.is_empty() {
        return Some(CollisionAsset {
            polygon: Vec::new(),
            rectangles: Some(Vec::new()),
        });
    }
    let raster_rectangles = decompose_alpha_runs(&mask, width, height);
    let rectangles = (raster_rectangles.len() <= 256).then(|| {
        raster_rectangles
            .into_iter()
            .map(|rectangle| {
                let x0 = rectangle.min_x as f64 * original_width as f64 / width as f64;
                let x1 = rectangle.max_x as f64 * original_width as f64 / width as f64;
                let y0 = rectangle.min_y as f64 * original_height as f64 / height as f64;
                let y1 = rectangle.max_y as f64 * original_height as f64 / height as f64;
                (
                    ((x0 + x1) / 2.0 - original_width as f64 / 2.0) as f32,
                    (original_height as f64 / 2.0 - (y0 + y1) / 2.0) as f32,
                    ((x1 - x0) / 2.0) as f32,
                    ((y1 - y0) / 2.0) as f32,
                )
            })
            .collect()
    });
    points.sort_by(|left, right| left.0.total_cmp(&right.0).then(left.1.total_cmp(&right.1)));
    points.dedup();
    fn cross(origin: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
        (a.0 - origin.0) * (b.1 - origin.1) - (a.1 - origin.1) * (b.0 - origin.0)
    }
    let mut lower = Vec::new();
    for point in &points {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], *point) <= 0.0
        {
            lower.pop();
        }
        lower.push(*point);
    }
    let mut upper = Vec::new();
    for point in points.iter().rev() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], *point) <= 0.0
        {
            upper.pop();
        }
        upper.push(*point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    if lower.len() < 3 {
        let min_x = points.iter().map(|point| point.0).fold(f64::INFINITY, f64::min);
        let max_x = points.iter().map(|point| point.0).fold(f64::NEG_INFINITY, f64::max) + 1.0;
        let min_y = points.iter().map(|point| point.1).fold(f64::INFINITY, f64::min);
        let max_y = points.iter().map(|point| point.1).fold(f64::NEG_INFINITY, f64::max) + 1.0;
        lower = vec![(min_x, min_y), (max_x, min_y), (max_x, max_y), (min_x, max_y)];
    }
    let polygon = lower
        .into_iter()
        .map(|(x, y)| {
            let original_x = x * original_width as f64 / width as f64;
            let original_y = y * original_height as f64 / height as f64;
            (
                (original_x - original_width as f64 / 2.0) as f32,
                (original_height as f64 / 2.0 - original_y) as f32,
            )
        })
        .collect();
    Some(CollisionAsset {
        polygon,
        rectangles,
    })
}

fn hydrate_look_dimensions(archive: &mut ZipArchive<File>, project: &mut Project) {
    hydrate_assets(archive, project);
}

pub(crate) fn hydrate_collision_asset(
    project: &Project,
    scene_name: &str,
    sprite_name: &str,
    look_index: usize,
) -> Result<bool, ProjectError> {
    let key = (scene_name.to_owned(), sprite_name.to_owned(), look_index);
    if project
        .visual_collision_cache
        .lock()
        .expect("cache visual envenenado")
        .contains_key(&key)
    {
        return Ok(true);
    }
    let Some(source_path) = &project.source_path else {
        return Ok(false);
    };
    let Some(look) = project
        .scenes
        .iter()
        .find(|scene| scene.name == scene_name)
        .and_then(|scene| scene.sprites.iter().find(|sprite| sprite.name == sprite_name))
        .and_then(|sprite| sprite.looks.get(look_index))
    else {
        return Ok(false);
    };
    if look.file_name.is_empty() {
        return Ok(false);
    }
    if source_path.is_dir() {
        for candidate in [
            format!("{scene_name}/images/{}", look.file_name),
            format!("images/{}", look.file_name),
        ] {
            let Ok(bytes) = std::fs::read(source_path.join(candidate)) else {
                continue;
            };
            if let Some(asset) = collision_shapes_from_image(&bytes) {
                project
                    .visual_collision_cache
                    .lock()
                    .expect("cache visual envenenado")
                    .insert(key, Arc::new(asset));
                return Ok(true);
            }
        }
        return Ok(false);
    }
    let file = File::open(source_path).map_err(|error| ProjectError::Io(error.to_string()))?;
    let mut archive = ZipArchive::new(file).map_err(|error| ProjectError::Zip(error.to_string()))?;
    for candidate in [
        format!("{scene_name}/images/{}", look.file_name),
        format!("images/{}", look.file_name),
    ] {
        let Ok(mut entry) = archive.by_name(&candidate) else {
            continue;
        };
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|error| ProjectError::Io(error.to_string()))?;
        if let Some(asset) = collision_shapes_from_image(&bytes) {
            project
                .visual_collision_cache
                .lock()
                .expect("cache visual envenenado")
                .insert(key, Arc::new(asset));
            return Ok(true);
        }
    }
    Ok(false)
}

fn hydrate_assets(archive: &mut ZipArchive<File>, project: &mut Project) {
    const HEADER_BYTES: u64 = 64 * 1024;
    let physics_sprites: BTreeSet<(String, String)> = project
        .scenes
        .iter()
        .flat_map(|scene| {
            scene.sprites.iter().filter_map(move |sprite| {
                sprite
                    .scripts
                    .iter()
                    .flat_map(|script| &script.bricks)
                    .any(|brick| brick.kind == "SetPhysicsObjectTypeBrick")
                    .then(|| (scene.name.clone(), sprite.name.clone()))
            })
        })
        .collect();
    let mut dimensions_cache = BTreeMap::new();
    let mut polygon_cache: BTreeMap<String, Option<CollisionAsset>> = BTreeMap::new();
    for scene in &mut project.scenes {
        for sprite in &mut scene.sprites {
            let key = (scene.name.clone(), sprite.name.clone());
            let needs_polygon = physics_sprites.contains(&key);
            for look in &mut sprite.looks {
                if look.file_name.is_empty() {
                    continue;
                }
                let candidates = [
                    format!("{}/images/{}", scene.name, look.file_name),
                    format!("images/{}", look.file_name),
                ];
                for candidate in candidates {
                    if !needs_polygon {
                        if let Some(cached) = dimensions_cache.get(&candidate) {
                            if let Some((width, height)) = *cached {
                                look.width = Some(width);
                                look.height = Some(height);
                                break;
                            }
                            continue;
                        }
                    }
                    let Ok(mut entry) = archive.by_name(&candidate) else {
                        continue;
                    };
                    let mut bytes = Vec::new();
                    let header_ok = entry
                        .by_ref()
                        .take(HEADER_BYTES)
                        .read_to_end(&mut bytes)
                        .is_ok();
                    let mut dimensions = if let Some(cached) = dimensions_cache.get(&candidate) {
                        *cached
                    } else if header_ok {
                        read_image_dimensions(&bytes)
                    } else {
                        None
                    };
                    dimensions_cache.insert(candidate.clone(), dimensions);
                    if let Some((width, height)) = dimensions {
                        look.width = Some(width);
                        look.height = Some(height);
                    }
                    if needs_polygon {
                        if !polygon_cache.contains_key(&candidate) {
                            let complete = entry.read_to_end(&mut bytes).is_ok();
                            if dimensions.is_none() && complete {
                                dimensions = read_image_dimensions(&bytes);
                                dimensions_cache.insert(candidate.clone(), dimensions);
                                if let Some((width, height)) = dimensions {
                                    look.width = Some(width);
                                    look.height = Some(height);
                                }
                            }
                            let polygon = complete
                                .then(|| collision_shapes_from_image(&bytes))
                                .flatten();
                            polygon_cache.insert(candidate.clone(), polygon);
                        }
                        if let Some(asset) = polygon_cache.get(&candidate).cloned().flatten() {
                            look.collision_polygon = Some(asset.polygon);
                            look.collision_rectangles = asset.rectangles;
                        } else {
                            look.collision_polygon = None;
                            look.collision_rectangles = None;
                        }
                    } else if dimensions.is_none() && entry.read_to_end(&mut bytes).is_ok() {
                        dimensions = read_image_dimensions(&bytes);
                        dimensions_cache.insert(candidate.clone(), dimensions);
                        if let Some((width, height)) = dimensions {
                            look.width = Some(width);
                            look.height = Some(height);
                        }
                    }
                    if dimensions.is_some() {
                        break;
                    }
                }
            }
        }
    }
}

fn hydrate_sound_durations(archive: &mut ZipArchive<File>, project: &mut Project) {
    let mut cache = BTreeMap::new();
    for scene in &mut project.scenes {
        for sprite in &mut scene.sprites {
            for sound in &mut sprite.sounds {
                if !sound.file_name.to_ascii_lowercase().ends_with(".mp3") {
                    continue;
                }
                let candidates = [
                    format!("{}/sounds/{}", scene.name, sound.file_name),
                    format!("sounds/{}", sound.file_name),
                ];
                for candidate in candidates {
                    if let Some(cached) = cache.get(&candidate) {
                        if let Some(duration) = *cached {
                            sound.duration_seconds = Some(duration);
                            break;
                        }
                        continue;
                    }
                    let Ok(mut entry) = archive.by_name(&candidate) else {
                        continue;
                    };
                    let duration = mp3_duration::from_read(&mut entry)
                        .ok()
                        .map(|duration| duration.as_secs_f64());
                    cache.insert(candidate.clone(), duration);
                    if let Some(duration) = duration {
                        sound.duration_seconds = Some(duration);
                        break;
                    }
                }
            }
        }
    }
}

pub fn parse_project(xml: &str) -> Result<Project, ProjectError> {
    let root = parse_document(xml)?;
    if root.name != "program" {
        return Err(ProjectError::Xml(format!(
            "raiz <{}> encontrada; esperada <program>",
            root.name
        )));
    }
    let header = root
        .child("header")
        .ok_or_else(|| ProjectError::Xml("cabeçalho ausente".into()))?;
    let globals = GlobalDefinitions::collect(&root)?;
    let Some(scenes) = root.child("scenes") else {
        return parse_legacy_project(&root, header, &globals);
    };

    let mut user_data = UserDataDeclarations {
        global_variables: collect_root_declaration_names(&root, "programVariableList", "userVariable")?,
        global_lists: collect_root_declaration_names(&root, "programListOfLists", "userList")?,
        global_dictionaries: collect_root_declaration_names(&root, "programDictionaryList", "userDictionary")?,
        ..UserDataDeclarations::default()
    };
    let mut parsed_scenes = Vec::new();
    for scene_node in scenes.children_named("scene") {
        let scene_name = scene_node.child_text("name").unwrap_or_default().trim().to_owned();
        let mut sprites = Vec::new();
        if let Some(object_list) = scene_node.child("objectList") {
            for object_node in object_list.children_named("object") {
                let mut base_ancestors = vec![&root, scenes, scene_node, object_list, object_node];
                let definition = match object_node.attribute("reference") {
                    Some(reference) => {
                        let definition = resolve_reference(object_node, &base_ancestors[..base_ancestors.len() - 1], reference)
                            .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?;
                        base_ancestors = find_node_path(&root, definition)
                            .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?;
                        definition
                    }
                    None => object_node,
                };
                let sprite_name = definition
                    .attribute("name")
                    .map(str::to_owned)
                    .or_else(|| definition.child_text("name").map(str::to_owned))
                    .unwrap_or_default();
                let sprite_variables = collect_nested_declaration_names(
                    definition,
                    "userVariables",
                    "userVariable",
                    &base_ancestors,
                )?;
                let sprite_lists = collect_nested_declaration_names(
                    definition,
                    "userLists",
                    "userList",
                    &base_ancestors,
                )?;
                if !sprite_variables.is_empty() {
                    user_data.sprite_variables.insert(
                        (scene_name.clone(), sprite_name.clone()),
                        sprite_variables,
                    );
                }
                let sprite_dictionaries = collect_nested_declaration_names(
                    definition,
                    "userDictionaries",
                    "userDictionary",
                    &base_ancestors,
                )?;
                if !sprite_lists.is_empty() {
                    user_data.sprite_lists.insert(
                        (scene_name.clone(), sprite_name.clone()),
                        sprite_lists,
                    );
                }
                if !sprite_dictionaries.is_empty() {
                    user_data.sprite_dictionaries.insert(
                        (scene_name.clone(), sprite_name.clone()),
                        sprite_dictionaries,
                    );
                }
                let scripts = parse_modern_script_list(
                    definition.child("scriptList"),
                    &base_ancestors,
                    &globals,
                )?;
                sprites.push(Sprite {
                    name: sprite_name,
                    looks: parse_look_list(definition),
                    sounds: parse_sound_list(definition),
                    scripts,
                });
            }
        }
        parsed_scenes.push(Scene {
            name: scene_name,
            sprites,
        });
    }

    let project_defined_scripts = parse_modern_script_list(
        root.child("projectDefinedScripts"),
        &[&root],
        &globals,
    )?;
    for scene in &mut parsed_scenes {
        for sprite in &mut scene.sprites {
            for global_script in &project_defined_scripts {
                let already_present = sprite.scripts.iter().any(|script| {
                    script.kind == "UserDefinedScript"
                        && script.user_defined_brick_id.as_deref()
                            == global_script.user_defined_brick_id.as_deref()
                });
                if !already_present {
                    sprite.scripts.push(global_script.clone());
                }
            }
        }
    }

    Ok(Project {
        name: header.child_text("programName").unwrap_or_default().to_owned(),
        language_version: header
            .child_text("catrobatLanguageVersion")
            .unwrap_or("0")
            .trim()
            .parse()
            .unwrap_or(0.0),
        screen_width: parse_u32(header.child_text("screenWidth")),
        screen_height: parse_u32(header.child_text("screenHeight")),
        legacy_format: false,
        scenes: parsed_scenes,
        user_data,
        source_path: None,
        visual_collision_cache: Default::default(),
    })
}

fn parse_modern_script_list(
    script_list: Option<&XmlNode>,
    base_ancestors: &[&XmlNode],
    globals: &GlobalDefinitions,
) -> Result<Vec<Script>, ProjectError> {
    let Some(script_list) = script_list else {
        return Ok(Vec::new());
    };
    let mut scripts = Vec::new();
    for script_node in script_list.children_named("script") {
        let mut bricks = Vec::new();
        if let Some(brick_list) = script_node.child("brickList") {
            for brick_node in &brick_list.children {
                let mut ancestors = base_ancestors.to_vec();
                ancestors.extend([script_list, script_node, brick_list, brick_node]);
                bricks.extend(parse_modern_brick(brick_node, &ancestors, globals)?);
            }
        }
        scripts.push(Script {
            kind: normalize_project_defined_type(
                script_node.attribute("type").unwrap_or_default().to_owned(),
            ),
            commented_out: script_node
                .child_text("commentedOut")
                .is_some_and(|value| value.trim() == "true"),
            bricks,
            condition: parse_script_condition(script_node),
            broadcast_message: script_node
                .child_text("receivedMessage")
                .map(str::to_owned),
            bounce_target: script_node
                .child_text("spriteToBounceOffName")
                .map(str::to_owned)
                .filter(|target| !target.is_empty()),
            user_defined_brick_id: script_node
                .child_text("userDefinedBrickID")
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty()),
            user_defined_inputs: parse_user_defined_script_inputs(script_node),
            user_defined_screen_refresh: script_node
                .child_text("screenRefresh")
                .map(|value| !value.trim().eq_ignore_ascii_case("false"))
                .unwrap_or(true),
        });
    }
    Ok(scripts)
}

fn normalize_project_defined_type(kind: String) -> String {
    match kind.as_str() {
        "ProjectDefinedScript" => "UserDefinedScript".to_owned(),
        "ProjectDefinedBrick" => "UserDefinedBrick".to_owned(),
        _ => kind,
    }
}

fn parse_legacy_project(
    root: &XmlNode,
    header: &XmlNode,
    globals: &GlobalDefinitions,
) -> Result<Project, ProjectError> {
    let object_list = root.child("objectList").ok_or(ProjectError::MissingScenes)?;
    let mut user_data = UserDataDeclarations {
        global_variables: collect_root_declaration_names(root, "programVariableList", "userVariable")?,
        global_lists: collect_root_declaration_names(root, "programListOfLists", "userList")?,
        global_dictionaries: collect_root_declaration_names(root, "programDictionaryList", "userDictionary")?,
        ..UserDataDeclarations::default()
    };
    let mut sprites = Vec::new();

    for object_node in object_list.children_named("object") {
        let definition = match object_node.attribute("reference") {
            Some(reference) => {
                let ancestors = vec![root, object_list];
                resolve_reference(object_node, &ancestors, reference)
                    .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?
            }
            None => object_node,
        };
        let definition_ancestors = find_node_path(root, definition)
            .unwrap_or_else(|| vec![root, object_list, object_node]);
        let sprite_name = definition
            .attribute("name")
            .map(str::to_owned)
            .or_else(|| definition.child_text("name").map(str::to_owned))
            .unwrap_or_default();
        let sprite_variables = collect_nested_declaration_names(
            definition,
            "userVariables",
            "userVariable",
            &definition_ancestors,
        )?;
        let sprite_lists = collect_nested_declaration_names(
            definition,
            "userLists",
            "userList",
            &definition_ancestors,
        )?;
        if !sprite_variables.is_empty() {
            user_data.sprite_variables.insert(
                ("Scene".to_owned(), sprite_name.clone()),
                sprite_variables,
            );
        }
        let sprite_dictionaries = collect_nested_declaration_names(
            definition,
            "userDictionaries",
            "userDictionary",
            &definition_ancestors,
        )?;
        if !sprite_lists.is_empty() {
            user_data.sprite_lists.insert(
                ("Scene".to_owned(), sprite_name.clone()),
                sprite_lists,
            );
        }
        if !sprite_dictionaries.is_empty() {
            user_data.sprite_dictionaries.insert(
                ("Scene".to_owned(), sprite_name.clone()),
                sprite_dictionaries,
            );
        }
        let mut scripts = Vec::new();
        if let Some(script_list) = definition.child("scriptList") {
            for script_node in &script_list.children {
                let mut bricks = Vec::new();
                if let Some(brick_list) = script_node.child("brickList") {
                    for brick_node in &brick_list.children {
                        let ancestors = vec![
                            root,
                            object_list,
                            object_node,
                            script_list,
                            script_node,
                            brick_list,
                            brick_node,
                        ];
                        bricks.push(parse_brick(brick_node, &ancestors, globals)?);
                    }
                }
                scripts.push(Script {
                    kind: normalize_legacy_type(&script_node.name),
                    commented_out: script_node
                        .child_text("commentedOut")
                        .is_some_and(|value| value.trim() == "true"),
                    bricks,
                    condition: parse_script_condition(script_node),
                    broadcast_message: script_node
                        .child_text("receivedMessage")
                        .map(str::to_owned),
                    bounce_target: script_node
                        .child_text("spriteToBounceOffName")
                        .map(str::to_owned)
                        .filter(|target| !target.is_empty()),
                    ..Script::default()
                });
            }
        }
        sprites.push(Sprite {
            name: sprite_name,
            looks: parse_look_list(definition),
            sounds: parse_sound_list(definition),
            scripts,
        });
    }

    Ok(Project {
        name: header.child_text("programName").unwrap_or_default().to_owned(),
        language_version: header
            .child_text("catrobatLanguageVersion")
            .unwrap_or("0")
            .trim()
            .parse()
            .unwrap_or(0.0),
        screen_width: parse_u32(header.child_text("screenWidth")),
        screen_height: parse_u32(header.child_text("screenHeight")),
        legacy_format: true,
        user_data,
        source_path: None,
        visual_collision_cache: Default::default(),
        scenes: vec![Scene {
            name: "Scene".to_owned(),
            sprites,
        }],
    })
}

fn normalize_legacy_type(raw: &str) -> String {
    let mut characters = raw.chars();
    let normalized = match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => String::new(),
    };
    match normalized.as_str() {
        "ChangeGhostEffectByNBrick" => "ChangeTransparencyByNBrick".to_owned(),
        "SetGhostEffectBrick" => "SetTransparencyBrick".to_owned(),
        _ => normalized,
    }
}

fn legacy_formula_category(brick_type: &str, field: &str) -> String {
    let kind = normalize_legacy_type(brick_type);
    match (kind.as_str(), field) {
        (_, "xPosition") => "X_POSITION".to_owned(),
        (_, "yPosition") => "Y_POSITION".to_owned(),
        (_, "xMovement") => "X_POSITION_CHANGE".to_owned(),
        (_, "yMovement") => "Y_POSITION_CHANGE".to_owned(),
        ("ChangeVariableBrick", "variableFormula") => "VARIABLE_CHANGE".to_owned(),
        (_, "variableFormula") => "VARIABLE".to_owned(),
        ("ChangeSizeByNBrick", "size") => "SIZE_CHANGE".to_owned(),
        (_, "size") => "SIZE".to_owned(),
        (_, "ifCondition") => "IF_CONDITION".to_owned(),
        (_, "degrees") => "DEGREES".to_owned(),
        (_, "steps") => "STEPS".to_owned(),
        (_, "transparency") => "TRANSPARENCY".to_owned(),
        _ => camel_to_upper_snake(field),
    }
}

fn camel_to_upper_snake(value: &str) -> String {
    let mut output = String::new();
    for (index, character) in value.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
            output.push('_');
        }
        output.extend(character.to_uppercase());
    }
    output
}

fn parse_u32(value: Option<&str>) -> u32 {
    value.and_then(|value| value.trim().parse().ok()).unwrap_or(0)
}

fn parse_modern_brick(
    node: &XmlNode,
    ancestors: &[&XmlNode],
    globals: &GlobalDefinitions,
) -> Result<Vec<Brick>, ProjectError> {
    let main = parse_brick(node, ancestors, globals)?;
    let kind = main.kind.clone();
    let commented_out = main.commented_out;
    let mut output = vec![main];

    match kind.as_str() {
        "IfLogicBeginBrick" | "IfThenLogicBeginBrick" => {
            if let Some(branches) = node.child("ifBranchBricks") {
                output.extend(parse_nested_bricks(branches, ancestors, globals)?);
            }
            if kind == "IfLogicBeginBrick" {
                output.push(synthetic_brick("IfLogicElseBrick", commented_out));
            }
            if kind == "IfLogicBeginBrick" {
                if let Some(branches) = node.child("elseBranchBricks") {
                    output.extend(parse_nested_bricks(branches, ancestors, globals)?);
                }
                output.push(synthetic_brick("IfLogicEndBrick", commented_out));
            } else {
                output.push(synthetic_brick("IfThenLogicEndBrick", commented_out));
            }
        }
        "RepeatBrick" | "RepeatUntilBrick" | "ForeverBrick" => {
            if let Some(loop_bricks) = node.child("loopBricks") {
                output.extend(parse_nested_bricks(loop_bricks, ancestors, globals)?);
            }
            output.push(synthetic_brick(
                if kind == "ForeverBrick" { "LoopEndlessBrick" } else { "LoopEndBrick" },
                commented_out,
            ));
        }
        _ => {}
    }
    Ok(output)
}

fn parse_nested_bricks(
    container: &XmlNode,
    ancestors: &[&XmlNode],
    globals: &GlobalDefinitions,
) -> Result<Vec<Brick>, ProjectError> {
    let mut output = Vec::new();
    for child in &container.children {
        let mut child_ancestors = ancestors.to_vec();
        child_ancestors.push(container);
        child_ancestors.push(child);
        output.extend(parse_modern_brick(child, &child_ancestors, globals)?);
    }
    Ok(output)
}

fn synthetic_brick(kind: &str, commented_out: bool) -> Brick {
    Brick {
        kind: kind.to_owned(),
        commented_out,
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

fn parse_brick(
    node: &XmlNode,
    ancestors: &[&XmlNode],
    globals: &GlobalDefinitions,
) -> Result<Brick, ProjectError> {
    let kind = node
        .attribute("type")
        .map(str::to_owned)
        .unwrap_or_else(|| normalize_legacy_type(&node.name));
    let kind = normalize_project_defined_type(kind);
    let mut formulas = BTreeMap::new();
    if let Some(formula_list) = node.child("formulaList") {
        for formula_node in formula_list.children_named("formula") {
            if kind == "UserDefinedBrick" && formula_node.attribute("category").is_none() {
                continue;
            }
            let category = formula_node.attribute("category").unwrap_or_default().to_owned();
            formulas.insert(category, Formula::from_expr_optimized(parse_formula(formula_node)));
        }
    }
    if formulas.is_empty() {
        for field in &node.children {
            let Some(formula_node) = field.child("formulaTree").or_else(|| field.child("formula")) else {
                continue;
            };
            let kind = node.attribute("type").unwrap_or(node.name.as_str());
            let category = legacy_formula_category(kind, &field.name);
            formulas.insert(category, Formula::from_expr_optimized(parse_formula(formula_node)));
        }
    }
    let variable = node
        .child("userVariable")
        .map(|binding| parse_binding(binding, ancestors, &globals.variables))
        .transpose()?;
    let list = node
        .child("userList")
        .map(|binding| parse_binding(binding, ancestors, &globals.lists))
        .transpose()?;
    let dictionary = node
        .child("userDictionary")
        .map(|binding| parse_binding(binding, ancestors, &globals.dictionaries))
        .transpose()?;
    let list_bindings = node
        .child("userDataList")
        .map(|container| {
            let mut bindings = BTreeMap::new();
            let mut child_ancestors = ancestors.to_vec();
            child_ancestors.push(container);
            for data in container.children_named("userData") {
                let category = data.attribute("category").unwrap_or_default().to_owned();
                let binding = parse_binding(data, &child_ancestors, &globals.lists)?;
                bindings.insert(category, binding);
            }
            Ok::<BTreeMap<String, VariableBinding>, ProjectError>(bindings)
        })
        .transpose()?
        .unwrap_or_default();
    let user_defined_arguments = if kind == "UserDefinedBrick" {
        parse_user_defined_arguments(node, ancestors)?
    } else {
        Vec::new()
    };

    Ok(Brick {
        kind,
        commented_out: node
            .child_text("commentedOut")
            .is_some_and(|value| value.trim() == "true"),
        formulas,
        variable,
        list,
        dictionary,
        list_bindings,
        look_name: node
            .child("look")
            .map(|look| parse_look_reference(look, ancestors))
            .transpose()?
            .flatten(),
        broadcast_message: node.child_text("broadcastMessage").map(str::to_owned),
        clone_target: node
            .child("objectToClone")
            .map(|target| parse_sprite_reference(target, ancestors))
            .transpose()?
            .flatten()
            .filter(|name| !name.is_empty()),
        motion_target: node
            .child("destinationSprite")
            .or_else(|| node.child("pointedObject"))
            .map(|target| parse_sprite_reference(target, ancestors))
            .transpose()?
            .flatten(),
        spinner_selection: node
            .child_text("spinnerSelection")
            .or_else(|| node.child_text("selection"))
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(0),
        physics_type: node
            .child_text("type")
            .and_then(PhysicsObjectType::from_name)
            .unwrap_or_default(),
        sound_name: node
            .child("sound")
            .map(|sound| parse_sound_reference(sound, ancestors))
            .transpose()?
            .flatten(),
        text_alignment: node
            .child_text("alignmentSelection")
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(1),
        scene_name: node
            .child_text("sceneToStart")
            .or_else(|| node.child_text("sceneForTransition"))
            .map(str::to_owned),
        user_defined_brick_id: node
            .child_text("userDefinedBrickID")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty()),
        user_defined_arguments,
    })
}

fn parse_user_defined_script_inputs(script: &XmlNode) -> Vec<String> {
    script
        .child("userDefinedBrickInputs")
        .map(|inputs| {
            inputs
                .children
                .iter()
                .filter_map(|input| input.descendant("name"))
                .map(|name| name.text.trim().to_owned())
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn parse_user_defined_arguments(
    brick: &XmlNode,
    ancestors: &[&XmlNode],
) -> Result<Vec<(String, Formula)>, ProjectError> {
    let mut input_names = Vec::new();
    if let Some(container) = brick.child("userDefinedBrickDataList") {
        let definition = match container.attribute("reference") {
            Some(reference) => resolve_reference(container, ancestors, reference)
                .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?,
            None => container,
        };
        for input in definition.children_named("userDefinedBrickInput") {
            if let Some(name) = input.child("input").and_then(user_defined_input_name) {
                input_names.push(name);
            }
        }
    }
    let Some(formulas) = brick.child("formulaList") else {
        return Ok(Vec::new());
    };
    Ok(formulas
        .children_named("formula")
        .enumerate()
        .map(|(index, formula)| {
            let name = formula
                .attribute("input")
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .or_else(|| input_names.get(index).cloned())
                .unwrap_or_default();
            (name, Formula::from_expr_optimized(parse_formula(formula)))
        })
        .collect())
}

fn user_defined_input_name(node: &XmlNode) -> Option<String> {
    if node.children.is_empty() {
        let name = node.text.trim();
        return (!name.is_empty()).then(|| name.to_owned());
    }
    node.children
        .iter()
        .filter(|child| matches!(child.name.as_str(), "input" | "name"))
        .find_map(user_defined_input_name)
}

fn collect_root_declaration_names(
    root: &XmlNode,
    list_name: &str,
    child_name: &str,
) -> Result<BTreeSet<String>, ProjectError> {
    let (container, ancestors) = if let Some(container) = root.child(list_name) {
        (container, vec![root, container])
    } else if let Some(variables) = root.child("variables") {
        let Some(container) = variables.child(list_name) else {
            return Ok(BTreeSet::new());
        };
        (container, vec![root, variables, container])
    } else {
        return Ok(BTreeSet::new());
    };
    collect_declaration_names(container, child_name, &ancestors)
}

fn collect_nested_declaration_names(
    node: &XmlNode,
    container_name: &str,
    child_name: &str,
    ancestors: &[&XmlNode],
) -> Result<BTreeSet<String>, ProjectError> {
    let Some(container) = node.child(container_name) else {
        return Ok(BTreeSet::new());
    };
    let mut ancestors = ancestors.to_vec();
    ancestors.push(container);
    collect_declaration_names(container, child_name, &ancestors)
}

fn collect_declaration_names(
    container: &XmlNode,
    child_name: &str,
    ancestors: &[&XmlNode],
) -> Result<BTreeSet<String>, ProjectError> {
    let mut names = BTreeSet::new();
    for declaration in container.children_named(child_name) {
        let reference = declaration.attribute("reference");
        let definition = match reference {
            Some(reference) => resolve_reference(declaration, ancestors, reference)
                .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?,
            None => declaration,
        };
        let name = definition
            .child_text("name")
            .map(str::to_owned)
            .or_else(|| definition.descendant("name").map(|node| node.text.clone()))
            .or_else(|| {
                if definition.text.is_empty() {
                    None
                } else {
                    Some(definition.text.clone())
                }
            })
            .filter(|name| !name.is_empty())
            .ok_or_else(|| {
                ProjectError::MissingVariableName(reference.unwrap_or("<definição inline>").to_owned())
            })?;
        names.insert(name);
    }
    Ok(names)
}

fn parse_script_condition(script: &XmlNode) -> Option<Formula> {
    let formulas = script
        .child("formulaMap")
        .or_else(|| script.child("formulaList"))?;
    let condition = formulas
        .children_named("formula")
        .find(|formula| formula.attribute("category") == Some("IF_CONDITION"))?;
    Some(Formula::from_expr_optimized(parse_formula(condition)))
}

fn parse_sound_list(object: &XmlNode) -> Vec<SoundData> {
    object
        .child("soundList")
        .map(|list| {
            list.children_named("sound")
                .map(|sound| SoundData {
                    name: sound
                        .attribute("name")
                        .map(str::to_owned)
                        .or_else(|| sound.child_text("name").map(str::to_owned))
                        .unwrap_or_default(),
                    file_name: sound
                        .attribute("fileName")
                        .map(str::to_owned)
                        .or_else(|| sound.child_text("fileName").map(str::to_owned))
                        .unwrap_or_default(),
                    duration_seconds: None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_look_list(object: &XmlNode) -> Vec<LookData> {
    object
        .child("lookList")
        .map(|list| {
            list.children_named("look")
                .map(|look| LookData {
                    name: look
                        .attribute("name")
                        .map(str::to_owned)
                        .or_else(|| look.child_text("name").map(str::to_owned))
                        .unwrap_or_default(),
                    file_name: look
                        .attribute("fileName")
                        .map(str::to_owned)
                        .or_else(|| look.child_text("fileName").map(str::to_owned))
                        .unwrap_or_default(),
                    width: None,
                    height: None,
                    collision_polygon: None,
            collision_rectangles: None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_sprite_reference(
    node: &XmlNode,
    ancestors: &[&XmlNode],
) -> Result<Option<String>, ProjectError> {
    let definition = match node.attribute("reference") {
        Some(reference) => resolve_reference(node, ancestors, reference)
            .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?,
        None => node,
    };
    Ok(definition
        .attribute("name")
        .map(str::to_owned)
        .or_else(|| definition.child_text("name").map(str::to_owned)))
}

fn parse_sound_reference(
    node: &XmlNode,
    ancestors: &[&XmlNode],
) -> Result<Option<String>, ProjectError> {
    let definition = match node.attribute("reference") {
        Some(reference) => resolve_reference(node, ancestors, reference)
            .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?,
        None => node,
    };
    Ok(definition
        .attribute("name")
        .map(str::to_owned)
        .or_else(|| definition.child_text("name").map(str::to_owned)))
}

fn parse_look_reference(
    node: &XmlNode,
    ancestors: &[&XmlNode],
) -> Result<Option<String>, ProjectError> {
    let definition = match node.attribute("reference") {
        Some(reference) => resolve_reference(node, ancestors, reference)
            .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?,
        None => node,
    };
    Ok(definition
        .attribute("name")
        .map(str::to_owned)
        .or_else(|| definition.child_text("name").map(str::to_owned)))
}

fn parse_formula(node: &XmlNode) -> Expr {
    let element_type = node.child_text("type").unwrap_or("").trim().to_owned();
    let value = node.child_text("value").unwrap_or("").to_owned();
    let left = node.child("leftChild").map(parse_formula);
    let right = node.child("rightChild").map(parse_formula);

    match element_type.as_str() {
        "NUMBER" => Expr::Number(value),
        "STRING" => Expr::String(value),
        "USER_VARIABLE" => Expr::Variable(value),
        "USER_DEFINED_BRICK_INPUT" => Expr::UserDefinedInput(value),
        "USER_LIST" => Expr::List(value),
        "SENSOR" => Expr::Sensor(value),
        "COLLISION_FORMULA" => Expr::Collision(value),
        "BRACKET" => right.unwrap_or_else(|| unsupported(&element_type, &value)),
        "OPERATOR" => match Operator::from_name(&value) {
            Some(operator) => match (left, right) {
                (Some(left), Some(right)) => Expr::Binary {
                    operator,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                (None, Some(expression)) => Expr::Unary {
                    operator,
                    expression: Box::new(expression),
                },
                _ => unsupported(&element_type, &value),
            },
            None => unsupported(&element_type, &value),
        },
        "FUNCTION" => {
            let mut arguments = Vec::new();
            arguments.extend(left);
            arguments.extend(right);
            if let Some(additional) = node.child("additionalChildren") {
                arguments.extend(additional.children.iter().map(parse_formula));
            }
            match Function::from_name(&value) {
                Some(function) if function.arity() == Some(arguments.len()) => Expr::Function {
                    function,
                    arguments,
                },
                _ => unsupported(&element_type, &value),
            }
        }
        _ => unsupported(&element_type, &value),
    }
}

fn unsupported(element_type: &str, value: &str) -> Expr {
    Expr::Unsupported {
        element_type: element_type.to_owned(),
        value: value.to_owned(),
    }
}

fn parse_binding(
    node: &XmlNode,
    ancestors: &[&XmlNode],
    global_definitions: &HashSet<usize>,
) -> Result<VariableBinding, ProjectError> {
    let reference = node.attribute("reference");
    let definition = match reference {
        Some(reference) => resolve_reference(node, ancestors, reference)
            .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?,
        None => node,
    };
    let display_reference = reference.unwrap_or("<definição inline>");
    let name = definition
        .descendant("name")
        .map(|node| node.text.clone())
        .filter(|name| !name.is_empty())
        .or_else(|| {
            if definition.text.is_empty() {
                None
            } else {
                Some(definition.text.clone())
            }
        })
        .ok_or_else(|| ProjectError::MissingVariableName(display_reference.to_owned()))?;
    Ok(VariableBinding {
        name,
        scope: if global_definitions.contains(&node_id(definition)) {
            VariableScope::Global
        } else {
            VariableScope::Sprite
        },
    })
}

#[derive(Default)]
struct GlobalDefinitions {
    variables: HashSet<usize>,
    lists: HashSet<usize>,
    dictionaries: HashSet<usize>,
}

impl GlobalDefinitions {
    fn collect(root: &XmlNode) -> Result<Self, ProjectError> {
        Ok(Self {
            variables: collect_global_list(root, "programVariableList")?,
            lists: collect_global_list(root, "programListOfLists")?,
            dictionaries: collect_global_list(root, "programDictionaryList")?,
        })
    }
}

fn collect_global_list(root: &XmlNode, name: &str) -> Result<HashSet<usize>, ProjectError> {
    let mut definitions = HashSet::new();
    let (list, ancestors) = if let Some(list) = root.child(name) {
        (list, vec![root, list])
    } else if let Some(container) = root.child("variables") {
        let Some(list) = container.child(name) else {
            return Ok(definitions);
        };
        (list, vec![root, container, list])
    } else {
        return Ok(definitions);
    };
    for reference_node in &list.children {
        let Some(reference) = reference_node.attribute("reference") else {
            continue;
        };
        let definition = resolve_reference(reference_node, &ancestors, reference)
            .ok_or_else(|| ProjectError::InvalidReference(reference.to_owned()))?;
        definitions.insert(node_id(definition));
    }
    Ok(definitions)
}

fn node_id(node: &XmlNode) -> usize {
    std::ptr::from_ref(node) as usize
}

fn find_node_path<'a>(node: &'a XmlNode, target: &XmlNode) -> Option<Vec<&'a XmlNode>> {
    fn visit<'a>(node: &'a XmlNode, target: &XmlNode, path: &mut Vec<&'a XmlNode>) -> bool {
        path.push(node);
        if std::ptr::eq(node, target) {
            return true;
        }
        for child in &node.children {
            if visit(child, target, path) {
                return true;
            }
        }
        path.pop();
        false
    }

    let mut path = Vec::new();
    if visit(node, target, &mut path) {
        Some(path)
    } else {
        None
    }
}

/// Resolve o subconjunto XPath produzido pelo XStream: `..`, nomes e índices 1-based.
fn resolve_reference<'a>(
    reference_node: &'a XmlNode,
    ancestors: &[&'a XmlNode],
    reference: &str,
) -> Option<&'a XmlNode> {
    let mut ancestors = ancestors.to_vec();
    let mut current = reference_node;
    for component in reference.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                current = ancestors.pop()?;
            }
            component => {
                let (name, index) = parse_path_component(component)?;
                current = current
                    .children
                    .iter()
                    .filter(|child| child.name == name)
                    .nth(index - 1)?;
            }
        }
    }
    Some(current)
}

fn parse_path_component(component: &str) -> Option<(&str, usize)> {
    if let Some(open) = component.find('[') {
        let close = component.find(']')?;
        let index = component[open + 1..close].parse().ok()?;
        Some((&component[..open], index))
    } else {
        Some((component, 1))
    }
}

#[derive(Debug)]
struct XmlNode {
    name: String,
    attributes: BTreeMap<String, String>,
    text: String,
    children: Vec<XmlNode>,
}

impl XmlNode {
    fn new(name: String, attributes: BTreeMap<String, String>) -> Self {
        Self {
            name,
            attributes,
            text: String::new(),
            children: Vec::new(),
        }
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    fn child(&self, name: &str) -> Option<&XmlNode> {
        self.children.iter().find(|child| child.name == name)
    }

    fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a XmlNode> {
        self.children.iter().filter(move |child| child.name == name)
    }

    fn child_text(&self, name: &str) -> Option<&str> {
        self.child(name).map(|child| child.text.as_str())
    }

    fn descendant(&self, name: &str) -> Option<&XmlNode> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.descendant(name))
    }
}

fn parse_document(xml: &str) -> Result<XmlNode, ProjectError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(event)) => {
                let node = XmlNode::new(
                    String::from_utf8_lossy(event.name().as_ref()).into_owned(),
                    parse_attributes(&event)?,
                );
                stack.push(node);
            }
            Ok(Event::Empty(event)) => {
                let node = XmlNode::new(
                    String::from_utf8_lossy(event.name().as_ref()).into_owned(),
                    parse_attributes(&event)?,
                );
                attach_node(node, &mut stack, &mut root)?;
            }
            Ok(Event::End(event)) => {
                let node = stack.pop().ok_or_else(|| {
                    ProjectError::Xml("fechamento sem abertura correspondente".into())
                })?;
                if node.name.as_bytes() != event.name().as_ref() {
                    return Err(ProjectError::Xml(format!(
                        "esperado </{}>, encontrado </{}>",
                        node.name,
                        String::from_utf8_lossy(event.name().as_ref())
                    )));
                }
                attach_node(node, &mut stack, &mut root)?;
            }
            Ok(Event::Text(event)) => {
                if let Some(current) = stack.last_mut() {
                    let text = event
                        .xml10_content()
                        .map_err(|error| ProjectError::Xml(error.to_string()))?;
                    current.text.push_str(&text);
                }
            }
            Ok(Event::GeneralRef(event)) => {
                if let Some(current) = stack.last_mut() {
                    if let Some(character) = event
                        .resolve_char_ref()
                        .map_err(|error| ProjectError::Xml(error.to_string()))?
                    {
                        current.text.push(character);
                    } else {
                        let reference = event
                            .decode()
                            .map_err(|error| ProjectError::Xml(error.to_string()))?;
                        let expanded = match reference.as_ref() {
                            "lt" => "<",
                            "gt" => ">",
                            "amp" => "&",
                            "apos" => "'",
                            "quot" => "\"",
                            other => {
                                return Err(ProjectError::Xml(format!(
                                    "entidade não suportada: &{other};"
                                )))
                            }
                        };
                        current.text.push_str(expanded);
                    }
                }
            }
            Ok(Event::CData(event)) => {
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(&String::from_utf8_lossy(&event));
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(ProjectError::Xml(error.to_string())),
        }
    }
    if !stack.is_empty() {
        return Err(ProjectError::Xml("elementos sem fechamento".into()));
    }
    root.ok_or_else(|| ProjectError::Xml("documento vazio".into()))
}

fn parse_attributes(
    event: &quick_xml::events::BytesStart<'_>,
) -> Result<BTreeMap<String, String>, ProjectError> {
    let mut attributes = BTreeMap::new();
    for attribute in event.attributes() {
        let attribute = attribute.map_err(|error| ProjectError::Xml(error.to_string()))?;
        attributes.insert(
            String::from_utf8_lossy(attribute.key.as_ref()).into_owned(),
            attribute
                .unescape_value()
                .map_err(|error| ProjectError::Xml(error.to_string()))?
                .into_owned(),
        );
    }
    Ok(attributes)
}

fn attach_node(
    node: XmlNode,
    stack: &mut [XmlNode],
    root: &mut Option<XmlNode>,
) -> Result<(), ProjectError> {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else if root.replace(node).is_some() {
        return Err(ProjectError::Xml("múltiplas raízes".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xpath_indexa_irmaos_a_partir_de_um() {
        let xml = "<program><scenes><scene><objectList><object name=\"a\"/><object name=\"b\"/></objectList></scene></scenes></program>";
        let root = parse_document(xml).unwrap();
        let scenes = root.child("scenes").unwrap();
        let scene = scenes.child("scene").unwrap();
        let objects = scene.child("objectList").unwrap();
        let second = objects.children_named("object").nth(1).unwrap();
        assert_eq!(second.attribute("name"), Some("b"));
    }

    #[test]
    fn objeto_moderno_por_referencia_herda_script_e_look() {
        let xml = r#"<program><header><programName>ref</programName><catrobatLanguageVersion>1.14</catrobatLanguageVersion><screenWidth>480</screenWidth><screenHeight>800</screenHeight></header><scenes><scene><name>Scene</name><objectList><object name="template"><lookList><look name="idle" fileName="idle.png"/></lookList><soundList><sound name="music" fileName="music.mp3"/></soundList><scriptList><script type="StartScript"><brickList><brick type="NoteBrick"/></brickList></script></scriptList></object><object reference="../object[1]"/></objectList></scene></scenes></program>"#;
        let project = parse_project(xml).unwrap();
        assert_eq!(project.sprite_count(), 2);
        let referenced = &project.scenes[0].sprites[1];
        assert_eq!(referenced.name, "template");
        assert_eq!(referenced.looks.len(), 1);
        assert_eq!(referenced.sounds.len(), 1);
        assert_eq!(referenced.sounds[0].file_name, "music.mp3");
        assert_eq!(referenced.scripts.len(), 1);
        assert_eq!(referenced.scripts[0].bricks.len(), 1);
    }

    #[test]
    fn brick_de_som_resolve_referencia_e_texto_preserva_alinhamento() {
        let xml = r#"<program><header><programName>sound</programName><catrobatLanguageVersion>1.14</catrobatLanguageVersion><screenWidth>480</screenWidth><screenHeight>800</screenHeight></header><scenes><scene><name>Scene</name><objectList><object name="actor"><soundList><sound name="music" fileName="music.mp3"/></soundList><scriptList><script type="StartScript"><brickList><brick type="PlaySoundAndWaitBrick"><sound reference="../../../../../soundList/sound"/></brick><brick type="ShowTextColorSizeAlignmentBrick"><alignmentSelection>0</alignmentSelection></brick><brick type="SceneStartBrick"><sceneToStart>1-1</sceneToStart></brick><brick type="SceneTransitionBrick"><sceneForTransition>pause</sceneForTransition></brick></brickList></script></scriptList></object></objectList></scene></scenes></program>"#;
        let project = parse_project(xml).unwrap();
        let bricks = &project.scenes[0].sprites[0].scripts[0].bricks;
        assert_eq!(bricks[0].sound_name.as_deref(), Some("music"));
        assert_eq!(bricks[1].text_alignment, 0);
        assert_eq!(bricks[2].scene_name.as_deref(), Some("1-1"));
        assert_eq!(bricks[3].kind, "SceneTransitionBrick");
        assert_eq!(bricks[3].scene_name.as_deref(), Some("pause"));
    }

    #[test]
    fn declaracoes_globais_por_referencia_e_locais_sao_coletadas() {
        let xml = r#"<program><header><programName>declarations</programName><catrobatLanguageVersion>1.14</catrobatLanguageVersion><screenWidth>480</screenWidth><screenHeight>800</screenHeight></header><programVariableList><userVariable reference="../../scenes/scene/objectList/object/scriptList/script/brickList/brick/userVariable"/></programVariableList><programListOfLists><userList reference="../../scenes/scene/objectList/object/scriptList/script/brickList/brick[2]/userList"/></programListOfLists><scenes><scene><name>Main</name><objectList><object name="actor"><userVariables><userVariable><name>localOnly</name></userVariable></userVariables><userLists><userList><name>localList</name></userList></userLists><scriptList><script type="StartScript"><brickList><brick type="NoteBrick"><userVariable>globalOnly</userVariable></brick><brick type="NoteBrick"><userList><name>globalList</name></userList></brick></brickList></script></scriptList></object></objectList></scene></scenes></program>"#;
        let project = parse_project(xml).unwrap();
        assert!(project.user_data.global_variables.contains("globalOnly"));
        assert!(project.user_data.global_lists.contains("globalList"));
        assert_eq!(
            project.user_data.sprite_variables.get(&("Main".into(), "actor".into())),
            Some(&["localOnly".into()].into_iter().collect())
        );
        assert_eq!(
            project.user_data.sprite_lists.get(&("Main".into(), "actor".into())),
            Some(&["localList".into()].into_iter().collect())
        );
    }

    #[test]
    fn goto_e_pointto_resolvem_alvos_e_spinner_selection() {
        let xml = r#"<program><header><programName>motion targets</programName><catrobatLanguageVersion>1.14</catrobatLanguageVersion><screenWidth>480</screenWidth><screenHeight>800</screenHeight></header><scenes><scene><name>Scene</name><objectList><object name="target"/><object name="actor"><scriptList><script type="StartScript"><brickList><brick type="GoToBrick"><destinationSprite reference="../../../../../../object[1]"/><spinnerSelection>82</spinnerSelection></brick><brick type="PointToBrick"><pointedObject reference="../../../../../../object[1]"/></brick><brick type="GoToBrick"><spinnerSelection>80</spinnerSelection></brick><brick type="GoToBrick"><spinnerSelection>81</spinnerSelection></brick><brick type="SetRotationStyleBrick"><selection>2</selection></brick></brickList></script></scriptList></object></objectList></scene></scenes></program>"#;
        let project = parse_project(xml).unwrap();
        let bricks = &project.scenes[0].sprites[1].scripts[0].bricks;
        assert_eq!(bricks[0].motion_target.as_deref(), Some("target"));
        assert_eq!(bricks[0].spinner_selection, 82);
        assert_eq!(bricks[1].motion_target.as_deref(), Some("target"));
        assert_eq!(bricks[2].spinner_selection, 80);
        assert_eq!(bricks[3].spinner_selection, 81);
        assert_eq!(bricks[4].kind, "SetRotationStyleBrick");
        assert_eq!(bricks[4].spinner_selection, 2);
    }

    #[test]
    fn mascara_concava_em_u_gera_tres_retangulos_para_vhacd() {
        let mut image = image::RgbaImage::new(7, 7);
        for y in 0..7 {
            for x in 0..7 {
                if y >= 5 || x < 2 || x >= 5 {
                    image.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
                }
            }
        }
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let asset = collision_shapes_from_image(bytes.get_ref()).unwrap();
        assert!(asset.polygon.len() >= 3);
        let rectangles = asset.rectangles.unwrap();
        assert_eq!(rectangles.len(), 3, "{rectangles:#?}");
        assert!(rectangles.iter().all(|rectangle| rectangle.2 > 0.0 && rectangle.3 > 0.0));
    }

    #[test]
    fn texto_de_string_preserva_espacos_e_entidades() {
        let root = parse_document("<program><value> a &amp; b </value></program>").unwrap();
        assert_eq!(root.child_text("value"), Some(" a & b "));
    }

    #[test]
    fn user_defined_brick_preserva_dois_argumentos_e_metadados() {
        let xml = r#"<program><header><programName>custom</programName><catrobatLanguageVersion>1.14</catrobatLanguageVersion><screenWidth>480</screenWidth><screenHeight>800</screenHeight></header><scenes><scene><name>Scene</name><objectList><object name="actor"><scriptList><script type="StartScript"><brickList><brick type="UserDefinedBrick"><formulaList><formula input="first"><type>NUMBER</type><value>1</value></formula><formula input="second"><type>NUMBER</type><value>2</value></formula></formulaList><userDefinedBrickID>custom-id</userDefinedBrickID></brick></brickList></script><script type="UserDefinedScript"><brickList/><userDefinedBrickID>custom-id</userDefinedBrickID><userDefinedBrickInputs><userVariable><default><name>first</name></default></userVariable><userVariable><default><name>second</name></default></userVariable></userDefinedBrickInputs><screenRefresh>false</screenRefresh></script></scriptList></object></objectList></scene></scenes></program>"#;
        let project = parse_project(xml).unwrap();
        let scripts = &project.scenes[0].sprites[0].scripts;
        let arguments = &scripts[0].bricks[0].user_defined_arguments;
        assert_eq!(arguments.len(), 2);
        assert_eq!(arguments[0].0, "first");
        assert_eq!(arguments[1].0, "second");
        assert!(matches!(arguments[0].1.root(), Expr::Number(_)));
        assert!(matches!(arguments[1].1.root(), Expr::Number(_)));
        assert_eq!(scripts[1].user_defined_brick_id.as_deref(), Some("custom-id"));
        assert_eq!(scripts[1].user_defined_inputs, vec!["first", "second"]);
        assert!(!scripts[1].user_defined_screen_refresh);
    }

    #[test]
    fn project_defined_script_eh_compartilhado_por_todos_os_sprites() {
        let xml = r#"<program><header><programName>global</programName><catrobatLanguageVersion>1.14</catrobatLanguageVersion><screenWidth>480</screenWidth><screenHeight>800</screenHeight></header><scenes><scene><name>Scene</name><objectList><object name="one"><scriptList><script type="StartScript"><brickList><brick type="ProjectDefinedBrick"><userDefinedBrickID>global-id</userDefinedBrickID></brick></brickList></script></scriptList></object><object name="two"/></objectList></scene></scenes><projectDefinedScripts><script type="ProjectDefinedScript"><brickList><brick type="NoteBrick"/></brickList><userDefinedBrickID>global-id</userDefinedBrickID><ownerSpriteName>one</ownerSpriteName><screenRefresh>false</screenRefresh></script></projectDefinedScripts></program>"#;
        let project = parse_project(xml).unwrap();
        assert_eq!(project.scenes[0].sprites.len(), 2);
        for sprite in &project.scenes[0].sprites {
            let globals: Vec<_> = sprite.scripts.iter().filter(|script| {
                script.kind == "UserDefinedScript"
                    && script.user_defined_brick_id.as_deref() == Some("global-id")
            }).collect();
            assert_eq!(globals.len(), 1, "{}: {:?}", sprite.name, sprite.scripts);
            assert_eq!(globals[0].bricks.len(), 1);
            assert!(!globals[0].user_defined_screen_refresh);
        }
        assert_eq!(project.scenes[0].sprites[0].scripts[0].bricks[0].kind, "UserDefinedBrick");
    }
}
