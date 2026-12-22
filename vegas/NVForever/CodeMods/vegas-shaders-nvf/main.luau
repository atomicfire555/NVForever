-- SPDX-License-Identifier: GPL-3.0-or-later (with the additional terms in LICENSE-VegasShaders.md)
-- Vegas Shaders for NVForever (UNOFFICIAL): works out each effect's inputs once per frame, as the
-- effects' UpdateConstants do in Vegas Shaders, and hands them to the shaders in shaders.luau.

local PLAYER = 0x14
-- The default Mojave climate: sunrise 06:00-08:00, sunset 18:00-20:00 (NVForever docs/spec-notes/world.md).
local SUNRISE_BEGIN, SUNRISE_END, SUNSET_BEGIN, SUNSET_END = 6.0, 8.0, 18.0, 20.0
local SUN_SOUTH = math.rad(9.0)

-- Draw order. NVForever runs at most four mod shaders in all, so one that nothing uses is not registered.
local ORDER = { "air", "sun", "lens", "grade" }
local PRIORITY = { air = 100, sun = 101, lens = 102, grade = 103 }

local cfg: { [string]: any } = {}
local handles: { [string]: any } = {}
local failed: { [string]: boolean } = {}
local time_real = 0.0
local focus = 0.0
local water_fade = 0.0
local was_underwater = false
local hour_global: number? = nil
local warned: { [string]: boolean } = {}
local dirty = false

local KEYS_BOOL = { "fog_enabled", "rays_enabled", "rays_time", "glare_enabled", "dof_enabled", "dof_distant",
    "sharp_enabled", "sharp_cas", "water_enabled", "low_enabled", "cinema_enabled", "color_enabled" }
local KEYS_FLOAT = {
    "fog_opacity", "fog_start", "fog_range", "fog_height_falloff", "fog_sun_scatter", "fog_noise", "fog_night",
    "fog_clear", "fog_foggy", "fog_saturation",
    "rays_day", "rays_night", "rays_intensity", "rays_length", "rays_luminance", "rays_tint", "rays_r", "rays_g", "rays_b",
    "glare_strength", "glare_halo_size", "glare_halo", "glare_spikes", "glare_spike_length", "glare_spike_width",
    "glare_spike", "glare_rotation", "glare_streak_length", "glare_streak_width", "glare_streak", "glare_chromatic",
    "glare_sun_size", "glare_sunset",
    "dof_hyperfocal", "dof_radius", "dof_bokeh", "dof_near_cut", "dof_speed", "dof_distant_start", "dof_distant_end",
    "dof_distant_strength", "dof_distant_radius",
    "sharp_strength", "sharp_distance",
    "water_amount", "water_viscosity", "water_time_a", "water_time_b",
    "low_health", "low_fatigue", "low_grey", "low_blur", "low_vignette", "low_darkness",
    "cinema_chroma", "cinema_grain", "cinema_overlay", "cinema_vignette", "cinema_vignette_radius",
    "color_strength", "color_base_gamma", "color_effect_gamma", "color_effect_gamma_r", "color_effect_gamma_g",
    "color_effect_gamma_b", "color_curve", "color_curve_r", "color_curve_g", "color_curve_b", "color_bleach",
    "color_bleach_luma", "color_contrast", "color_fade", "color_linearization", "color_saturation",
}
local ADJUST = { "brightness", "contrast", "saturation", "strength", "dark_r", "dark_g", "dark_b", "light_r", "light_g", "light_b" }
for _, group in ipairs({ "day", "night", "in" }) do
    for _, name in ipairs(ADJUST) do
        table.insert(KEYS_FLOAT, group .. "_" .. name)
    end
end

local function warn_once(key: string, text: string)
    if not warned[key] then
        warned[key] = true
        log.warn("Vegas Shaders: " .. text)
    end
end

local function lerp(a: number, b: number, t: number): number
    return a + (b - a) * t
end

local function sat(x: number): number
    return math.clamp(x, 0.0, 1.0)
end

local function ramp(a: number, b: number, x: number): number
    return sat((x - a) / (b - a))
end

local function smooth(a: number, b: number, x: number): number
    local t = ramp(a, b, x)
    return t * t * (3.0 - 2.0 * t)
end

local function read_config()
    for _, key in ipairs(KEYS_BOOL) do
        cfg[key] = config.get_bool(key) == true
    end
    for _, key in ipairs(KEYS_FLOAT) do
        cfg[key] = config.get_float(key) or 0.0
    end
end

local function adjusts(): boolean
    for _, group in ipairs({ "day", "night", "in" }) do
        for _, name in ipairs(ADJUST) do
            if name ~= "strength" and math.abs(cfg[group .. "_" .. name] - 1.0) > 0.0005 then
                return true
            end
        end
    end
    return false
end

local function wanted(name: string): boolean
    local sun_work = cfg.rays_enabled or cfg.glare_enabled
    if name == "air" then
        return cfg.fog_enabled or sun_work
    elseif name == "sun" then
        return sun_work
    elseif name == "lens" then
        return cfg.dof_enabled or cfg.dof_distant or cfg.sharp_enabled or cfg.water_enabled or cfg.low_enabled
    end
    return cfg.cinema_enabled or cfg.color_enabled or adjusts()
end

local function sync_shaders()
    for _, name in ipairs(ORDER) do
        if handles[name] and not wanted(name) then
            render_fx.remove_post_shader(handles[name])
            handles[name] = nil
        end
    end
    for _, name in ipairs(ORDER) do
        -- The sun reads the air pass's mask. Never read ordinary scene alpha as sunlight.
        if not handles[name] and wanted(name) and (name ~= "sun" or handles.air) then
            local handle, err = render_fx.register_post_shader({
                shader_key = "vs-" .. name,
                wgsl_source = VSNF_SHADERS[name],
                priority = PRIORITY[name],
            })
            if handle then
                handles[name] = handle
                failed[name] = nil
                render_fx.update_post_shader_uniforms(handle, {}, false)
            elseif not failed[name] then
                failed[name] = true
                log.warn("Vegas Shaders: the " .. name .. " shader is not running: " .. (err and err.message or "unknown error"))
            end
        end
    end
end

local function game_hour(): number
    if not hour_global then
        local ok, id = pcall(forms.by_editor_id, "GameHour")
        if ok and id then
            hour_global = id
        end
    end
    if hour_global then
        local ok, hour = pcall(globals.get, hour_global)
        if ok and type(hour) == "number" then
            return hour % 24.0
        end
    end
    warn_once("hour", "the game clock could not be read; the sun effects use noon")
    return 12.0
end

-- The same path NVForever's sun takes: due east at sunrise, due west at sunset, 9 degrees to the south.
local function sun_direction(hour: number): (number, number, number)
    local day = SUNSET_END - SUNRISE_BEGIN
    local t = (hour - SUNRISE_BEGIN) % 24.0
    local theta = if t <= day then math.pi * t / day else math.pi + math.pi * (t - day) / (24.0 - day)
    local c, k, s = math.cos(theta), -math.tan(SUN_SOUTH), math.sin(theta)
    local n = math.sqrt(c * c + k * k + s * s)
    return c / n, k / n, s / n
end

local function mix3(a: { number }, b: { number }, t: number): { number }
    return { lerp(a[1], b[1], t), lerp(a[2], b[2], t), lerp(a[3], b[3], t) }
end

-- Linear colours. The mod API does not give the weather's own sky and sun colours, which Vegas Shaders
-- reads from the game, so the time of day picks between these.
local SUN_DAY = { 1.0, 0.86, 0.68 }
local SUN_LOW = { 1.0, 0.45, 0.16 }
local SUNSET_BOOST = { 0.45, 0.10, 0.02 }
local FOG_DAY = { 0.42, 0.44, 0.46 }
local FOG_LOW = { 0.40, 0.22, 0.12 }
local FOG_NIGHT = { 0.010, 0.014, 0.024 }

local function share_of(av: string): number
    local ok, now = pcall(actors.get_av, PLAYER, av)
    local ok_base, base = pcall(actors.get_base_av, PLAYER, av)
    if ok and ok_base and type(now) == "number" and type(base) == "number" and base > 0.0 then
        return now / base
    end
    return 1.0
end

local function push(name: string, params: { number }, enabled: boolean)
    local handle = handles[name]
    if handle then
        local ok, err = render_fx.update_post_shader_uniforms(handle, params, enabled)
        if not ok then
            warn_once("push-" .. name, name .. " settings were refused: " .. (err and err.message or "unknown error"))
        end
    end
end

local function low_health(): (number, number, number, number)
    if not cfg.low_enabled then
        return 0.0, 0.0, 0.0, 0.0
    end
    local health = share_of("Health")
    if health <= 0.0 then
        return 0.0, 0.0, 0.0, 0.0
    end
    if health < cfg.low_health then
        local k = 1.0 - health / cfg.low_health
        return sat(k * cfg.low_grey), k * 0.01 * cfg.low_blur, k * 20.0 * cfg.low_vignette, (1.0 - k) * cfg.low_darkness
    end
    local fatigue = share_of("Fatigue")
    if fatigue < cfg.low_fatigue then
        return sat((1.0 - fatigue / cfg.low_fatigue) * cfg.low_grey), 0.0, 0.0, 0.0
    end
    return 0.0, 0.0, 0.0, 0.0
end

local function update(dt: number)
    time_real = (time_real + dt) % 36000.0

    local state = weather.get_state()
    local interior = state ~= nil and state.is_interior == true
    local underwater = state ~= nil and state.is_underwater == true
    if not state then
        warn_once("weather", "the weather could not be read; clear weather outdoors is assumed")
    end

    local hour = game_hour()
    local sx, sy, sz = sun_direction(hour)
    local day = ramp(SUNRISE_BEGIN, SUNRISE_END, hour) - ramp(SUNSET_BEGIN, SUNSET_END, hour)
    local low = 1.0 - math.max(sz, 0.0)
    local outside = not interior and not underwater
    local sun_up = outside and sz > 0.0
    local sunset = low ^ 8.0
    local sun = mix3(SUN_DAY, SUN_LOW, sunset)

    if handles.air then
        local foggy = 0.0
        if state then
            foggy = 1.0 - ramp(12000.0, 26000.0, state.effective_fog_end or 26000.0)
            if state.effective_precipitation == "rain" then
                foggy = 1.0
            end
        end
        local opacity = 0.0
        if cfg.fog_enabled and outside then
            opacity = math.min(cfg.fog_opacity * lerp(cfg.fog_clear, cfg.fog_foggy, foggy) * lerp(cfg.fog_night, 1.0, day), 0.85)
        end
        local fog = mix3(FOG_NIGHT, mix3(FOG_LOW, FOG_DAY, smooth(0.0, 0.5, sz)), day)
        local grey = 0.2126 * fog[1] + 0.7152 * fog[2] + 0.0722 * fog[3]
        fog = mix3({ grey, grey, grey }, fog, cfg.fog_saturation)
        local mask = if handles.sun and sun_up and (cfg.rays_enabled or cfg.glare_enabled) then 1.0 else 0.0
        push("air", {
            sx, sy, sz, mask,
            opacity, cfg.fog_start, 1.0 / math.max(cfg.fog_range, 1.0), cfg.fog_height_falloff,
            cfg.fog_sun_scatter, cfg.fog_noise, smooth(0.1, 0.6, day), time_real * 0.02,
            math.max(fog[1], 0.0), math.max(fog[2], 0.0), math.max(fog[3], 0.0), low,
            sun[1], sun[2], sun[3], math.max(cfg.rays_luminance, 0.001),
            SUNSET_BOOST[1], SUNSET_BOOST[2], SUNSET_BOOST[3], cfg.rays_intensity,
        }, mask > 0.0 or opacity > 0.0)
    end

    if handles.sun then
        local height = math.max(sz, 0.0)
        local curve = smooth(0.0, 1.0, day)
        -- 0.4: Vegas Shaders adds the rays before tone mapping, which holds the bright end down. NVForever's
        -- picture is already tone mapped here, so the full amount washes it out.
        local rays = if cfg.rays_enabled and sun_up then 0.4 * lerp(cfg.rays_night, cfg.rays_day, curve) else 0.0
        local time_factor = if cfg.rays_time then lerp(0.2, 4.0, low ^ 4.0) else 1.0
        local colour = {}
        local custom = { cfg.rays_r, cfg.rays_g, cfg.rays_b }
        local boost = sat((1.0 - height) ^ 8.0) * day
        local bright = {}
        for i = 1, 3 do
            bright[i] = (1.0 + height) * sun[i] + SUNSET_BOOST[i] * boost
            colour[i] = lerp(bright[i], custom[i] ^ 2.2, cfg.rays_tint)
        end
        local glare = 0.0
        if cfg.glare_enabled and sun_up then
            local lowness = sat(1.0 - height / 0.35)
            glare = cfg.glare_strength * sat(height / 0.06) * (1.0 + (cfg.glare_sunset - 1.0) * lowness * lowness) * sat(day * 2.0 - 1.0)
        end
        local lines = math.floor(cfg.glare_spikes * 0.5 + 0.5)
        local first = math.rad(cfg.glare_rotation)
        local step = if lines > 0 then math.pi / lines else 0.0
        push("sun", {
            sx, sy, sz, rays,
            colour[1], colour[2], colour[3], cfg.rays_length,
            low, time_factor, glare, cfg.glare_halo_size,
            cfg.glare_halo, lines, cfg.glare_spike_length, cfg.glare_spike_width,
            cfg.glare_spike, cfg.glare_streak_length, cfg.glare_streak_width, cfg.glare_streak,
            cfg.glare_chromatic, cfg.glare_sun_size, math.cos(first), math.sin(first),
            math.cos(step), math.sin(step), 0.0, 0.0,
            bright[1], bright[2], bright[3], 0.0,
        }, sun_up and handles.air ~= nil)
    end

    -- Water lens: starts when you come up, gone after 1.5 seconds. A long gap (a load) starts nothing.
    if dt >= 0.5 then
        was_underwater = underwater
        water_fade = 0.0
    elseif underwater then
        was_underwater = true
        water_fade = 0.0
    elseif was_underwater then
        was_underwater = false
        water_fade = 1.0
    elseif water_fade > 0.0 then
        water_fade = math.max(0.0, water_fade - dt / 1.5)
    end

    if handles.lens then
        local hyper = cfg.dof_hyperfocal * 1000.0
        if cfg.dof_enabled then
            if camera and camera.player_view then
                local view = camera.player_view()
                local aim = if view and view.crosshair_dist then math.clamp(view.crosshair_dist, 1.0, hyper) else hyper
                if focus <= 0.0 or dt >= 0.5 then
                    focus = aim
                end
                focus = math.clamp(lerp(focus, aim, 1.0 - math.exp(-3.0 * dt / math.max(cfg.dof_speed, 0.02))), 1.0, hyper)
            else
                -- NVForever 0.10.1 has no player_view: 0 tells the shader to focus on the middle of the picture.
                focus = 0.0
            end
        end
        local water = if cfg.water_enabled then cfg.water_amount * water_fade else 0.0
        local grey, blur, vignette, floor_level = low_health()
        local distant = if cfg.dof_distant and outside then cfg.dof_distant_strength else 0.0
        local sharp = if cfg.sharp_enabled then cfg.sharp_distance * 1000.0 else 0.0
        push("lens", {
            time_real * cfg.water_time_a, time_real * cfg.water_time_b, cfg.water_viscosity, water,
            grey, blur, vignette, floor_level,
            cfg.sharp_strength, sharp, if cfg.sharp_cas then 1.0 else 0.0, 0.0,
            focus, hyper, cfg.dof_near_cut, if cfg.dof_enabled then 1.0 else 0.0,
            cfg.dof_distant_start, cfg.dof_distant_end, distant, cfg.dof_distant_radius,
            cfg.dof_bokeh, cfg.dof_radius, 0.0, 0.0,
        }, water > 0.0 or grey > 0.0 or blur > 0.0 or vignette > 0.0 or sharp > 0.0 or cfg.dof_enabled or distant > 0.0)
    end

    if handles.grade then
        local a = {}
        local curve = smooth(0.0, 1.0, day)
        for _, name in ipairs(ADJUST) do
            a[name] = if interior then cfg["in_" .. name] else lerp(cfg["night_" .. name], cfg["day_" .. name], curve)
        end
        local film = if cfg.cinema_enabled then 1.0 else 0.0
        push("grade", {
            a.brightness, a.contrast, a.saturation, a.strength,
            a.dark_r, a.dark_g, a.dark_b, cfg.cinema_vignette_radius,
            a.light_r, a.light_g, a.light_b, cfg.cinema_vignette * film,
            cfg.cinema_overlay * film, cfg.cinema_grain * film, cfg.cinema_chroma * film, if cfg.color_enabled then 1.0 else 0.0,
            cfg.color_curve, cfg.color_curve_r, cfg.color_curve_g, cfg.color_curve_b,
            cfg.color_effect_gamma, cfg.color_effect_gamma_r, cfg.color_effect_gamma_g, cfg.color_effect_gamma_b,
            cfg.color_strength, cfg.color_base_gamma, cfg.color_fade, cfg.color_contrast,
            cfg.color_saturation, cfg.color_bleach, cfg.color_bleach_luma, cfg.color_linearization,
        }, true)
    end
end

function on_init()
    read_config()
    sync_shaders()
    events.subscribe("tick")
    events.subscribe("game-loaded")
    log.info("Vegas Shaders for NVForever 0.1.1 (unofficial) loaded")
end

function on_config_changed(_key: string)
    dirty = true
end

function on_event(kind: string, data: any)
    if kind == "game-loaded" then
        hour_global = nil
        focus = 0.0
        water_fade = 0.0
        was_underwater = false
    elseif kind == "tick" then
        if dirty then
            dirty = false
            read_config()
            if not cfg.dof_enabled then
                focus = 0.0
            end
            sync_shaders()
        end
        update(math.max(data.dt or 0.0, 0.0))
    end
end
