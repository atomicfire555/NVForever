//! Vegas Shaders' effects in place of NVForever's own that do the same job
//! (docs/design/vegas-shaders.md) [fork only: not for upstream].
//!
//! While the menu's god rays or sharpening are on (vegas_finish.rs), or the code mod [`MOD`]'s, the
//! Graphics rows Sun shafts and Sharpening do not act (`graphics::apply` draws from
//! [`VegasOverlap::over`]) and are greyed with the reason (settings.rs). The rows' saved values
//! are never written, so what the player chose is back once the effect or the mod is off.

use crate::graphics::Graphics;
use bevy::prelude::*;
use nvf_assets::vegas_values::P;

/// The code mod's id (`vegas/NVForever/CodeMods/vegas-shaders-nvf/codemod.toml`).
pub const MOD: &str = "vegas-shaders-nvf";

/// Which of NVForever's effects one of Vegas Shaders' replaces now.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VegasOverlap {
    pub rays: bool,
    pub sharpen: bool,
    /// Its bloom (vegas_tone.rs), ambient occlusion and bounce light (vegas_light.rs).
    pub bloom: bool,
    pub occlusion: bool,
    pub bounce: bool,
    /// Its heat haze (vegas_finish.rs).
    pub heat: bool,
    /// Its light in the air (vegas_light.rs).
    pub shafts: bool,
    /// Its clouds (vegas_clouds.rs; `Graphics::volume`, `flat_shade`).
    pub clouds: bool,
}

/// One of the mod's screen shaders as the engine holds it: its key, whether it draws, its values.
pub type Pass<'a> = (&'a str, bool, &'a [f32]);

impl VegasOverlap {
    /// From the mod's registered shaders (main.luau `push`: `vs-sun` holds the god rays' strength
    /// in its fourth value, `vs-lens` the sharpening's reach in its tenth). `vs-sun` does not draw
    /// indoors and by night: the answer from before stays then, so the row does not come and go.
    pub fn next<'a>(self, passes: impl Iterator<Item = Pass<'a>>) -> Self {
        let mut now = Self::default();
        for (key, draws, values) in passes {
            let above = |i: usize| values.get(i).is_some_and(|v| *v > 0.0);
            match key {
                "vs-sun" => now.rays = if draws { above(3) } else { self.rays },
                "vs-lens" => now.sharpen = draws && above(9),
                _ => {}
            }
        }
        now
    }

    /// What is drawn when the player chose `g`.
    pub fn over(self, mut g: Graphics) -> Graphics {
        g.light_shafts &= !(self.rays || self.shafts);
        g.volumetric_light &= !self.shafts;
        g.volumetric_clouds &= !self.clouds;
        g.cloud_shadows &= !self.clouds;
        g.sharpen &= !self.sharpen;
        g.bloom &= !self.bloom;
        g.ambient_occlusion &= !self.occlusion;
        g.ssgi &= !self.bounce;
        g.heat_haze &= !self.heat;
        // Vegas Shaders' fog tints the distance itself (vegas_screen.rs, its own row).
        g.desert_haze &= !g.vegas_fog;
        g.aerial_perspective &= !g.vegas_fog;
        g
    }
}

/// Why the Sun shafts row cannot apply now.
pub fn rays_status(w: &World) -> Option<&'static str> {
    let v = w.get_resource::<VegasOverlap>()?;
    if v.rays { Some("Replaced by Vegas Shaders' God rays.") } else { shafts_status(w) }
}

/// Why the Volumetric light row cannot apply now.
pub fn shafts_status(w: &World) -> Option<&'static str> {
    w.get_resource::<VegasOverlap>().is_some_and(|v| v.shafts).then_some("Replaced by Vegas Shaders' Volumetric Light.")
}

/// Why the Sharpening row cannot apply now.
pub fn sharpen_status(w: &World) -> Option<&'static str> {
    w.get_resource::<VegasOverlap>().is_some_and(|v| v.sharpen).then_some("Replaced by Vegas Shaders' Sharpening.")
}

/// Why the Bloom row cannot apply now.
pub fn bloom_status(w: &World) -> Option<&'static str> {
    w.get_resource::<VegasOverlap>().is_some_and(|v| v.bloom).then_some("Replaced by Vegas Shaders' Bloom.")
}

/// Why the Ambient occlusion and the Screen-space bounce light rows cannot apply now.
pub fn occlusion_status(w: &World) -> Option<&'static str> {
    w.get_resource::<VegasOverlap>().is_some_and(|v| v.occlusion).then_some("Replaced by Vegas Shaders' own.")
}

pub fn bounce_status(w: &World) -> Option<&'static str> {
    w.get_resource::<VegasOverlap>().is_some_and(|v| v.bounce).then_some("Replaced by Vegas Shaders' own.")
}

/// Why the Heat haze row cannot apply now.
pub fn heat_status(w: &World) -> Option<&'static str> {
    w.get_resource::<VegasOverlap>().is_some_and(|v| v.heat).then_some("Replaced by Vegas Shaders' Heat Haze.")
}

/// Why the Volumetric clouds and Cloud shadows rows cannot apply now.
pub fn clouds_status(w: &World) -> Option<&'static str> {
    w.get_resource::<VegasOverlap>().is_some_and(|v| v.clouds).then_some("Replaced by Vegas Shaders' Volumetric Clouds.")
}

/// Why the Desert haze and Aerial perspective rows cannot apply now.
pub fn haze_status(w: &World) -> Option<&'static str> {
    w.get_resource::<Graphics>().is_some_and(|g| g.vegas_fog).then_some("Replaced by Vegas Shaders' Fog patches.")
}

/// Follow the mod's shaders. Written only when the answer changes.
pub fn follow(state: Option<Res<crate::codemod_render_fx::CodemodRenderFxState>>, mut overlap: ResMut<VegasOverlap>, graphics: Option<ResMut<Graphics>>) {
    let mut next = state.map_or_else(VegasOverlap::default, |s| overlap.next(s.post_passes(MOD)));
    // The menu's own god rays and sharpening (vegas_finish.rs).
    next.rays |= P::RaysOn.on();
    next.sharpen |= P::SharpOn.on();
    next.bloom = P::BloomOn.on() && crate::vegas_tone::wanted();
    (next.occlusion, next.bounce) = ((P::AmbientOn.on() || P::OccludeOn.on()) && crate::vegas_light::wanted(), (P::AmbientOn.on() || P::BounceOn.on()) && crate::vegas_light::wanted());
    next.heat = P::HeatOn.on();
    next.shafts = P::ShaftsOn.on() && crate::vegas_light::wanted();
    next.clouds = crate::vegas_clouds::wanted();
    if *overlap != next {
        let now = |aside: bool| if aside { "set aside" } else { "as chosen" };
        info!("Vegas Shaders: NVForever's own Sun shafts {}, Sharpening {}, Bloom {}, Ambient occlusion {}, bounce light {}, Heat haze {}, Volumetric light {}, clouds and their shadows {}", now(next.rays), now(next.sharpen), now(next.bloom), now(next.occlusion), now(next.bounce), now(next.heat), now(next.shafts), now(next.clouds));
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

    fn values(at: usize, v: f32) -> Vec<f32> {
        let mut p = vec![0.0; 32];
        p[at] = v;
        p
    }

    #[test]
    fn only_the_effect_that_draws_sets_the_engines_own_aside() {
        let off = VegasOverlap::default();
        let (rays, no_rays, sharp, no_sharp) = (values(3, 0.2), values(10, 0.5), values(9, 3000.0), values(8, 1.0));
        assert_eq!(off.next([("vs-sun", true, &rays[..]), ("vs-lens", true, &no_sharp[..])].into_iter()), VegasOverlap { rays: true, sharpen: false, ..Default::default() });
        assert_eq!(off.next([("vs-sun", true, &no_rays[..]), ("vs-lens", true, &sharp[..])].into_iter()), VegasOverlap { rays: false, sharpen: true, ..Default::default() }, "the glare alone is no god ray");
        assert_eq!(off.next([("vs-air", true, &rays[..])].into_iter()), off);
        // By night the shader rests: the row stays as it was; with the mod gone it is back.
        let on = VegasOverlap { rays: true, sharpen: true, ..Default::default() };
        assert_eq!(on.next([("vs-sun", false, &[][..]), ("vs-lens", false, &sharp[..])].into_iter()), VegasOverlap { rays: true, sharpen: false, ..Default::default() });
        assert_eq!(on.next(std::iter::empty()), off);
    }

    #[test]
    fn the_players_choice_is_drawn_over_never_changed() {
        let mut g = Graphics::preset(crate::graphics::Preset::Vanilla);
        (g.light_shafts, g.sharpen) = (true, true);
        assert_eq!(VegasOverlap::default().over(g), g);
        let drawn = VegasOverlap { rays: true, sharpen: true, ..Default::default() }.over(g);
        assert!(!drawn.light_shafts && !drawn.sharpen && g.light_shafts && g.sharpen);
        (g.desert_haze, g.aerial_perspective) = (true, true);
        assert_eq!(VegasOverlap::default().over(g), g);
        g.vegas_fog = true;
        let foggy = VegasOverlap::default().over(g);
        assert!(!foggy.desert_haze && !foggy.aerial_perspective && foggy.vegas_fog && g.desert_haze);
        (g.desert_haze, g.aerial_perspective, g.vegas_fog) = (false, false, false);
        (g.light_shafts, g.sharpen) = (false, false);
        assert_eq!(VegasOverlap { rays: true, sharpen: true, ..Default::default() }.over(g), g, "it turns nothing on");
    }

    /// The values the test above reads are where the shipped mod puts them.
    #[test]
    fn the_shipped_mod_keeps_the_values_where_they_are_read() {
        let main = include_str!("../../../vegas/NVForever/CodeMods/vegas-shaders-nvf/main.luau").replace("\r\n", "\n");
        assert!(main.contains("push(\"sun\", {\n            sx, sy, sz, rays,\n"));
        assert!(main.contains("            grey, blur, vignette, floor_level,\n            cfg.sharp_strength, sharp, "));
        assert!(main.contains("push(\"lens\", {\n            time_real * cfg.water_time_a, time_real * cfg.water_time_b, cfg.water_viscosity, water,\n"));
        assert!(main.contains("shader_key = \"vs-\" .. name"));
        assert!(include_str!("../../../vegas/NVForever/CodeMods/vegas-shaders-nvf/codemod.toml").contains(&format!("id = \"{MOD}\"")));
    }
}
