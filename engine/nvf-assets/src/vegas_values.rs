//! Every adjustable value of the Vegas Shaders port (UNOFFICIAL; docs/design/vegas-shaders.md
//! "The menu"): one table that the in-game menu (nvforever vegas_menu.rs), the settings file
//! (vegas_settings.rs, `VegasShaders.toml`) and the shaders all read. Sections and keys are Vegas
//! Shaders' own, so its settings file can be read as it is; the starting values are its defaults.
//!
//! The shaders get the values each frame in `globals.vegas.values` (bevy_render `VegasFrame`)
//! and name them through `vegas_values.wesl`, which [`shader`] writes: after a change here run
//! `VEGAS_WRITE=1 cargo test -p nvf-assets --lib vegas_values`.

use std::sync::atomic::{AtomicU32, Ordering};

/// How a value is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Number,
    Whole,
    Switch,
}

/// One value.
#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub id: &'static str,
    /// "Sandstorm.Main"; "Bodycam.Main/Night/Interiors" for a value that differs by day, by night
    /// and indoors, "Water.Default/Interiors" for one that differs indoors alone,
    /// "PBR.Main/Night/Interiors/Rain/NightRain" for one that differs in the rain too, and
    /// "Terrain.Main/Night/Rain/NightRain" for one that is the outdoors' alone.
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub start: &'static [f32],
    pub low: f32,
    pub high: f32,
    pub kind: Kind,
    pub note: &'static str,
}


use Turns::{Always, Row, Value};

impl Param {
    /// The value's section for part `k`, as the file names it.
    pub fn section_of(&self, k: usize) -> String {
        // (What follows a `#` only keeps values of one section apart on the pages.)
        let section = self.section.split('#').next().unwrap_or(self.section);
        let (effect, names) = section.rsplit_once('.').unwrap_or(("", section));
        format!("{effect}.{}", names.split('/').nth(k).unwrap_or(names))
    }

    /// Whether its parts are the views' (first person, third, vanity), not the hours'.
    pub fn by_view(&self) -> bool {
        self.section.contains("View/")
    }

    /// `v` within what the value may be.
    pub fn fit(&self, v: f32) -> f32 {
        let v = if v.is_finite() { v.clamp(self.low, self.high) } else { self.start[0] };
        if self.kind == Kind::Number { v } else { v.round() }
    }
}

macro_rules! table {
    (@kind n) => { Kind::Number };
    (@kind w) => { Kind::Whole };
    (@kind b) => { Kind::Switch };
    ($($section:literal { $($id:ident $key:literal $label:literal [$($start:literal),+] $low:literal $high:literal $kind:ident $note:literal;)+ })+) => {
        /// The values by name, in the table's order.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum P { $($($id,)+)+ }
        pub const ALL: &[P] = &[$($(P::$id,)+)+];
        pub const PARAMS: &[Param] = &[$($(Param {
            id: stringify!($id), section: $section, key: $key, label: $label, start: &[$($start),+],
            low: $low, high: $high, kind: table!(@kind $kind), note: $note,
        },)+)+];
    };
}

table! {
    "Sandstorm.Main" {
        StormSight "Visibility" "How far you see" [2200.0] 200.0 30000.0 n "Through the full storm, in game units (70 is a metre).";
        StormHeight "HeightFalloff" "Height" [2500.0] 200.0 50000.0 n "The dust thins over about this many units above you.";
        StormBillow "Billowing" "Rolling clouds" [0.7] 0.0 1.0 n "0: an even haze. 1: thick clouds with clearer gaps.";
        StormScale "NoiseScale" "Cloud size" [900.0] 100.0 10000.0 n "In game units.";
        StormSpeed "WindSpeed" "Speed in full wind" [2000.0] 0.0 5000.0 n "Units a second, the way the weather's wind blows.";
        StormCalm "MinWindSpeed" "Speed without wind" [700.0] 0.0 5000.0 n "";
        StormStreaks "StreakStrength" "Sand streaks" [1.0] 0.0 4.0 n "Thin streaks blown past you.";
        StormRed "DustColorR" "Dust: red" [0.86] 0.0 1.0 n "";
        StormGreen "DustColorG" "Dust: green" [0.68] 0.0 1.0 n "";
        StormBlue "DustColorB" "Dust: blue" [0.48] 0.0 1.0 n "";
        StormSun "SunScattering" "Glow toward the sun" [1.5] 0.0 10.0 n "";
        StormLight "Brightness" "Brightness" [1.0] 0.0 10.0 n "";
        StormFade "FadeSpeed" "How fast it builds" [0.25] 0.01 10.0 n "A share a second: 0.25 is about four seconds.";
        StormGrass "GrassWind" "Wind in the grass" [3.0] 1.0 10.0 n "How much harder the grass sways at the storm's height.";
        StormForce "ForceStorm" "Show it now" [0.0] 0.0 1.0 b "The full storm outdoors in any weather, to try it out.";
        StormLamps "LightScattering" "Lamps glow through it" [1.0] 0.0 20.0 n "";
        StormBright "EmissiveThreshold" "Fire shows from" [3.0] 0.0 50.0 n "How bright it must be to be seen through the dust.";
        StormThrough "EmissiveDistance" "Through how much dust" [400.0] 0.0 5000.0 n "In game units.";
        StormSteps "Steps" "Steps through it" [12.0] 4.0 12.0 w "";
        StormFine "Octaves" "Detail" [3.0] 1.0 3.0 w "";
    }
    "Snow.Main" {
        SnowFlakes "Flakes" "Flakes" [0.5] 0.0 2.0 n "";
        SnowSpeed "Speed" "Speed" [1.4] 0.0 5.0 n "";
        SnowForce "ForceSnow" "Make it snow now" [0.0] 0.0 1.0 b "Snow outdoors in any weather, to try it out.";
    }
    "SnowAccumulation.Main" {
        SnowGrow "Increase" "Hours to settle" [0.3] 0.01 6.0 n "Game hours of snowfall.";
        SnowThaw "Decrease" "Hours to melt" [12.0] 0.01 48.0 n "Game hours.";
        SnowRed "SnowColorR" "Snow: red" [0.9] 0.0 1.0 n "";
        SnowGreen "SnowColorG" "Snow: green" [0.9] 0.0 1.0 n "";
        SnowBlue "SnowColorB" "Snow: blue" [0.8] 0.0 1.0 n "";
        SnowSun "SunPower" "Brightness" [1.0] 0.0 3.0 n "";
        SnowKept "Persistent" "Kept spot by spot" [0.0] 0.0 1.0 b "It melts in the sun first, drifts, and keeps your tracks.";
        SnowShade "PersistentShade" "Melts in shade" [0.35] 0.02 1.0 n "Times as fast as in the sun.";
        SnowDrifts "PersistentDrifts" "Drifts in hollows" [0.5] 0.0 1.0 n "";
        SnowTracks "PersistentFootprints" "Your tracks" [0.7] 0.0 1.0 n "";
        SnowTrackSize "PersistentFootprintSize" "Size of a track" [10.0] 2.0 200.0 n "Half its length, in game units.";
        SnowMapSize "PersistentMapSize" "Kept within" [8192.0] 1024.0 65536.0 n "In game units.";
        SnowLook "Look" "Gathers in patches" [1.0] 0.0 1.0 w "0: an even cover.";
    }
    "Precipitations.Main" {
        RainOpacity "Opacity" "Opacity" [1.0] 0.0 2.0 n "";
        RainBend "Refraction" "Bending" [1.0] 0.0 2.0 n "How far the drops bend what is behind them.";
        RainColour "Coloring" "Colour" [1.1] 0.0 5.0 n "";
        RainBloom "Bloom" "Glow" [0.5] 0.0 2.0 n "How much bright light behind them lights the drops.";
        RainSpeed "Speed" "Speed" [3.0] 0.0 10.0 n "";
        RainTall "VerticalScale" "Drop length" [1.6] 0.1 5.0 n "Lower: longer streaks.";
        RainForce "ForceRain" "Make it rain now" [0.0] 0.0 1.0 b "Rain outdoors in any weather, to try it out.";
    }
    "WetnessEffects.Main" {
        WetMost "MaxRainWetness" "Wetness" [0.5] 0.0 2.5 n "How wet surfaces open to the sky get.";
        WetLeast "MinRainWetness" "Wetness of walls" [0.65] 0.0 0.9 n "";
        WetSpeed "WeatherTransitionSpeed" "How fast it soaks" [3.0] 0.2 8.0 n "";
        OwnPuddles "MaxPuddleWetness" "Plain puddles: how full" [1.5] 0.0 6.0 n "These four are for Puddles at quality 0.";
        OwnPuddleSize "PuddleRadius" "Plain puddles: size" [1.0] 0.1 3.0 n "";
        OwnPuddleFlat "PuddleMaxAngle" "Plain puddles: flatness" [0.95] 0.6 1.0 n "";
        OwnPuddleFrom "PuddleMinWetness" "Plain puddles: start at" [0.85] 0.0 1.0 n "";
        WetHeights "HeightAwareness" "Water gathers low" [1.0] 0.0 1.0 n "On the ground, by its relief.";
        WetCrevices "CreviceFill" "Fills cracks up to" [0.5] 0.0 1.0 n "";
        WetBumps "NormalAwareness" "Bumps dry" [0.5] 0.0 1.0 n "";
    }
    "WetnessEffects.HudRaindrops" {
        DropsOn "Enabled" "Drops on what you hold" [1.0] 0.0 1.0 b "And on objects and people out in the rain.";
        DropsMany "Density" "How many" [0.6] 0.0 1.0 n "";
        DropsSize "DropSize" "Drop size" [8.0] 0.5 64.0 n "";
        DropsGloss "Gloss" "Gloss" [0.8] 0.0 1.0 n "";
        DropsDark "Darkness" "Darkening" [0.3] 0.0 1.0 n "";
        DropsBend "Reflection" "Highlights" [2.5] 0.0 8.0 n "";
        DropsSpeed "AnimSpeed" "Pace of the drops" [1.0] 0.0 8.0 n "";
        DropsTime "WetTime" "Seconds to wet through" [20.0] 0.5 600.0 n "";
        DropsAll "AllObjects" "On everything out in the rain" [1.0] 0.0 1.0 b "";
        DropsLens "Refraction" "Drops magnify" [1.0] 0.0 4.0 n "";
        DropsFilm "WetGloss" "Gloss between drops" [0.3] 0.0 1.0 n "";
    }
    "Puddles.Main" {
        PuddleCover "Coverage" "Coverage" [0.262] 0.0 1.0 n "The share of level ground under water when they are full.";
        PuddleSize "Size" "Size" [250.0] 32.0 8192.0 n "In game units.";
        PuddleFill "FillHours" "Hours to fill" [0.5] 0.01 48.0 n "Game hours of steady rain.";
        PuddleDry "DryHours" "Hours to dry" [3.0] 0.01 96.0 n "Game hours of sunshine.";
        PuddleNight "NightDrying" "Drying at night" [0.35] 0.0 1.0 n "A share of the sunny speed.";
        PuddleRough "Roughness" "Water roughness" [0.03] 0.01 0.5 n "Lower: sharper reflections.";
        PuddleDark "Darkening" "Deep water darkens" [1.0] 0.0 2.0 n "";
        PuddleEdge "EdgeSoftness" "Soft shore" [0.108] 0.005 0.5 n "";
        PuddleSlope "SlopeStart" "Level enough to start" [0.92] 0.5 0.999 n "";
        PuddleFlat "SlopeFull" "Level enough to be full" [0.97] 0.5 1.0 n "";
        PuddleCavity "Cavity" "Hollows fill first" [1.993] 0.0 2.0 n "";
        PuddleRing "WetRing" "Soaked rim" [0.12] 0.0 0.5 n "";
        PuddleRipple "Ripples" "Ripples" [2.0] 0.0 2.0 n "";
        PuddleKind "Quality" "Quality" [2.0] 0.0 3.0 w "0: plain puddles, 1: puddles, 2: cracks fill first, 3: all of it.";
        PuddleMirror "Mirror" "Mirror" [0.0] 0.0 1.0 n "More than water really reflects.";
        PuddleThings "ObjectPuddles" "On roads and slabs too" [1.0] 0.0 1.0 b "";
        PuddleShown "ReflectionPuddles" "Mirror what is on screen" [1.0] 0.0 1.0 b "With the Reflections page.";
    }
    "VolumetricFog.Main" {
        FogAmount "Amount" "Amount" [0.4] 0.0 4.0 n "";
        FogStart "StartDistance" "Starts at" [0.0] 0.0 100000.0 n "Game units from you.";
        FogColour "FogSaturation" "Colour" [1.7] 0.0 3.0 n "";
        FogBase "BaseDensity" "Density" [0.2] 0.0 2.0 n "Its own fog, whatever the weather's is.";
        FogWeather "WeatherImpact" "Follows the weather" [0.5] 0.0 1.0 n "";
        FogNoon "MorningFogDip" "Thins at noon" [0.5] 0.0 1.0 n "";
        FogDawn "SunriseSunsetBoost" "More at dawn and dusk" [0.3] 0.0 2.0 n "";
        FogHides "Extinction" "Hides" [3.0] 0.0 10.0 n "";
        FogGlows "Inscattering" "Glows" [1.6] 0.0 10.0 n "";
        FogWind "WindAngle" "Drifts toward" [45.0] 0.0 360.0 n "Degrees.";
        FogSpeed "WindSpeed" "Drift speed" [0.3] 0.0 5.0 n "";
        FogScale "NoiseScale" "Patch size" [1.0] 0.1 10.0 n "Higher: smaller patches.";
        FogPatches "NoiseStrength" "Patches" [0.7] 0.0 2.0 n "0: an even fog.";
        FogSun "SunGlow" "Glow round the sun" [0.25] 0.0 2.0 n "";
        FogTint "AerialStrength" "Distance tint" [0.5] 0.0 2.0 n "";
        FogTintFrom "AerialRangeStart" "Distance tint starts" [0.3] 0.0 1.0 n "A share of the way to the horizon.";
        FogFar "DistantFogRange" "Horizon softening begins nearer" [0.9] 0.0 1.0 n "";
        FogFarBlend "DistantFogBlend" "Horizon softening" [0.3] 0.0 2.0 n "";
        FogShadow "ShadowStrength" "Sunlight in it is cut by shadows" [1.0] 0.0 1.0 n "";
    }
    "VolumetricFog.Night" {
        FogNightThick "DensityScale" "Density" [1.0] 0.0 4.0 n "Times the day's.";
        FogNightAmount "AmountScale" "Amount" [1.0] 0.0 3.0 n "Times the day's.";
        FogNightRed "TintR" "Tint: red" [1.0] 0.0 2.0 n "";
        FogNightGreen "TintG" "Tint: green" [1.0] 0.0 2.0 n "";
        FogNightBlue "TintB" "Tint: blue" [1.0] 0.0 2.0 n "";
    }
    "DustMotes.Main" {
        MotesMany "Density" "How many" [0.5] 0.0 1.0 n "";
        MotesSize "Size" "Size" [0.15] 0.01 0.5 n "In game units.";
        MotesLight "Brightness" "Brightness" [1.0] 0.0 10.0 n "";
        MotesFar "MaxDistance" "Seen up to" [250.0] 100.0 1000.0 n "Game units. Farther costs more.";
        MotesDrift "Drift" "Drift" [1.0] 0.0 5.0 n "";
        MotesGlint "Glint" "Glint" [0.45] 0.0 0.9 n "Brighter between you and a light.";
        MotesIn "Interiors" "Indoors" [1.0] 0.0 1.0 b "";
        MotesOut "Exteriors" "Outdoors" [1.0] 0.0 1.0 b "";
        MotesSun "SunShare" "In sunlight" [0.0] 0.0 2.0 n "Outdoors, by day.";
    }
    "GunFX.Main" {
        GunSmoke "VolumetricSmoke" "Smoke" [1.0] 0.0 1.0 b "All of it.";
        GunPuff "MuzzlePuff" "A puff at each shot" [1.0] 0.0 1.0 b "";
        GunTrail "AfterFireTrail" "A trail after firing" [1.0] 0.0 1.0 b "";
        GunRoom "RoomHaze" "Haze indoors" [1.0] 0.0 1.0 b "Builds up while you keep firing.";
        GunThick "SmokeDensity" "Smoke density" [1.0] 0.0 3.0 n "";
        GunFlash "FlashStrength" "Muzzle flash on the smoke" [1.0] 0.0 3.0 n "";
        GunGlow "BarrelGlow" "Hot barrels glow" [1.0] 0.0 1.0 b "";
        GunGlowLight "GlowStrength" "Glow brightness" [1.0] 0.0 3.0 n "";
        GunHeat "HeatPerShot" "Heat a shot" [0.85] 0.0 3.0 n "";
        GunCool "CoolRate" "Cooling" [1.0] 0.1 4.0 n "";
        GunHaze "HeatHaze" "Heat shimmer" [1.0] 0.0 1.0 b "Over a hot barrel.";
        GunBlast "MuzzleBlast" "Muzzle blast ripple" [1.0] 0.0 1.0 b "";
        GunHazeMuch "HazeStrength" "Shimmer strength" [1.0] 0.0 3.0 n "";
        GunSparks "Sparks" "Sparks" [1.0] 0.0 1.0 b "Burning powder thrown from the muzzle.";
        GunEnergy "EnergyWeapons" "Energy weapons too" [0.0] 0.0 1.0 b "";
        GunBounce "FlashBounce" "The flash lights what is near" [1.0] 0.0 1.0 b "";
        GunMetal "GlowMetalOnly" "Only metal glows" [1.0] 0.0 1.0 b "Wooden stocks stay cool.";
    }
    "MotionBlur.FirstPersonView" {
        BlurFirst "Enabled" "First person" [1.0] 0.0 1.0 b "";
        BlurFirstScale "BlurScale" "Strength" [4.0] 0.0 10.0 n "";
        BlurFirstCut "BlurCutOff" "Leaves slow turns sharp" [15.0] 0.0 100.0 n "";
        BlurFirstMost "BlurOffsetMax" "At most" [24.0] 0.0 100.0 n "";
    }
    "MotionBlur.ThirdPersonView" {
        BlurThird "Enabled" "Third person" [0.0] 0.0 1.0 b "";
        BlurThirdScale "BlurScale" "Strength" [4.0] 0.0 10.0 n "";
        BlurThirdCut "BlurCutOff" "Leaves slow turns sharp" [15.0] 0.0 100.0 n "";
        BlurThirdMost "BlurOffsetMax" "At most" [24.0] 0.0 100.0 n "";
    }
    "LocalExposure.Main" {
        ExposeShade "Shadows" "Lift the shade" [0.4] 0.0 1.0 n "";
        ExposeBright "Highlights" "Calm the bright parts" [0.3] 0.0 1.0 n "";
        ExposeEdge "EdgeGuard" "Guard the edges" [1.0] 0.0 4.0 n "Keeps halos from forming.";
        ExposeWide "Blur" "Area" [4.0] 0.5 12.0 n "Larger: only broad areas are evened out.";
        ExposeIn "Interiors" "Indoors" [1.0] 0.0 1.0 b "";
        ExposeOut "Exteriors" "Outdoors" [1.0] 0.0 1.0 b "";
    }
    "Lens.Main/Night/Interiors" {
        LensStrength "Strength" "Strength" [0.4, 0.4, 0.05] 0.0 3.0 n "";
        LensReach "BloomExponent" "Reach round a light" [0.7, 0.7, 0.6] 0.1 3.0 n "";
        LensSmudge "Smudginess" "Smudges" [0.0, 0.4, 0.2] 0.0 3.0 n "";
    }
    "Dream.Main" {
        DreamLevel "Level" "How deep" [0.5] 0.0 1.0 n "Drives everything below.";
        DreamBreathes "Breathing" "Comes and goes" [1.0] 0.0 1.0 b "";
        DreamPace "BreathingSpeed" "How fast it breathes" [1.0] 0.0 5.0 n "";
        DreamWarp "Warp" "Warp" [1.0] 0.0 3.0 n "";
        DreamSplit "ColourSplit" "Red and blue apart" [1.0] 0.0 3.0 n "";
        DreamHue "HueDrift" "Drifting colours" [1.0] 0.0 3.0 n "";
        DreamColour "Saturation" "Extra colour" [1.0] 0.0 3.0 n "";
        DreamTrails "Tracers" "Tracers" [1.0] 0.0 1.5 n "";
        DreamTunnel "Tunnel" "Tunnel when still" [1.0] 0.0 1.0 n "";
        DreamDelay "TunnelDelay" "Seconds until the tunnel" [4.0] 0.0 120.0 n "";
        DreamMelt "Melt" "Melts" [1.0] 0.0 1.0 n "";
        DreamMeltEvery "MeltInterval" "Minutes between melts" [7.0] 0.0 60.0 n "0: never.";
        DreamBlocks "Macroblocks" "Glitch blocks" [1.0] 0.0 3.0 n "";
        DreamMosh "Datamosh" "Glitch smears" [1.0] 0.0 3.0 n "";
        DreamGlitchEvery "GlitchInterval" "Seconds between glitches" [85.0] 0.0 3600.0 n "0: never.";
        DreamDark "Vignette" "Dark edges" [1.0] 0.0 1.5 n "";
        DreamDither "Dither" "Coarse colour" [1.0] 0.0 1.0 n "";
        DreamPixels "PixelSize" "Pixel size" [0.0] 0.0 32.0 n "0: as DreamSim, 240 lines.";
        DreamHurt "LowHealth" "Deeper when hurt" [0.0] 0.0 1.0 n "";
    }
    "Bodycam.Main/Night/Interiors" {
        BodyBend "Fisheye" "Wide lens" [0.45, 0.45, 0.45] 0.0 1.0 n "";
        BodyFit "FitEdges" "Fill the screen" [0.9, 0.9, 0.9] 0.0 1.0 n "";
        BodyBorder "Border" "Black frame" [0.95, 0.95, 0.95] 0.0 1.0 n "";
        BodyShape "BorderShape" "Frame shape" [0.75, 0.75, 0.75] 0.0 1.0 n "0: an oval. 1: rounded corners.";
        BodyFringe "Fringe" "Colour fringes" [3.1, 3.1, 3.1] 0.0 10.0 n "";
        BodySplit "ColourSplit" "Red and blue apart" [0.0, 0.0, 0.0] 0.0 5.0 n "";
        BodyEdges "EdgeBlur" "Soft edges" [1.6, 1.6, 1.6] 0.0 2.0 n "";
        BodySoft "LensBlur" "Soft all over" [0.5, 0.5, 0.5] 0.0 2.0 n "";
        BodyDark "Vignette" "Dark corners" [0.75, 0.75, 0.75] 0.0 1.0 n "";
        BodyVeil "VeilingGlare" "Glare" [0.65, 0.35, 0.45] 0.0 2.0 n "";
        BodySharp "Sharpen" "Oversharpening" [0.5, 0.5, 0.5] 0.0 3.0 n "";
        BodyExposure "Exposure" "Exposure" [0.75, 0.7, 1.25] 0.5 3.0 n "";
        BodyContrast "Contrast" "Contrast" [1.25, 1.1, 1.25] 0.5 2.0 n "";
        BodyColour "Saturation" "Colour" [0.7, 0.8, 0.6] 0.0 2.0 n "";
        BodyLift "Lift" "Lift the shade" [0.2, 0.4, 0.3] 0.0 1.5 n "";
        BodyCool "Cool" "Cooler colours" [1.0, 0.4, 0.3] 0.0 1.0 n "";
        BodyGlow "Glow" "Glow" [0.8, 0.8, 0.8] 0.0 2.0 n "";
        BodyGrain "Grain" "Grain" [2.0, 2.0, 2.0] 0.0 2.0 n "";
        BodyColumns "ColumnNoise" "Column noise" [0.6, 1.0, 0.8] 0.0 2.0 n "";
        BodyBlocks "Blocks" "Video blocks" [0.2, 0.3, 0.2] 0.0 1.0 n "";
        BodyChroma "ChromaSubsample" "Soft colour" [0.75, 0.75, 0.75] 0.0 1.0 n "";
        BodyTrails "PFrameTrails" "Trails" [0.35, 0.45, 0.35] 0.0 1.0 n "";
        BodyBlur "MotionBlur" "Smear when turning" [0.5, 0.5, 0.5] 0.0 3.0 n "";
        BodyDirt "LensDirt" "Lens dirt" [0.4, 0.4, 0.4] 0.0 2.0 n "";
        BodyTint "Tint" "Green cast" [0.55, 0.55, 0.55] 0.0 1.0 n "";
        BodyFps "VideoFps" "Frames a second" [30.0, 30.0, 30.0] 0.0 60.0 w "0: every frame.";
        BodyBreakup "Breakup" "Breaks up when fast" [0.1, 1.0, 1.0] 0.0 2.0 n "";
        BodyShutter "RollingShutter" "Rolling shutter" [0.1, 1.0, 1.0] 0.0 3.0 n "";
        BodyBounce "Bounce" "Bounces as you walk" [1.0, 1.0, 1.0] 0.0 2.0 n "The picture only: your aim stays.";
        BodyBreath "Breathing" "Breathing" [0.65, 0.65, 0.65] 0.0 2.0 n "";
        BodyLag "CameraInertia" "Lag in turns" [0.75, 0.75, 0.75] 0.0 2.0 n "";
        BodyJolt "GunJolt" "Jolts at a shot" [1.0, 1.0, 1.0] 0.0 3.0 n "";
        BodyFlash "Overload" "Flash washes out" [1.0, 1.2, 1.0] 0.0 2.0 n "";
        BodyLow "LowLight" "Low light" [0.0, 0.6, 0.2] 0.0 1.0 n "Nearly black and white, with more grain.";
        BodySmear "LightSmear" "Light streaks" [0.3, 1.0, 0.6] 0.0 2.0 n "";
        BodyNear "NearBlur" "Near things blur" [0.75, 0.75, 0.75] 0.0 2.0 n "Hands and gun.";
        BodyNearAt "NearDistance" "Nearer than" [110.0, 110.0, 110.0] 30.0 300.0 n "In game units.";
        BodyRing "MosquitoNoise" "Shimmer round edges" [0.45, 0.45, 0.45] 0.0 1.0 n "As compressed video has.";
        BodyText "Text" "Date and time" [0.0, 0.0, 0.0] 0.0 1.0 n "";
    }
    "ShadowsExteriors.Deferred" {
        SunNoon "SunNoonElevation" "Height at noon" [45.0] 20.0 75.0 n "Degrees. Lower: longer shadows.";
        SunStrength "PhysicalSunStrength" "Sunlight" [1.0] 0.0 2.5 n "";
        SunBalance "PhysicalSunAmbientBalance" "Sky light by day" [0.6] 0.25 1.0 n "Lower: more contrast.";
        MoonStrength "PhysicalMoonStrength" "Moonlight" [1.0] 0.0 2.5 n "";
        MoonGlow "PhysicalMoonSkyGlow" "Glow round the moon" [0.65] 0.0 2.0 n "In the sky. Needs the Sky page on.";
        MoonBalance "PhysicalMoonAmbientBalance" "Sky light by night" [0.75] 0.25 1.0 n "";
    }
    "ShadowsInteriors.Deferred" {
        LampBalance "PhysicalLightsAmbientBalance" "Room light" [0.72] 0.25 1.0 n "Lower: more contrast round the lamps.";
        LampCone "PhysicalLightsConeShaping" "Beams under shades" [0.75] 0.0 1.0 n "";
        LampFill "PhysicalLightsFillSpecSuppress" "No stray glints" [0.85] 0.0 1.0 n "";
        LampFire "PhysicalLightsFireBlackbody" "Fires redden as they dip" [0.65] 0.0 1.0 n "";
    }
    "PBR.Main" {
        ShineOut "ReflectivityExterior" "Shine outdoors" [1.0] 0.0 3.0 n "";
        ShineIn "ReflectivityInterior" "Shine indoors" [1.0] 0.0 3.0 n "";
        BridgeOn "VanillaBridge" "Highlights as the game has them" [1.0] 0.0 1.0 b "Their size and strength come from the game's own data.";
        BridgeMuch "VanillaBridgeAmount" "How much of that" [1.0] 0.0 1.0 n "";
        BridgeMaps "VanillaBridgeOverMaps" "Over _rmaos maps too" [0.0] 0.0 1.0 b "";
        BridgeMost "VanillaBridgeDielectricMax" "Most a plain surface reflects" [0.04] 0.01 1.0 n "Head on.";
        ShineFar "SpecularDistance" "Highlights end at" [100000.0] 0.0 100000.0 n "In game units.";
        GlowMuch "GlowScale" "Glowing parts" [1.0] 0.0 4.0 n "";
        GlowOwn "DecoupleGlowMaps" "Glow in the dark" [1.0] 0.0 1.0 b "Off: glowing parts dim with the light on them.";
        HairShine "HairHighlight" "Hair's shine" [1.0] 0.0 4.0 n "";
        SkyAlong "SkylightingMode" "Sky light by direction" [0.0] 0.0 1.0 b "Off: from all of the sky.";
    }
    "PBR.Main/Night/Interiors/Rain/NightRain" {
        LightScale "LightingScale" "Sun and lamps" [1.15, 1.0, 1.0, 1.15, 1.0] 0.0 3.0 n "";
        AmbientScale "AmbientScale" "Ambient light" [0.5, 0.5, 0.5, 0.5, 0.5] 0.0 3.0 n "";
        ColourScale "Saturation" "Colour" [1.0, 1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "";
        MetalScale "MetalnessScale" "Metal" [1.0, 1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "";
        RoughScale "RoughnessScale" "Roughness" [1.07, 1.0, 1.0, 1.0, 1.0] 0.25 2.0 n "Lower: glossier.";
        CreviceScale "AOScale" "Shade in crevices" [1.0, 1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "What a _rmaos map says of it.";
        RoughPlain "Roughness" "Roughness without a map" [1.0, 1.0, 1.0, 1.0, 1.0] 0.0 3.0 n "Of what has no _rmaos map.";
        SkyAlongBy "SkylightingDirectionality" "Of it the surface's own way" [0.6, 0.6, 0.6, 0.6, 0.6] 0.0 1.0 n "0: straight up.";
    }
    "Terrain.Main/Night/Rain/NightRain" {
        LandLight "LightingScale" "Sun and lamps" [1.15, 1.0, 1.15, 1.0] 0.0 3.0 n "";
        LandAmbient "AmbientScale" "Ambient light" [0.5, 0.5, 0.5, 0.5] 0.0 3.0 n "";
        LandRough "Roughness" "Roughness" [1.0, 1.0, 0.7, 0.6] 0.0 2.0 n "";
        LandMetal "Metallicness" "Metal" [0.0, 0.0, 0.0, 0.0] 0.0 1.0 n "";
        LandColour "TerrainSaturation" "Colour" [1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "";
    }
    "Terrain.Macro" {
        LandMacro "Enabled" "Large patches" [0.0] 0.0 1.0 b "A slow change of brightness and tint over the land.";
        LandMacroSize "Size" "Patch size" [2000.0] 256.0 40000.0 n "In game units.";
        LandMacroLight "Brightness" "Lighter and darker" [0.4] 0.0 1.5 n "";
        LandMacroTint "Tint" "Warmer and cooler" [0.25] 0.0 1.0 n "";
        LandMacroMuch "Strength" "Strength" [1.0] 0.0 2.0 n "";
    }
    "PBR.Dust" {
        DustOn "Enabled" "Dust on top of things" [0.0] 0.0 1.0 b "A thin coat of sand where things face up.";
        DustAmount "Amount" "Amount" [0.25] 0.0 1.0 n "";
        DustRed "ColorR" "Dust: red" [0.66] 0.0 1.0 n "";
        DustGreen "ColorG" "Dust: green" [0.56] 0.0 1.0 n "";
        DustBlue "ColorB" "Dust: blue" [0.43] 0.0 1.0 n "";
        DustPatches "Patchiness" "Patches" [0.8] 0.0 1.0 n "";
        DustSize "Size" "Patch size" [600.0] 32.0 20000.0 n "In game units.";
        DustFrom "UpFrom" "Starts at" [0.55] -1.0 1.0 n "1: only level tops.";
        DustFull "UpFull" "Full at" [0.85] -1.0 1.0 n "";
        DustOut "Exteriors" "Outdoors" [1.0] 0.0 1.0 b "";
        DustIn "Interiors" "Indoors" [0.0] 0.0 1.0 b "";
        DustVary "Variation" "Differs from place to place" [0.7] 0.0 1.0 n "";
    }
    "Grass.Main" {
        GrassLight "Brightness" "Brightness" [1.3] 0.0 4.0 n "";
        GrassNight "NightBrightness" "Brightness at night" [1.0] 0.0 4.0 n "";
    }
    "Grass.Interaction" {
        GrassBends "Enabled" "Bends as you walk through" [1.0] 0.0 1.0 b "";
        GrassReach "Radius" "Reach" [100.0] 10.0 1000.0 n "In game units.";
        GrassStanding "StrengthStanding" "Push while standing" [120.0] 0.0 1000.0 n "";
        GrassRunning "StrengthMax" "Push while running" [150.0] 0.0 1000.0 n "";
        GrassSpeed "SpeedForMax" "Speed for the full push" [300.0] 1.0 5000.0 n "";
        GrassBack "SpringBackSeconds" "Seconds to spring back" [0.5] 0.01 10.0 n "";
        GrassLag "PositionLagSeconds" "Trails behind you" [0.08] 0.0 2.0 n "";
    }
    "VolumetricFog.NearFog" {
        NearFogOn "Enabled" "On" [0.0] 0.0 1.0 b "";
        NearFogMuch "Opacity" "Amount" [0.18] 0.0 0.85 n "";
        NearFogFrom "StartDistance" "Starts at" [250.0] 0.0 10000.0 n "Game units from you.";
        NearFogRange "Range" "Builds up over" [4500.0] 200.0 40000.0 n "Game units.";
        NearFogHeight "HeightFalloff" "Stays low" [0.45] 0.0 1.0 n "0: the same at any height.";
        NearFogSun "SunScatter" "Glow toward the sun" [0.45] 0.0 2.0 n "";
        NearFogNoise "NoiseStrength" "Wisps" [0.35] 0.0 1.0 n "";
        NearFogNight "NightScale" "At night" [0.65] 0.0 2.0 n "Times the day's.";
        NearFogClear "ClearWeatherScale" "In clear weather" [0.15] 0.0 1.0 n "";
        NearFogFoggy "FoggyWeatherScale" "In fog and rain" [1.6] 0.0 3.0 n "";
        NearFogColour "Saturation" "Colour" [0.85] 0.0 2.0 n "";
    }
    "GodRays.Status" {
        RaysOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "GodRays.Main" {
        RaysDay "DayMultiplier" "By day" [1.0] 0.0 4.0 n "";
        RaysNight "NightMultiplier" "At dawn and dusk" [0.5] 0.0 4.0 n "";
        RaysMuch "RayIntensity" "Strength" [1.0] 0.0 4.0 n "";
        RaysLong "RayLength" "Length" [1.0] 0.0 3.0 n "";
        RaysFrom "Luminance" "Only from what is bright" [0.8] 0.01 2.0 n "Lower: more of the sky casts rays.";
        RaysTime "TimeEnabled" "Strongest near sunset" [0.0] 0.0 1.0 b "And weak at noon.";
    }
    "GodRays.Coloring" {
        RaysRed "RayR" "Own colour: red" [1.0] 0.0 1.0 n "";
        RaysGreen "RayG" "Own colour: green" [1.0] 0.0 1.0 n "";
        RaysBlue "RayB" "Own colour: blue" [1.0] 0.0 1.0 n "";
        RaysTint "Saturate" "Use the own colour" [0.0] 0.0 1.0 n "0: the sun's colour.";
    }
    "SunGlare.Status" {
        GlareOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "SunGlare.Main" {
        GlareMuch "Strength" "Strength" [1.5] 0.0 10.0 n "";
        GlareHaloSize "HaloSize" "Halo size" [0.02] 0.002 0.5 n "In screen heights.";
        GlareHalo "HaloStrength" "Halo" [1.0] 0.0 10.0 n "";
        GlareSpikes "Spikes" "Points of the star" [16.0] 0.0 16.0 w "0: no star.";
        GlareSpikeLong "SpikeLength" "Point length" [0.08] 0.005 1.0 n "";
        GlareSpikeWide "SpikeWidth" "Point width" [0.0014] 0.0003 0.05 n "";
        GlareSpike "SpikeStrength" "Point brightness" [2.5] 0.0 10.0 n "";
        GlareTurn "SpikeRotation" "Star turned by" [14.0] 0.0 180.0 n "Degrees.";
        GlareStreakLong "StreakLength" "Streak length" [0.45] 0.01 2.0 n "";
        GlareStreakWide "StreakWidth" "Streak width" [0.003] 0.0003 0.05 n "";
        GlareStreak "StreakStrength" "Streak brightness" [0.9] 0.0 10.0 n "0: no streak.";
        GlareRainbow "Chromatic" "Rainbow" [0.25] 0.0 1.0 n "";
        GlareSun "SunSize" "Sun patch" [0.012] 0.002 0.1 n "The part of the picture checked for cover.";
        GlareLow "SunsetStrength" "At sunset" [0.6] 0.0 4.0 n "";
        GlareCloud "CloudContrastLow" "Shows from" [1.4] 0.0 20.0 n "Times as bright as the sky round it: hidden behind clouds.";
        GlareClear "CloudContrastHigh" "In full from" [3.0] 0.0 40.0 n "";
    }
    "DepthOfField.Status" {
        FocusOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "DepthOfField.FirstPersonView/ThirdPersonView/VanityView" {
        FocusHere "Enabled" "In this view" [1.0, 1.0, 1.0] 0.0 1.0 b "";
        FocusWhen "Mode" "When" [0.0, 0.0, 0.0] 0.0 2.0 w "0 always, 1 not while you talk to someone, 2 only then.";
        FocusReach "BlurFallOff" "Sharp beyond" [1.5, 1.5, 1.5] 0.1 20.0 n "Thousands of game units: looking farther than this, all is sharp.";
        FocusMuch "Radius" "Blur" [1.5, 1.5, 1.5] 0.0 10.0 n "";
        FocusBright "DiameterRange" "Bright spots grow above" [0.8, 0.8, 0.8] 0.0 1.0 n "";
        FocusNear "NearBlurCutOff" "Nothing blurs nearer than" [100.0, 200.0, 0.0] 0.0 1000.0 n "Keeps your gun, or yourself, sharp.";
        FocusFar "DistantBlur" "Blur the far distance" [1.0, 1.0, 1.0] 0.0 1.0 b "";
        FocusFarMuch "DistantBlurStrength" "Far blur strength" [1.0, 1.0, 1.0] 0.0 4.0 n "";
        FocusFarFrom "DistantBlurStartRange" "Far blur starts" [30000.0, 30000.0, 30000.0] 0.0 200000.0 n "";
        FocusFarTo "DistantBlurEndRange" "Far blur is full" [150000.0, 150000.0, 150000.0] 100.0 400000.0 n "";
        FocusFarWide "BaseBlurRadius" "Far blur" [1.0, 2.0, 2.0] 0.0 10.0 n "";
    }
    "DepthOfField.Bokeh" {
        BokehOn "Bokeh" "Shaped highlights" [0.0] 0.0 1.0 b "Bright lights out of focus take the shape of the lens's opening.";
        BokehSides "BokehShape" "Shape" [6.0] 0.0 8.0 w "0 round, 5 to 8 sides.";
        BokehFrom "BokehThreshold" "Brighter than" [0.75] 0.0 1.0 n "";
        BokehMuch "BokehIntensity" "Brightness" [1.0] 0.0 10.0 n "";
        BokehSize "BokehSize" "Size" [12.0] 1.0 64.0 n "Pixels, on a screen 1080 high.";
        BokehTurn "BokehRotation" "Turned by" [0.0] 0.0 360.0 n "Degrees.";
        BokehMost "BokehMaxSprites" "Highlights at most" [4096.0] 256.0 16384.0 w "More: finer, and more work.";
    }
    "Sharpening.Status" {
        SharpOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Sharpening.Main/Interiors" {
        SharpMuch "Strength" "Strength" [0.75, 0.75] 0.0 2.0 n "";
        SharpFar "Offset" "Fades out by" [2.0, 2.0] 0.1 20.0 n "Thousands of game units.";
    }
    "Sharpening.Main" {
        SharpCas "CAS" "Adaptive (CAS)" [0.0] 0.0 1.0 b "AMD's filter: gentler on edges that are sharp already.";
    }
    "WaterLens.Status" {
        DripOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "WaterLens.Main" {
        DripMuch "Amount" "Amount" [0.1] 0.0 1.0 n "";
        DripThick "Viscosity" "Bending" [0.05] 0.0 1.0 n "";
        DripPaceA "TimeMultA" "Speed" [0.1] 0.0 2.0 n "";
        DripPaceB "TimeMultB" "Second speed" [0.2] 0.0 2.0 n "";
    }
    "LowHF.Status" {
        HurtOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "LowHF.Main" {
        HurtBelow "HealthLimit" "Starts below" [0.5] 0.01 1.0 n "A share of your health.";
        HurtGrey "LumaMultiplier" "Colour drains" [1.0] 0.0 2.0 n "";
        HurtBlur "BlurMultiplier" "Blur" [0.2] 0.0 2.0 n "";
        HurtDark "VignetteMultiplier" "Dark edges" [1.0] 0.0 3.0 n "";
        HurtFloor "DarknessMultiplier" "Never darker than" [1.0] 0.0 2.0 n "Higher: lighter.";
    }
    "Cinema.Status" {
        FilmOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Cinema.Main" {
        FilmFringe "ChromaticAberration" "Colour fringes" [1.0] 0.0 10.0 n "";
        FilmGrain "FilmGrainAmount" "Grain" [0.3] 0.0 5.0 n "";
        FilmOver "OverlayStrength" "Deeper colour" [0.1] 0.0 1.0 n "";
        FilmDark "VignetteDarkness" "Dark edges" [1.2] 0.0 3.0 n "";
        FilmRadius "VignetteRadius" "Edge width" [0.6] 0.0 1.0 n "";
        FilmBarsFar "LetterBoxDepth" "Bars behind what is nearer than" [0.0] 0.0 1000.0 n "Game units. 0: the bars cover everything.";
    }
    "Coloring.Status" {
        ToneOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Coloring.Default" {
        ToneMuch "Strength" "Strength" [0.5] 0.0 1.0 n "";
        ToneColour "Saturation" "Less colour" [-0.1] -1.0 1.0 n "Below 0: more colour.";
        ToneContrast "Contrast" "Contrast" [0.8] 0.0 2.0 n "";
        ToneFade "Fade" "Fade" [0.0] 0.0 1.0 n "";
        ToneBleach "Bleach" "Bleach" [0.1] 0.0 1.0 n "";
        ToneBleachLuma "BleachLuma" "Bleach by brightness" [0.2] 0.0 1.0 n "";
        ToneLinear "Linearization" "Linearization" [1.1] 0.5 3.0 n "";
        ToneBase "BaseGamma" "Gamma" [1.6] 0.5 3.0 n "";
        ToneCurve "ColorCurve" "Curve" [1.2] 0.0 10.0 n "";
        ToneCurveR "ColorCurveR" "Curve: red" [0.9] 0.0 10.0 n "";
        ToneCurveG "ColorCurveG" "Curve: green" [1.0] 0.0 10.0 n "";
        ToneCurveB "ColorCurveB" "Curve: blue" [1.0] 0.0 10.0 n "";
        ToneGamma "EffectGamma" "Effect gamma" [0.9] 0.1 3.0 n "";
        ToneGammaR "EffectGammaR" "Effect gamma: red" [1.0] 0.1 3.0 n "";
        ToneGammaG "EffectGammaG" "Effect gamma: green" [1.0] 0.1 3.0 n "";
        ToneGammaB "EffectGammaB" "Effect gamma: blue" [1.0] 0.1 3.0 n "";
    }
    "Water.Status" {
        WaterOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Water.Default/Interiors" {
        WaterWide "waveWidth" "Wave size" [0.8, 0.8] 0.1 4.0 n "Higher: smaller, closer waves.";
        WaterChop "choppiness" "Choppiness" [0.7, 0.5] 0.0 3.0 n "";
        WaterSpeed "waveSpeed" "Wave speed" [0.7, 0.7] 0.0 4.0 n "";
        WaterMirror "reflectivity" "Reflections" [1.0, 0.0] 0.0 2.0 n "";
        WaterBend "refractionPower" "Bending" [0.2, 0.2] 0.0 2.0 n "How far the waves bend what is under them.";
        WaterMurk "turbidity" "Murkiness" [3.0, 1.0] 0.0 10.0 n "";
        WaterDark "depthDarkness" "Darkens with depth" [1.0, 10.0] 0.0 20.0 n "";
        WaterShore "shoreFactor" "Soft shore" [6.0, 6.0] 0.0 8.0 n "";
        WaterWash "shoreMovement" "Shore movement" [0.3, 0.6] 0.0 4.0 n "";
    }
    "Skin.Status" {
        SkinOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Skin.Main/Interiors" {
        SkinShine "SpecularStrength" "Highlights" [0.7, 0.65] 0.0 3.0 n "";
        SkinRough "Roughness" "Roughness" [0.56, 0.58] 0.1 1.0 n "Lower: oilier.";
        SkinColour "Saturation" "Colour" [1.0, 1.0] 0.0 2.0 n "";
        SkinSpread "Scattering" "Light under the skin" [1.0, 1.0] 0.0 3.0 n "";
        SkinThrough "Translucency" "Light through ears" [0.5, 0.5] 0.0 2.0 n "";
        SkinShade "ShadowScatter" "Warm shadow edges" [1.0, 1.0] 0.0 2.0 n "";
    }
    "AmbientOcclusion.Status" {
        OccludeOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "AmbientOcclusion.Exteriors/Interiors" {
        OccludeRange "Range" "Reach" [30.0, 30.0] 1.0 150.0 n "In game units.";
        OccludeMuch "StrengthMultiplier" "Strength" [1.0, 1.0] 0.0 5.0 n "";
        OccludeLeast "ClampStrength" "Never darker than" [0.25, 0.2] 0.0 1.0 n "";
        OccludeLuma "LumThreshold" "Spares brighter than" [0.7, 0.5] 0.0 5.0 n "";
        OccludeBias "AngleBias" "Closer things count more" [1.6, 0.0] 0.0 5.0 n "The older shade only.";
    }
    "AmbientOcclusion.GTAO" {
        OccludePixels "MaxRadius" "Widest on screen" [64.0] 4.0 256.0 n "In pixels.";
        OccludeTrue "Enabled" "By angles" [0.0] 0.0 1.0 b "Open flat ground stays unshaded. Off: the older shade.";
    }
    "BounceLight.Status" {
        BounceOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "BounceLight.Main" {
        BounceMuch "Strength" "Strength" [1.5] 0.0 5.0 n "";
        BounceReach "Radius" "Reach" [150.0] 10.0 1000.0 n "In game units.";
        BounceFar "DrawDistance" "Seen up to" [6000.0] 100.0 20000.0 n "";
        BounceOff "OffScreenLight" "Light from off the screen" [1.0] 0.0 4.0 n "";
        BounceAgain "MultiBounce" "Bounces again" [1.0] 0.0 2.0 n "";
        BounceHalf "HalfSamples" "Half the samples" [0.0] 0.0 1.0 b "Faster, a little more grain.";
        BounceEdges "HardEdges" "Stops at edges" [1.0] 0.0 1.0 b "";
    }
    "VolumetricClouds.Status" {
        CloudOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "VolumetricClouds.Main" {
        CloudFair "CoveragePleasant" "In fair weather" [0.4] 0.0 1.0 n "How much of the sky they fill.";
        CloudCloudy "CoverageCloudy" "In cloudy weather" [0.7] 0.0 1.0 n "";
        CloudRainy "CoverageRainy" "In rain" [0.95] 0.0 1.0 n "";
        CloudSnowy "CoverageSnow" "In snow" [0.9] 0.0 1.0 n "";
        CloudBase "CloudBase" "Height" [1500.0] 200.0 8000.0 n "In metres.";
        CloudThick "Thickness" "Depth of the layer" [1800.0] 100.0 6000.0 n "In metres.";
        CloudDensity "Density" "Density" [1.0] 0.05 5.0 n "";
        CloudShapeSize "ShapeSize" "Size of the shapes" [9000.0] 500.0 50000.0 n "";
        CloudDetailSize "DetailSize" "Size of the wisps" [500.0] 50.0 10000.0 n "";
        CloudErosion "Erosion" "Wisps eat the edges" [0.5] 0.0 1.0 n "";
        CloudEdge "EdgeSharpness" "Edge sharpness" [2.0] 1.0 8.0 n "";
        CloudSmooth "ShapeSmoothing" "Smooth the shapes" [0.0] 0.0 3.0 n "";
        CloudTurbulence "Turbulence" "Turbulence" [1.0] 0.0 2.0 n "";
        CloudDetailSmooth "DetailSmoothness" "Smooth the wisps" [0.5] 0.0 1.0 n "";
        CloudWeatherSize "WeatherSize" "Size of the pattern" [30000.0] 2000.0 200000.0 n "Where clouds form.";
        CloudSun "SunStrength" "Sun on them" [1.4] 0.0 10.0 n "";
        CloudAmbient "AmbientStrength" "Sky light on them" [0.7] 0.0 10.0 n "";
        CloudForward "ForwardScattering" "Glow toward the sun" [0.6] 0.0 0.95 n "";
        CloudSteps "Steps" "Steps" [48.0] 8.0 256.0 w "Fewer: faster, grainier.";
        CloudFine "FineDetail" "Finer wisps" [0.0] 0.0 1.0 n "";
        CloudFineSize "FineDetailSize" "Size of the finer wisps" [140.0] 10.0 5000.0 n "";
        CloudHeaps "CumulusShape" "Heaped clouds" [1.0] 0.0 1.0 n "";
        CloudTower "Towering" "Storm towers" [0.0] 0.0 1.0 n "";
        CloudTowerHigh "TowerHeight" "Height of the towers" [5.0] 1.0 8.0 n "";
        CloudAnvil "TowerAnvil" "Anvil tops" [1.0] 0.0 1.0 n "";
        CloudSharp "Sharpness" "Sharpness" [0.5] 0.0 3.0 n "";
        CloudTint "WeatherTint" "The weather's own colour" [0.5] 0.0 1.0 n "";
        CloudFar "MaxDistance" "Seen up to" [80000.0] 5000.0 200000.0 n "In metres.";
        CloudHaze "HazeDistance" "Thin out by" [30000.0] 1000.0 200000.0 n "In metres.";
        CloudWind "WindSpeed" "Speed" [1.0] 0.0 20.0 n "";
        CloudEvolve "Evolution" "Change shape" [8.0] 0.0 50.0 n "";
        CloudHistory "History" "Steadiness" [0.8] 0.0 0.95 n "";
        CloudBright "Brightness" "Brightness" [1.0] 0.0 5.0 n "";
        CloudShade "Shadows" "Shade on the ground" [0.6] 0.0 1.0 n "";
        CloudShadeRange "ShadowRange" "Shade reaches" [30000.0] 4000.0 100000.0 n "In metres across.";
        CloudShadeEven "ShadowPrefilter" "Smooth shade" [0.0] 0.0 1.0 b "";
        CloudShadeSoft "ShadowSoftness" "How smooth" [1.5] 0.5 4.0 n "";
    }
    "Reflections.Status" {
        MirrorOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Reflections.Main" {
        MirrorRain "RainWetness" "Wet ground" [1.0] 0.0 2.0 n "";
        MirrorWalls "WetWalls" "Wet walls" [1.0] 0.0 1.0 n "";
        MirrorGround "GroundSheen" "Dry ground" [0.0] 0.0 2.0 n "Outdoors.";
        MirrorFloors "InteriorFloors" "Floors indoors" [0.0] 0.0 2.0 n "Every floor, wood and carpet too.";
        MirrorRough "Roughness" "Roughness of dry floors" [0.4] 0.02 1.0 n "";
        MirrorWetRough "WetRoughness" "Roughness of wet ground" [0.08] 0.02 1.0 n "";
        MirrorFar "MaxDistance" "Reach of a ray" [4000.0] 200.0 20000.0 n "In game units.";
        MirrorSteps "Steps" "Steps" [24.0] 4.0 64.0 w "Fewer: faster, coarser.";
        MirrorThick "Thickness" "Thickness of things" [1.0] 0.1 10.0 n "";
        MirrorSeen "DrawDistance" "Seen up to" [8000.0] 500.0 50000.0 n "";
        MirrorSky "SkyFallback" "Reflect the sky" [1.0] 0.0 1.0 b "Where a ray finds nothing on screen.";
        MirrorMuch "Mirror" "Like a mirror" [0.0] 0.0 1.0 n "Every surface that reflects.";
        MirrorSmooth "MirrorSmoothOnly" "Only the very smooth" [0.0] 0.0 1.0 b "";
        MirrorBump "BumpStrength" "Bumps bend it" [1.0] 0.0 1.0 n "";
        MirrorProbe "ProbeStrength" "Rough surfaces" [1.0] 0.0 2.0 n "They reflect the surroundings, without a ray.";
        MirrorAll "TraceAllSurfaces" "Walls and things too" [1.0] 0.0 1.0 b "Off: rays for floors and wet ground only.";
        MirrorCube "CubeMap" "The surroundings off screen" [1.0] 0.0 1.0 b "";
        MirrorCubeMuch "CubeStrength" "Of them" [1.5] 0.0 2.0 n "";
        MirrorGrid "GridFallback" "The light grid off screen" [1.0] 0.0 1.0 b "Needs Ambient Light's.";
        MirrorGridMuch "GridBrightness" "Of it" [1.0] 0.0 4.0 n "";
        MirrorKnown "MaterialAware" "By the surfaces' materials" [1.0] 0.0 2.0 w "0: no, 1: those with maps of their own, 2: all.";
        MirrorKnownMuch "MaterialReflect" "Those reflect" [1.0] 0.0 2.0 n "";
        MirrorKnownRough "MaterialRoughnessScale" "Their roughness" [1.0] 0.1 2.0 n "";
        MirrorKnownMost "MaterialMaxRoughness" "Rays up to a roughness of" [0.5] 0.05 1.0 n "";
        MirrorAdd "ReflectAdd" "Laid on top" [0.0] 0.0 1.0 n "0: in place of the surface's colour.";
        MirrorShade "SpecularOcclusion" "Dims in the shade" [1.0] 0.0 1.0 n "";
        MirrorShadeAt "SpecularOcclusionLevel" "How bright is lit" [0.5] 0.05 4.0 n "";
        MirrorLamps "MirrorLampHighlight" "Lamps' own highlights" [0.0] 0.0 1.0 n "What stays of them on a mirror.";
        GlassMuch "GlassReflect" "Glass" [1.0] 0.0 2.0 n "Windows, bottles and shop fronts.";
        GlassRough "GlassRoughness" "Its roughness" [0.03] 0.01 0.5 n "";
    }
    "GPUParticles.Main" {
        FallOn "Enabled" "On" [0.0] 0.0 1.0 b "";
        FallCount "Count" "How many" [32768.0] 64.0 262144.0 w "";
        FallSize "Size" "Size" [1.0] 0.2 4.0 n "";
        FallSpeed "Speed" "Speed" [1.0] 0.2 3.0 n "";
        FallOpacity "Opacity" "Opacity" [0.8] 0.0 1.0 n "";
        FallRadius "Radius" "Reach" [1200.0] 200.0 4000.0 n "In game units.";
        FallSplash "Splashes" "Splashes" [1.0] 0.0 1.0 b "";
    }
    "Particles.Status" {
        PuffOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Particles.Main" {
        PuffMuch "Strength" "How much they are lit" [1.0] 0.0 1.0 n "";
        PuffSun "SunShare" "Sun they catch" [0.6] 0.0 2.0 n "";
        PuffPhase "SunPhase" "Glow toward the sun" [0.3] -0.9 0.9 n "";
        PuffSoft "SoftScale" "Smoke fades where it meets things" [0.25] 0.0 2.0 n "0: a hard line.";
        PuffMeshSoft "MeshSoftScale" "Glows and flashes too" [0.25] 0.0 2.0 n "";
    }
    "AmbientLight.Status" {
        AmbientOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "AmbientLight.Main" {
        AmbientReach "Radius" "Reach" [250.0] 10.0 1000.0 n "In game units.";
        AmbientMuch "OcclusionStrength" "Shade" [2.5] 0.0 4.0 n "";
        AmbientLeast "DarkestOcclusion" "Never darker than" [0.25] 0.0 1.0 n "";
        AmbientLuma "BrightnessFade" "Spares brighter than" [0.7] 0.0 4.0 n "";
        AmbientFar "DrawDistance" "Seen up to" [4000.0] 500.0 50000.0 n "";
        AmbientBounce "ComputeGIStrength" "Bounce light" [1.0] 0.0 20.0 n "";
        AmbientRooms "InteriorBalance" "Rooms keep their brightness" [0.0] 0.0 1.0 b "The shade takes only the room's own light.";
        AmbientRoomShare "InteriorBounceShare" "Of it given back" [1.0] 0.0 4.0 n "";
        AmbientOut "ExteriorBalance" "Sunlight is not shaded" [0.0] 0.0 1.0 b "Outdoors the shade takes only the sky's light.";
        AmbientEdges "EdgeReject" "No outline round things" [1.0] 0.0 1.0 b "";
        AmbientAway "MinReach" "Keeps its samples apart" [1.0] 0.0 1.0 b "";
        AmbientAwayBy "MinReachTexels" "Apart by" [0.75] 0.0 8.0 n "In half-size pixels.";
        AmbientSmooth "NormalSmoothing" "Smooths low-poly shapes" [36.0] 0.0 64.0 n "In half-size pixels.";
        AmbientSmoothWide "NormalSmoothingWorld" "Over at least" [0.0] 0.0 64.0 n "In game units.";
        AmbientBias "HorizonBias" "Ignores slopes under" [0.0] 0.0 45.0 n "In degrees.";
        AmbientKeep "Temporal" "Steady from frame to frame" [1.0] 0.0 1.0 b "";
        AmbientGather "ComputeGI" "Bounce light in the same search" [1.0] 0.0 1.0 b "Finer. Off: the simple one.";
        AmbientThick "ComputeGIThickness" "Thickness of things" [100.0] 5.0 500.0 n "In game units.";
        AmbientThin "ComputeGIThinOcclusion" "Thin things shade little" [0.0] 0.0 1.0 b "Poles, chair legs, railings.";
        AmbientFine "ComputeGIQuality" "Quality" [0.0] 0.0 2.0 w "Samples: 16, 36 or 64.";
        GridCell "GridCellSize" "Size of a cell" [200.0] 50.0 800.0 n "In game units.";
        GridSpread "GridSpread" "Passes on from cell to cell" [0.3] 0.0 0.6 n "";
        GridScreen "GridScreenStrength" "Fed by what is seen" [6.0] 0.0 40.0 n "";
        GridBlock "GridBlocking" "Walls stop it" [1.0] 0.0 4.0 n "";
        GridWalls "GridWallMemory" "Remembers the walls" [1.0] 0.0 1.0 b "";
        GridLamps "GridLamps" "Lamps feed it" [8.0] 0.0 40.0 n "Indoors and by night.";
        GridFine "GridFine" "A finer grid close by" [1.0] 0.0 1.0 b "";
        GridColour "GridColour" "Its colour" [0.25] 0.0 1.0 n "";
    }
    "Exposure.Status" {
        MeterOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Exposure.Main/Night/Interiors" {
        MeterMiddle "MinBrightness" "Brighten below" [0.2, 0.3, 1.0] 0.0 2.0 n "The whole picture's brightness; what is brighter is darkened.";
        MeterMuch "MaxBrightness" "How strongly" [0.5, 0.0, 0.3] 0.0 1.0 n "";
        MeterDark "DarkAdaptSpeed" "Pace into the dark" [0.2, 0.2, 0.2] 0.01 5.0 n "";
        MeterLight "LightAdaptSpeed" "Pace into the light" [0.2, 0.2, 0.2] 0.01 5.0 n "";
        MeterFloor "MinMeteredLuma" "Counts no darker than" [0.0, 0.03, 0.005] 0.0 0.5 n "Keeps the darkest nights and caves dark.";
    }
    "Exposure.Main" {
        MeterMode "Mode" "How" [0.0] 0.0 1.0 w "0: the values above. 1: as an eye does, in two stages, and it takes out the colour of the light; the values below.";
        MeterCount "Histogram" "Leave out the extremes" [0.0] 0.0 1.0 b "So a lamp or the sun does not darken all the rest.";
        MeterCutLow "HistogramLowPercent" "Darkest left out" [10.0] 0.0 90.0 n "Percent.";
        MeterCutHigh "HistogramHighPercent" "Brightest left out" [5.0] 0.0 90.0 n "Percent.";
    }
    "Exposure.Main/Night/Interiors" {
        EyeMuch "AdaptExposure" "Eye: exposure" [1.0, 1.0, 1.0] 0.0 1.0 n "With 1 above.";
        EyeWhite "AdaptWhiteBalance" "Eye: colour of the light" [1.0, 1.0, 1.0] 0.0 1.0 n "Warm or blue light is partly taken for white.";
        EyeWeather "AdaptWeatherLight" "Eye: the weather's light counts" [1.0, 1.0, 0.0] 0.0 1.0 n "0: the picture alone.";
    }
    "LUT.Main" {
        LutBefore "PreTonemapping" "Before tone mapping" [0.0] 0.0 1.0 b "For tables made for it.";
    }
    "LUT.Status" {
        LutOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "LUT.Main" {
        LutMuch "Strength" "Strength" [1.0] 0.0 1.0 n "";
        LutBright "HDRCompat" "Keep what is over-bright" [1.0] 0.0 1.0 b "";
    }
    "Cloth.Main" {
        ClothOn "Enabled" "On" [0.0] 0.0 1.0 b "";
        ClothMuch "WindIntensity" "How far it moves" [6.0] 0.0 30.0 n "In game units.";
        ClothCalm "CalmFactor" "In a calm" [0.6] 0.0 1.7 n "A share of the above; it rises to 1.7 in a gale.";
        ClothSpeed "WindSpeed" "Speed of the billows" [220.0] 0.0 800.0 n "";
        ClothLong "Wavelength" "Length of a billow" [260.0] 16.0 1000.0 n "";
        ClothFlutter "FlutterSpeed" "Flutters a second" [3.0] 0.0 10.0 n "";
        ClothFlutterMuch "FlutterAmount" "Flutter" [0.35] 0.0 1.0 n "";
        ClothRipple "RippleAmount" "Billow out" [0.5] 0.0 1.0 n "";
        ClothRippleSize "RippleScale" "Finer ripples" [0.012] 0.001 0.1 n "";
    }
    "ShadowsExteriors.Main" {
        ShadeOn "Enabled" "On" [0.0] 0.0 1.0 b "";
        ShadeDark "Darkness" "Darkness" [0.75] 0.0 1.0 n "";
        ShadeNight "NightMinDarkness" "Darkness without a moon" [0.65] 0.0 1.0 n "";
    }
    "VolumetricLight.Status" {
        ShaftsOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "VolumetricLight.Main" {
        ShaftsMuch "Strength" "Strength" [0.3] 0.0 3.0 n "";
        ShaftsDark "Darken" "Shaded air dims" [0.4] 0.0 1.0 n "";
        ShaftsThick "Density" "Density" [0.000963391] 0.0 2.0 n "";
        ShaftsFar "MaxDistance" "Reach" [5000.0] 500.0 15000.0 n "In game units.";
        ShaftsPhase "Anisotropy" "Gathers round the sun" [0.5] 0.0 0.9 n "";
        ShaftsRain "RainStrength" "In rain" [0.5] 0.0 1.0 n "By day and by night.";
        ShaftsSteps "Steps" "Steps" [16.0] 4.0 48.0 w "Fewer: faster, coarser.";
    }
    "VolumetricLight.Night" {
        ShaftsNightMuch "Strength" "Strength" [0.09] 0.0 3.0 n "";
        ShaftsNightDark "Darken" "Shaded air dims" [0.12] 0.0 1.0 n "";
        ShaftsNightThick "Density" "Density" [0.02] 0.0 2.0 n "";
        ShaftsNightFar "MaxDistance" "Reach" [5000.0] 500.0 15000.0 n "In game units.";
        ShaftsNightPhase "Anisotropy" "Gathers round the moon" [0.5] 0.0 0.9 n "";
    }
    "HeatHaze.Status" {
        HeatOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "HeatHaze.Main" {
        HeatMuch "Strength" "Strength" [2.5] 0.0 8.0 n "";
        HeatFrom "StartDistance" "Starts at" [1500.0] 0.0 20000.0 n "In game units.";
        HeatFull "FullDistance" "Full at" [12000.0] 1000.0 60000.0 n "";
        HeatBand "HorizonBand" "Height of the band" [0.25] 0.02 1.0 n "How far above and below the horizon it reaches.";
        HeatScale "NoiseScale" "Ripple size" [40.0] 5.0 200.0 n "Higher: finer, busier ripples.";
        HeatSpeed "Speed" "Speed" [0.6] 0.0 3.0 n "";
        HeatHour "PeakHour" "Hottest hour" [14.5] 8.0 18.0 n "";
        HeatCloudy "CloudyScale" "In cloudy weather" [0.35] 0.0 1.0 n "";
    }
    "Underwater.Status" {
        UnderOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Water.Default" {
        UnderCaustics "causticsStrength" "Light on the bottom" [3.0] 0.0 10.0 n "";
        UnderRays "causticsStrengthS" "Rays of light" [0.2] 0.0 5.0 n "";
        UnderRed "inExtCoeff_R" "Red" [1.0] 0.0 4.0 n "";
        UnderGreen "inExtCoeff_G" "Green" [1.0] 0.0 4.0 n "";
        UnderBlue "inExtCoeff_B" "Blue" [1.0] 0.0 4.0 n "";
        UnderThick "inScattCoeff" "Hides what is far" [1.0] 0.0 4.0 n "";
    }
    "Flashlight.Status" {
        TorchOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Flashlight.Main" {
        TorchMuch "Dimmer" "Brightness" [4.0] 0.0 50.0 n "";
        TorchFar "Distance" "Reach" [1000.0] 10.0 12000.0 n "In game units.";
        TorchWide "Angle" "Width" [30.0] 5.0 63.0 n "In degrees from the middle to the edge.";
        TorchGun "AttachToWeapon" "Rides the gun" [1.0] 0.0 1.0 b "";
        TorchOwn "UseOwnColour" "Its own colour" [0.0] 0.0 1.0 b "Off: your Pip-Boy's colour.";
        TorchRed "ColorR" "Red" [2.0] 0.0 10.0 n "";
        TorchGreen "ColorG" "Green" [2.0] 0.0 10.0 n "";
        TorchBlue "ColorB" "Blue" [1.0] 0.0 10.0 n "";
    }
    "Flashlight.Deferred" {
        TorchShadows "Shadows" "Shadows" [1.0] 0.0 1.0 b "";
        TorchBeam "BeamStrength" "Beam in the air" [1.0] 0.0 3.0 n "";
        TorchPhase "BeamAnisotropy" "Beam gathers forward" [0.45] 0.0 0.92 n "";
    }
    "SkyDither.Status" {
        DitherOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "SkyDither.Main" {
        DitherMuch "Strength" "Strength" [1.0] 0.0 4.0 n "";
        DitherSky "SkyOnly" "In the sky alone" [1.0] 0.0 1.0 b "";
        DitherAll "AtToneMap" "And where light turns to colour" [1.0] 0.0 1.0 b "Over the whole picture, faintly.";
        DitherStill "Pattern" "Pattern" [0.0] 0.0 1.0 w "0: new every frame. 1: always the same.";
    }
    "Tonemapping.Status" {
        MapOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Tonemapping.Main/Interiors" {
        MapCurve "TonemappingMode" "Curve" [10.0, 10.0] 0.0 11.0 w "0 none, 1 VT Lottes, 2 Lottes, 3 Reinhard, 4 Reinhard-Jodie, 5 ACES, 6 ACES fitted, 7 Uncharted 2, 8 Uchimura, 9 AgX, 10 DICE, 11 GT7.";
    }
    "Tonemapping.Main/Night/Interiors" {
        MapExposure "Exposure" "Exposure" [2.5, 1.5, 1.3] 0.05 10.0 n "";
        MapColour "Saturation" "Colour" [1.0, 1.0, 1.0] 0.0 2.0 n "";
        MapContrast "TonemapContrast" "Contrast" [1.0, 1.0, 1.0] 0.1 3.0 n "";
        MapLight "TonemapBrightness" "Brightness" [1.0, 1.0, 1.0] 0.1 3.0 n "";
        MapMiddle "TonemapMidpoint" "Midpoint" [1.0, 1.0, 1.0] 0.1 3.0 n "Lottes and Uchimura.";
        MapShoulder "TonemapShoulder" "Shoulder" [1.0, 1.0, 1.0] 0.0 3.0 n "";
        MapWhite "TonemapWhitePoint" "White point" [1.0, 1.0, 1.0] 0.1 5.0 n "";
        MapBright "HighlightSaturation" "Colour of highlights" [1.0, 1.0, 1.0] 0.0 3.0 n "VT Lottes and GT7.";
        MapNight "NightShift" "Night colour shift" [0.0, 0.6, 0.25] 0.0 1.0 n "In the dark colours fade toward blue.";
        MapNightBelow "NightShiftLevel" "Shift only below" [0.15, 0.15, 0.15] 0.01 1.0 n "How dark a spot must be.";
        MapIn "Linearization" "Gamma of the light" [2.2, 2.2, 2.2] 1.0 4.0 n "Higher: deeper shade and brighter light, before the curve.";
        MapOut "Gamma" "Gamma of the picture" [2.2, 2.2, 2.2] 1.0 4.0 n "Higher: a paler picture, after the curve.";
    }
    "Tonemapping.Main" {
        MapNightOn "NightShiftEnabled" "Night colour shift on" [0.0] 0.0 1.0 b "";
        MapHue "HueSafeClip" "Keep bright colours' hue" [1.0] 0.0 1.0 b "";
        MapAgx "AgxContrast" "Contrast in AgX too" [0.0] 0.0 1.0 b "";
    }
    "Bloom.Status" {
        BloomOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Bloom.Main/Night/Interiors" {
        BloomBlend "Blending" "Amount" [0.04, 0.04, 0.04] 0.0 1.0 n "";
        BloomMuch "Strength" "Strength" [1.0, 1.0, 1.0] 0.0 5.0 n "";
        BloomSteps "Passes" "Passes" [8.0, 8.0, 8.0] 2.0 8.0 w "More: wider.";
        BloomMix "PassBlending" "Blend of the passes" [0.0, 0.0, 0.0] 0.0 1.0 n "0: added together.";
        BloomSpread "Spread" "Spread" [0.0, 0.0, 0.0] -0.5 2.0 n "";
        BloomBoost "GlowBoost" "Boost for bright lights" [0.0, 0.0, 0.0] 0.0 10.0 n "";
    }
    "Bloom.Main" {
        BloomFrom "GlowLightLevel" "Boost starts at" [1.5] 1.0 3.0 n "";
        BloomLinear "LinearLight" "Blur as light" [0.0] 0.0 1.0 b "Bright lights in the dark keep a wider, stronger glow.";
        BloomSteady "AntiFlicker" "Steadier glow" [0.0] 0.0 1.0 b "Small glints count less.";
    }
    "ImageAdjust.Status" {
        AdjustOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "ImageAdjust.Main/Night/Interiors" {
        AdjustLight "Brightness" "Brightness" [1.0, 1.0, 1.0] 0.0 3.0 n "";
        AdjustContrast "Contrast" "Contrast" [1.0, 1.0, 1.0] 0.0 2.0 n "";
        AdjustColour "Saturation" "Colour" [1.0, 1.0, 1.0] 0.0 2.0 n "";
        AdjustMuch "Strength" "Strength" [1.0, 1.0, 1.0] 0.0 1.0 n "";
        AdjustDarkR "DarkColorR" "Shade: red" [1.0, 1.0, 1.0] 0.0 2.0 n "";
        AdjustDarkG "DarkColorG" "Shade: green" [1.0, 1.0, 1.0] 0.0 2.0 n "";
        AdjustDarkB "DarkColorB" "Shade: blue" [1.0, 1.0, 1.0] 0.0 2.0 n "";
        AdjustLightR "LightColorR" "Light: red" [1.0, 1.0, 1.0] 0.0 2.0 n "";
        AdjustLightG "LightColorG" "Light: green" [1.0, 1.0, 1.0] 0.0 2.0 n "";
        AdjustLightB "LightColorB" "Light: blue" [1.0, 1.0, 1.0] 0.0 2.0 n "";
    }
    "WorldSurface.Status" {
        AgeOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "WorldSurface.Main" {
        AgeMuch "Strength" "Strength" [1.0] 0.0 2.0 n "Of all of it.";
        AgeRooms "Interiors" "Indoors too" [0.0] 0.0 1.0 b "";
        AgeGrain "Detail" "Fine grain up close" [0.75] 0.0 2.0 n "";
        AgeFar "Distance" "Reach" [2400.0] 400.0 6000.0 n "In game units.";
        AgeShow "DebugView" "Show where" [0.0] 0.0 1.0 w "1: red rust, green moss, blue water's edge.";
    }
    "WorldSurface.Dust" {
        AgeDustOn "Enabled" "Dust in the cracks" [1.0] 0.0 1.0 b "";
        AgeDust "Strength" "How much" [0.55] 0.0 2.0 n "";
    }
    "WorldSurface.Rust" {
        AgeRustOn "Enabled" "Rust" [1.0] 0.0 1.0 b "On bare metal.";
        AgeRust "Strength" "How much" [0.65] 0.0 2.0 n "";
    }
    "WorldSurface.Waterline" {
        AgeWaterOn "Enabled" "Water's edge" [1.0] 0.0 1.0 b "Dark, muddy and green just above the water.";
        AgeWater "Strength" "How much" [0.75] 0.0 2.0 n "";
    }
    "WorldSurface.Moss" {
        AgeMossOn "Enabled" "Moss and lichen" [1.0] 0.0 1.0 b "On shaded stone outdoors.";
        AgeMoss "Strength" "How much" [0.3] 0.0 2.0 n "";
    }
    "Foliage.Main" {
        LeafGlow "Translucency" "Leaves glow against the sun" [0.0] 0.0 1.0 n "0: off.";
        LeafGather "Power" "Gathers round the sun" [4.0] 0.5 16.0 n "Higher: only when you look almost straight into it.";
        LeafLow "SunGate" "Fades with a low sun" [4.0] 0.0 20.0 n "";
    }
    "BloodFluid.Status" {
        BloodOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "BloodFluid.Main" {
        BloodMovie "BMovieMode" "B-movie" [0.0] 0.0 1.0 b "More of everything: pressure, pools, blasts.";
        BloodMuch "Strength" "How solid" [1.0] 0.0 1.5 n "";
        BloodOut "BrightnessExterior" "Brightness outdoors" [0.7] 0.0 4.0 n "";
        BloodIn "BrightnessInterior" "Brightness indoors" [1.0] 0.0 4.0 n "";
        BloodSheenOut "SheenExterior" "Wet sheen outdoors" [1.0] 0.0 4.0 n "";
        BloodSheenIn "SheenInterior" "Wet sheen indoors" [1.0] 0.0 4.0 n "";
        BloodPool "PoolVolume" "Size of the pools" [1.0] 0.2 3.0 n "";
        BloodSpread "SpreadSpeed" "How fast they spread" [1.0] 0.2 3.0 n "";
        BloodThick "Viscosity" "Thickness" [1.0] 0.3 3.0 n "";
        BloodDry "DryTime" "Seconds to dry" [90.0] 15.0 300.0 n "";
        BloodRim "Meniscus" "Raised rim" [1.0] 0.0 2.5 n "";
        BloodDrag "DragSmears" "Smears under a sliding body" [1.0] 0.0 1.0 b "";
        BloodStump "DismemberBoost" "Bleeding of severed limbs" [1.6] 0.0 4.0 n "";
        BloodJets "Geysers" "Spurting stumps" [1.0] 0.0 1.0 b "";
        BloodPress "GeyserStrength" "Pressure" [1.0] 0.0 3.0 n "";
        BloodWalls "WallSplats" "Blasts on walls" [1.0] 0.0 1.0 b "They run down.";
        BloodWallSize "WallSplatSize" "Size of the blasts" [1.0] 0.2 3.0 n "";
        BloodFeet "Footprints" "Bloody footprints" [1.0] 0.0 1.0 b "";
        BloodBursts "GibBursts" "Bursts and gore" [1.0] 0.0 1.0 b "";
        BloodLens "LensSplats" "Drops on the camera" [1.0] 0.0 1.0 b "Of a kill close by.";
        BloodFar "Distance" "Reach" [1800.0] 400.0 4000.0 n "In game units.";
        BloodNoDecals "HideVanillaDecals" "Hide the game's blood decals" [0.0] 0.0 1.0 b "";
    }
    "Plants.Wind" {
        BushOn "Enabled" "On" [0.0] 0.0 1.0 b "";
        BushBend "Bend" "How far a gust leans them" [6.0] 0.0 100.0 n "Units for each 100 of their height.";
        BushStiff "StiffHeight" "Taller ones are stiffer from" [200.0] 20.0 5000.0 n "";
        BushQuiver "Flutter" "Quiver" [0.25] 0.0 4.0 n "";
        BushLeaf "LeafGust" "Gusts in the leaves" [1.5] 0.0 10.0 n "";
        BushLeafQuiver "LeafFlutter" "Quiver of the leaves" [0.12] 0.0 1.0 n "";
        BushLeafLean "LeafLean" "Leaves lean" [0.0] 0.0 50.0 n "";
        BushLeafHigh "LeafHeight" "Fully from this height" [120.0] 1.0 5000.0 n "";
    }
    "Sandstorm.Main" {
        StormTrees "TreeWind" "Wind in the trees" [2.5] 1.0 10.0 n "How much harder leaves swing at the storm's height.";
    }
    "Grass.Wind" {
        FieldOn "Enabled" "Gusts that roll over the field" [0.0] 0.0 1.0 b "";
        FieldGust "GustStrength" "How far a gust leans it" [2.0] 0.0 10.0 n "Of the grass's own sway.";
        FieldSize "GustSize" "Distance between gusts" [1200.0] 50.0 20000.0 n "In game units.";
        FieldSpeed "GustSpeed" "Speed" [300.0] 0.0 3000.0 n "Units a second in a middling wind.";
        FieldQuiver "Flutter" "Quiver of each tuft" [0.3] 0.0 10.0 n "";
        FieldWeather "UseGameWind" "Blows as the weather does" [1.0] 0.0 1.0 b "";
        FieldWay "Direction" "Else it blows toward" [0.0] 0.0 360.0 n "Degrees from north toward east.";
        FieldAhead "TimeOffset" "Seconds ahead" [0.0] 0.0 3600.0 n "For pictures at set moments.";
    }
    "Grass.Lights" {
        GrassLampsOn "Enabled" "Lamps light the grass" [1.0] 0.0 1.0 b "";
        GrassLampsMost "MaxLights" "Lamps at once" [8.0] 0.0 8.0 w "";
        GrassLamps "Strength" "How bright" [1.0] 0.0 1.0 n "";
    }
    "Grass.NormalMaps" {
        GrassBumpsOn "Enabled" "Normal maps" [1.0] 0.0 1.0 b "For grass that has them.";
        GrassBumps "Strength" "How much" [1.0] 0.0 4.0 n "";
        GrassShineOn "EnableSpecular" "Highlight of the sun" [1.0] 0.0 1.0 b "";
        GrassShine "SpecularStrength" "How bright" [0.5] 0.0 4.0 n "";
        GrassTight "Glossiness" "How tight" [32.0] 1.0 512.0 n "";
    }
    "Grass.LOD" {
        GrassSmallOn "Enabled" "Fade by size on screen" [0.0] 0.0 1.0 b "";
        GrassSmall "MinPixels" "Gone below" [8.0] 0.0 200.0 n "Pixels high.";
        GrassSmallFade "FadePixels" "Fades in over" [6.0] 0.5 200.0 n "Pixels.";
        GrassHeavy "DetailVertices" "Counts as detailed from" [300.0] 1.0 65535.0 w "Points in the model.";
        GrassHeavySoon "DetailStrength" "Detailed ones go sooner" [1.0] 0.0 10.0 n "";
    }
    "Grass.Main" {
        GrassWide "ScaleX" "Width" [1.0] 0.1 5.0 n "";
        GrassDeep "ScaleY" "Depth" [1.0] 0.1 5.0 n "";
        GrassTall "ScaleZ" "Height" [1.0] 0.1 5.0 n "";
        GrassCasts "CastShadows" "Casts shadows" [0.0] 0.0 1.0 b "With Physical lighting.";
        GrassCastsFar "CastShadowsReach" "Shadows up to" [450.0] 50.0 10000.0 n "In game units.";
    }
    "Grass.GPUGrass" {
        BladeOn "Enabled" "Thousands of blades" [0.0] 0.0 1.0 b "The near grass as blades instead of pictures on cards.";
        BladeKeep "KeepCards" "Keep the cards too" [0.0] 0.0 1.0 b "";
        BladeFar "BladeDistance" "Reach" [7000.0] 0.0 20000.0 n "In game units; cards beyond.";
        BladeDense "Density" "Clumps per tuft" [1.0] 1.0 6.0 n "";
        BladeExtra "ExtraRadius" "Extra clumps stand within" [60.0] 0.0 300.0 n "In game units.";
        BladeMany "Blades" "Blades near you" [64.0] 1.0 128.0 w "In each clump.";
        BladeManyFar "BladesFar" "Blades far off" [8.0] 1.0 128.0 w "";
        BladeNear "LodNear" "All of them up to" [600.0] 0.0 20000.0 n "";
        BladeThin "LodFar" "Fewest from" [2500.0] 0.0 20000.0 n "";
        BladeCurves "DetailDistance" "Curved up to" [1200.0] 0.0 20000.0 n "";
        BladeCover "Coverage" "How bushy" [1.0] 0.2 6.0 n "";
        BladePixel "MinPixelWidth" "Never thinner than" [0.75] 0.0 4.0 n "Pixels.";
        BladeTall "HeightScale" "Height" [0.9] 0.2 2.0 n "";
        BladeShort "LengthMin" "Shortest blade" [0.4] 0.1 1.0 n "A share of the plant's height.";
        BladeReach "TipReach" "Tips reach out" [1.0] 0.2 2.0 n "";
        BladeSpread "Spread" "Roots stand apart" [0.15] 0.0 1.0 n "";
        BladeBend "Bend" "Bow" [0.5] 0.0 1.0 n "";
        BladeKink "Kink" "Kinks" [0.5] 0.0 2.0 n "";
        BladeDroop "Droop" "Droop" [0.5] 0.0 1.0 n "";
        BladeFlutter "Flutter" "Flutter" [0.15] 0.0 2.0 n "";
        BladeVary "Variation" "Lighter and darker blades" [0.2] 0.0 1.0 n "";
        BladeTip "TipLift" "Warmer tips" [0.3] 0.0 1.0 n "";
        BladeColour "Saturation" "Colour" [1.0] 0.0 2.0 n "";
    }
    "HandBlood.Status" {
        HandsOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "PBR.Metal" {
        MetalOn "MetalOn" "Metal by its colour" [1.0] 0.0 1.0 b "For what has no _rmaos map.";
        MetalHeld "FirstPerson" "In your hands" [1.0] 0.0 1.0 n "";
        MetalWorld "World" "In the world" [0.5] 0.0 1.0 n "Of what no material class names.";
        MetalFar "FadeDistance" "Seen up to" [0.0] 0.0 4000.0 n "Game units. 0: as far as highlights are.";
        MetalBare "GreyMetal" "Grey parts in your hands" [0.45] 0.0 1.0 n "Where the game's highlight mask is bare.";
        MetalBareWorld "WorldGreyMetal" "Grey parts in the world" [0.0] 0.0 1.0 n "";
        MetalTintFrom "ColourStart" "Too colourful from" [0.25] 0.0 1.0 n "Colour beyond this is paint or rust.";
        MetalTintTo "ColourEnd" "Never metal from" [0.55] 0.0 1.0 n "";
        MetalRough "Roughness" "Roughness of bare metal" [0.36] 0.05 1.0 n "";
        MetalPolish "PolishedRoughness" "Roughness of polished metal" [0.16] 0.05 1.0 n "";
        MetalMirror "Reflections" "Reflections" [0.75] 0.0 4.0 n "";
        MetalSharp "SharpSky" "Sharper reflections" [0.5] 0.0 1.0 n "";
        MetalAround "CubeReflections" "Reflects what is round it" [1.0] 0.0 1.0 n "0: only the light's average colour.";
        MetalCoat "Clearcoat" "Lacquer" [0.0] 0.0 1.0 n "";
        MetalPearl "Pearlescence" "Pearl" [0.0] 0.0 1.0 n "Its colour turns with the angle.";
    }
    "PBR.EnvMaps" {
        ChromeLit "Lighting" "Chrome follows the light" [0.45] 0.0 1.0 n "The game's own reflections on guns, glass and props.";
        ChromeMuch "Strength" "Strength" [1.2] 0.0 8.0 n "";
        ChromeMetal "WithMetal" "Over metal" [0.25] 0.0 1.0 n "Metal reflects its surroundings already.";
        ChromeAround "CubeReflections" "Shows what is really round it" [1.0] 0.0 1.0 n "";
        ChromeData "FromGameData" "Metal is what the game has chromed" [0.0] 0.0 1.0 b "Instead of by its colour.";
        ChromeNoMask "FromGameDataNoMask" "All over, where it has no mask" [1.0] 0.0 1.0 n "";
        ChromeShare "FromGameDataAmount" "How much of that is metal" [0.5] 0.0 1.0 n "";
    }
    "PBR.MaterialRules" {
        RulesOn "Enabled" "Classes by name" [1.0] 0.0 1.0 b "Guns, glass, wood, rock and so on, by the table VegasShaders.materials.txt.";
    }
    "PBR.Rmaos" {
        MapsOn "Enabled" "Material maps" [1.0] 0.0 1.0 b "Uses the _rmaos.dds beside a texture.";
        MapsLive "On" "Show them" [1.0] 0.0 1.0 b "To compare.";
        MapsMetal "MetalFromMap" "Metal from the map" [1.0] 0.0 1.0 b "";
        MapsShine "SpecularFromMap" "Reflections from the map" [1.0] 0.0 1.0 b "";
        MapsShade "Occlusion" "Shade from the map" [1.0] 0.0 1.0 n "";
    }
    "PBR.MicroShadow" {
        CreviceOn "Enabled" "Crevices take the light too" [0.0] 0.0 1.0 b "Sun and lamps reach into cracks less, by the _rmaos map.";
        CreviceMuch "Strength" "Strength" [1.0] 0.0 3.0 n "";
        CreviceLeast "Bounce" "Least light in a crevice" [0.3] 0.0 1.0 n "";
    }
    "Terrain.Erosion" {
        GullyOn "Enabled" "Gullies on far slopes" [0.0] 0.0 1.0 b "";
        GullyDeep "Depth" "Depth" [1.0] 0.0 4.0 n "";
        GullyWide "Spacing" "Spacing" [1024.0] 128.0 16384.0 n "In game units.";
        GullyDark "GullyDarkening" "Darker floors" [0.35] 0.0 1.0 n "";
        GullyNear "NearDistance" "Fewer nearer than" [8000.0] 0.0 200000.0 n "";
        GullyFar "FarDistance" "In full from" [40000.0] 0.0 400000.0 n "";
        GullyLeast "NearStrength" "Near mountains keep" [0.15] 0.0 1.0 n "";
        GullyFine "FarDetail" "Finer ones far away" [1.0] 0.0 1.0 n "";
    }
    "Terrain.LOD" {
        FarNoise "LODNoiseScale" "Patches on far land" [0.7] 0.0 1.0 n "";
        FarNoiseSize "LODNoiseTile" "Their size" [2.7] 0.1 10.0 n "Higher: smaller.";
    }
    "Terrain.LODBlending" {
        FarOn "Enabled" "Match far land to near" [0.0] 0.0 1.0 b "";
        FarLight "Brightness" "Brightness of far land" [1.0] 0.01 5.0 n "";
        FarGamma "Gamma" "Gamma of far land" [1.0] 0.1 3.0 n "";
        FarPlain "DisableVertexColors" "Near land without painted tints" [0.0] 0.0 1.0 b "";
    }
    "Specular.Status" {
        SheenOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Specular.Exterior/Rain" {
        SheenSun "SunStrength" "The sun's" [0.6, 0.6] 0.0 4.0 n "";
        SheenRough "Roughness" "Roughness" [0.8, 0.55] 0.05 1.0 n "";
        SheenSky "SkyReflections" "The sky's" [0.3, 0.4] 0.0 4.0 n "";
        SheenFar "DistanceFade" "Gone at" [30000.0, 30000.0] 500.0 300000.0 n "In game units.";
        SheenCalm "SpecularAA" "Steadies far shapes" [1.0, 1.0] 0.0 1.0 n "";
        SheenBase "Reflectance" "Head on" [0.04, 0.04] 0.0 0.2 n "";
    }
    "Skin.Main" {
        SkinGame "VanillaMatchedHighlights" "Highlights as strong as the game's" [0.0] 0.0 1.0 n "";
        SkinSky "SkyReflection" "Sky at glancing angles" [1.0] 0.0 2.0 n "";
        SkinRain "RainWetness" "Wet in the rain" [0.5] 0.0 1.0 n "";
    }
    "Water.Placed" {
        PoolWaves "waveWidth" "Wave size" [0.8] 0.1 4.0 n "Higher: smaller, closer waves.";
        PoolChop "choppiness" "Choppiness" [0.5] 0.0 3.0 n "";
        PoolSpeed "waveSpeed" "Wave speed" [0.7] 0.0 4.0 n "";
        PoolMirror "reflectivity" "Reflections" [0.0] 0.0 2.0 n "";
        PoolBend "refractionPower" "Bending" [0.2] 0.0 2.0 n "";
        PoolMurk "turbidity" "Murkiness" [1.0] 0.0 10.0 n "";
        PoolDark "depthDarkness" "Darkens with depth" [10.0] 0.0 20.0 n "";
        PoolShore "shoreFactor" "Soft shore" [6.0] 0.0 8.0 n "";
        PoolWash "shoreMovement" "Shore movement" [0.6] 0.0 4.0 n "";
    }
    "WetnessEffects.Raindrops" {
        RingsAll "EnableRaindropFx" "Drops on the ground" [1.0] 0.0 1.0 b "";
        RingsOn "EnableRipples" "Rings" [1.0] 0.0 1.0 b "";
        RingsFar "RaindropFxRange" "Seen up to" [1000.0] 0.0 4096.0 n "In game units.";
        RingsGrid "RaindropGridSize" "Space between drops" [4.0] 1.0 32.0 n "";
        RingsEvery "RaindropInterval" "Seconds between drops" [1.0] 0.1 4.0 n "";
        RingsChance "RaindropChance" "How many" [0.5] 0.0 1.0 n "";
        RingsMuch "RippleStrength" "Strength of rings" [1.0] 0.0 3.0 n "";
        RingsWide "RippleRadius" "Size of rings" [1.0] 0.1 2.0 n "";
        RingsThick "RippleBreadth" "Width of rings" [0.5] 0.05 1.0 n "";
        RingsLast "RippleLifetime" "Seconds a ring lasts" [0.5] 0.05 4.0 n "";
    }
    "Skin.SSS" {
        DiscThrough "Transmission" "Light through ears by thickness" [0.0] 0.0 1.0 b "Needs the sun's shadows.";
    }
    "BloomLegacy.Status" {
        OldBloomOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "BloomLegacy.Exteriors/Interiors" {
        OldBloomMuch "BloomIntensity" "Strength" [1.4, 1.4] 0.0 5.0 n "";
        OldBloomColour "BloomSaturation" "Colour" [1.2, 1.2] 0.0 3.0 n "";
        OldBloomLuma "Luminance" "Brightness it expects" [0.06, 0.06] 0.0 1.0 n "Lower: more of the picture glows.";
        OldBloomMiddle "MiddleGray" "Middle grey" [0.18, 0.18] 0.0 1.0 n "";
        OldBloomScene "OriginalIntensity" "The picture under it" [1.0, 1.0] 0.0 2.0 n "";
        OldBloomSceneColour "OriginalSaturation" "The picture's colour" [1.0, 1.0] 0.0 2.0 n "";
        OldBloomWhite "WhiteCutOff" "White from" [0.8, 0.8] 0.01 5.0 n "";
    }
    "DitherBuster.Status" {
        SteadyOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "DitherBuster.Main" {
        SteadyMuch "Strength" "Strength" [1.0] 0.0 1.0 n "";
        SteadyMask "MaskPower" "Finds edges" [0.5] 0.0 2.0 n "Higher: more of them.";
        SteadyDots "DitherThreshold" "Lone pixels stand out by" [0.08] 0.0 1.0 n "0: they stay.";
        SteadyWide "Radius" "Along the edge" [1.0] 0.0 3.0 n "In pixels.";
        SteadySoft "GateSoftness" "Softer choice" [0.0] 0.0 1.0 n "";
    }
    "AmbientOcclusion.Skylighting" {
        RoofOn "Enabled" "On" [0.0] 0.0 1.0 b "Outdoors, under roofs, porches and bridges.";
        RoofMuch "Strength" "Strength" [1.0] 0.0 1.0 n "";
        RoofFar "Distance" "Looks up as far as" [800.0] 64.0 4000.0 n "In game units.";
        RoofShare "ShareApply" "The sky's share only" [1.0] 0.0 1.0 b "Off: the whole picture there.";
        RoofOpenAt "OpenThreshold" "Open from" [0.85] 0.5 1.0 n "This much sky seen counts as open.";
        RoofScale "AmbientScale" "The sky against the sun" [1.0] 0.0 10.0 n "";
        RoofSoft "SoftWidth" "Softness of the edge" [40.0] 1.0 500.0 n "In game units.";
        RoofMirror "Reflections" "Reflections of the sky too" [0.0] 0.0 1.0 b "";
        RoofMirrorLeast "MinReflection" "Of them stays" [0.1] 0.0 1.0 n "";
        RoofCap "LightCap" "Takes at most" [0.1] 0.0 10.0 n "In shares of the sky's light. 0: no limit.";
        RoofSides "OpenSides" "Light from open sides" [1.0] 0.0 1.0 n "";
    }
    "POM.Main" {
        ReliefMuch "HeightMapScale" "Depth of bumps on things" [0.4] 0.0 2.0 n "0.4: as the map has it.";
    }
    "ShadowsExteriors.TerrainShadows" {
        HillsOn "Enabled" "On" [0.0] 0.0 1.0 b "";
        HillsMuch "Strength" "Of the sunlight they take" [1.0] 0.0 1.0 n "";
        HillsSharp "Contrast" "Sharpness of the edge" [1.5] 0.5 8.0 n "";
    }
    "ShadowsInteriors.Forward" {
        LampShadeMuch "Strength" "How dark lamps' shadows are" [1.0] 0.0 1.0 n "";
    }
    "Reflections.RT" {
        HeldMirror "Weapon" "The gun in your hands" [0.65] 0.0 2.0 n "By the surroundings, without rays.";
        HeldMetal "WeaponMetal" "Of its metal" [1.0] 0.0 1.0 n "";
        HeldRough "WeaponRoughness" "Its roughness" [0.28] 0.02 1.0 n "";
        HeldHands "WeaponHands" "Hands and gloves too" [0.0] 0.0 1.0 b "";
    }
    "Reflections.RT#Rays" {
        RayMirrorOn "Enabled" "Trace rays" [0.0] 0.0 1.0 b "Reflects what is off the screen too: behind you, round a corner.";
        RayMirrorOnly "RaysOnly" "By rays alone" [1.0] 0.0 1.0 b "Off: the screen's own picture first.";
        RayMirrorMetal "MetalBounce" "Shining metal in it reflects too" [0.5] 0.0 1.0 n "Up to this roughness. 0: it does not.";
        RayMirrorRough "MaxRoughness" "Rays up to a roughness of" [0.5] 0.02 1.0 n "";
        RayMirrorFar "Distance" "Reach of a ray traced" [6000.0] 200.0 30000.0 n "In game units.";
        RayMirrorNear "ScreenTolerance" "The screen's colour within" [0.02] 0.002 0.2 n "Taken where what a ray meets is on screen, this share of its distance.";
        RayMirrorLight "EstimateBrightness" "Brightness of what is off screen" [1.0] 0.0 4.0 n "";
        RayMirrorSun "SunShadows" "The sun's shadows there" [1.0] 0.0 1.0 b "";
        RayMirrorLamps "HitLamps" "Lamps there" [1.0] 0.0 1.0 b "";
        RayMirrorTorch "HitFlashlight" "Your flashlight there" [1.0] 0.0 1.0 b "";
        RayMirrorSeen "VisibleNormals" "Even gloss" [1.0] 0.0 1.0 b "Less noise on rough things.";
        RayMirrorShare "RayReuse" "Rough pixels share rays" [0.0] 0.0 1.0 b "";
        RayMirrorShareFrom "ReuseRoughness" "From a roughness of" [0.2] 0.0 1.0 n "";
        RayMirrorSky "SkyPanorama" "The real sky" [1.0] 0.0 1.0 b "Where a ray meets nothing. Off: its plain colours.";
        RayMirrorGrid "HitAmbientGrid" "The light grid lights it" [1.0] 0.0 1.0 b "Needs Ambient Light's.";
        RayMirrorPictures "HitTextures" "Textures there" [1.0] 0.0 1.0 b "Off: plain colours.";
        RayMirrorOwn "ShadeOffscreen" "Lit where it stands" [1.0] 0.0 1.0 b "Off: by the surroundings round you.";
        RayMirrorGlow "GlowBrightness" "Glowing things" [3.0] 0.0 16.0 n "";
        RayMirrorTouch "ContactSharpness" "Blur where things touch" [0.3] 0.05 1.0 n "";
        RayMirrorTouchBy "ContactSpread" "Blurred in full from" [0.5] 0.01 4.0 n "A share of your distance.";
        RayMirrorQuarter "RoughShare" "A quarter of the rays from" [0.3] 0.0 1.0 n "A roughness.";
        RayMirrorReach "RoughReach" "Reach on rough things" [0.35] 0.0 0.99 n "0: the whole of it.";
        RayMirrorClean "Denoiser" "Clean the noise" [1.0] 0.0 1.0 b "";
        RayMirrorKeep "DenoiserHistory" "Over frames" [32.0] 1.0 128.0 n "";
        RayMirrorKeepSmooth "DenoiserMirrorHistory" "Over frames on mirrors" [4.0] 1.0 128.0 n "";
        RayMirrorBlur "DenoiserBlur" "Widest blur" [10.0] 0.0 32.0 n "";
        RayMirrorLag "DenoiserAntiLag" "Lets go of old light at" [2.5] 0.5 16.0 n "";
        RayMirrorEdges "MirrorJitter" "Fine edges in mirrors" [1.0] 0.0 2.0 w "";
        RayMirrorEdgesKeep "MirrorJitterHistory" "Over frames there" [8.0] 2.0 32.0 n "";
    }
    "~Main.Quality" {
        GearSkin "GearWeatherSkin" "Of it on bare skin" [0.5] 0.0 1.0 n "";
        GearSize "GearWeatherScale" "Size of the blotches" [3.0] 0.5 20.0 n "In game units.";
    }
    "CloudShadows.Main" {
        FlatShadeWater "WaterShadows" "On water too" [0.0] 0.0 1.0 b "";
        FlatShadeDeep "WaterDeepShare" "Of it on deep water" [0.2] 0.0 1.0 n "";
    }
    "ShadowsExteriors.RT" {
        RaySunFar "Range" "Traced up to" [6000.0] 500.0 30000.0 n "In game units; the shadow maps take over there.";
        RaySunOff "NormalBias" "Rays start off the surface by" [2.0] 0.0 16.0 n "";
        RaySunOffFar "NormalBiasPerUnit" "And by the distance times" [0.0005] 0.0 0.01 n "";
        RaySunStart "StartBias" "And toward the sun by" [1.0] 0.0 16.0 n "";
        RaySunLong "RayLength" "Reach of a ray" [30000.0] 1000.0 60000.0 n "";
        RaySunNearest "NearestBlocker" "Edges by the nearest thing" [0.0] 0.0 1.0 b "A little slower.";
        RaySunLeaves "LeafTransmission" "Light through leaves" [0.0] 0.0 1.0 n "";
        RaySunTouch "ContactShadows" "Small shadows where things touch" [1.0] 0.0 1.0 n "";
        RaySunTouchLong "ContactLength" "Reach of those" [24.0] 1.0 128.0 n "In pixels.";
        RaySunKeep "DenoiserHistory" "Smoothed over frames" [32.0] 1.0 64.0 n "";
        RaySunBlur "DenoiserMaxRadius" "Widest soft edge" [32.0] 1.0 64.0 n "In pixels.";
    }
    "ShadowsInteriors.RT" {
        RayLampTouch "ContactShadows" "Small shadows where things touch" [1.0] 0.0 1.0 n "";
        RayLampTouchLong "ContactLength" "Reach of those" [24.0] 1.0 128.0 n "In pixels.";
        RayLampKeep "DenoiserHistory" "Smoothed over frames" [32.0] 1.0 64.0 n "";
        RayLampKeepRest "ManyLightsHistory" "The other lamps' over frames" [16.0] 1.0 64.0 n "";
        RayLampBlur "DenoiserMaxRadius" "Widest soft edge" [32.0] 1.0 64.0 n "In pixels.";
    }
    "AmbientOcclusion.RT" {
        RayOpenOn "Enabled" "Trace the occlusion" [0.0] 0.0 1.0 b "By what is really round a place, on screen or not.";
        RayOpenRays "RayCount" "Rays a pixel" [2.0] 1.0 16.0 w "";
        RayOpenFar "Distance" "Reach" [120.0] 8.0 1000.0 n "In game units.";
        RayOpenCuts "AOAlpha" "Fences and leaves" [1.0] 0.0 2.0 w "0: left out, 1: as if they had no holes, 2: by their holes.";
        RayOpenPart "Interleave" "A pixel in" [1.0] 1.0 4.0 w "1, 2 or 4 a frame; the others keep their last.";
        RayRoundClean "Denoise" "Clean the noise" [1.0] 0.0 1.0 b "";
        RayRoundWide "DenoiseKernel" "Width of that" [3.0] 3.0 5.0 w "3 or 5.";
        RayRoundFade "RtFarFade" "Fades out far away" [1.0] 0.0 1.0 b "";
        RayBounceOn "GI" "Trace the bounce light" [0.0] 0.0 1.0 b "Sunlit walls tint what is beside them, on screen or not.";
        RayBounceFar "GIDistance" "Reach of its rays" [1500.0] 100.0 8000.0 n "In game units.";
        RayBounceOff "GIOffscreen" "By the sun and the lamps" [1.0] 0.0 1.0 n "";
        RayBounceScreen "GIScreenLight" "Take the picture's light" [0.0] 0.0 1.0 b "Where a ray ends on screen.";
        RayBounceLamps "GIGameLamps" "Lamps too" [1.0] 0.0 1.0 b "";
        RayBounceMost "GIClamp" "Brightest a ray brings" [1.0] 0.05 4.0 n "";
        RayBounceGlow "GlowGI" "Glowing things light too" [0.0] 0.0 4.0 n "";
        RayBounceAround "GIAmbient" "The light round about bounces" [0.0] 0.0 1.0 n "";
        RayBounceSky "GISky" "The sky's light" [0.0] 0.0 1.0 n "Where a ray meets nothing.";
        RayBounceLag "GIDenoiseAntiLag" "Lets go of old light at" [3.0] 0.0 16.0 n "";
        RayBounceAgain "RadianceCache" "Light that bounces more than once" [0.0] 0.0 1.0 b "From the light grid; needs Ambient Light's.";
        RayBounceAgainMuch "CacheStrength" "Of it" [1.0] 0.0 2.0 n "";
    }
    "VolumetricLight.RT#Rays" {
        RayAirRays "RaysPerCell" "Rays a pixel" [2.0] 1.0 8.0 w "";
        RayAirFar "Range" "Traced up to" [8000.0] 500.0 20000.0 n "In game units; the shadow maps beyond.";
        RayAirFade "FadeLength" "Gives way over" [1000.0] 1.0 8000.0 n "In game units.";
        RayAirLong "RayLength" "Reach of its rays" [20000.0] 100.0 60000.0 n "In game units.";
    }
    "PBR.Main/Night/Interiors/Rain/NightRain" {
        SkyLightScale "SkylightingScale" "Sky light" [0.5, 0.5, 0.0, 0.5, 0.5] 0.0 3.0 n "Light in the sky's own colours, over the ambient light.";
        SkyLightColour "SkylightingSaturation" "Sky light's colour" [1.0, 1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "";
    }
    "Terrain.Main/Night/Rain/NightRain" {
        LandSkyLight "SkylightingScale" "Sky light" [0.5, 0.5, 0.5, 0.5] 0.0 3.0 n "";
        LandSkyColour "SkylightingSaturation" "Sky light's colour" [1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "";
        SkyAlongLand "SkylightingDirectionality" "Sky light the ground's own way" [0.6, 0.6, 0.6, 0.6] 0.0 1.0 n "With Sky light by direction (Materials). 0: straight up.";
    }
    "MotionBlur.FirstPersonView" {
        BlurFirstWide "GaussianWeight" "Even smear" [6.0] 0.1 30.0 n "Lower: only a faint far end.";
    }
    "MotionBlur.ThirdPersonView" {
        BlurThirdWide "GaussianWeight" "Even smear" [6.0] 0.1 30.0 n "";
    }
    "Flashlight.Interiors" {
        TorchRoomMuch "Dimmer" "Brightness" [-1.0] -1.0 50.0 n "Indoors. -1 here and below: as above.";
        TorchRoomFar "Distance" "Reach" [-1.0] -1.0 12000.0 n "";
        TorchRoomWide "Angle" "Width" [-1.0] -1.0 63.0 n "";
        TorchRoomRed "ColorR" "Red" [-1.0] -1.0 10.0 n "";
        TorchRoomGreen "ColorG" "Green" [-1.0] -1.0 10.0 n "";
        TorchRoomBlue "ColorB" "Blue" [-1.0] -1.0 10.0 n "";
        TorchRoomNear "NearFade" "Fades out nearer than" [-1.0] -1.0 1000.0 n "";
        TorchRoomSpot "HotspotLimit" "Evens out the hot spot" [-1.0] -1.0 10.0 n "";
    }
    "Cinema.Main" {
        FilmBars "AspectRatio" "Black bars: picture's shape" [2.35] 1.0 4.0 n "Width over height of what stays. 1: none.";
        FilmBarsWhen "Mode" "Bars when" [3.0] 0.0 4.0 w "0 always, 1 not while you talk to someone, 2 only then, 3 never here, 4 as 2.";
    }
    "Tonemapping.Main/Night/Interiors" {
        MapSky "SkyMultiplier" "Sky" [0.6, 1.0, 1.0] 0.0 3.0 n "How bright the sky is. Needs the Sky page on.";
        MapWeatherContrast "WeatherContrast" "Weather's own contrast" [0.0, 0.0, 0.0] 0.0 2.0 n "";
        MapTint "ToneMappingColor" "Weather's own tint" [1.0, 1.0, 1.0] 0.0 2.0 n "";
    }
    "Sky.Status" {
        SkyOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "Sky.Main" {
        SkyThick "AthmosphereThickness" "Air at the horizon" [2.0] 0.0 10.0 n "";
        SkyWide "SunInfluence" "Sun's side" [1.0] 0.1 10.0 n "How wide a side of the sky the sun lights.";
        SkySunMuch "SunStrength" "Glow of a low sun" [1.0] 0.0 5.0 n "";
        SkyGlare "GlareStrength" "Glare of the sun" [1.0] 0.1 5.0 n "Higher: less of it.";
        SkyStars "StarStrength" "Stars" [1.0] 0.0 5.0 n "";
        SkyTwinkle "StarTwinkle" "Twinkling" [1.0] 0.0 5.0 n "How fast the stars twinkle.";
        SkyMoon "MoonBrightness" "Moon" [1.0] 0.0 4.0 n "The disc, and its light on the world.";
        SkyDisk "UseSunDiskColor" "Sun's glow in the disc's colour" [0.0] 0.0 1.0 b "";
        SkySunsetR "SunsetR" "Sunset: red" [0.5] 0.0 1.0 n "";
        SkySunsetG "SunsetG" "Sunset: green" [0.0] 0.0 1.0 n "";
        SkySunsetB "SunsetB" "Sunset: blue" [0.03] 0.0 1.0 n "";
        SkyColorLook "ColorLook" "Colours below" [1.0] 0.0 1.0 b "All of the tints, the colourfulness and the sunset's boost.";
        SkyDayR "TintDayR" "Day: red" [0.55] 0.0 2.0 n "";
        SkyDayG "TintDayG" "Day: green" [0.78] 0.0 2.0 n "";
        SkyDayB "TintDayB" "Day: blue" [1.0] 0.0 2.0 n "";
        SkyNightR "TintNightR" "Night: red" [1.0] 0.0 2.0 n "";
        SkyNightG "TintNightG" "Night: green" [1.0] 0.0 2.0 n "";
        SkyNightB "TintNightB" "Night: blue" [1.0] 0.0 2.0 n "";
        SkyLowDayR "TintHorizonDayR" "Horizon by day: red" [1.0] 0.0 2.0 n "";
        SkyLowDayG "TintHorizonDayG" "Horizon by day: green" [1.0] 0.0 2.0 n "";
        SkyLowDayB "TintHorizonDayB" "Horizon by day: blue" [1.0] 0.0 2.0 n "";
        SkyLowNightR "TintHorizonNightR" "Horizon at night: red" [1.0] 0.0 2.0 n "";
        SkyLowNightG "TintHorizonNightG" "Horizon at night: green" [1.0] 0.0 2.0 n "";
        SkyLowNightB "TintHorizonNightB" "Horizon at night: blue" [1.0] 0.0 2.0 n "";
        SkyReach "TintGradientHeight" "Horizon's colour reaches" [0.3] 0.01 1.0 n "0.3: about 17 degrees up. 1: overhead.";
        SkyTintKeep "TintKeepsBrightness" "Tints keep the brightness" [1.0] 0.0 1.0 b "";
        SkyColourDay "SaturationDay" "Colourfulness by day" [1.6] 0.0 2.0 n "";
        SkyColourNight "SaturationNight" "Colourfulness at night" [1.0] 0.0 2.0 n "";
    }
    "Sky.Physical" {
        SkyAir "Enabled" "Real air" [1.0] 0.0 1.0 b "Blue overhead, pale at the horizon, red and gold as the sun sets.";
        SkyAirMuch "Brightness" "Brightness" [1.0] 0.0 4.0 n "Against the weather's own sky.";
        SkyAirWeather "WeatherTint" "Keeps the weather's colours" [0.35] 0.0 1.0 n "";
        SkyAirHaze "Haze" "Haze" [1.0] 0.0 10.0 n "A wider, whiter glow round the sun and a paler horizon.";
        SkyMany "MultipleScattering" "Light scattered more than once" [0.0] 0.0 1.0 b "A paler, softer sky low down.";
        SkyLand "GroundAlbedo" "Light back from the land" [0.3] 0.0 1.0 n "With the line above.";
        SkyLights "LightsObjects" "This sky lights the world" [0.0] 0.0 1.0 b "Instead of the weather's own sky colours.";
    }
    "Sky.Clouds" {
        SkyCloudSeen "Transparency" "Opacity" [1.0] 0.0 1.0 n "";
        SkyCloudLight "Brightness" "Brightness" [1.0] 0.0 3.0 n "";
        CloudBump "UseNormals" "Clouds are lit by their shape" [0.0] 0.0 1.0 b "Needs cloud textures made for it.";
    }
    "HandBlood.Main" {
        HandsHit "PerHit" "Blood from each hit" [0.35] 0.0 1.0 n "More the nearer.";
        HandsReach "Reach" "Within" [220.0] 10.0 1000.0 n "In game units.";
        HandsDry "DryTime" "Seconds to dry" [90.0] 1.0 3600.0 n "";
        HandsFade "FadeTime" "Seconds to wear off" [600.0] 0.0 36000.0 n "0: it stays. Water washes it off.";
        HandsCell "CellSize" "Size of the drops" [1.5] 0.2 20.0 n "";
        HandsRed "ColorR" "Red" [0.11] 0.0 1.0 n "Until the game's own blood is seen.";
        HandsGreen "ColorG" "Green" [0.012] 0.0 1.0 n "";
        HandsBlue "ColorB" "Blue" [0.012] 0.0 1.0 n "";
        HandsLight "Brightness" "Brightness" [1.0] 0.05 2.0 n "";
        HandsRun "Run" "How far drops run" [1.0] 0.0 2.0 n "";
        HandsRunTime "RunTime" "Seconds they run" [4.0] 0.1 60.0 n "";
        HandsShow "DebugView" "Always covered" [0.0] 0.0 1.0 b "To see it without a fight.";
    }
    "Footprints.Main" {
        PrintsOn "Enabled" "On" [1.0] 0.0 1.0 b "";
        PrintsShape "Shape" "Shape of your boots" [1.0] 0.0 1.0 b "The soles you wear.";
        PrintsSand "Sand" "In sand and dirt" [1.0] 0.0 1.0 b "";
        PrintsDeep "SandStrength" "How deep" [1.0] 0.0 3.0 n "";
        PrintsStay "SandFadeSeconds" "Seconds they stay" [90.0] 5.0 3600.0 n "";
    }
    "Cloth.Main" {
        CoatTop "HeightTop" "Coats held above" [95.0] 0.0 200.0 n "Units over the feet.";
        CoatLow "HeightBottom" "Loosest at" [25.0] 0.0 200.0 n "";
        CoatLegs "LegCut" "Still below" [14.0] 0.0 100.0 n "Boots and ankles.";
        CoatPin "PinFraction" "Top part that stays" [0.4] 0.0 0.9 n "";
        CoatDrag "MotionDrag" "Trails as you walk" [0.1] 0.0 1.0 n "";
        CoatMost "MotionMax" "Trails at most" [30.0] 0.0 100.0 n "";
        CoatSpring "MotionSpring" "Swings back" [1.5] 0.1 10.0 n "Swings a second.";
        CoatDamp "MotionDamping" "Settles" [0.25] 0.02 1.0 n "";
        CoatStride "StrideSwing" "Swish of your steps" [6.0] 0.0 40.0 n "";
        CoatStep "StrideLength" "Units a swish" [250.0] 20.0 1000.0 n "";
        CoatTurn "TurnLag" "Lags behind a turn" [0.12] 0.0 1.0 n "Seconds.";
        CoatRooms "MotionIndoors" "Indoors too" [1.0] 0.0 1.0 b "";
        CoatGap "LimbGap" "Off the legs by" [1.0] 0.0 20.0 n "Before it moves.";
        CoatFade "LimbFade" "Fully after" [6.0] 0.1 40.0 n "";
        CoatWalk "WalkSim" "Coats hang from the hips" [1.0] 0.0 1.0 b "Off: they ride the legs.";
        CoatHang "WalkHang" "How fully" [1.0] 0.0 1.0 n "";
        CoatWalkSpring "WalkSpring" "Hem swings back" [1.4] 0.1 10.0 n "";
        CoatWalkDamp "WalkDamping" "Hem settles" [0.2] 0.02 1.0 n "";
        CoatWalkDrag "WalkDrag" "Air holds the hem" [1.0] 0.0 5.0 n "";
        CoatMargin "WalkLegMargin" "Kept off your legs by" [1.5] 0.0 10.0 n "";
        CoatSwing "WalkMaxSwing" "Swings at most" [25.0] 0.0 100.0 n "";
        CoatAngle "WalkMaxAngle" "And at most" [35.0] 0.0 90.0 n "Degrees.";
        CoatCap "WalkDragCap" "Air's hold stops growing at" [180.0] 10.0 1000.0 n "Units a second.";
        CoatSmooth "WalkHemSmooth" "Hem moves as one" [1.0] 0.0 1.0 n "";
        CoatStill "StillWeights" "Poles and ropes stay still" [1.0] 0.0 1.0 b "";
        CoatAuto "AutoDetect" "Find coats by their shape" [0.0] 0.0 1.0 b "";
        CoatShare "AutoShare" "Hanging part needed" [2.0] 0.0 50.0 n "Percent.";
        ClothWayX "WindDirX" "Own wind: east" [1.0] -1.0 1.0 n "Used when it does not follow the weather.";
        ClothWayY "WindDirY" "Own wind: north" [0.0] -1.0 1.0 n "";
        ClothWayZ "WindDirZ" "Own wind: up" [0.0] -1.0 1.0 n "";
        ClothWeather "UseGameWind" "Follows the weather's wind" [1.0] 0.0 1.0 b "";
        CoatBones "UseSkeleton" "What hangs is told by the body" [1.0] 0.0 1.0 b "What stands off the legs, under the hips. Off: by height, as below. For clothes put on afterwards.";
        CoatMask "SkinMask" "Else by height over" [1.0] 1.0 2.0 w "1: your feet, 2: the garment's own lower edge.";
    }
    "Cloth.Interiors" {
        ClothRoomOn "Enabled" "Cloth sways indoors" [0.0] 0.0 1.0 b "";
        ClothRoomMuch "Strength" "How much" [1.0] 0.0 2.0 n "";
        ClothRoomWind "WindIntensity" "How far" [2.0] 0.0 12.0 n "";
        ClothRoomSpeed "WindSpeed" "Speed" [80.0] 0.0 400.0 n "";
        ClothRoomWave "Wavelength" "Length of a sway" [400.0] 16.0 1000.0 n "";
        ClothRoomQuick "FlutterSpeed" "Quiver: speed" [0.8] 0.0 6.0 n "";
        ClothRoomQuiver "FlutterAmount" "Quiver" [0.1] 0.0 1.0 n "";
        ClothRoomRipple "RippleAmount" "Billows" [0.3] 0.0 1.0 n "";
    }
    "PipboyFit.Main" {
        FitOn "Enabled" "On" [1.0] 0.0 1.0 b "Takes effect when your outfit next changes or the game starts.";
        FitMuch "Strength" "How much" [1.0] 0.0 1.0 n "";
        FitKnee "Knee" "Starts at" [0.7] 0.0 0.99 n "A share of the casing's inside.";
        FitFall "Falloff" "Eases over" [2.0] 0.0 10.0 n "";
        FitFrom "Start" "Casing from" [4.5] 0.0 30.0 n "Units from the elbow.";
        FitTo "End" "Casing to" [17.0] 0.0 30.0 n "";
        FitMidY "CenterY" "Middle across" [0.1] -10.0 10.0 n "";
        FitMidZ "CenterZ" "Middle up" [0.4] -10.0 10.0 n "";
        FitWideY "RadiusY" "Inside across" [2.6] 0.5 10.0 n "";
        FitWideZ "RadiusZ" "Inside up" [2.6] 0.5 10.0 n "";
        FitWrist "WristScale" "Narrows at the wrist to" [0.6] 0.1 1.0 n "";
        FitAxis "Axis" "Axis along the arm" [0.0] 0.0 2.0 w "0 x, 1 y, 2 z.";
        FitPower "PowerArmor" "In power armor too" [1.0] 0.0 1.0 b "";
        FitThird "ThirdPerson" "In third person too" [1.0] 0.0 1.0 b "";
    }
    "PBR.LampFalloff" {
        PoolOut "Exterior" "Pools of light outdoors" [0.0] 0.0 1.0 b "Bright by the lamp and dim at the edge of its reach.";
        PoolIn "Interior" "Pools of light indoors" [0.0] 0.0 1.0 b "";
        PoolWide "Falloff" "Size of the bright part" [0.25] 0.05 1.0 n "A share of the lamp's reach.";
        PoolMuch "Brightness" "Brightness" [1.0] 0.1 4.0 n "";
    }
    "Skin.Scattering/Interiors" {
        SoftOn "ScreenSpace" "Light spreads under the skin" [1.0, 1.0] 0.0 1.0 b "";
        SoftWide "Width" "How far" [28.6, 28.6] 0.0 200.0 n "";
        SoftDepth "DepthFollow" "Stops at edges" [1.0, 1.0] 0.0 8.0 n "";
        SoftDetail "AlbedoDetail" "Pores stay sharp" [1.0, 1.0] 0.0 1.0 n "";
        SoftRed "StrengthRed" "Red" [0.48, 0.48] 0.0 1.0 n "";
        SoftGreen "StrengthGreen" "Green" [0.41, 0.41] 0.0 1.0 n "";
        SoftBlue "StrengthBlue" "Blue" [0.28, 0.28] 0.0 1.0 n "";
        SoftReachRed "FalloffRed" "Reach: red" [1.0, 1.0] 0.0 1.0 n "";
        SoftReachGreen "FalloffGreen" "Reach: green" [0.37, 0.37] 0.0 1.0 n "";
        SoftReachBlue "FalloffBlue" "Reach: blue" [0.3, 0.3] 0.0 1.0 n "";
    }
    "Skin.SSS" {
        DiscKind "Kernel" "How it spreads" [1.0] 1.0 2.0 w "1: by the values above, 2: as measured on skin, by those below.";
        DiscSize "Radius" "Size" [1.0] 0.1 4.0 n "";
        DiscRed "ScatterRed" "Red" [3.5] 0.05 20.0 n "In millimetres.";
        DiscGreen "ScatterGreen" "Green" [0.9] 0.05 20.0 n "";
        DiscBlue "ScatterBlue" "Blue" [0.32] 0.05 20.0 n "";
        DiscDetail "AlbedoDetail" "Pores stay sharp" [1.0] 0.0 1.0 n "";
        DiscDepth "DepthFollow" "Stops at edges" [1.0] 0.1 4.0 n "";
    }
    "WetnessEffects.Debug" {
        ForceWet "WetnessOverride" "Force wetness" [-1.0] -1.0 1.0 n "To try it in dry weather. -1: by the weather.";
        ForcePools "PuddleOverride" "Force puddles" [-1.0] -1.0 1.0 n "";
        ForceRain "RainOverride" "Force rings" [-1.0] -1.0 1.0 n "";
    }
    "Puddles.Debug" {
        ForcePuddles "LevelOverride" "Force the water level" [-1.0] -1.0 1.0 n "To try it in dry weather. -1: by the weather.";
    }
    "Snow.Main" {
        FlakeWorld "WorldSpace" "Flakes keep their place" [0.0] 0.0 1.0 b "You walk through the snow instead of it moving with you.";
        FlakeSize "WorldFlakeSize" "Size" [1.8] 0.5 3.0 n "";
        FlakeMany "WorldDensity" "How many" [1.0] 0.0 1.0 n "";
        FlakeFar "WorldDistance" "Seen up to" [1200.0] 200.0 1300.0 n "In game units.";
        FlakeSolid "WorldOpacity" "How solid" [0.8] 0.0 1.0 n "";
        FlakeMarks "WorldSurfaceMarks" "Marks where they land" [1.0] 0.0 1.0 b "";
        FlakeWind "WorldCloudWind" "Drift with the clouds" [0.7] 0.0 2.0 n "";
        FlakeGusts "WorldPlantWind" "Sway with the gusts" [0.0] 0.0 3.0 n "";
    }
    "VolumetricFog.Main" {
        FogKind "ClassicLook" "Look" [0.0] 0.0 2.0 w "0: as now, 1: as the first Vegas Shaders had it, 2: that one's height too.";
        FogFoggy "FoggyWeatherImpact" "In foggy weather it follows it" [-1.0] -1.0 2.0 n "-1: no more than in any other.";
        FogFoggyFar "FoggyWeatherFar" "Foggy is what ends nearer than" [12000.0] 0.0 200000.0 n "In game units.";
        FogClearFar "ClearWeatherFar" "Clear is what ends farther than" [26000.0] 0.0 300000.0 n "";
        FogFloor "GameFogFloor" "The game's own fog" [0.0] 0.0 1.0 n "0: none of it outdoors, 1: all of it under this one.";
        FogFloorFrom "GameFogStart" "The game's own starts at" [-1.0] -1.0 100000.0 n "-1: by the weather.";
        FogHue "WeatherFogColor" "In the weather's fog colour" [1.0] 0.0 1.0 n "0: in the sky's.";
        FogHigh "HeightFalloff" "Reaches up" [50.0] 0.1 2000.0 n "Higher: it thins more slowly upward.";
        FogGround "MaxHeight" "Thins from" [3.0] -100.0 100.0 n "In thousands of game units.";
        FogLayer "HeightLayer" "A layer near the ground" [0.0] 0.0 1.0 b "";
        FogLayerAt "LayerBase" "The layer's top" [0.0] -50000.0 100000.0 n "In game units.";
        FogLayerThin "LayerThickness" "Thins out over" [2000.0] 50.0 50000.0 n "";
        FogLayerEye "LayerFollowsCamera" "Moves with your eye" [0.0] 0.0 1.0 b "";
        FogBends "HeightInfluence" "Thins upward" [1.0] 0.0 1.0 n "";
        FogGather "PhaseAsymmetry" "Glow gathers round the sun" [0.6] 0.0 1.0 n "";
        FogRainSky "RainyDisablesSkyFilter" "Over the sky in rain" [1.0] 0.0 1.0 b "";
        FogCloudSky "CloudyDisablesSkyFilter" "Over the sky under clouds" [1.0] 0.0 1.0 b "";
        FogTintAt "AerialStartDistance" "Distance tint starts at" [-1.0] -1.0 150000.0 n "Game units; -1: by the share above.";
        FogTintOwn "AerialTintBlend" "Distance tint in its own colour" [0.0] 0.0 1.0 n "";
        FogTintDay "AerialDayFadeStart" "In full from" [0.85] 0.0 1.0 n "How much of a day it must be.";
        FogTintRed "AerialTintR" "Its colour: red" [0.6] 0.0 2.0 n "";
        FogTintGreen "AerialTintG" "Its colour: green" [0.7] 0.0 2.0 n "";
        FogTintBlue "AerialTintB" "Its colour: blue" [1.0] 0.0 2.0 n "";
        FogFarAt "DistantFogStart" "Horizon softening starts at" [-1.0] -1.0 150000.0 n "Game units; -1: by the share above.";
        FogFarHigh "DistantFogHeight" "Softening reaches up" [0.3] 0.0 10.0 n "";
        FogEdge "EdgeAA" "Softens the land's edge" [0.4] 0.0 1.0 n "";
        FogLeast "MinDensityFloor" "Never thinner than" [0.0] 0.0 1.0 n "A share of it, at any height.";
        FogOld "LegacyFog" "The old fog" [0.0] 0.0 1.0 b "As before its rewrite, for presets made for it.";
        FogOldest "LegacyAs441" "Exactly as in 4.4.1" [0.0] 0.0 1.0 b "";
        FogOldBase "MinimumBaseFog" "Old fog: least" [0.2] 0.0 10.0 n "";
        FogOldSun "SunPower" "Old fog: the sun in it" [0.2] 0.0 10.0 n "";
        FogOldThick "HeightFogDensity" "Old height fog: density" [0.6] 0.0 10.0 n "";
        FogOldFall "HeightFogFalloff" "Old height fog: thins upward" [50.0] 0.01 500.0 n "";
        FogOldDist "HeightFogDist" "Old height fog: farther" [0.4] 0.01 10.0 n "";
        FogOldSky "HeightFogSkyColor" "Old height fog in weather's colour" [4.0] 0.0 50.0 n "";
        FogOldHigh "HeightFogHeight" "Old height fog: from" [3.0] -100.0 100.0 n "";
        FogOldMuch "HeightFogBlend" "Old height fog: strength" [1.0] 0.0 1.0 n "";
        FogOldRoll "HeightFogRolloff" "Old height fog: curve" [1.3] 0.05 10.0 n "";
        FogOldColour "HeightFogSaturation" "Old height fog: colour" [1.7] 0.0 5.0 n "";
        FogOldGlow "HeightFogInscattering" "Old height fog: glow" [1.6] 0.0 10.0 n "";
        FogOldNight "FogNight" "Old fog: at night" [2.0] 0.0 10.0 n "";
        FogPlainSky "SimpleFogSkyColor" "Old plain fog in weather's colour" [20.0] 0.0 50.0 n "";
        FogPlainHigh "SimpleFogHeight" "Old plain fog: reaches up" [0.2] 0.001 10.0 n "";
        FogPlainMuch "SimpleFogBlend" "Old plain fog: strength" [0.5] 0.0 1.0 n "";
    }
    "VolumetricFog.Night" {
        FogNightFloor "GameFogFloorScale" "The game's own fog" [1.0] 0.0 1.0 n "Times the day's.";
        FogNightStart "StartDistance" "Starts at" [-1.0] -1.0 100000.0 n "-1: as by day.";
        FogNightHigh "HeightFalloffScale" "Reaches up" [1.0] 0.0 3.0 n "Times the day's.";
        FogNightGround "MaxHeightOffset" "Thins from" [0.0] -100.0 100.0 n "Added to the day's.";
        FogNightPatches "NoiseStrengthScale" "Patches" [1.0] 0.0 3.0 n "Times the day's.";
        FogNightSpeed "WindSpeedScale" "Drift speed" [1.0] 0.0 5.0 n "Times the day's.";
        FogNightHides "ExtinctionScale" "Hides" [1.0] 0.0 3.0 n "Times the day's.";
        FogNightGlows "InscatteringScale" "Glows" [1.0] 0.0 3.0 n "Times the day's.";
        FogNightLight "NightAmbientStrength" "Moonlight in it" [1.0] 0.0 5.0 n "";
        FogNightSky "DisableSkyMask" "Over the sky" [0.0] 0.0 1.0 b "";
    }
    "VolumetricFog.Interiors" {
        FogRoom "Amount" "Amount" [0.25] 0.0 4.0 n "";
        FogRoomStart "StartDistance" "Starts at" [0.0] 0.0 15000.0 n "";
        FogRoomColour "FogSaturation" "Colour" [0.5] 0.0 3.0 n "";
        FogRoomBase "BaseDensity" "Density" [0.3] 0.0 2.0 n "";
        FogRoomCell "WeatherImpact" "Follows the room's own" [0.0] 0.0 1.0 n "";
        FogRoomFloor "GameFogFloor" "The room's own fog" [1.0] 0.0 1.0 n "";
        FogRoomFloorFrom "GameFogStart" "The room's own starts at" [-1.0] -1.0 15000.0 n "-1: as the room has it.";
        FogRoomHigh "HeightFalloff" "Reaches up" [50.0] 0.1 2000.0 n "";
        FogRoomGround "MaxHeight" "Thins from" [0.0] -100.0 100.0 n "";
        FogRoomBends "HeightInfluence" "Thins upward" [0.0] 0.0 1.0 n "";
        FogRoomHides "Extinction" "Hides" [0.4] 0.0 10.0 n "";
        FogRoomGlows "Inscattering" "Glows" [0.35] 0.0 10.0 n "";
        FogRoomWind "WindAngle" "Drifts toward" [0.0] 0.0 360.0 n "";
        FogRoomSpeed "WindSpeed" "Drift speed" [0.1] 0.0 5.0 n "";
        FogRoomScale "NoiseScale" "Patch size" [1.0] 0.1 10.0 n "";
        FogRoomPatches "NoiseStrength" "Patches" [0.5] 0.0 2.0 n "";
        FogRoomOldBase "MinimumBaseFog" "Old fog: least" [0.3] 0.0 10.0 n "";
        FogRoomOldThick "HeightFogDensity" "Old height fog: density" [0.6] 0.0 10.0 n "";
        FogRoomOldFall "HeightFogFalloff" "Old height fog: thins upward" [50.0] 0.01 500.0 n "";
        FogRoomOldDist "HeightFogDist" "Old height fog: farther" [0.4] 0.01 10.0 n "";
        FogRoomOldHigh "HeightFogHeight" "Old height fog: from" [0.0] -100.0 100.0 n "";
        FogRoomOldMuch "HeightFogBlend" "Old height fog: strength" [1.0] 0.0 1.0 n "";
        FogRoomOldRoll "HeightFogRolloff" "Old height fog: curve" [1.3] 0.05 10.0 n "";
        FogRoomOldColour "HeightFogSaturation" "Old height fog: colour" [0.5] 0.0 5.0 n "";
        FogRoomOldGlow "HeightFogInscattering" "Old height fog: glow" [0.35] 0.0 10.0 n "";
        FogRoomPlainHigh "SimpleFogHeight" "Old plain fog: reaches up" [0.5] 0.001 10.0 n "";
        FogRoomPlainMuch "SimpleFogBlend" "Old plain fog: strength" [0.2] 0.0 1.0 n "";
        HazeOn "LampHazeEnabled" "Haze round lamps" [0.0] 0.0 1.0 b "";
        HazeMuch "LampHaze" "Haze: strength" [0.02] 0.0 1.0 n "";
        HazeForward "LampHazeAnisotropy" "Haze: gathers forward" [0.3] 0.0 0.9 n "";
        HazeCore "LampHazeCore" "Haze: size of the glow" [0.1] 0.05 1.0 n "A share of the lamp's reach.";
        HazeLamps "LampHazeMaxLamps" "Haze: most lamps" [8.0] 1.0 8.0 w "";
    }
    "Flashlight.Main" {
        TorchMuzzle "AttachToMuzzle" "From the muzzle" [1.0] 0.0 1.0 b "Off: from the gun's middle.";
        TorchX "OffsetX" "Moved along the beam" [0.0] -200.0 200.0 n "In game units.";
        TorchY "OffsetY" "Moved to the side" [0.0] -200.0 200.0 n "";
        TorchZ "OffsetZ" "Moved up" [0.0] -200.0 200.0 n "";
        TorchNear "NearFade" "Fades out nearer than" [0.0] 0.0 1000.0 n "So close walls do not turn white.";
        TorchSpot "HotspotLimit" "Evens out the hot spot" [0.0] 0.0 10.0 n "0: as it is.";
        TorchSoft "SoftEdges" "Wraps round things" [0.0] 0.0 1.0 b "";
    }
    "Flashlight.Deferred" {
        TorchFall "Falloff" "Fades with distance" [4.0] 0.0 32.0 n "0: evenly to the end of its reach.";
        TorchLens "Cookie" "Rings of the lens" [0.0] 0.0 1.0 n "";
        TorchBias "ShadowBias" "Shadows start behind things by" [0.004] 0.0 0.1 n "";
    }
    "GunFX.Main" {
        GunWisp "HeatSmoke" "Smoke off a hot barrel" [1.0] 0.0 1.0 b "";
        GunPort "EjectionSmoke" "Smoke at the ejection port" [1.0] 0.0 1.0 b "";
    }
    "VolumetricClouds.Main" {
        CloudPixels "Resolution" "Picture size" [0.0] 0.0 5.0 w "0: half the screen each way, 1: the whole of it, more: larger still.";
        CloudHalf "HalfResolution" "The whole screen" [0.0] 0.0 1.0 b "An older switch: as 1 above.";
        CloudOwnMaps "FromWeatherTextures" "Cover by the weather's own clouds" [1.0] 0.0 1.0 n "";
        CloudCalm "Stable" "Steadier" [0.0] 0.0 1.0 b "For uneven frame rates and frame generation.";
        CloudFlat "HideGameClouds" "In place of the game's flat clouds" [1.0] 0.0 1.0 b "";
        CloudFrontier "FrontierClouds" "The Frontier keeps its own" [1.0] 0.0 1.0 b "Off: these clouds in that mod's world too.";
        CloudClock "GameTime" "Move while you wait and sleep" [1.0] 0.0 1.0 b "";
        CloudShadeSide "ShadowResolution" "Detail of their shade" [256.0] 128.0 2048.0 w "";
        CloudShadeReal "PhysicalShadows" "A thick cloud takes all the sun" [0.0] 0.0 1.0 b "";
        CloudMoon "PhysicalMoonlight" "All of the moon's light on them" [0.0] 0.0 1.0 b "";
        CloudSky "PhysicalSkyLight" "The sky's own light on them" [0.0] 0.0 1.0 b "";
        CloudMirror "WaterReflections" "In the water's mirror" [1.0] 0.0 1.0 n "";
    }
    "CloudShadows.Main" {
        FlatShadeOn "Enabled" "On" [0.0] 0.0 1.0 b "";
        FlatShadeMuch "Strength" "Strength" [0.6] 0.0 1.0 n "How much of the sun a clouded patch takes.";
        FlatShadeSolid "Density" "How solid the clouds count" [3.0] 0.0 8.0 n "";
        FlatShadeHigh "Height" "Cast from this high" [140000.0] 1000.0 1000000.0 n "In game units.";
        FlatShadeWide "TileSize" "Land a cloud picture covers" [400000.0] 1000.0 10000000.0 n "In game units.";
        FlatShadeSpeed "Speed" "Speed" [1.0] 0.0 20.0 n "";
    }
    "Bodycam.Main/Night/Interiors" {
        BodyAuto "AutoExposure" "Exposure lags" [0.8, 0.8, 0.8] 0.0 1.0 n "Out into the sun, white at first.";
        BodyAutoSpeed "ExposureSpeed" "Seconds to catch up" [1.5, 1.5, 1.5] 0.1 10.0 n "";
        BodyHiccups "Hiccups" "Hiccups" [0.3, 0.3, 0.3] 0.0 1.0 n "A frozen or broken frame now and then.";
        BodyFocus "Autofocus" "Hunts for focus" [0.8, 0.8, 0.8] 0.0 2.0 n "";
    }
    "Bodycam.Main" {
        BodyTextSize "TextSize" "Size of the date" [4.0] 1.0 12.0 n "";
        BodyTextStyle "OsdStyle" "Look of the date" [1.0] 0.0 3.0 w "0: plain, 1: with a red dot, 2: in a corner of its own, 3: small.";
        BodyHud "MinimalHud" "Hides the HUD" [0.0] 0.0 1.0 b "";
        BodyHudAuto "MinimalHudAutoFade" "Shows it when you need it" [1.0] 0.0 1.0 b "Hurt, or a weapon out.";
        BodyView "WideView" "Field of view" [0.0] 0.0 150.0 n "0: yours.";
        BodyMic "Mic" "Sound through its microphone" [0.0] 0.0 1.0 n "";
        BodyMicTone "MicTone" "How small it is" [0.7] 0.0 1.0 n "";
        BodyMicLevel "MicCompression" "Evens out loud and quiet" [0.7] 0.0 1.0 n "";
        BodyMicGain "MicGain" "Gain" [6.0] -24.0 24.0 n "In dB.";
        BodyMicBits "MicBits" "Bits" [10.0] 0.0 16.0 w "0: all.";
        BodyMicRate "MicSampleRate" "Samples a second" [16000.0] 0.0 48000.0 w "0: all.";
        BodyMicHiss "MicHiss" "Hiss" [0.3] 0.0 1.0 n "";
    }
    "AmbientOcclusion.Exteriors/Interiors" {
        OccludeHere "Enabled" "On here" [1.0, 1.0] 0.0 1.0 b "";
        OccludeBlur "BlurRadiusMultiplier" "Smoothing" [2.0, 2.0] 0.0 10.0 n "";
        OccludeDrop "BlurDropThreshold" "Smooths across a gap of" [8.0, 8.0] 0.1 100.0 n "In game units.";
    }
    "AmbientLight.Main" {
        AmbientBlur "BlurRadius" "Smoothing" [1.0] 0.5 4.0 n "";
        GridMuch "GridBounce" "Light grid" [0.0] 0.0 40.0 n "Light that spreads from cell to cell round you. 0: off.";
        GridSteps "GridSteps" "Spreads over so many cells" [8.0] 1.0 16.0 w "";
    }
    "BounceLight.Main" {
        BounceBlur "BlurRadius" "Smoothing" [1.5] 0.0 5.0 n "";
        BounceKeep "Temporal" "Steady from frame to frame" [1.0] 0.0 1.0 b "";
    }
    "VolumetricLight.Main" {
        ShaftsKeep "Temporal" "Steady from frame to frame" [0.9] 0.0 0.95 n "";
        ShaftsBlur "BlurRadius" "Smoothing" [4.0] 0.0 8.0 n "";
    }
    "VolumetricLight.RT" {
        WideOn "ExpandedLook" "The wide look" [0.0] 0.0 1.0 b "Longer shafts in thin dust, with a glow round the sun.";
        WideFar "ExpandedDistance" "Reach" [8000.0] 2000.0 16000.0 n "In game units.";
        WideThick "ExpandedDensity" "Density" [0.015] 0.0 2.0 n "";
        WideHigh "ExpandedHeight" "Dust thins over" [1500.0] 0.0 20000.0 n "In game units. 0: even.";
        WideGlow "ExpandedSunGlow" "Glow round the sun" [0.3] 0.0 0.9 n "";
        WideTight "ExpandedGlowSharpness" "Tightness of the glow" [0.85] 0.6 0.95 n "";
        WideClouds "ExpandedClouds" "Clouds shade it" [1.0] 0.0 1.0 b "";
    }
    "VolumetricLight.RT#Rays" {
        RayAirOn "Enabled" "Trace it" [1.0] 0.0 1.0 b "While another ray traced effect is on: hills, trees and fences cut the light beyond the shadow maps too.";
        RayAirKeep "Temporal" "Steady from frame to frame" [0.9] 0.0 0.97 n "Where it is traced.";
        RayAirKeepMoving "TemporalMoving" "The same as you move" [0.7] 0.0 0.97 n "";
        RayAirWide "Expanded" "The wide look where it is traced" [1.0] 0.0 1.0 b "";
    }
    "Reflections.Main" {
        MirrorKeep "Temporal" "Steady from frame to frame" [0.85] 0.0 0.95 n "";
        MirrorBlur "BlurRadius" "Smoothing" [8.0] 0.0 8.0 n "";
        CubeMoves "CubeMoveThreshold" "Surroundings redrawn after" [256.0] 0.0 1000.0 n "Game units walked.";
        CubeAges "CubeRefreshSeconds" "And after" [10.0] 0.0 600.0 n "Seconds, when the light has changed.";
    }
    "WetnessEffects.Reflections" {
        PoolMirrorOn "Enabled" "On" [0.0] 0.0 1.0 b "Only wet ground and puddles, without the page Reflections.";
        PoolMirrorMuch "Strength" "Strength" [1.0] 0.0 2.0 n "";
        PoolMirrorFar "MaxDistance" "Reach of a ray" [1500.0] 100.0 10000.0 n "In game units.";
        PoolMirrorThick "Thickness" "Thickness of things" [50.0] 1.0 500.0 n "In game units.";
        PoolMirrorSteps "Steps" "Steps" [24.0] 4.0 64.0 w "";
        PoolMirrorRough "RoughnessCutoff" "Up to a roughness of" [0.434] 0.05 1.0 n "";
        PoolMirrorEdge "EdgeFade" "Fades at the picture's edge" [0.279] 0.01 0.5 n "";
        PoolMirrorSeen "MaxCameraDistance" "Seen up to" [4000.0] 500.0 50000.0 n "In game units.";
    }
    "~Main.Quality#size" {
        FullSize "MaxQuality" "Light and reflections at full size" [0.0] 0.0 1.0 b "Slower, finer.";
    }
    "~Main.Quality" {
        GearOn "GearWeather" "On" [0.0] 0.0 1.0 b "";
        GearMuch "GearWeatherStrength" "Strength" [1.0] 0.0 2.0 n "";
        GearWet "GearWeatherWet" "Rain" [1.0] 0.0 2.0 n "";
        GearFrost "GearWeatherFrost" "Frost and snow" [1.0] 0.0 2.0 n "";
        GearSand "GearWeatherSand" "Dust and sand" [1.0] 0.0 2.0 n "";
        GearMud "GearWeatherMud" "Mud" [1.0] 0.0 2.0 n "";
        GearPace "GearWeatherSpeed" "How fast it builds up" [1.0] 0.1 20.0 n "";
        GearForce "GearWeatherForce" "To try it" [0.0] 0.0 5.0 w "0: by the weather, 1: wet, 2: frost, 3: sand, 4: mud, 5: all.";
    }
    "PBR.Linear" {
        TintGamma "Gamma" "Gamma of the textures" [2.2] 1.0 3.0 n "2.2: as they are made.";
        TintGammaNight "NightGamma" "By night" [0.0] 0.0 3.0 n "0: the same.";
    }
    "~WeatherMode.Main" {
        SkyModeOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "~WeatherMode.General" {
        SkyModeNightRed "CoeffNightR" "Night's red" [0.6] 0.0 4.0 n "";
        SkyModeNightGreen "CoeffNightG" "Night's green" [0.6] 0.0 4.0 n "";
        SkyModeNightBlue "CoeffNightB" "Night's blue" [0.5] 0.0 4.0 n "";
        SkyModeFogRed "CoeffFogR" "The fog's red" [0.9] 0.0 4.0 n "";
        SkyModeFogGreen "CoeffFogG" "The fog's green" [0.88] 0.0 4.0 n "";
        SkyModeFogBlue "CoeffFogB" "The fog's blue" [0.86] 0.0 4.0 n "";
        SkyModeSunRed "CoeffSunR" "The sun's red" [1.0] 0.0 4.0 n "";
        SkyModeSunGreen "CoeffSunG" "The sun's green" [0.9] 0.0 4.0 n "";
        SkyModeSunBlue "CoeffSunB" "The sun's blue" [0.8] 0.0 4.0 n "";
    }
    "~Transitions.Main" {
        DuskPower "TransitionCurvePower" "From day to night" [1.0] 0.05 8.0 n "Of every value that has one for each. 1: evenly, more: sharper.";
    }
    "~Main.Precipitations" {
        NoFalling "RemovePrecipitations" "Without the game's rain and snow" [0.0] 0.0 1.0 b "";
    }
    "~Main.Water" {
        NoMurk "RemoveUnderwater" "No fog under water" [0.0] 0.0 1.0 b "";
    }
    "ShadowsExteriors.Deferred" {
        SunArc "PhysicalSunArc" "The sun climbs in the south" [1.0] 0.0 1.0 b "Off: straight overhead, as the game has it.";
        SunPath "RealSunPath" "Always so" [0.0] 0.0 1.0 b "Also with the physical sun off.";
        SunTurn "SunAzimuthOffset" "Turned about the sky by" [0.0] -180.0 180.0 n "In degrees.";
        SunClouded "PhysicalSunWeatherCoupling" "Clouds and rain dim it" [1.0] 0.0 1.0 b "";
        MoonOn "PhysicalMoon" "The moon by its phase" [1.0] 0.0 1.0 b "";
    }
    "LowHF.Main" {
        HurtTired "FatigueLimit" "Or under this much of your fatigue" [0.25] 0.0 1.0 n "";
    }
    "TAA.Main" {
        EdgeKeep "HistoryWeight" "Of the frame before stays" [0.9] 0.5 0.97 n "With TAA. More: smoother, softer.";
        EdgeClip "ClipGamma" "How far it may differ" [1.25] 0.5 2.5 n "Less: no ghosts, more shimmer.";
        EdgeHeld "WeaponTAA" "On your hands and gun" [1.0] 0.0 1.0 n "";
        EdgeMip "MipBias" "Texture detail" [-0.5] -1.5 0.0 n "With TAA. Less than 0: sharper.";
    }
    "~Main.RayTracing" {
        RayReach "SceneRadius" "Rays know things within" [8192.0] 1000.0 40000.0 n "In game units, round you.";
        RaySmall "CullSmallAngle" "Leave out what looks smaller than" [0.0] 0.0 0.05 n "In radians. 0: nothing.";
        RayBudget "BuildTrianglesPerFrame" "Triangles made ready a frame" [0.0] 0.0 4000000.0 w "0: all that come.";
        RayBudgetNear "BuildNearRadius" "At once within" [2048.0] 0.0 10000.0 n "";
        RayTested "AlphaTested" "Fences and leaves" [1.0] 0.0 1.0 b "By their textures' holes.";
        RayPictures "AlbedoDetail" "Texture detail" [128.0] 64.0 256.0 w "64, 128 or 256. Needs a restart.";
        RayCuts "AlphaDetail" "Detail of holes" [256.0] 64.0 256.0 w "64, 128 or 256. Needs a restart.";
        RayHair "BlendedHair" "Hair" [1.0] 0.0 1.0 b "";
        RayDecals "Decals" "Posters and stains" [1.0] 0.0 1.0 b "";
        RayGlows "GlowTextures" "Glowing parts" [1.0] 0.0 1.0 b "";
        RayActors "Actors" "People and creatures" [1.0] 0.0 1.0 b "As they stand, every frame.";
        RayActorsFar "ActorRadius" "Of them within" [3000.0] 500.0 20000.0 n "In game units.";
        RayActorsEach "ActorUpdateInterval" "Their pose every" [1.0] 1.0 8.0 w "Frames. 1: always as they stand now.";
        RayActorsStill "ActorStillSkip" "Leave alone who stands still" [0.0] 0.0 1.0 b "Faster in towns.";
        RayActorsStir "ActorStillThreshold" "Still means under" [0.05] 0.0 4.0 n "In game units.";
        RayGrass "Grass" "Grass" [1.0] 0.0 1.0 b "The tufts near you.";
        RayGrassFar "GrassRadius" "Of it within" [1500.0] 100.0 8000.0 n "In game units.";
        RayGrassMost "GrassMaxTufts" "Tufts at most" [8192.0] 0.0 65536.0 w "The nearest.";
        RayLeaves "LeafCards" "Leaves of trees" [0.0] 0.0 3.0 w "0: none. 2: two crossed cards a leaf, 3: a level one too.";
        RayFarThings "FarObjectLOD" "Distant buildings and rocks" [0.0] 0.0 1.0 b "Out to the reach below.";
        RayFarLand "FarLandLOD" "Distant land" [0.0] 0.0 1.0 b "The mountains on the skyline.";
        RayFar "FarRadius" "Of the distance within" [40000.0] 8192.0 200000.0 n "In game units.";
        RayMaps "OpacityMicromaps" "Faster fences and leaves" [0.0] 0.0 1.0 b "Opacity micromaps: the card itself knows where a fence or a leaf is solid. For RTX 40 and 50 cards and others that have them. The same picture; needs one restart. Off to compare, at once.";
    }
    "ShadowsExteriors.RT" {
        RaySunOn "Enabled" "Trace the sun's shadows" [0.0] 0.0 1.0 b "Far hills, fences and people, each as sharp as it should be.";
        RaySunDisc "SunAngle" "Width of the sun" [0.0] 0.0 5.0 n "In degrees. 0: the real one, half a degree.";
        RaySunHalf "HalfResolution" "At half size" [0.0] 0.0 1.0 b "Faster, softer.";
        RaySunInstead "Mode" "In place of the shadow maps" [1.0] 0.0 1.0 b "Off: beside them.";
        RaySunMuch "Strength" "How dark beside them" [1.0] 0.0 1.0 n "";
        RaySunClean "ShadowDenoiser" "Real soft edges" [1.0] 0.0 1.0 b "Sharp where things touch, softer further off.";
        RaySunPenumbra "Penumbra" "Real soft edges, the older way" [0.0] 0.0 1.0 b "The same here as the one above.";
        RaySunSame "ForwardDepthTolerance" "Same surface within" [0.02] 0.002 0.2 n "A share of its distance.";
    }
    "ShadowsInteriors.RT" {
        RayLampOn "Enabled" "Trace the lamps' shadows" [0.0] 0.0 1.0 b "Every lamp near you, not the few with shadow maps.";
        RayLampMost "MaxLamps" "Lamps with shadows" [63.0] 0.0 254.0 w "The nearest.";
        RayLampEach "LampsPerPixel" "Lamps traced a pixel" [2.0] 1.0 3.0 w "Its brightest.";
        RayLampRest "ManyLights" "All the other lamps too" [0.0] 0.0 1.0 b "One ray for all of them.";
        RayLampSize "LampRadius" "Size of a lamp" [1.0] 0.0 32.0 n "Larger: softer edges.";
        RayLampUnseen "InvisibleLightRadius" "Of lights with no lamp" [24.0] -1.0 128.0 n "-1: as the others.";
        RayLampReal "PhysicalLampSize" "As large as its glass" [1.0] 0.0 1.0 b "";
        RayLampScale "PhysicalLampScale" "Times" [1.0] 0.25 4.0 n "";
        RayLampLeast "PhysicalLampMin" "At least" [2.0] 0.0 16.0 n "";
        RayLampLargest "PhysicalLampMax" "At most" [24.0] 1.0 64.0 n "";
        RayLampUnknown "PhysicalLampUnknown" "Of lamps without one" [0.0] 0.0 64.0 n "0: the sizes above.";
        RayLampPerReach "PhysicalLampPerReach" "And their reach times" [0.0] 0.0 0.25 n "";
        RayLampOff "StartOffset" "Rays start off the surface by" [0.5] 0.0 31.0 n "";
        RayLampOffFar "StartOffsetPerUnit" "And by the distance times" [0.002] 0.0 0.02 n "";
        RayLampShort "LampStop" "Stop short of the lamp by" [12.0] 0.0 64.0 n "";
        RayLampShortOut "ExteriorLampStop" "Outdoors by" [40.0] 0.0 200.0 n "";
        RayLampSkip "SkipLampModels" "A lamp's model stops no light" [1.0] 0.0 1.0 b "";
        RayLampOut "Exteriors" "Outdoors too" [0.0] 0.0 1.0 b "Street lamps and fires at night.";
        RayLampTorch "Flashlight" "Your flashlight's too" [0.0] 0.0 1.0 b "";
        RayLampClean "ShadowDenoiser" "Real soft edges" [1.0] 0.0 1.0 b "";
        RayLampSame "DepthTolerance" "Same surface within" [0.02] 0.0 0.2 n "A share of its distance.";
    }
    "AmbientOcclusion.RT" {
        RayBounceMuch "GIStrength" "How much bounce light" [1.0] 0.0 20.0 n "";
    }
    "~Main.RayTracing#Where" {
        RayIn "RTInteriors" "Ray tracing indoors" [0.0] 0.0 1.0 b "Needs a card that traces rays, and one restart. The parts below then act at once.";
        RayOut "RTExteriors" "Ray tracing outdoors" [0.0] 0.0 1.0 b "The same outdoors, where it costs the most.";
    }
}

/// A value that is words: names to look for, separated by commas.
#[derive(Clone, Copy, Debug)]
pub struct Words {
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub start: &'static str,
    pub note: &'static str,
}

pub const WORDS: &[Words] = &[
    Words { section: "Cloth.Main", key: "Keywords", label: "Coats and cloth are textures with", start: "cape,cloak,duster,coat,flag,banner,curtain,drape,tarp,poncho,robe,scarf,shawl,tent,lucassimms/outfit,mysteriousstranger/outfit,rangerarmor/nv_ranger,rangerpatrol,rileysranger/outfit,oasisdruid/outfit,wastelanddoctor01/outfit,projectpuritydoctor/outfit,bosscribe/outfit,arcadesdoctor,combatranger,riotgear", note: "Pieces of a texture's path, separated by commas." },
    Words { section: "Cloth.Main", key: "Exclude", label: "But not with", start: "scape,probe,microbe,wardrobe,drobe,content,intent,extent,patent,potent,latent,flagpole,flagstone,pole,stone", note: "" },
    Words { section: "Cloth.Main", key: "ExcludeParts", label: "Nor files named with", start: "hat,helmet,head,hair,glove,boot,shoe,mask,goggle,hand,body,beard,mouth,teeth,eyes", note: "" },
    Words { section: "Cloth.Main", key: "ForceOff", label: "Never", start: "gore/,meatcap,creatures/", note: "" },
    Words { section: "Plants.Wind", key: "Keywords", label: "Plants are textures with", start: "creosote,sagebrush,josh,yucca,mesquite,coyotetobacco,maize", note: "Pieces of a texture's path, separated by commas. The next start reads them." },
    Words { section: "Plants.Wind", key: "Exclude", label: "But not with", start: "cactus,stump,agave,dead", note: "" },
    Words { section: "PipboyFit.Main", key: "Exclude", label: "Left as they are", start: "pipboy", note: "Pieces of a shape's name." },
    Words { section: "Reflections.Main", key: "RoughnessOverrides", label: "Polished whatever their maps say", start: "nv_ultralux_centertiles:0.1, ul_marbleblack:0.12", note: "A piece of a texture's name, a colon and its roughness, separated by commas. As places load." },
    Words { section: "Sandstorm.Main", key: "Keyword", label: "Sandstorms are weathers named", start: "sandstorm,duststorm", note: "Pieces of the weather's name." },
];

/// The words now, where they are not as they start.
static SAID: std::sync::RwLock<[Option<String>; WORDS.len()]> = std::sync::RwLock::new([const { None }; WORDS.len()]);

/// The words of `section`.`key`.
pub fn text(section: &str, key: &str) -> String {
    WORDS.iter().position(|w| w.section == section && w.key == key).map(said).unwrap_or_default()
}

pub fn said(i: usize) -> String {
    SAID.read().ok().and_then(|s| s[i].clone()).unwrap_or_else(|| WORDS[i].start.to_string())
}

/// Sets words `i` (nvforever vegas_settings.rs alone).
pub fn say(i: usize, words: &str) {
    if let Ok(mut s) = SAID.write() {
        s[i] = (words != WORDS[i].start).then(|| words.to_string());
    }
}

/// What turns an effect on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turns {
    /// A Graphics row of NVForever's settings.
    Row(&'static str),
    /// A value of the table: the menu alone has it.
    Value(P),
    /// Nothing: a page of what is always there.
    Always,
}

/// A page of the menu: an effect with its values.
#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub group: &'static str,
    pub name: &'static str,
    pub turns: Turns,
    /// What it does, in a sentence or two.
    pub about: &'static str,
    /// Its sections, each under its heading ("": none).
    pub sections: &'static [(&'static str, &'static str)],
}

const fn page(group: &'static str, name: &'static str, turns: Turns, about: &'static str, sections: &'static [(&'static str, &'static str)]) -> Page {
    Page { group, name, turns, about, sections }
}

pub const PAGES: &[Page] = &[
    page("Light", "Sun and Moon", Row("vegas-sun"), "A lower, warmer sun on a real arc, and moonlight by the moon's phase.", &[("ShadowsExteriors.Deferred", ""), ("~Transitions.Main", "From day to night")]),
    page("Light", "Sun Shadows", Value(P::ShadeOn), "How dark the shadows of the sun and the moon are. Their sharpness is NVForever's own Shadow filter.", &[("ShadowsExteriors.Main", "")]),
    page("Light", "Terrain Shadows", Value(P::HillsOn), "Hills and mountains shade the land far past the sun's shadow maps. NVForever's row Terrain shadows works them out.", &[("ShadowsExteriors.TerrainShadows", "")]),
    page("Light", "Lamps", Row("vegas-lamps"), "Lamps as big as they look: beams under shades, soft highlights, contrast in rooms.", &[("ShadowsInteriors.Deferred", ""), ("PBR.LampFalloff", "Pools of light"), ("ShadowsInteriors.Forward", "Shadows")]),
    page("Light", "Ambient Light", Value(P::AmbientOn), "Shade in corners and light from lit surfaces together, as Vegas Shaders has it to start with; it takes the place of the two pages below.", &[("AmbientLight.Main", ""), ("AmbientLight.Status", "")]),
    page("Light", "Ambient Occlusion", Value(P::OccludeOn), "Shade where things meet and in corners. NVForever's own rests meanwhile.", &[("AmbientOcclusion.Exteriors/Interiors", ""), ("AmbientOcclusion.GTAO", ""), ("AmbientOcclusion.Status", ""), ("AmbientOcclusion.Skylighting", "Under roofs")]),
    page("Light", "Bounce Light", Value(P::BounceOn), "Lit surfaces throw their colour on what is near them. NVForever's own screen-space bounce rests meanwhile.", &[("BounceLight.Main", ""), ("BounceLight.Status", "")]),
    page("Light", "Volumetric Light", Value(P::ShaftsOn), "Sun and moonlight in the air, cut by what throws a shadow. NVForever's own rests meanwhile.", &[("VolumetricLight.Main", "By day"), ("VolumetricLight.Night", "By night"), ("VolumetricLight.Status", ""), ("VolumetricLight.RT", "The wide look")]),
    page("Light", "Flashlight", Value(P::TorchOn), "Your light as Vegas Shaders has it: in your Pip-Boy's colour, on the gun, with a beam in the air.", &[("Flashlight.Main", ""), ("Flashlight.Interiors", "Indoors"), ("Flashlight.Deferred", ""), ("Flashlight.Status", "")]),
    page("Light", "Reflections", Value(P::MirrorOn), "Wet streets mirror the neon, the lamps and the sky; dry ground and floors can too.", &[("Reflections.Main", ""), ("Reflections.Status", ""), ("Reflections.RT", "The gun in your hands")]),
    page("Light", "Ray Tracing", Always, "Shadows, mirrors and light by rays through the world round you, on screen or not. Needs an RTX card or one like it, and Physical lighting. Each part goes with its own page.", &[("~Main.RayTracing#Where", ""), ("Reflections.RT#Rays", "Reflections"), ("ShadowsExteriors.RT", "The sun's shadows"), ("ShadowsInteriors.RT", "The lamps' shadows"), ("AmbientOcclusion.RT", "Corners and bounce light"), ("VolumetricLight.RT#Rays", "Light in the air"), ("~Main.RayTracing", "What the rays know of")]),
    page("Light", "Dust Motes", Row("vegas-dust-motes"), "Specks of dust floating in lamplight.", &[("DustMotes.Main", "")]),
    page("Light", "God Rays", Value(P::RaysOn), "Rays of light from the sun past what stands before it. NVForever's own sun shafts rest meanwhile.", &[("GodRays.Main", ""), ("GodRays.Coloring", "Colour"), ("GodRays.Status", "")]),
    page("Light", "Sun Glare", Value(P::GlareOn), "The sun as a lens sees it: a halo, a star and a streak.", &[("SunGlare.Main", ""), ("SunGlare.Status", "")]),
    page("Weather", "Sky", Value(P::SkyOn), "The sky's colours, the air's light in them, the stars and the moon. Needs Physical lighting.", &[("Sky.Main", ""), ("Sky.Physical", "Real air"), ("Sky.Clouds", "Flat clouds"), ("Sky.Status", "")]),
    page("Weather", "Fog", Row("vegas-fog"), "Drifting patches of fog, thicker at dawn and dusk, and a softened horizon.", &[("VolumetricFog.Main", ""), ("VolumetricFog.Night", "At night"), ("VolumetricFog.Interiors", "Indoors")]),
    page("Weather", "Near Fog", Value(P::NearFogOn), "A thin haze close by that hugs the ground, thicker in bad weather.", &[("VolumetricFog.NearFog", "")]),
    page("Weather", "Sandstorm", Row("vegas-sandstorm"), "While the weather is a sandstorm: rolling dust and streaks of sand.", &[("Sandstorm.Main", "")]),
    page("Weather", "Snow", Row("vegas-snow"), "Falling snow, and snow that lies on the ground.", &[("Snow.Main", "Falling"), ("SnowAccumulation.Main", "Lying")]),
    page("Weather", "Drops and Flakes", Value(P::FallOn), "Rain and snow as single drops and flakes in the world, that land and splash, in place of those drawn over the picture.", &[("GPUParticles.Main", ""), ("~Main.Precipitations", "")]),
    page("Weather", "Rain and Wetness", Row("vegas-materials"), "Falling rain, wet surfaces, puddles and drops. Part of the materials switch.", &[("Precipitations.Main", "Falling rain"), ("WetnessEffects.Main", "Wet surfaces"), ("WetnessEffects.HudRaindrops", "Drops"), ("Puddles.Main", "Puddles"), ("WetnessEffects.Raindrops", "Rings"), ("WetnessEffects.Debug", "Try it out"), ("Puddles.Debug", ""), ("WetnessEffects.Reflections", "Reflections")]),
    page("Weather", "Volumetric Clouds", Value(P::CloudOn), "Clouds with depth, lit by the sun, that drift and shade the ground. NVForever's own clouds and cloud shadows rest meanwhile.", &[("VolumetricClouds.Main", ""), ("VolumetricClouds.Status", "")]),
    page("Weather", "Cloud Shadows", Value(P::FlatShadeOn), "The game's own flat clouds throw moving shade on the land. Not with the volumetric clouds, which have a shade of their own.", &[("CloudShadows.Main", "")]),
    page("Weather", "Heat Haze", Value(P::HeatOn), "The far ground shimmers on hot, clear afternoons. NVForever's own heat haze rests meanwhile.", &[("HeatHaze.Main", ""), ("HeatHaze.Status", "")]),
    page("Weather", "Weather Colors", Value(P::SkyModeOn), "Every weather's colours times these.", &[("~WeatherMode.General", ""), ("~WeatherMode.Main", "")]),
    page("World", "Materials", Row("vegas-materials"), "Metal, stone, cloth and paint each reflect light their own way.", &[("PBR.Main/Night/Interiors/Rain/NightRain", ""), ("PBR.Main", ""), ("PBR.Dust", "Dust"), ("PBR.Metal", "Metal"), ("PBR.EnvMaps", "Chrome and glass"), ("PBR.MaterialRules", "Material classes"), ("PBR.Rmaos", "Material maps"), ("PBR.MicroShadow", "Crevices"), ("POM.Main", ""), ("PBR.Linear", "Textures")]),
    page("World", "Surface Shine", Value(P::SheenOn), "The sun's highlight and the sky's reflection on every surface outdoors.", &[("Specular.Exterior/Rain", ""), ("Specular.Status", "")]),
    page("World", "Ground", Row("vegas-materials"), "The landscape's shading. Part of the materials switch.", &[("Terrain.Main/Night/Rain/NightRain", ""), ("Terrain.Macro", "Large patches"), ("Terrain.Erosion", "Gullies"), ("Terrain.LOD", "Far land"), ("Terrain.LODBlending", "")]),
    page("World", "Grass", Row("vegas-materials"), "Grass that bends as you walk. Part of the materials switch.", &[("Grass.Main", ""), ("Grass.Interaction", "Bending"), ("Grass.Wind", "Wind"), ("Grass.Lights", "Lamps"), ("Grass.NormalMaps", "Bumps and highlight"), ("Grass.LOD", "Small grass")]),
    page("World", "3D Grass", Value(P::BladeOn), "The near grass as thousands of blades. Needs a strong graphics card.", &[("Grass.GPUGrass", "")]),
    page("World", "Plants", Value(P::BushOn), "Bushes, yuccas and Joshua trees move in the same wind as the grass.", &[("Plants.Wind", ""), ("Foliage.Main", "Leaves against the sun")]),
    page("World", "Weathering", Value(P::AgeOn), "Dust in the cracks, rust on metal, moss on shaded stone, and a muddy line above water.", &[("WorldSurface.Main", ""), ("WorldSurface.Dust", "Dust"), ("WorldSurface.Rust", "Rust"), ("WorldSurface.Waterline", "Water's edge"), ("WorldSurface.Moss", "Moss"), ("WorldSurface.Status", "")]),
    page("World", "Footprints", Value(P::PrintsOn), "Your own footprints, where each foot lands, in the shape of the boots you wear.", &[("Footprints.Main", "")]),
    page("World", "Flowing Blood", Value(P::BloodOn), "Blood that pools and creeps downhill, spurts, runs down walls and sticks to boots.", &[("BloodFluid.Main", ""), ("BloodFluid.Status", "")]),
    page("World", "Blood on Your Hands", Value(P::HandsOn), "Blood on your gloves and weapon after a close kill.", &[("HandBlood.Main", ""), ("HandBlood.Status", "")]),
    page("World", "Gear Weather", Value(P::GearOn), "Rain, frost, dust and mud gather on your arms and the gun in your hands.", &[("~Main.Quality", "")]),
    page("World", "Pip-Boy Sleeve", Value(P::FitOn), "Sleeves are pulled in under the Pip-Boy instead of poking through it.", &[("PipboyFit.Main", "")]),
    page("World", "Water", Value(P::WaterOn), "Vegas Shaders' own waves, depth, murk and reflections in place of NVForever's look.", &[("Water.Default/Interiors", ""), ("Water.Status", ""), ("Water.Placed", "Pools and basins")]),
    page("World", "Underwater", Value(P::UnderOn), "Under water: a wavering view, rays of light, light playing on the bottom, and the dark below. Murkiness is on the Water page.", &[("Water.Default", ""), ("Underwater.Status", ""), ("~Main.Water", "")]),
    page("World", "Skin", Value(P::SkinOn), "Light that spreads under the skin, glows through ears, and two highlights as real skin has. Needs the Materials switch, and NVForever's Subsurface scattering.", &[("Skin.Main/Interiors", ""), ("Skin.Status", ""), ("Skin.Main", ""), ("Skin.Scattering/Interiors", "Under the skin"), ("Skin.SSS", "As measured")]),
    page("World", "Particles", Value(P::PuffOn), "Smoke, dust, blood and debris take the light round them instead of glowing in the dark.", &[("Particles.Main", ""), ("Particles.Status", "")]),
    page("World", "Cloth", Value(P::ClothOn), "Flags, banners, curtains, tarps and tents move in the wind. The switch takes effect when you next start the game.", &[("Cloth.Main", ""), ("Cloth.Interiors", "Indoors")]),
    page("World", "Gun Effects", Row("vegas-gun-smoke"), "Smoke that hangs in the air after you shoot.", &[("GunFX.Main", "")]),
    page("Camera", "Motion Blur", Row("vegas-motion-blur"), "The picture smears when you turn fast.", &[("MotionBlur.FirstPersonView", "First person"), ("MotionBlur.ThirdPersonView", "Third person")]),
    page("Camera", "Depth of Field", Value(P::FocusOn), "Sharp where you look, soft nearer and farther.", &[("DepthOfField.FirstPersonView/ThirdPersonView/VanityView", ""), ("DepthOfField.Bokeh", "Shaped highlights"), ("DepthOfField.Status", "")]),
    page("Camera", "Sharpening", Value(P::SharpOn), "Crisper detail near you. NVForever's own sharpening rests meanwhile.", &[("Sharpening.Main/Interiors", ""), ("Sharpening.Main", ""), ("Sharpening.Status", "")]),
    page("Camera", "Water on the Lens", Value(P::DripOn), "Water runs off the picture as you come up from a dive.", &[("WaterLens.Main", ""), ("WaterLens.Status", "")]),
    page("Camera", "Low Health", Value(P::HurtOn), "The picture greys, blurs and darkens when you are badly hurt.", &[("LowHF.Main", ""), ("LowHF.Status", "")]),
    page("Camera", "Local Exposure", Row("vegas-local-exposure"), "Shade is lifted and bright parts are calmed, each part of the picture by itself.", &[("LocalExposure.Main", "")]),
    page("Camera", "Lens Smudges", Row("vegas-lens-smudges"), "Bright lights show the smudges on the glass.", &[("Lens.Main/Night/Interiors", "")]),
    page("Camera", "Dream", Row("vegas-dream"), "A trip: warping, drifting colours, tracers and glitches.", &[("Dream.Main", "")]),
    page("Camera", "Body Camera", Row("vegas-body-camera"), "The picture as a police body camera would film it.", &[("Bodycam.Main/Night/Interiors", ""), ("Bodycam.Main", "")]),
    page("Picture", "Tone Mapping", Value(P::MapOn), "How bright light is brought within what the screen can show, with Vegas Shaders' curves in place of NVForever's.", &[("Tonemapping.Main/Interiors", ""), ("Tonemapping.Main/Night/Interiors", ""), ("Tonemapping.Main", ""), ("Tonemapping.Status", "")]),
    page("Picture", "Exposure", Value(P::MeterOn), "The picture brightens in the dark and darkens in bright light, as eyes do.", &[("Exposure.Main/Night/Interiors", ""), ("Exposure.Main", ""), ("Exposure.Status", "")]),
    page("Picture", "Color Tables", Value(P::LutOn), "LUTs: files that say what each colour turns into, by day, by night and indoors.", &[("LUT.Main", ""), ("LUT.Status", "")]),
    page("Picture", "Bloom", Value(P::BloomOn), "Light that spreads round what is bright, in place of NVForever's.", &[("Bloom.Main/Night/Interiors", ""), ("Bloom.Main", ""), ("Bloom.Status", "")]),
    page("Picture", "Old Bloom", Value(P::OldBloomOn), "The glow round bright things as older versions had it. Rests while Bloom is on.", &[("BloomLegacy.Exteriors/Interiors", ""), ("BloomLegacy.Status", "")]),
    page("Picture", "Image Adjust", Value(P::AdjustOn), "Brightness, contrast and colour, by day, by night and indoors.", &[("ImageAdjust.Main/Night/Interiors", ""), ("ImageAdjust.Status", "")]),
    page("Picture", "Cinema", Value(P::FilmOn), "Film grain, colour fringes, deeper colour and dark edges.", &[("Cinema.Main", ""), ("Cinema.Status", "")]),
    page("Picture", "Coloring", Value(P::ToneOn), "A colour grade with curves, bleach and gamma.", &[("Coloring.Default", ""), ("Coloring.Status", "")]),
    page("Picture", "Sky Dither", Value(P::DitherOn), "Hides the bands in the sky's smooth colours.", &[("SkyDither.Main", ""), ("SkyDither.Status", "")]),
    page("Picture", "Steadier Edges", Value(P::SteadyOn), "Takes lone flickering pixels and stepped edges out of the picture.", &[("DitherBuster.Main", ""), ("DitherBuster.Status", "")]),
    page("Picture", "Edges and Upscaling", Always, "Anti-aliasing, DLSS, FSR and made-up frames, HDR: NVForever's own do what Vegas Shaders' TAA, SMAA, FSR and DLSS pages did.", &[("TAA.Main", "TAA"), ("~Main.Quality#size", "Vegas Shaders' effects")]),
];

impl Page {
    /// The page's values, by section, save the one that turns it on.
    pub fn values(&self) -> impl Iterator<Item = (&'static str, Vec<P>)> + use<> {
        let (sections, turns) = (self.sections, self.turns);
        let of = move |section: &str| -> Vec<P> { ALL.iter().copied().filter(|p| p.get().section == section && turns != Turns::Value(*p)).collect() };
        sections.iter().map(move |(section, heading)| (*heading, of(section))).filter(|(_, v)| !v.is_empty())
    }
}

/// The most parts a value has.
pub const PARTS: usize = 5;

/// Every value now, [`PARTS`] each, as its bits against its start's: all zero is as it starts.
static NOW: [AtomicU32; PARAMS.len() * PARTS] = [const { AtomicU32::new(0) }; PARAMS.len() * PARTS];

/// How much it rains, 0 to 1, for the values that differ by it.
static RAIN: AtomicU32 = AtomicU32::new(0);

/// Which view it is, for the values that differ by it: 0 first person, 1 third, 2 the vanity
/// camera (nvforever vegas_finish.rs sets it).
static VIEW: AtomicU32 = AtomicU32::new(0);

pub fn set_view(view: u32) {
    VIEW.store(view.min(2), Ordering::Relaxed);
}

/// Sets how much it rains (nvforever vegas_settings.rs alone).
pub fn set_rain(share: f32) {
    RAIN.store(share.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

impl P {
    pub fn get(self) -> &'static Param {
        &PARAMS[self as usize]
    }

    /// The value now; by day of one that differs by the hour.
    pub fn v(self) -> f32 {
        self.part(0)
    }

    /// Whether a switch is on.
    pub fn on(self) -> bool {
        self.v() > 0.5
    }

    /// Part `k` of the value now.
    pub fn part(self, k: usize) -> f32 {
        let start = self.get().start;
        let k = k.min(start.len() - 1);
        f32::from_bits(NOW[self as usize * PARTS + k].load(Ordering::Relaxed) ^ start[k].to_bits())
    }

    /// The value by the hour: `night` 0 to 1, or indoors.
    pub fn at(self, night: f32, indoors: bool) -> f32 {
        self.blend(|k| self.part(k), night, indoors)
    }

    fn blend(self, part: impl Fn(usize) -> f32, night: f32, indoors: bool) -> f32 {
        let mix = |a: usize, b: usize, by: f32| part(a) + (part(b) - part(a)) * by.clamp(0.0, 1.0);
        let rainy = |dry: [usize; 2], wet: [usize; 2]| {
            let rain = f32::from_bits(RAIN.load(Ordering::Relaxed));
            let (a, b) = (mix(dry[0], dry[1], night), mix(wet[0], wet[1], night));
            a + (b - a) * rain
        };
        match self.get().start.len() {
            3 if self.get().by_view() => part(VIEW.load(Ordering::Relaxed) as usize),
            2 if self.get().section.ends_with("/Rain") => mix(0, 1, f32::from_bits(RAIN.load(Ordering::Relaxed))),
            5 if indoors => part(2),
            5 => rainy([0, 1], [3, 4]),
            4 => rainy([0, 1], [2, 3]),
            3 if !indoors => part(0) + (part(1) - part(0)) * night.clamp(0.0, 1.0),
            // The last part is indoors.
            n if indoors => part(n - 1),
            _ => part(0),
        }
    }

    /// What [`Self::at`] gives as the value starts.
    pub fn starts_at(self, night: f32, indoors: bool) -> f32 {
        self.blend(|k| self.get().start[k.min(self.get().start.len() - 1)], night, indoors)
    }

    /// Sets part `k` (nvforever vegas_settings.rs alone).
    pub fn set(self, k: usize, v: f32) {
        let q = self.get();
        let k = k.min(q.start.len() - 1);
        NOW[self as usize * PARTS + k].store(q.fit(v).to_bits() ^ q.start[k].to_bits(), Ordering::Relaxed);
    }

    /// The value a file calls `section`.`key` ("Bodycam.Night", "Fisheye"), and which part of it.
    pub fn named(section: &str, key: &str) -> Option<(P, usize)> {
        ALL.iter().copied().find_map(|p| {
            let q = p.get();
            (q.key == key).then(|| (0..q.start.len()).find(|k| q.section_of(*k) == section)).flatten().map(|k| (p, k))
        })
    }
}

/// The hour as nvforever vegas_settings.rs last had it: how much of it is night, and whether indoors.
static HOUR: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

pub fn set_hour(night: f32, indoors: bool) {
    HOUR[0].store(night.to_bits(), Ordering::Relaxed);
    HOUR[1].store(u32::from(indoors), Ordering::Relaxed);
}

/// How much of the hour is night, and whether it is indoors.
pub fn hour() -> (f32, bool) {
    (f32::from_bits(HOUR[0].load(Ordering::Relaxed)), HOUR[1].load(Ordering::Relaxed) != 0)
}

impl P {
    /// The value for the hour and the place it is now.
    pub fn now(self) -> f32 {
        let (night, indoors) = hour();
        self.at(night, indoors)
    }
}

/// How many values the shaders have room for, in fours (bevy_render `VegasFrame::values`).
pub const FOURS: usize = 384;
/// The first value that is the engine's alone: the shaders get those before it.
pub const ENGINES: usize = P::SkyLightScale as usize;

/// `StormSight` as the shaders write it: `STORM_SIGHT`.
fn shouted(id: &str) -> String {
    let mut out = String::new();
    for (i, c) in id.chars().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// `vegas_values.wesl`.
pub fn shader() -> String {
    let mut out = String::from("// Written by vegas_values.rs `shader`; do not change it here. Where each value of the Vegas\n// Shaders port stands in `globals.vegas.values`, four to a vector.\n");
    for (i, p) in PARAMS[..ENGINES].iter().enumerate() {
        out += &format!("const {}: u32 = {i}u;\n", shouted(p.id));
    }
    out
}

pub const SHADER: &str = include_str!("vegas_values.wesl");
/// `vegas_wind.wesl`: the gusts.
pub const WIND: bevy::asset::Handle<bevy::shader::Shader> = bevy::asset::uuid_handle!("6b9e1c47-3a20-4f8d-b5c3-25510a1e5c79");
/// `vegas_marks.wesl`: weathering, footprints and blood.
pub const MARKS: bevy::asset::Handle<bevy::shader::Shader> = bevy::asset::uuid_handle!("6b9e1c47-3a20-4f8d-b5c3-25510a1e5c78");
pub const HANDLE: bevy::asset::Handle<bevy::shader::Shader> = bevy::asset::uuid_handle!("6b9e1c47-3a20-4f8d-b5c3-25510a1e5c77");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaders_names_are_the_tables() {
        if std::env::var_os("VEGAS_WRITE").is_some() {
            std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/vegas_values.wesl"), shader()).unwrap();
            return;
        }
        assert!(SHADER.replace("\r\n", "\n") == shader(), "run VEGAS_WRITE=1 cargo test -p nvf-assets --lib vegas_values");
        const { assert!(ENGINES <= FOURS * 4, "too many values: raise FOURS and bevy_render VEGAS_FOURS") };
    }

    #[test]
    fn every_value_can_be_what_it_starts_as() {
        for p in PARAMS {
            assert_eq!(p.start.len(), p.section.split('/').count(), "{}", p.id);
            for v in p.start {
                assert!(p.fit(*v) == *v && p.low < p.high, "{} {v}", p.id);
            }
            assert!(!p.label.is_empty() && !p.label.ends_with('.') && p.label.len() <= 34, "{}", p.id);
            assert!(p.note.is_empty() || p.note.ends_with('.'), "{}", p.id);
            assert!(p.kind != Kind::Switch || (p.low, p.high) == (0.0, 1.0), "{}", p.id);
        }
    }

    #[test]
    fn a_file_names_each_value_once() {
        let mut seen = std::collections::BTreeSet::new();
        for (i, p) in ALL.iter().enumerate() {
            let q = p.get();
            assert_eq!(*p as usize, i);
            for k in 0..q.start.len() {
                assert!(seen.insert((q.section_of(k), q.key)), "{} twice", q.id);
                assert_eq!(P::named(&q.section_of(k), q.key), Some((*p, k)));
            }
        }
        assert_eq!(P::named("Bodycam", "Fisheye"), None);
        assert_eq!(P::named("Bodycam.Night", "Fisheye"), Some((P::BodyBend, 1)));
    }

    /// (The one value no effect reads by the clock of a test: nothing else here sets one.)
    #[test]
    fn a_value_is_what_it_was_set_to() {
        let p = P::BodyColumns;
        assert_eq!((p.v(), p.at(0.5, false), p.at(0.0, true)), (0.6, 0.8, 0.8));
        p.set(1, 9.0);
        assert_eq!((p.v(), p.part(1), p.at(1.0, false)), (0.6, 2.0, 2.0), "no more than it may be");
        p.set(1, 1.0);
        assert_eq!(p.at(1.0, false), 1.0);
        // One that differs in the rain too.
        assert_eq!((P::RoughScale.at(0.0, false), P::RoughScale.at(1.0, false), P::LandLight.at(0.0, false), P::SkyLightScale.at(0.0, true)), (1.07, 1.0, 1.15, 0.0));
    }

    #[test]
    fn every_value_stands_on_one_page() {
        for p in ALL {
            let on: Vec<_> = PAGES.iter().filter(|g| g.sections.iter().any(|(s, _)| *s == p.get().section)).map(|g| g.name).collect();
            assert_eq!(on.len(), 1, "{:?}: {on:?}", p);
        }
        for g in PAGES {
            assert!(g.about.ends_with('.') && g.values().next().is_some(), "{}", g.name);
        }
    }

    /// A slider that turns nothing is worse than none: each value's name stands in the engine's
    /// code or shaders. Colours are read by their red, `Water.Placed`'s by the open water's.
    #[test]
    fn every_value_is_read_by_something() {
        let mut words = std::collections::HashSet::new();
        let mut folders: Vec<std::path::PathBuf> = ["src", "../nvforever/src", "../nvf-play/src", "../vendor/bevy_pbr/src"].iter().map(|d| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(d)).collect();
        while let Some(d) = folders.pop() {
            for f in std::fs::read_dir(&d).unwrap().flatten().map(|f| f.path()) {
                let name = f.file_name().unwrap().to_string_lossy().into_owned();
                if f.is_dir() {
                    folders.push(f);
                } else if (name.ends_with(".rs") || name.ends_with(".wesl")) && !name.starts_with("vegas_values") && !name.starts_with("vegas_gpu_tests") {
                    let text = std::fs::read_to_string(&f).unwrap();
                    words.extend(text.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase())).map(str::to_string));
                }
            }
        }
        // (What the last part of this file reads itself.)
        let own = include_str!("vegas_values.rs");
        let own = &own[own.find("\nimpl P {").unwrap_or(0)..own.find("\nmod tests {").unwrap()];
        words.extend(own.split(|c: char| !c.is_alphanumeric()).map(str::to_string));
        let read = |id: &str| words.contains(id) || words.contains(&shouted(id));
        let idle: Vec<_> = PARAMS.iter().filter(|p| {
            let red = p.id.strip_suffix("Green").or(p.id.strip_suffix("Blue")).map(|c| format!("{c}Red"));
            !read(p.id) && !red.is_some_and(|r| read(&r)) && p.section != "Water.Placed"
        }).map(|p| p.id).collect();
        assert!(idle.is_empty(), "nothing reads {idle:?}");
    }
}
