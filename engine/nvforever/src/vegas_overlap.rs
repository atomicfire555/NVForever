//! Vegas Shaders' effects in place of NVForever's own that do the same job
//! (docs/design/vegas-shaders.md) [fork only: not for upstream].
//!
//! While an effect of the **O** menu is on, NVForever's rows for the same job do not act
//! (`graphics::apply` draws from [`VegasOverlap::over`]; the visual preset by
//! `TonePresets::aside`, the flashlight in flashlight.rs, the ray-traced bounce light by
//! [`bounces_from_the_start`]) and are greyed with the reason ([`grey`], the table
//! `nvf_play::settings_layout::VEGAS_REPLACES`, which the launcher follows too). The rows' saved values
//! are never written, so what the player chose is back once the effect is off.
//!
//! The code mod [`MOD`] did part of this before the effects were in the engine. All of it is here
//! now, so its screen shaders are left out: drawn as well, each effect would be there twice.

use crate::graphics::Graphics;
use bevy::prelude::*;
use nvf_assets::vegas_values::P;

/// The code mod's id (`vegas/NVForever/CodeMods/vegas-shaders-nvf/codemod.toml`).
pub const MOD: &str = "vegas-shaders-nvf";

/// Whether the screen shaders of the code mod `id` are left out (once told in the log).
pub fn left_out(id: &str) -> bool {
    static TOLD: std::sync::Once = std::sync::Once::new();
    if id == MOD {
        TOLD.call_once(|| info!("Vegas Shaders: the code mod {MOD} is not needed in this build and does not draw; its effects are in the O menu"));
    }
    id == MOD
}

/// Which of NVForever's effects one of Vegas Shaders' replaces now.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VegasOverlap {
    pub rays: bool,
    pub sharpen: bool,
    /// Its bloom (vegas_tone.rs), ambient occlusion and bounce light (vegas_light.rs).
    pub bloom: bool,
    pub occlusion: bool,
    pub bounce: bool,
    /// Its tone mapping or its exposure: the eye adaptation would darken a sunny day and lift a
    /// night once more, which Vegas Shaders sets by itself.
    pub eye: bool,
    /// Its heat haze (vegas_finish.rs).
    pub heat: bool,
    /// Its light in the air (vegas_light.rs).
    pub shafts: bool,
    /// Its clouds (vegas_clouds.rs; `Graphics::volume`, `flat_shade`).
    pub clouds: bool,
    /// Its shade from the flat clouds (cloud_shadows.rs `calibration`).
    pub flat_shade: bool,
}

impl VegasOverlap {
    /// What is drawn when the player chose `g`.
    pub fn over(self, mut g: Graphics) -> Graphics {
        g.light_shafts &= !(self.rays || self.shafts);
        g.volumetric_light &= !self.shafts;
        g.volumetric_clouds &= !self.clouds;
        g.cloud_shadows = (g.cloud_shadows || self.flat_shade) && !self.clouds;
        g.sharpen &= !self.sharpen;
        g.bloom &= !self.bloom;
        g.glow &= !self.bloom;
        g.neon_glow &= !self.bloom;
        g.eye_adaptation &= !self.eye;
        g.ambient_occlusion &= !self.occlusion;
        g.ssgi &= !self.bounce;
        g.heat_haze &= !self.heat;
        // Vegas Shaders' fog tints the distance itself (vegas_screen.rs, its own row).
        g.desert_haze &= !g.vegas_fog;
        g.aerial_perspective &= !g.vegas_fog;
        g
    }
}

/// Whether the effect `name` of the table is on in the menu.
fn effect_on(name: &str) -> bool {
    match name {
        "Bloom" => P::BloomOn.on(),
        "Tonemapping" => P::MapOn.on(),
        "Exposure" => P::MeterOn.on(),
        "Sharpening" => P::SharpOn.on(),
        "GodRays" => P::RaysOn.on(),
        "VolumetricLight" => P::ShaftsOn.on(),
        "AmbientLight" => P::AmbientOn.on(),
        "AmbientOcclusion" => P::OccludeOn.on(),
        "BounceLight" => P::BounceOn.on(),
        "HeatHaze" => P::HeatOn.on(),
        "VolumetricClouds" => P::CloudOn.on(),
        "Flashlight" => P::TorchOn.on(),
        _ => false,
    }
}

/// Why the row `key` rests now.
pub fn replaced(w: &World, key: &str) -> Option<&'static str> {
    let row = |row: &str| match row {
        "physical-pbr" => nvf_assets::authored::physical_pbr(),
        "vegas-fog" => w.get_resource::<Graphics>().is_some_and(|g| g.vegas_fog),
        _ => false,
    };
    nvf_play::settings_layout::vegas_replaced(key, effect_on, row)
}

/// Greys the rows of the table while they rest. (A status is a plain function, so each key is
/// written out; the test holds the list to the table.) The ray-traced rows have a status already,
/// which asks [`replaced`] too (rt_settings.rs).
macro_rules! rows {
    ($($key:literal)*) => {
        pub fn grey(app: &mut App) {
            $(nvf_play::settings::set_disabled_status(app, $key, |w| replaced(w, $key));)*
        }
        #[cfg(test)]
        const GREYED: &[&str] = &[$($key),*];
    };
}
rows! {
    "bloom" "glow" "neon-glow" "eye-adaptation" "tonemap-preset" "sharpen" "light-shafts" "volumetric-light" "volumetric-light-strength"
    "ambient-occlusion" "ssgi" "heat-haze" "volumetric-clouds" "cloud-height" "cloud-shadows" "desert-haze" "aerial-perspective"
    "flashlight-shadows" "flashlight-type" "flashlight-colour" "flashlight-red" "flashlight-green" "flashlight-blue"
    "flashlight-range" "flashlight-brightness" "flashlight-beam-width" "flashlight-beam-softness"
}

/// Whether a settings file (`VegasShaders.toml`) has a bounce light of Vegas Shaders' on. The
/// ray-traced one is chosen at the start, before the menu's values are read: it is left off then,
/// and where it runs already the menu's adds nothing indoors (vegas_light.rs `round_about`).
pub fn bounces_from_the_start(toml: &str) -> bool {
    nvf_play::settings_layout::vegas_effects_on(toml).iter().any(|e| e == "AmbientLight" || e == "BounceLight")
}

/// Follow the menu. Written only when the answer changes.
pub fn follow(mut overlap: ResMut<VegasOverlap>, graphics: Option<ResMut<Graphics>>) {
    let light = crate::vegas_light::wanted();
    let next = VegasOverlap {
        rays: P::RaysOn.on(),
        sharpen: P::SharpOn.on(),
        bloom: crate::vegas_tone::blooms() && crate::vegas_tone::wanted(),
        occlusion: (P::AmbientOn.on() || P::OccludeOn.on()) && light,
        bounce: (P::AmbientOn.on() || P::BounceOn.on()) && light,
        eye: (P::MapOn.on() || P::MeterOn.on()) && nvf_assets::authored::physical_pbr(),
        heat: P::HeatOn.on(),
        shafts: P::ShaftsOn.on() && light,
        clouds: crate::vegas_clouds::wanted(),
        flat_shade: P::FlatShadeOn.on(),
    };
    if *overlap != next {
        info!("Vegas Shaders: of NVForever's own set aside now: {next:?}");
        *overlap = next;
        // Those that draw by the rows themselves look again.
        if let Some(mut g) = graphics {
            g.set_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_choice_is_drawn_over_never_changed() {
        let mut g = Graphics::preset(crate::graphics::Preset::Vanilla);
        (g.light_shafts, g.sharpen, g.glow, g.neon_glow, g.eye_adaptation) = (true, true, true, true, true);
        assert_eq!(VegasOverlap::default().over(g), g);
        let drawn = VegasOverlap { rays: true, sharpen: true, bloom: true, eye: true, ..Default::default() }.over(g);
        assert!(!drawn.light_shafts && !drawn.sharpen && !drawn.glow && !drawn.neon_glow && !drawn.eye_adaptation && g.light_shafts && g.sharpen && g.glow);
        (g.desert_haze, g.aerial_perspective) = (true, true);
        assert_eq!(VegasOverlap::default().over(g), g);
        g.vegas_fog = true;
        let foggy = VegasOverlap::default().over(g);
        assert!(!foggy.desert_haze && !foggy.aerial_perspective && foggy.vegas_fog && g.desert_haze);
        let off = Graphics { light_shafts: false, sharpen: false, ..Graphics::preset(crate::graphics::Preset::Vanilla) };
        assert_eq!(VegasOverlap { rays: true, sharpen: true, ..Default::default() }.over(off), off, "it turns nothing on");
    }

    #[test]
    fn every_row_of_the_table_is_greyed_and_every_effect_known() {
        for key in nvf_play::settings_layout::VEGAS_REPLACES.iter().map(|r| r.0).chain(nvf_play::settings_layout::VEGAS_ROW_REPLACES.iter().map(|r| r.0)) {
            assert!(GREYED.contains(&key) || key.starts_with("rt-"), "{key}");
        }
        // Every effect of the table is a page of the menu, by its section.
        for effect in nvf_play::settings_layout::VEGAS_REPLACES.iter().flat_map(|r| r.1) {
            let status = format!("{effect}.Status");
            assert!(nvf_assets::vegas_values::ALL.iter().any(|p| p.get().section == status && p.get().key == "Enabled"), "{effect}");
        }
    }

    #[test]
    fn the_old_code_mod_is_left_out() {
        assert!(left_out(MOD) && !left_out("another"));
        assert!(include_str!("../../../vegas/NVForever/CodeMods/vegas-shaders-nvf/codemod.toml").contains(&format!("id = \"{MOD}\"")));
        assert!(bounces_from_the_start("[_Shaders.AmbientLight.Status]\nEnabled = true\n") && !bounces_from_the_start("[_Shaders.Bloom.Status]\nEnabled = true\n"));
    }
}
