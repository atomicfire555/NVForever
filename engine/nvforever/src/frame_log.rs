//! Where the frames' time goes, in every run's log (2026-12-27): one line every
//! [`EVERY`] seconds of play with the frame rate, the main thread's time by Bevy schedule, the
//! scripts' and the player's physics steps' share of it, the render thread's by stage, and what
//! the frame limiter waited; then the slowest frame's own split. So a player's log says whether
//! the game's own work, the render thread or a limit holds the frames, without a switch, a
//! second start or a screenshot of the overlay's frame split (`perf_overlay/split.rs`, which has
//! the GPU's time too; its timestamps cost a little, so they stay with the overlay).
//!
//! Only frames in play count: menus, loading screens and pauses are left out. What is timed is timed with a clock read at each mark: small schedules around
//! the main ones, as `start_times.rs` has them, and systems between the render thread's sets,
//! about twenty reads a frame in all.
//!
//! - **main thread**: from the start of `First` to the end of `Last`, less the frame limiter's
//!   wait where it is made in `Last`; by schedule. **scripts** and **physics steps** lie inside it.
//! - **between frames**: from the end of `Last` to the next `First`: the hand-over to the render
//!   thread with what the main thread waits for it there, the extraction and the window's events.
//!   The limiter's wait lies in it too (`frame_pace.rs`) and is taken off.
//! - **render thread**: the `Render` schedule. Its `views` stage holds the wait for the window's
//!   next image, given on its own as well.
//!
//! The two threads work side by side, so a frame takes about as long as the longer of the main
//! thread (with what comes between its frames) and the render thread, or as the GPU or a limit
//! holds it.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bevy::ecs::schedule::{ScheduleLabel, SingleThreadedExecutor};
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, RenderSystems};

/// Seconds of play between two lines.
const EVERY: f64 = 30.0;

/// A frame this long is counted on its own (ms).
const LONG: f64 = 50.0;

/// The main thread's parts, by the mark that ends each.
const MAIN: [&str; 6] = ["First", "PreUpdate", "fixed steps and states", "Update", "PostUpdate", "Last"];

/// The render thread's stages, by the mark that ends each.
const RENDER: [&str; 5] = ["assets and views", "queues", "buffers and bind groups", "recording and submitting", "cleaning up"];

/// The marks round the main schedules, each a schedule of its own.
#[derive(ScheduleLabel, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Mark {
    Begins,
    /// The end of [`MAIN`]'s part with this number.
    Ends(usize),
}

/// One frame of the main thread, milliseconds.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Frame {
    /// From this frame's start to the next one's.
    whole: f64,
    parts: [f64; MAIN.len()],
    /// From the end of `Last` to the next start, less the limiter's wait.
    between: f64,
    limiter: f64,
    scripts: f64,
    physics: f64,
    steps: u32,
}

impl Frame {
    fn main(&self) -> f64 {
        self.parts.iter().sum()
    }

    fn add(&mut self, f: &Frame) {
        self.whole += f.whole;
        for (sum, part) in self.parts.iter_mut().zip(f.parts) {
            *sum += part;
        }
        self.between += f.between;
        self.limiter += f.limiter;
        self.scripts += f.scripts;
        self.physics += f.physics;
        self.steps += f.steps;
    }

    fn per(&self, n: f64) -> Frame {
        Frame {
            whole: self.whole / n,
            parts: self.parts.map(|p| p / n),
            between: self.between / n,
            limiter: self.limiter / n,
            scripts: self.scripts / n,
            physics: self.physics / n,
            steps: 0,
        }
    }

    /// The main thread's split, in words.
    fn split(&self) -> String {
        let parts: Vec<String> = MAIN.iter().zip(self.parts).map(|(name, ms)| format!("{name} {ms:.1}")).collect();
        format!("main thread {:.1} ms ({}; of it scripts {:.1}, physics steps {:.1}), {:.1} ms between frames", self.main(), parts.join(", "), self.scripts, self.physics, self.between)
    }
}

/// The render thread's sums since the main thread last took them.
#[derive(Default, Clone, Copy, Debug)]
struct RenderSums {
    frames: u32,
    stages: [Duration; RENDER.len()],
}

#[derive(Resource, Clone, Default)]
struct RenderClock(Arc<Mutex<RenderSums>>);

/// When the render thread's stage under way began.
#[derive(Resource, Default)]
struct RenderAt(Option<Instant>);

/// The frames since the last line.
#[derive(Resource, Default)]
struct FrameLog {
    /// When this frame and its part under way began.
    began: Option<(Instant, Instant)>,
    now: Frame,
    /// When the last frame's `Last` ended, and whether that frame was played.
    ended: Option<Instant>,
    played: bool,
    sum: Frame,
    frames: u32,
    long: u32,
    slowest: Frame,
    /// Totals at the last frame, whose growth is a frame's own.
    limiter_total: u64,
    scripts_total: f64,
    /// The swapchain's totals at the last line.
    waits: (u64, u64, u64, u64),
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// A frame begins: the one before is whole now, and counted if it was played and this one
/// followed it in play.
fn begins(mut log: ResMut<FrameLog>, render: Res<RenderClock>, mut physics: Option<ResMut<nvf_play::phys_load::PhysLoad>>, measuring: Option<Res<crate::graphics::MeasuringDiagnostics>>, cap: CapInputs) {
    let now = Instant::now();
    let log = &mut *log;
    let limiter_total = crate::frame_pace::LIMITER_WAITED_TOTAL_NANOS.load(Ordering::Relaxed);
    let limiter = (limiter_total - log.limiter_total) as f64 / 1e6;
    log.limiter_total = limiter_total;
    // The steps' time since the last frame; the measuring aid takes the same counts itself.
    let (steps, step_ms) = match physics.as_deref_mut() {
        Some(p) if measuring.is_none() => {
            let taken = std::mem::take(p);
            (taken.ticks, taken.step_secs * 1e3)
        }
        _ => (0, 0.0),
    };
    if let (Some((began, _)), Some(ended), true) = (log.began, log.ended, log.played) {
        let mut f = log.now;
        f.whole = ms(now - began);
        // The wait is made between frames, or in `Last` without a render thread of its own.
        let between = ms(now - ended);
        f.between = (between - limiter).max(0.0);
        let last = MAIN.len() - 1;
        f.parts[last] = (f.parts[last] - (limiter - between).max(0.0)).max(0.0);
        (f.limiter, f.steps, f.physics) = (limiter, steps, step_ms);
        log.sum.add(&f);
        log.frames += 1;
        log.long += u32::from(f.whole >= LONG);
        if f.whole > log.slowest.whole {
            log.slowest = f;
        }
    }
    if log.sum.whole >= EVERY * 1e3 {
        let sums = std::mem::take(&mut *render.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let waits = bevy::render::view::SWAPCHAIN_WAITS.totals();
        // Presents and image takes since the last line, on whichever thread they were made.
        let swapchain = Duration::from_nanos(waits.0.saturating_sub(log.waits.0) + waits.2.saturating_sub(log.waits.2));
        info!("{}", line(&log.sum, log.frames, log.long, &sums, swapchain, &cap.describe()));
        info!("frame times: the slowest took {:.1} ms: {}, the limiter {:.1} ms", log.slowest.whole, log.slowest.split(), log.slowest.limiter);
        (log.sum, log.frames, log.long, log.slowest, log.waits) = (default(), 0, 0, default(), waits);
    }
    log.now = Frame::default();
    log.began = Some((now, now));
}

/// The limits on the frames, for the line.
#[derive(bevy::ecs::system::SystemParam)]
struct CapInputs<'w> {
    pace: Option<Res<'w, crate::frame_pace::FramePace>>,
    refresh: Option<Res<'w, crate::frame_pace::Refresh>>,
    generation: Option<Res<'w, crate::frame_gen::FrameGeneration>>,
    usable: Option<Res<'w, crate::frame_gen::FrameGenUsable>>,
    cap: Option<Res<'w, crate::frame_gen::FrameGenCap>>,
    dlssg: Option<Res<'w, crate::frame_gen::DlssgRequest>>,
}

impl CapInputs<'_> {
    /// The display sync, its refresh rate, the frame limit and frame generation, as they are now.
    fn describe(&self) -> String {
        let Some(pace) = &self.pace else { return "no display".into() };
        let refresh = self.refresh.as_deref().copied().unwrap_or_default();
        let hz = refresh.millihertz.map_or_else(|| "refresh rate unknown".to_string(), |m| format!("{:.0} Hz", f64::from(m) / 1000.0));
        let limit = match crate::frame_pace::effective_cap(pace.cap, refresh.vrr_cap) {
            0 => "no frame limit".to_string(),
            cap => format!("a limit of {cap} shown"),
        };
        let generation = match self.generation.as_deref().map(|g| g.kind).unwrap_or_default() {
            crate::frame_gen::FrameGenKind::Fsr if self.usable.as_ref().is_some_and(|u| u.0) => {
                let cap = self.cap.as_deref().copied().unwrap_or_default();
                format!("FSR frame generation {}x, at most {} real", cap.shown, cap.real)
            }
            crate::frame_gen::FrameGenKind::Dlss if self.dlssg.as_ref().is_some_and(|d| d.on) => format!("DLSS frame generation {}x", self.dlssg.as_ref().map_or(1, |d| d.frames) + 1),
            _ => "no frame generation".to_string(),
        };
        format!("{:?}, {hz}, {limit}, {generation}", pace.sync)
    }
}

fn line(sum: &Frame, frames: u32, long: u32, render: &RenderSums, swapchain: Duration, limits: &str) -> String {
    let n = f64::from(frames.max(1));
    let mean = sum.per(n);
    let rn = f64::from(render.frames.max(1));
    let stages: Vec<String> = RENDER.iter().zip(render.stages).map(|(name, d)| format!("{name} {:.1}", ms(d) / rn)).collect();
    let all: Duration = render.stages.iter().sum();
    format!(
        "frame times: {frames} real frames in {:.0} s of play, {:.1} a second, {:.1} ms each, {long} of {LONG:.0} ms or more; {}; {:.1} physics steps a frame; render thread {:.1} ms ({}); the window's images and presents {:.1} ms; the frame limiter waited {:.1} ms ({limits})",
        sum.whole / 1e3,
        n / (sum.whole / 1e3).max(1e-6),
        mean.whole,
        mean.split(),
        f64::from(sum.steps) / n,
        ms(all) / rn,
        stages.join(", "),
        ms(swapchain) / n,
        mean.limiter,
    )
}

/// The end of the main thread's part `part`.
fn part_ends<const PART: usize>(mut log: ResMut<FrameLog>, state: Option<Res<State<nvf_play::PlayState>>>, script: Option<Res<nvf_play::script::ScriptState>>) {
    let now = Instant::now();
    let log = &mut *log;
    let Some((_, at)) = &mut log.began else { return };
    log.now.parts[PART] = ms(now - std::mem::replace(at, now));
    if PART + 1 == MAIN.len() {
        log.ended = Some(now);
        log.played = state.is_some_and(|s| *s.get() == nvf_play::PlayState::Playing);
        let total = script.as_deref().and_then(|s| s.rt.as_ref()).map_or(0.0, |rt| rt.stats.total_ms);
        // A new game's count starts at nothing again.
        log.now.scripts = if total >= log.scripts_total { total - log.scripts_total } else { total };
        log.scripts_total = total;
    }
}

fn render_begins(mut at: ResMut<RenderAt>) {
    at.0 = Some(Instant::now());
}

fn stage_ends<const STAGE: usize>(clock: Res<RenderClock>, mut at: ResMut<RenderAt>) {
    let now = Instant::now();
    let Some(began) = at.0.replace(now) else { return };
    let mut sums = clock.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    sums.stages[STAGE] += now - began;
    sums.frames += u32::from(STAGE + 1 == RENDER.len());
}

pub struct FrameLogPlugin;

impl Plugin for FrameLogPlugin {
    fn build(&self, app: &mut App) {
        let clock = RenderClock::default();
        app.init_resource::<FrameLog>().init_resource::<nvf_play::phys_load::PhysLoad>().insert_resource(clock.clone());
        let ends = (0..MAIN.len()).map(Mark::Ends);
        for mark in std::iter::once(Mark::Begins).chain(ends) {
            app.init_schedule(mark);
            app.edit_schedule(mark, |s| {
                s.set_executor(SingleThreadedExecutor::new());
            });
        }
        let mut order = app.world_mut().resource_mut::<bevy::app::MainScheduleOrder>();
        order.insert_before(First, Mark::Begins);
        order.insert_after(First, Mark::Ends(0));
        order.insert_after(PreUpdate, Mark::Ends(1));
        order.insert_before(Update, Mark::Ends(2));
        order.insert_after(Update, Mark::Ends(3));
        order.insert_after(PostUpdate, Mark::Ends(4));
        order.insert_after(Last, Mark::Ends(5));
        app.add_systems(Mark::Begins, begins)
            .add_systems(Mark::Ends(0), part_ends::<0>)
            .add_systems(Mark::Ends(1), part_ends::<1>)
            .add_systems(Mark::Ends(2), part_ends::<2>)
            .add_systems(Mark::Ends(3), part_ends::<3>)
            .add_systems(Mark::Ends(4), part_ends::<4>)
            .add_systems(Mark::Ends(5), part_ends::<5>);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(clock).init_resource::<RenderAt>().add_systems(
                Render,
                (
                    render_begins.before(RenderSystems::ExtractCommands),
                    stage_ends::<0>.after(RenderSystems::PrepareViews).before(RenderSystems::Queue),
                    stage_ends::<1>.after(RenderSystems::PhaseSort).before(RenderSystems::Prepare),
                    stage_ends::<2>.after(RenderSystems::Prepare).before(RenderSystems::Render),
                    stage_ends::<3>.after(RenderSystems::Render).before(RenderSystems::Cleanup),
                    stage_ends::<4>.after(RenderSystems::PostCleanup),
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_gives_a_frames_own_times() {
        let one = Frame { whole: 25.0, parts: [0.5, 1.0, 0.5, 12.0, 5.0, 1.0], between: 2.0, limiter: 3.0, scripts: 4.5, physics: 2.5, steps: 4 };
        assert_eq!(one.main(), 20.0);
        let mut sum = Frame::default();
        for _ in 0..40 {
            sum.add(&one);
        }
        let render = RenderSums { frames: 40, stages: [Duration::from_millis(40), Duration::from_millis(80), Duration::from_millis(120), Duration::from_millis(200), Duration::from_millis(0)] };
        let text = line(&sum, 40, 2, &render, Duration::from_millis(20), "Vsync, 144 Hz, no frame limit, no frame generation");
        assert_eq!(
            text,
            "frame times: 40 real frames in 1 s of play, 40.0 a second, 25.0 ms each, 2 of 50 ms or more; main thread 20.0 ms (First 0.5, PreUpdate 1.0, fixed steps and states 0.5, Update 12.0, PostUpdate 5.0, Last 1.0; of it scripts 4.5, physics steps 2.5), 2.0 ms between frames; 4.0 physics steps a frame; render thread 11.0 ms (assets and views 1.0, queues 2.0, buffers and bind groups 3.0, recording and submitting 5.0, cleaning up 0.0); the window's images and presents 0.5 ms; the frame limiter waited 3.0 ms (Vsync, 144 Hz, no frame limit, no frame generation)"
        );
    }

    /// The marks stand round the main schedules: work in `Update` is `Update`'s, and only frames
    /// in play are counted.
    #[test]
    fn a_frames_work_is_counted_where_it_is_done() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin, FrameLogPlugin)).init_state::<nvf_play::PlayState>();
        app.add_systems(Update, || std::thread::sleep(Duration::from_millis(5)));
        app.add_systems(PostUpdate, || std::thread::sleep(Duration::from_millis(2)));
        app.update();
        let playing = |app: &mut App, state| {
            app.insert_state::<nvf_play::PlayState>(state);
        };
        playing(&mut app, nvf_play::PlayState::Menu);
        app.update();
        *app.world_mut().resource_mut::<FrameLog>() = default();
        app.update();
        app.update();
        assert_eq!(app.world().resource::<FrameLog>().frames, 0, "a menu");
        playing(&mut app, nvf_play::PlayState::Playing);
        for _ in 0..4 {
            app.update();
        }
        let log = app.world().resource::<FrameLog>();
        assert_eq!(log.frames, 3, "the frame under way is not whole yet");
        let mean = log.sum.per(3.0);
        assert!(mean.parts[3] >= 5.0 && mean.parts[4] >= 2.0 && mean.parts[3] > mean.parts[4], "{mean:?}");
        assert!(mean.whole >= mean.main() - 1e-6, "{mean:?}");
    }
}
