//! Vegas Shaders' colour tables (UNOFFICIAL port of its LUT effect; docs/design/vegas-
//! shaders.md): a picture or `.cube` file that says what each colour turns into, one by day, one
//! by night and one indoors, laid on the finished picture by vegas_finish.wesl. The switch and the
//! strength are in the Vegas Shaders menu; which files, too (`DayLUT`, `NightLUT` and
//! `InteriorLUT` in the settings file). They are looked for in `VegasShaders\LUTs` in NVForever's
//! folder, and where Vegas Shaders keeps them, in the game's `Data\Textures` or a mod's.
//!
//! A picture is a strip of squares side by side, blue rising from square to square, red across and
//! green down in each: as wide as its height times itself.
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use nvf_assets::vegas_values::P;
use std::path::PathBuf;

/// The tables as 3D pictures: by day, by night, indoors. One that is missing changes nothing.
#[derive(Resource, ExtractResource, Clone, Default)]
#[extract_app(bevy::render::RenderApp)]
pub struct VegasLuts(pub [Handle<Image>; 3]);

/// The names the tables were made from, and whether each was found, for the menu.
#[derive(Resource, Default)]
pub struct LutsMade {
    names: Option<[String; 3]>,
    pub found: [bool; 3],
}

/// The table's own name in Vegas Shaders for one that changes nothing.
pub const NEUTRAL: &str = "neutral_lut.png";

/// A table: its side, and its colours, red fastest and blue slowest.
#[derive(Debug, PartialEq)]
struct Table(usize, Vec<[f32; 3]>);

impl Table {
    fn neutral(n: usize) -> Self {
        let at = |i: usize| i as f32 / (n - 1) as f32;
        Self(n, (0..n * n * n).map(|i| [at(i % n), at(i / n % n), at(i / n / n)]).collect())
    }

    /// An Adobe `.cube` file with a 3D table.
    fn cube(text: &str) -> Option<Self> {
        let (mut n, mut out) = (0, Vec::new());
        for line in text.lines().map(str::trim) {
            if let Some(size) = line.strip_prefix("LUT_3D_SIZE") {
                n = size.trim().parse().ok()?;
            } else if line.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') {
                let mut v = line.split_whitespace().map(|v| v.parse::<f32>());
                out.push([v.next()?.ok()?, v.next()?.ok()?, v.next()?.ok()?]);
            }
        }
        ((2..=128).contains(&n) && out.len() == n * n * n).then_some(Self(n, out))
    }

    /// A strip of squares, its pixels' rows from the top.
    fn strip(width: usize, height: usize, pixels: &[u8]) -> Option<Self> {
        let n = height;
        if !(2..=128).contains(&n) || width != n * n || pixels.len() < width * height * 4 {
            return None;
        }
        let at = |i: usize| {
            let (r, g, b) = (i % n, i / n % n, i / n / n);
            let p = (g * width + b * n + r) * 4;
            [0, 1, 2].map(|c| f32::from(pixels[p + c]) / 255.0)
        };
        Some(Self(n, (0..n * n * n).map(at).collect()))
    }

    fn read(name: &str, bytes: &[u8]) -> Option<Self> {
        let ext = name.rsplit('.').next()?.to_ascii_lowercase();
        if ext == "cube" {
            return Self::cube(&String::from_utf8_lossy(bytes));
        }
        let img = Image::from_buffer(bytes, ImageType::Extension(&ext), CompressedImageFormats::NONE, false, ImageSampler::Default, RenderAssetUsages::MAIN_WORLD).ok()?;
        let img = if matches!(img.texture_descriptor.format, TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb) { img } else { img.convert(TextureFormat::Rgba8UnormSrgb)? };
        Self::strip(img.width() as usize, img.height() as usize, img.data.as_deref()?)
    }

    fn image(&self) -> Image {
        let side = self.0 as u32;
        let texels = self.1.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]).flat_map(|v| half::f16::from_f32(v).to_le_bytes()).collect();
        let size = Extent3d { width: side, height: side, depth_or_array_layers: side };
        Image::new(size, TextureDimension::D3, texels, TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD)
    }
}

/// The file called `name`, from NVForever's folder, the game's Data or a mod.
fn find(home: Option<&PathBuf>, name: &str) -> Option<Vec<u8>> {
    // A name alone: nothing outside the folders.
    if name.is_empty() || name.contains("..") || name.contains(':') || name.starts_with(['/', '\\']) {
        return None;
    }
    let own = home.and_then(|h| std::fs::read(h.join("VegasShaders").join("LUTs").join(name.replace('\\', "/"))).ok());
    own.or_else(|| ["VegasShaders", "NewVegasReloaded"].iter().find_map(|folder| fnv_game::mod_files::read_loose(&format!("Textures\\{folder}\\LUTs\\{name}"))))
}

fn follow(mut commands: Commands, settings: Option<Res<crate::vegas_settings::VegasSettings>>, mut made: ResMut<LutsMade>, luts: Option<Res<VegasLuts>>, mut images: ResMut<Assets<Image>>) {
    let Some(settings) = settings else { return };
    let used = P::LutOn.on();
    if luts.is_some() && (!used || made.names.as_ref() == Some(&settings.luts)) {
        return;
    }
    if !used {
        // Tables that change nothing, for the pass to have something to read.
        commands.insert_resource(VegasLuts([0, 1, 2].map(|_| images.add(Table::neutral(2).image()))));
        return;
    }
    let home = settings.path.as_deref().and_then(|p| p.parent()).map(PathBuf::from);
    let mut found = [false; 3];
    let handles = [0, 1, 2].map(|i| {
        let name = &settings.luts[i];
        let table = find(home.as_ref(), name).and_then(|b| Table::read(name, &b));
        found[i] = table.is_some() || name.is_empty() || name.eq_ignore_ascii_case(NEUTRAL);
        if !found[i] {
            warn!("Vegas Shaders: colour table {name} not found, or not one this reads (a .cube file, or a strip of squares)");
        }
        images.add(table.unwrap_or_else(|| Table::neutral(2)).image())
    });
    commands.insert_resource(VegasLuts(handles));
    (made.names, made.found) = (Some(settings.luts.clone()), found);
}

pub struct VegasLutPlugin;

impl Plugin for VegasLutPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LutsMade>().add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<VegasLuts>::default()).add_systems(Update, follow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cube_file_and_a_strip_give_the_same_table() {
        let n = 3;
        let neutral = Table::neutral(n);
        let text = format!("TITLE \"x\"\nLUT_3D_SIZE {n}\nDOMAIN_MIN 0 0 0\n{}", neutral.1.iter().map(|c| format!("{} {} {}\n", c[0], c[1], c[2])).collect::<String>());
        assert_eq!(Table::cube(&text), Some(Table::neutral(n)));
        let mut pixels = vec![255u8; n * n * n * 4];
        for (i, c) in neutral.1.iter().enumerate() {
            let (r, g, b) = (i % n, i / n % n, i / n / n);
            (0..3).for_each(|k| pixels[(g * n * n + b * n + r) * 4 + k] = (c[k] * 255.0) as u8);
        }
        let strip = Table::strip(n * n, n, &pixels).unwrap();
        assert!(strip.1.iter().zip(&neutral.1).all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 0.005)));
        assert!(Table::strip(8, 3, &pixels).is_none() && Table::cube("LUT_3D_SIZE 2\n0 0 0").is_none());
        assert!(find(None, "../../secret.png").is_none());
    }
}
