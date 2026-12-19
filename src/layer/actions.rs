// Copyright © 2024-2026 Atamert Ölçgen.
// This file is part of Yer.
//
// Yer is free software: you can redistribute it and/or modify it under the
// terms of the GNU General Public License as published by the Free Software
// Foundation, either version 3 of the License, or (at your option) any later
// version.
//
// Yer is distributed in the hope that it will be useful, but WITHOUT ANY
// WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS
// FOR A PARTICULAR PURPOSE.  See the GNU General Public License for more
// details.
//
// You should have received a copy of the GNU General Public License along
// with Yer.  If not, see <https://www.gnu.org/licenses/>.

use bevy::prelude::*;

use crate::bitmap::BitmapHandle;
use crate::id::LayerId;
use crate::math::{ApproxEq, Transform2D};
use crate::undo::{Action, ReflectAction};

use super::components::{HeightMap, Layer, LayerBundle, LayerOrder, LAYER_SPACING};
use super::mask::{MaskBundle, MaskOrder, MASK_SPACING};
use super::BitmapRepeatMode;

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct CreateLayerAction {
    layer_bundle: LayerBundle,
    masks: Vec<MaskBundle>,
    parent_id: Option<LayerId>,
}

impl CreateLayerAction {
    pub fn new(layer_bundle: LayerBundle, parent_id: Option<LayerId>) -> Self {
        Self {
            layer_bundle,
            masks: vec![],
            parent_id,
        }
    }
}

impl Action for CreateLayerAction {
    fn apply(&self, world: &mut World) {
        let layer_order: LayerOrder = {
            let bottom_layer_order = self
                .parent_id
                .map(|parent_id| {
                    world
                        .query::<(&Layer, &LayerOrder)>()
                        .iter(world)
                        .find(|(layer, _)| layer.id() == parent_id)
                        .map(|(_, layer_order)| layer_order.0)
                        .unwrap()
                })
                .unwrap_or(0);
            // In case bottom layer is the topmost layer (no other layer
            // above it), we end up with the order of bottom_layer_order +
            // LAYER_SPACING for the new layer, just like Self::OnTop.
            let top_layer_order = world
                .query::<&LayerOrder>()
                .iter(world)
                .sort::<&LayerOrder>()
                .filter(|layer_order| layer_order.0 > bottom_layer_order)
                .next()
                .map_or(bottom_layer_order + 2 * LAYER_SPACING, |layer_order| {
                    layer_order.0
                });
            LayerOrder((bottom_layer_order + top_layer_order) / 2)
        };
        world.spawn((
            self.layer_bundle.clone(),
            layer_order,
            Children::spawn(SpawnIter(self.masks.clone().into_iter().enumerate().map(
                |(idx, mask_bundle)| (mask_bundle, MaskOrder::new(idx as u32 * MASK_SPACING)),
            ))),
        ));
    }

    fn revert(&self, world: &mut World) {
        DeleteLayerAction {
            layer_bundle: self.layer_bundle.clone(),
            masks: self.masks.clone(),
            parent_id: self.parent_id,
        }
        .apply(world)
    }
}

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct DeleteLayerAction {
    layer_bundle: LayerBundle,
    masks: Vec<MaskBundle>,
    parent_id: Option<LayerId>,
}

impl DeleteLayerAction {
    pub fn new(
        layer_bundle: LayerBundle,
        masks: Vec<MaskBundle>,
        parent_id: Option<LayerId>,
    ) -> Self {
        Self {
            layer_bundle,
            masks,
            parent_id,
        }
    }
}

impl Action for DeleteLayerAction {
    fn apply(&self, world: &mut World) {
        let layer_id = self.layer_bundle.layer.id();
        match world
            .query::<(Entity, &Layer)>()
            .iter(world)
            .find(|(_, layer)| layer.id() == layer_id)
        {
            Some((entity, _)) => {
                world.despawn(entity);
            }
            None => warn!(
                "Trying to delete non-existent layer with id '{}'",
                layer_id.simple()
            ),
        }
    }

    fn revert(&self, world: &mut World) {
        CreateLayerAction {
            layer_bundle: self.layer_bundle.clone(),
            masks: self.masks.clone(),
            parent_id: self.parent_id,
        }
        .apply(world);
    }
}

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct HeightMapBitmapChangeBitmapAction {
    layer_id: LayerId,
    old_bitmap_handle: BitmapHandle,
    new_bitmap_handle: BitmapHandle,
}

impl HeightMapBitmapChangeBitmapAction {
    pub fn new(
        layer_id: LayerId,
        old_bitmap_handle: BitmapHandle,
        new_bitmap_handle: BitmapHandle,
    ) -> Self {
        Self {
            layer_id,
            old_bitmap_handle,
            new_bitmap_handle,
        }
    }
}

impl Action for HeightMapBitmapChangeBitmapAction {
    fn apply(&self, world: &mut World) {
        world
            .query::<(&Layer, &mut HeightMap)>()
            .iter_mut(world)
            .find(|(layer, _)| layer.id() == self.layer_id)
            .map(|(_, mut height_map)| match height_map.as_mut() {
                HeightMap::Bitmap { bitmap_handle, .. } => {
                    *bitmap_handle = self.new_bitmap_handle.clone();
                }
                HeightMap::Constant(..) => unreachable!(),
            })
            .expect(&format!("Layer with id {} not found.", self.layer_id));
    }

    fn revert(&self, world: &mut World) {
        HeightMapBitmapChangeBitmapAction {
            layer_id: self.layer_id,
            old_bitmap_handle: self.new_bitmap_handle.clone(),
            new_bitmap_handle: self.old_bitmap_handle.clone(),
        }
        .apply(world);
    }
}

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct HeightMapBitmapUpdateFadeAmountAction {
    layer_id: LayerId,
    old_fade_amount: f32,
    new_fade_amount: f32,
}

impl HeightMapBitmapUpdateFadeAmountAction {
    pub fn new(layer_id: LayerId, old_fade_amount: f32, new_fade_amount: f32) -> Self {
        Self {
            layer_id,
            old_fade_amount,
            new_fade_amount,
        }
    }
}

impl Action for HeightMapBitmapUpdateFadeAmountAction {
    fn apply(&self, world: &mut World) {
        world
            .query::<(&Layer, &mut HeightMap)>()
            .iter_mut(world)
            .find(|(layer, _)| layer.id() == self.layer_id)
            .map(|(_, mut height_map)| match height_map.as_mut() {
                HeightMap::Bitmap { fade_amount, .. } => {
                    *fade_amount = self.new_fade_amount;
                }
                HeightMap::Constant(..) => unreachable!(),
            })
            .expect(&format!("Layer with id {} not found.", self.layer_id));
    }

    fn revert(&self, world: &mut World) {
        let reverse_action = Self {
            layer_id: self.layer_id,
            old_fade_amount: self.new_fade_amount,
            new_fade_amount: self.old_fade_amount,
        };
        reverse_action.apply(world);
    }
}

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct HeightMapBitmapUpdateRepeatMode {
    layer_id: LayerId,
    old_repeat_mode: BitmapRepeatMode,
    new_repeat_mode: BitmapRepeatMode,
}

impl HeightMapBitmapUpdateRepeatMode {
    pub fn new(
        layer_id: LayerId,
        old_repeat_mode: BitmapRepeatMode,
        new_repeat_mode: BitmapRepeatMode,
    ) -> Self {
        Self {
            layer_id,
            old_repeat_mode,
            new_repeat_mode,
        }
    }
}

impl Action for HeightMapBitmapUpdateRepeatMode {
    fn apply(&self, world: &mut World) {
        world
            .query::<(&Layer, &mut HeightMap)>()
            .iter_mut(world)
            .find(|(layer, _)| layer.id() == self.layer_id)
            .map(|(_, mut height_map)| match height_map.as_mut() {
                HeightMap::Bitmap { repeat_mode, .. } => {
                    *repeat_mode = self.new_repeat_mode;
                }
                HeightMap::Constant(..) => unreachable!(),
            })
            .expect(&format!("Layer with id {} not found.", self.layer_id));
    }

    fn revert(&self, world: &mut World) {
        let reverse_action = Self {
            layer_id: self.layer_id,
            old_repeat_mode: self.new_repeat_mode,
            new_repeat_mode: self.old_repeat_mode,
        };
        reverse_action.apply(world);
    }
}

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct HeightMapBitmapUpdateTransformAction {
    layer_id: LayerId,
    old_transform: Transform2D,
    new_transform: Transform2D,
}

impl HeightMapBitmapUpdateTransformAction {
    pub fn new(layer_id: LayerId, old_transform: Transform2D, new_transform: Transform2D) -> Self {
        Self {
            layer_id,
            old_transform,
            new_transform,
        }
    }
}

impl Action for HeightMapBitmapUpdateTransformAction {
    fn apply(&self, world: &mut World) {
        world
            .query::<(&Layer, &mut HeightMap)>()
            .iter_mut(world)
            .find(|(layer, _)| layer.id() == self.layer_id)
            .map(|(_, mut height_map)| match height_map.as_mut() {
                HeightMap::Bitmap { transform, .. } => {
                    *transform = self.new_transform.clone();
                }
                HeightMap::Constant(..) => unreachable!(),
            })
            .expect(&format!("Layer with id {} not found.", self.layer_id));
    }

    fn revert(&self, world: &mut World) {
        let reverse_action = Self {
            layer_id: self.layer_id,
            old_transform: self.new_transform.clone(),
            new_transform: self.old_transform.clone(),
        };
        reverse_action.apply(world);
    }
}

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct HeightMapConstantUpdateHeightAction {
    layer_id: LayerId,
    old_height: f32,
    new_height: f32,
}

impl HeightMapConstantUpdateHeightAction {
    pub fn new(layer_id: LayerId, old_height: f32, new_height: f32) -> Self {
        Self {
            layer_id,
            old_height,
            new_height,
        }
    }
}

impl Action for HeightMapConstantUpdateHeightAction {
    fn apply(&self, world: &mut World) {
        world
            .query::<(&Layer, &mut HeightMap)>()
            .iter_mut(world)
            .find(|(layer, _)| layer.id() == self.layer_id)
            .map(|(_, mut height_map)| match *height_map {
                HeightMap::Bitmap { .. } => unreachable!(),
                HeightMap::Constant(ref mut height) => {
                    debug_assert!(height.approx_eq(
                        self.old_height,
                        Some(0.001) // 0.1%
                    ));
                    *height = self.new_height;
                }
            })
            .expect(&format!("Layer with id {} not found.", self.layer_id));
    }

    fn revert(&self, world: &mut World) {
        let reverse_action = Self {
            layer_id: self.layer_id,
            old_height: self.new_height,
            new_height: self.old_height,
        };
        reverse_action.apply(world);
    }
}

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct RenameLayerAction {
    layer_id: LayerId,
    old_name: String,
    new_name: String,
}

impl RenameLayerAction {
    pub fn new<A, B>(layer_id: LayerId, old_name: A, new_name: B) -> Self
    where
        A: Into<String>,
        B: Into<String>,
    {
        Self {
            layer_id,
            old_name: old_name.into(),
            new_name: new_name.into(),
        }
    }

    fn rename(&self, world: &mut World, reversed: bool) {
        let (new_name, old_name) = if reversed {
            (&self.old_name, &self.new_name)
        } else {
            (&self.new_name, &self.old_name)
        };
        world
            .query::<&mut Layer>()
            .iter_mut(world)
            .find(|layer| layer.id() == self.layer_id)
            .map(|mut layer| {
                debug_assert!(layer.name == *old_name);
                layer.name = new_name.to_string();
            })
            .expect(&format!("Layer with id {} not found.", self.layer_id));
    }
}

impl Action for RenameLayerAction {
    fn apply(&self, world: &mut World) {
        let reversed = false;
        self.rename(world, reversed);
    }

    fn revert(&self, world: &mut World) {
        let reversed = true;
        self.rename(world, reversed);
    }
}

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct SwitchLayerPositionsAction(pub LayerId, pub LayerId);

impl Action for SwitchLayerPositionsAction {
    fn apply(&self, world: &mut World) {
        // TODO: Ensure the layers are adjacent.
        let (entity_a, order_a) = world
            .query::<(Entity, &Layer, &LayerOrder)>()
            .iter(world)
            .find(|(_, l, _)| l.id() == self.0)
            .map(|(e, _, o)| (e, o.0))
            .expect(format!("Unknown layer id: {}", self.0).as_str());
        let (entity_b, order_b) = world
            .query::<(Entity, &Layer, &LayerOrder)>()
            .iter(world)
            .find(|(_, l, _)| l.id() == self.1)
            .map(|(e, _, o)| (e, o.0))
            .expect(format!("Unknown layer id: {}", self.1).as_str());
        // Set the values in reverse order:
        world
            .entity_mut(entity_a)
            .get_mut::<LayerOrder>()
            .unwrap()
            .0 = order_b;
        world
            .entity_mut(entity_b)
            .get_mut::<LayerOrder>()
            .unwrap()
            .0 = order_a;
    }

    fn revert(&self, world: &mut World) {
        // Reverse of this action is just the same as applying.
        self.apply(world);
    }
}

#[derive(Debug, Reflect)]
#[reflect(Action)]
pub struct UpdateLayerAction {
    layer_id: LayerId,
    old_enable_baking: bool,
    new_enable_baking: bool,
    old_enable_preview: bool,
    new_enable_preview: bool,
}

impl UpdateLayerAction {
    pub fn toggle_enable_baking(layer: &Layer) -> Self {
        Self {
            layer_id: layer.id(),
            old_enable_baking: layer.enable_baking,
            new_enable_baking: !layer.enable_baking,
            old_enable_preview: layer.enable_preview,
            new_enable_preview: layer.enable_preview,
        }
    }

    pub fn toggle_enable_preview(layer: &Layer) -> Self {
        Self {
            layer_id: layer.id(),
            old_enable_baking: layer.enable_baking,
            new_enable_baking: layer.enable_baking,
            old_enable_preview: layer.enable_preview,
            new_enable_preview: !layer.enable_preview,
        }
    }
}

impl Action for UpdateLayerAction {
    fn apply(&self, world: &mut World) {
        world
            .query::<&mut Layer>()
            .iter_mut(world)
            .find(|layer| layer.id() == self.layer_id)
            .map(|mut layer| {
                layer.enable_baking = self.new_enable_baking;
                layer.enable_preview = self.new_enable_preview;
            })
            .expect(&format!("Layer with id {} not found.", self.layer_id));
    }

    fn revert(&self, world: &mut World) {
        let reverse_action = Self {
            layer_id: self.layer_id,
            old_enable_baking: self.new_enable_baking,
            new_enable_baking: self.old_enable_baking,
            old_enable_preview: self.new_enable_preview,
            new_enable_preview: self.old_enable_preview,
        };
        reverse_action.apply(world);
    }
}

#[cfg(test)]
mod tests {
    use super::super::LayerPlugin;
    use super::*;
    use crate::undo;

    use uuid::uuid;

    macro_rules! assert_layer_count {
        ($app:expr, $expected:expr) => {
            assert_eq!(
                $app.world_mut()
                    .query::<&Layer>()
                    .iter($app.world())
                    .count(),
                $expected
            )
        };
    }

    #[test]
    fn add_new_layer_on_top() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, LayerPlugin));
        app.finish();
        app.cleanup();
        app.update();

        assert_layer_count!(app, 0);
        app.world_mut()
            .commands()
            .queue(undo::PushAction::from(CreateLayerAction::new(
                LayerBundle::new_constant(),
                None,
            )));
        app.update();
        assert_layer_count!(app, 1);
    }

    #[test]
    fn add_new_layer_in_between() {
        const FIRST_LAYER_ORDER: u32 = 3000;

        let a: LayerId = uuid!("0192bf46-8e52-7dc5-b6f5-05bc9ae3aaa3").into();
        let b: LayerId = uuid!("0192bf47-0c63-79a3-983c-92445e2b56a9").into();

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, LayerPlugin));
        app.finish();
        app.cleanup();
        app.update();

        app.world_mut().commands().spawn_batch([
            (Layer::new(a), LayerOrder(FIRST_LAYER_ORDER)),
            (Layer::new(b), LayerOrder(FIRST_LAYER_ORDER + LAYER_SPACING)),
        ]);
        app.update();
        assert_layer_count!(app, 2);

        let initial_ids: Vec<LayerId> = app
            .world_mut()
            .query::<(&Layer, &LayerOrder)>()
            .iter(app.world())
            .sort::<&LayerOrder>()
            .map(|(layer, _)| layer.id())
            .collect();
        app.world_mut()
            .commands()
            .queue(undo::PushAction::from(CreateLayerAction::new(
                LayerBundle::new_constant(),
                Some(initial_ids[0]),
            )));
        app.update();
        assert_layer_count!(app, 3);

        let new_ids: Vec<LayerId> = app
            .world_mut()
            .query::<(&Layer, &LayerOrder)>()
            .iter(app.world())
            .sort::<&LayerOrder>()
            .map(|(layer, _)| layer.id())
            .collect();
        assert_eq!(new_ids[0], initial_ids[0]);
        assert_eq!(new_ids[2], initial_ids[1]);
    }

    #[test]
    fn switch_layer_positions_is_an_involution() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, LayerPlugin));
        app.finish();
        app.cleanup();
        app.update();

        app.world_mut()
            .commands()
            .queue(undo::PushAction::from(CreateLayerAction::new(
                LayerBundle::new_constant(),
                None,
            )));
        app.world_mut()
            .commands()
            .queue(undo::PushAction::from(CreateLayerAction::new(
                LayerBundle::new_constant(),
                None,
            )));
        app.update();
        let layer_id_ordered: Vec<LayerId> = {
            let world = app.world_mut();
            let layer_id_ordered = world
                .query::<(&Layer, &LayerOrder)>()
                .iter(world)
                .sort::<&LayerOrder>()
                .map(|(l, _)| l.id())
                .collect::<Vec<_>>();
            assert_eq!(layer_id_ordered.len(), 2);
            layer_id_ordered
        };
        {
            app.world_mut()
                .commands()
                .queue(undo::PushAction::from(SwitchLayerPositionsAction(
                    layer_id_ordered[0],
                    layer_id_ordered[1],
                )));
            app.update();
        }
        {
            let world = app.world_mut();
            let layer_id_ordered_reversed = world
                .query::<(&Layer, &LayerOrder)>()
                .iter(world)
                .sort::<&LayerOrder>()
                .map(|(l, _)| l.id())
                .collect::<Vec<_>>();
            assert_eq!(layer_id_ordered_reversed.len(), 2);
            assert_eq!(layer_id_ordered_reversed[0], layer_id_ordered[1]);
            assert_eq!(layer_id_ordered_reversed[1], layer_id_ordered[0]);
        };
        {
            app.world_mut()
                .commands()
                .queue(undo::PushAction::from(SwitchLayerPositionsAction(
                    layer_id_ordered[1],
                    layer_id_ordered[0],
                )));
            app.update();
        }
        {
            let world = app.world_mut();
            let layer_id_ordered_reversed_again = world
                .query::<(&Layer, &LayerOrder)>()
                .iter(world)
                .sort::<&LayerOrder>()
                .map(|(l, _)| l.id())
                .collect::<Vec<_>>();
            assert_eq!(layer_id_ordered_reversed_again, layer_id_ordered);
        };
    }
}
