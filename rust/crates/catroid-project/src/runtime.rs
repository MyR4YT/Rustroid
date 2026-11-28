use std::ops::Deref;
use std::rc::Rc;

use crate::{Scene, Sprite};

#[derive(Debug, Clone)]
pub(crate) struct RuntimeScene {
    pub(crate) sprites: Vec<RuntimeSprite>,
    clone_counter: usize,
}

impl RuntimeScene {
    pub(crate) fn new(scene: Scene) -> Self {
        Self {
            sprites: scene
                .sprites
                .into_iter()
                .enumerate()
                .map(|(definition_index, sprite)| RuntimeSprite {
                    name: sprite.name.clone(),
                    definition: Rc::new(sprite),
                    definition_index,
                    is_clone: false,
                    active: true,
                })
                .collect(),
            clone_counter: 0,
        }
    }

    pub(crate) fn clone_instance(&mut self, source_index: usize) -> Option<(usize, String)> {
        let source = self.sprites.get(source_index)?.clone();
        if !source.active {
            return None;
        }
        self.clone_counter += 1;
        let name = format!("{}-c{}", source.name, self.clone_counter);
        let instance = RuntimeSprite {
            name: name.clone(),
            definition: Rc::clone(&source.definition),
            definition_index: source.definition_index,
            is_clone: true,
            active: true,
        };
        let instance_index = self.sprites.len();
        self.sprites.push(instance);
        Some((instance_index, name))
    }

    pub(crate) fn delete_instance(&mut self, instance_index: usize) -> bool {
        let Some(instance) = self.sprites.get_mut(instance_index) else {
            return false;
        };
        if !instance.is_clone || !instance.active {
            return false;
        }
        instance.active = false;
        true
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RuntimeSprite {
    pub(crate) name: String,
    definition: Rc<Sprite>,
    pub(crate) definition_index: usize,
    pub(crate) is_clone: bool,
    pub(crate) active: bool,
}

impl Deref for RuntimeSprite {
    type Target = Sprite;

    fn deref(&self) -> &Self::Target {
        &self.definition
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Script;

    #[test]
    fn clones_compartilham_a_definicao_e_tem_nomes_independentes() {
        let scene = Scene {
            name: "Scene".into(),
            sprites: vec![Sprite {
                name: "actor".into(),
                looks: Vec::new(),
                sounds: Vec::new(),
                scripts: vec![Script {
                    kind: "WhenClonedScript".into(),
                    commented_out: false,
                    bricks: Vec::new(),
                    condition: None,
                    broadcast_message: None,
                    bounce_target: None,
                    ..Script::default()
                }],
            }],
        };
        let mut scene = RuntimeScene::new(scene);
        let original_definition = Rc::clone(&scene.sprites[0].definition);
        let (clone_index, clone_name) = scene.clone_instance(0).unwrap();
        let (nested_index, nested_name) = scene.clone_instance(clone_index).unwrap();

        assert_eq!(clone_name, "actor-c1");
        assert_eq!(nested_name, "actor-c1-c2");
        assert!(Rc::ptr_eq(&original_definition, &scene.sprites[clone_index].definition));
        assert!(Rc::ptr_eq(&original_definition, &scene.sprites[nested_index].definition));
        assert!(scene.sprites[clone_index].is_clone);
        assert!(scene.sprites[nested_index].is_clone);
    }
}
