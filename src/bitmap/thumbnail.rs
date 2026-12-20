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

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
#[cfg(test)]
use bevy::render::RenderPlugin;
use bevy_egui::{egui, EguiPlugin, EguiUserTextures};
use image::{DynamicImage, Rgb, RgbImage};

use crate::constants::THUMBNAIL_SIZE;

use super::handle::BitmapHandle;

// PLUGIN

pub struct ThumbnailPlugin;

impl Plugin for ThumbnailPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(test)]
        {
            if !app.is_plugin_added::<AssetPlugin>() {
                app.add_plugins(AssetPlugin::default());
            }
            if !app.is_plugin_added::<ImagePlugin>() {
                app.add_plugins(ImagePlugin::default());
            }
            if !app.is_plugin_added::<RenderPlugin>() {
                app.add_plugins(RenderPlugin::default());
            }
        }

        if !app.is_plugin_added::<EguiPlugin>() {
            // Do not configure Egui plugin here, do it in main if necessary.
            app.add_plugins(EguiPlugin::default());
        }

        app.init_resource::<Thumbnails>();
    }
}

// RESOURCES

#[derive(Clone, Debug, Reflect, Resource)]
#[reflect(Clone, Resource)]
pub struct Thumbnails {
    default_thumbnail: Handle<Image>,
    #[reflect(ignore)]
    default_thumbnail_id: egui::TextureId,
}

impl Thumbnails {
    pub fn get(&self, bitmap_handle: &BitmapHandle) -> egui::TextureId {
        // TODO: Return the thumbnail if it's processed.
        //
        //       Otherwise return default thumbnail id and start processing
        //       async.
        //
        //       Create a system that tracks async tasks and update the resource.
        //
        //       Implement this after upgrading bevy_egui (egui).
        self.default_thumbnail_id
    }

    fn create_default_thumbnail() -> DynamicImage {
        // TODO: Load an image asset instead of a flat color.
        //
        //       Until then hardcoding color here is okay.
        let color: Rgb<u8> = Rgb([127, 127, 127]);
        let image: DynamicImage =
            RgbImage::from_pixel(THUMBNAIL_SIZE.x, THUMBNAIL_SIZE.y, color).into();
        image
    }
}

impl FromWorld for Thumbnails {
    fn from_world(world: &mut World) -> Self {
        let default_thumbnail = {
            let mut images = world.resource_mut::<Assets<Image>>();
            let is_srgb = false;
            let asset_usage = RenderAssetUsages::default();
            images.add(Image::from_dynamic(
                Self::create_default_thumbnail(),
                is_srgb,
                asset_usage,
            ))
        };
        let default_thumbnail_id = world
            .resource_mut::<EguiUserTextures>()
            .add_image(bevy_egui::EguiTextureHandle::Weak(default_thumbnail.id()));
        Self {
            default_thumbnail,
            default_thumbnail_id,
        }
    }
}
