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


use Turns::{Row, Value};

impl Param {
    /// The value's section for part `k`, as the file names it.
    pub fn section_of(&self, k: usize) -> String {
        let (effect, names) = self.section.rsplit_once('.').unwrap_or(("", self.section));
        format!("{effect}.{}", names.split('/').nth(k).unwrap_or(names))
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
        FogFar "DistantFogRange" "Horizon softening starts" [0.9] 0.0 1.0 n "";
        FogFarBlend "DistantFogBlend" "Horizon softening" [0.3] 0.0 2.0 n "";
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
    }
    "ShadowsExteriors.Deferred" {
        SunNoon "SunNoonElevation" "Height at noon" [45.0] 20.0 75.0 n "Degrees. Lower: longer shadows.";
        SunStrength "PhysicalSunStrength" "Sunlight" [1.0] 0.0 2.5 n "";
        SunBalance "PhysicalSunAmbientBalance" "Sky light by day" [0.6] 0.25 1.0 n "Lower: more contrast.";
        MoonStrength "PhysicalMoonStrength" "Moonlight" [1.0] 0.0 2.5 n "";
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
    }
    "PBR.Main/Night/Interiors/Rain/NightRain" {
        LightScale "LightingScale" "Sun and lamps" [1.15, 1.0, 1.0, 1.15, 1.0] 0.0 3.0 n "";
        AmbientScale "AmbientScale" "Ambient light" [0.5, 0.5, 0.5, 0.5, 0.5] 0.0 3.0 n "";
        ColourScale "Saturation" "Colour" [1.0, 1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "";
        MetalScale "MetalnessScale" "Metal" [1.0, 1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "";
        RoughScale "RoughnessScale" "Roughness" [1.07, 1.0, 1.0, 1.0, 1.0] 0.25 2.0 n "Lower: glossier.";
        CreviceScale "AOScale" "Shade in crevices" [1.0, 1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "What a _rmaos map says of it.";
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
    }
    "DepthOfField.Status" {
        FocusOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "DepthOfField.FirstPersonView" {
        FocusReach "BlurFallOff" "Sharp beyond" [1.5] 0.1 20.0 n "Thousands of game units: looking farther than this, all is sharp.";
        FocusMuch "Radius" "Blur" [1.5] 0.0 10.0 n "";
        FocusBright "DiameterRange" "Bright spots grow above" [0.8] 0.0 1.0 n "";
        FocusNear "NearBlurCutOff" "Nothing blurs nearer than" [100.0] 0.0 1000.0 n "Keeps your gun sharp.";
        FocusFar "DistantBlur" "Blur the far distance" [1.0] 0.0 1.0 b "";
        FocusFarMuch "DistantBlurStrength" "Far blur strength" [1.0] 0.0 4.0 n "";
        FocusFarFrom "DistantBlurStartRange" "Far blur starts" [30000.0] 0.0 200000.0 n "";
        FocusFarTo "DistantBlurEndRange" "Far blur is full" [150000.0] 100.0 400000.0 n "";
        FocusFarWide "BaseBlurRadius" "Far blur" [1.0] 0.0 10.0 n "";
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
    }
    "AmbientOcclusion.GTAO" {
        OccludePixels "MaxRadius" "Widest on screen" [64.0] 4.0 256.0 n "In pixels.";
    }
    "BounceLight.Status" {
        BounceOn "Enabled" "On" [0.0] 0.0 1.0 b "";
    }
    "BounceLight.Main" {
        BounceMuch "Strength" "Strength" [1.5] 0.0 5.0 n "";
        BounceReach "Radius" "Reach" [150.0] 10.0 1000.0 n "In game units.";
        BounceFar "DrawDistance" "Seen up to" [6000.0] 100.0 20000.0 n "";
        BounceOff "OffScreenLight" "Light from off the screen" [1.0] 0.0 4.0 n "";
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
        TorchBeam "BeamStrength" "Beam in the air" [1.0] 0.0 3.0 n "";
        TorchPhase "BeamAnisotropy" "Beam gathers forward" [0.45] 0.0 0.92 n "";
    }
    "Flashlight.Deferred" {
        TorchShadows "Shadows" "Shadows" [1.0] 0.0 1.0 b "";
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
    "PBR.Main/Night/Interiors/Rain/NightRain" {
        SkyLightScale "SkylightingScale" "Sky light" [0.5, 0.5, 0.0, 0.5, 0.5] 0.0 3.0 n "Light in the sky's own colours, over the ambient light.";
        SkyLightColour "SkylightingSaturation" "Sky light's colour" [1.0, 1.0, 1.0, 1.0, 1.0] 0.0 2.0 n "";
    }
    "Terrain.Main/Night/Rain/NightRain" {
        LandSkyLight "SkylightingScale" "Sky light" [0.5, 0.5, 0.5, 0.5] 0.0 3.0 n "";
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
    }
    "Sky.Clouds" {
        SkyCloudSeen "Transparency" "Opacity" [1.0] 0.0 1.0 n "";
        SkyCloudLight "Brightness" "Brightness" [1.0] 0.0 3.0 n "";
    }
}

/// What turns an effect on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turns {
    /// A Graphics row of NVForever's settings.
    Row(&'static str),
    /// A value of the table: the menu alone has it.
    Value(P),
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
    page("Light", "Sun and Moon", Row("vegas-sun"), "A lower, warmer sun on a real arc, and moonlight by the moon's phase.", &[("ShadowsExteriors.Deferred", "")]),
    page("Light", "Sun Shadows", Value(P::ShadeOn), "How dark the shadows of the sun and the moon are. Their sharpness is NVForever's own Shadow filter.", &[("ShadowsExteriors.Main", "")]),
    page("Light", "Lamps", Row("vegas-lamps"), "Lamps as big as they look: beams under shades, soft highlights, contrast in rooms.", &[("ShadowsInteriors.Deferred", "")]),
    page("Light", "Ambient Light", Value(P::AmbientOn), "Shade in corners and light from lit surfaces together, as Vegas Shaders has it to start with; it takes the place of the two pages below.", &[("AmbientLight.Main", ""), ("AmbientLight.Status", "")]),
    page("Light", "Ambient Occlusion", Value(P::OccludeOn), "Shade where things meet and in corners. NVForever's own rests meanwhile.", &[("AmbientOcclusion.Exteriors/Interiors", ""), ("AmbientOcclusion.GTAO", ""), ("AmbientOcclusion.Status", "")]),
    page("Light", "Bounce Light", Value(P::BounceOn), "Lit surfaces throw their colour on what is near them. NVForever's own screen-space bounce rests meanwhile.", &[("BounceLight.Main", ""), ("BounceLight.Status", "")]),
    page("Light", "Volumetric Light", Value(P::ShaftsOn), "Sun and moonlight in the air, cut by what throws a shadow. NVForever's own rests meanwhile.", &[("VolumetricLight.Main", "By day"), ("VolumetricLight.Night", "By night"), ("VolumetricLight.Status", "")]),
    page("Light", "Flashlight", Value(P::TorchOn), "Your light as Vegas Shaders has it: in your Pip-Boy's colour, on the gun, with a beam in the air.", &[("Flashlight.Main", ""), ("Flashlight.Interiors", "Indoors"), ("Flashlight.Deferred", ""), ("Flashlight.Status", "")]),
    page("Light", "Reflections", Value(P::MirrorOn), "Wet streets mirror the neon, the lamps and the sky; dry ground and floors can too.", &[("Reflections.Main", ""), ("Reflections.Status", "")]),
    page("Light", "Dust Motes", Row("vegas-dust-motes"), "Specks of dust floating in lamplight.", &[("DustMotes.Main", "")]),
    page("Light", "God Rays", Value(P::RaysOn), "Rays of light from the sun past what stands before it. NVForever's own sun shafts rest meanwhile.", &[("GodRays.Main", ""), ("GodRays.Coloring", "Colour"), ("GodRays.Status", "")]),
    page("Light", "Sun Glare", Value(P::GlareOn), "The sun as a lens sees it: a halo, a star and a streak.", &[("SunGlare.Main", ""), ("SunGlare.Status", "")]),
    page("Weather", "Sky", Value(P::SkyOn), "The sky's colours, the air's light in them, the stars and the moon. Needs Physical lighting.", &[("Sky.Main", ""), ("Sky.Physical", "Real air"), ("Sky.Clouds", "Flat clouds"), ("Sky.Status", "")]),
    page("Weather", "Fog", Row("vegas-fog"), "Drifting patches of fog, thicker at dawn and dusk, and a softened horizon.", &[("VolumetricFog.Main", ""), ("VolumetricFog.Night", "At night")]),
    page("Weather", "Near Fog", Value(P::NearFogOn), "A thin haze close by that hugs the ground, thicker in bad weather.", &[("VolumetricFog.NearFog", "")]),
    page("Weather", "Sandstorm", Row("vegas-sandstorm"), "While the weather is a sandstorm: rolling dust and streaks of sand.", &[("Sandstorm.Main", "")]),
    page("Weather", "Snow", Row("vegas-snow"), "Falling snow, and snow that lies on the ground.", &[("Snow.Main", "Falling"), ("SnowAccumulation.Main", "Lying")]),
    page("Weather", "Drops and Flakes", Value(P::FallOn), "Rain and snow as single drops and flakes in the world, that land and splash, in place of those drawn over the picture.", &[("GPUParticles.Main", "")]),
    page("Weather", "Rain and Wetness", Row("vegas-materials"), "Falling rain, wet surfaces, puddles and drops. Part of the materials switch.", &[("Precipitations.Main", "Falling rain"), ("WetnessEffects.Main", "Wet surfaces"), ("WetnessEffects.HudRaindrops", "Drops"), ("Puddles.Main", "Puddles")]),
    page("Weather", "Volumetric Clouds", Value(P::CloudOn), "Clouds with depth, lit by the sun, that drift and shade the ground. NVForever's own clouds and cloud shadows rest meanwhile.", &[("VolumetricClouds.Main", ""), ("VolumetricClouds.Status", "")]),
    page("Weather", "Heat Haze", Value(P::HeatOn), "The far ground shimmers on hot, clear afternoons. NVForever's own heat haze rests meanwhile.", &[("HeatHaze.Main", ""), ("HeatHaze.Status", "")]),
    page("World", "Materials", Row("vegas-materials"), "Metal, stone, cloth and paint each reflect light their own way.", &[("PBR.Main/Night/Interiors/Rain/NightRain", ""), ("PBR.Main", ""), ("PBR.Dust", "Dust")]),
    page("World", "Ground", Row("vegas-materials"), "The landscape's shading. Part of the materials switch.", &[("Terrain.Main/Night/Rain/NightRain", ""), ("Terrain.Macro", "Large patches")]),
    page("World", "Grass", Row("vegas-materials"), "Grass that bends as you walk. Part of the materials switch.", &[("Grass.Main", ""), ("Grass.Interaction", "Bending")]),
    page("World", "Water", Value(P::WaterOn), "Vegas Shaders' own waves, depth, murk and reflections in place of NVForever's look.", &[("Water.Default/Interiors", ""), ("Water.Status", "")]),
    page("World", "Underwater", Value(P::UnderOn), "Under water: a wavering view, rays of light, light playing on the bottom, and the dark below. Murkiness is on the Water page.", &[("Water.Default", ""), ("Underwater.Status", "")]),
    page("World", "Skin", Value(P::SkinOn), "Light that spreads under the skin, glows through ears, and two highlights as real skin has. Needs the Materials switch, and NVForever's Subsurface scattering.", &[("Skin.Main/Interiors", ""), ("Skin.Status", "")]),
    page("World", "Particles", Value(P::PuffOn), "Smoke, dust, blood and debris take the light round them instead of glowing in the dark.", &[("Particles.Main", ""), ("Particles.Status", "")]),
    page("World", "Cloth", Value(P::ClothOn), "Flags, banners, curtains, tarps and tents move in the wind. The switch takes effect when you next start the game.", &[("Cloth.Main", "")]),
    page("World", "Gun Effects", Row("vegas-gun-smoke"), "Smoke that hangs in the air after you shoot.", &[("GunFX.Main", "")]),
    page("Camera", "Motion Blur", Row("vegas-motion-blur"), "The picture smears when you turn fast.", &[("MotionBlur.FirstPersonView", "First person"), ("MotionBlur.ThirdPersonView", "Third person")]),
    page("Camera", "Depth of Field", Value(P::FocusOn), "Sharp where you look, soft nearer and farther.", &[("DepthOfField.FirstPersonView", ""), ("DepthOfField.Status", "")]),
    page("Camera", "Sharpening", Value(P::SharpOn), "Crisper detail near you. NVForever's own sharpening rests meanwhile.", &[("Sharpening.Main/Interiors", ""), ("Sharpening.Main", ""), ("Sharpening.Status", "")]),
    page("Camera", "Water on the Lens", Value(P::DripOn), "Water runs off the picture as you come up from a dive.", &[("WaterLens.Main", ""), ("WaterLens.Status", "")]),
    page("Camera", "Low Health", Value(P::HurtOn), "The picture greys, blurs and darkens when you are badly hurt.", &[("LowHF.Main", ""), ("LowHF.Status", "")]),
    page("Camera", "Local Exposure", Row("vegas-local-exposure"), "Shade is lifted and bright parts are calmed, each part of the picture by itself.", &[("LocalExposure.Main", "")]),
    page("Camera", "Lens Smudges", Row("vegas-lens-smudges"), "Bright lights show the smudges on the glass.", &[("Lens.Main/Night/Interiors", "")]),
    page("Camera", "Dream", Row("vegas-dream"), "A trip: warping, drifting colours, tracers and glitches.", &[("Dream.Main", "")]),
    page("Camera", "Body Camera", Row("vegas-body-camera"), "The picture as a police body camera would film it.", &[("Bodycam.Main/Night/Interiors", "")]),
    page("Picture", "Tone Mapping", Value(P::MapOn), "How bright light is brought within what the screen can show, with Vegas Shaders' curves in place of NVForever's.", &[("Tonemapping.Main/Interiors", ""), ("Tonemapping.Main/Night/Interiors", ""), ("Tonemapping.Main", ""), ("Tonemapping.Status", "")]),
    page("Picture", "Exposure", Value(P::MeterOn), "The picture brightens in the dark and darkens in bright light, as eyes do.", &[("Exposure.Main/Night/Interiors", ""), ("Exposure.Status", "")]),
    page("Picture", "Color Tables", Value(P::LutOn), "LUTs: files that say what each colour turns into, by day, by night and indoors.", &[("LUT.Main", ""), ("LUT.Status", "")]),
    page("Picture", "Bloom", Value(P::BloomOn), "Light that spreads round what is bright, in place of NVForever's.", &[("Bloom.Main/Night/Interiors", ""), ("Bloom.Main", ""), ("Bloom.Status", "")]),
    page("Picture", "Image Adjust", Value(P::AdjustOn), "Brightness, contrast and colour, by day, by night and indoors.", &[("ImageAdjust.Main/Night/Interiors", ""), ("ImageAdjust.Status", "")]),
    page("Picture", "Cinema", Value(P::FilmOn), "Film grain, colour fringes, deeper colour and dark edges.", &[("Cinema.Main", ""), ("Cinema.Status", "")]),
    page("Picture", "Coloring", Value(P::ToneOn), "A colour grade with curves, bleach and gamma.", &[("Coloring.Default", ""), ("Coloring.Status", "")]),
    page("Picture", "Sky Dither", Value(P::DitherOn), "Hides the bands in the sky's smooth colours.", &[("SkyDither.Main", ""), ("SkyDither.Status", "")]),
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

/// How many values the shaders have room for, in fours (bevy_render `VegasFrame::values`).
pub const FOURS: usize = 128;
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
}
