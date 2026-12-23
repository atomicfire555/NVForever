//! Vegas Shaders' effects in place of NVForever's own that do the same job
//! (docs/design/vegas-shaders.md) [fork only: not for upstream].
//!
//! While the screen effects of the code mod [`MOD`] draw their god rays or their sharpening, the
//! Graphics rows Sun shafts and Sharpening do not act (`graphics::apply` draws from
//! [`VegasOverlap::over`]) and are greyed with the reason (settings.rs). The rows' saved values
//! are never written, so what the player chose is back once the effect or the mod is off.

use crate::graphics::Graphics;
use bevy::prelude::*;

/// The code mod's id (`vegas/NVForever/CodeMods/vegas-shaders-nvf/codemod.toml`).
pub const MOD: &str = "vegas-shaders-nvf";

/// Which of NVForever's effects one of Vegas Shaders' replaces now.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VegasOverlap {
    pub rays: bool,
    pub sharpen: bool,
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
        g.light_shafts &= !self.rays;
        g.sharpen &= !self.sharpen;
        // Vegas Shaders' fog tints the distance itself (vegas_screen.rs, its own row).
        g.desert_haze &= !g.vegas_fog;
        g.aerial_perspective &= !g.vegas_fog;
        g
    }
}

/// Why the Sun shafts row cannot apply now.
pub fn rays_status(w: &World) -> Option<&'static str> {
    w.get_resource::<VegasOverlap>().is_some_and(|v| v.rays).then_some("Replaced by Vegas Shaders' God rays.")
}

/// Why the Sharpening row cannot apply now.
pub fn sharpen_status(w: &World) -> Option<&'static str> {
    w.get_resource::<VegasOverlap>().is_some_and(|v| v.sharpen).then_some("Replaced by Vegas Shaders' Sharpening.")
}

/// Why the Desert haze and Aerial perspective rows cannot apply now.
pub fn haze_status(w: &World) -> Option<&'static str> {
    w.get_resource::<Graphics>().is_some_and(|g| g.vegas_fog).then_some("Replaced by Vegas Shaders' Fog patches.")
}

/// Follow the mod's shaders. Written only when the answer changes.
pub fn follow(state: Option<Res<crate::codemod_render_fx::CodemodRenderFxState>>, mut overlap: ResMut<VegasOverlap>) {
    let Some(state) = state else { return };
    let next = overlap.next(state.post_passes(MOD));
    if *overlap != next {
        info!("Vegas Shaders: NVForever's own Sun shafts {}, Sharpening {}", if next.rays { "set aside" } else { "as chosen" }, if next.sharpen { "set aside" } else { "as chosen" });
        *overlap = next;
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
        assert_eq!(off.next([("vs-sun", true, &rays[..]), ("vs-lens", true, &no_sharp[..])].into_iter()), VegasOverlap { rays: true, sharpen: false });
        assert_eq!(off.next([("vs-sun", true, &no_rays[..]), ("vs-lens", true, &sharp[..])].into_iter()), VegasOverlap { rays: false, sharpen: true }, "the glare alone is no god ray");
        assert_eq!(off.next([("vs-air", true, &rays[..])].into_iter()), off);
        // By night the shader rests: the row stays as it was; with the mod gone it is back.
        let on = VegasOverlap { rays: true, sharpen: true };
        assert_eq!(on.next([("vs-sun", false, &[][..]), ("vs-lens", false, &sharp[..])].into_iter()), VegasOverlap { rays: true, sharpen: false });
        assert_eq!(on.next(std::iter::empty()), off);
    }

    #[test]
    fn the_players_choice_is_drawn_over_never_changed() {
        let mut g = Graphics::preset(crate::graphics::Preset::Vanilla);
        (g.light_shafts, g.sharpen) = (true, true);
        assert_eq!(VegasOverlap::default().over(g), g);
        let drawn = VegasOverlap { rays: true, sharpen: true }.over(g);
        assert!(!drawn.light_shafts && !drawn.sharpen && g.light_shafts && g.sharpen);
        (g.desert_haze, g.aerial_perspective) = (true, true);
        assert_eq!(VegasOverlap::default().over(g), g);
        g.vegas_fog = true;
        let foggy = VegasOverlap::default().over(g);
        assert!(!foggy.desert_haze && !foggy.aerial_perspective && foggy.vegas_fog && g.desert_haze);
        (g.desert_haze, g.aerial_perspective, g.vegas_fog) = (false, false, false);
        (g.light_shafts, g.sharpen) = (false, false);
        assert_eq!(VegasOverlap { rays: true, sharpen: true }.over(g), g, "it turns nothing on");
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
