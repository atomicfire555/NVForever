# Vegas Shaders for NVForever (UNOFFICIAL) 0.1.1

A port of Vegas Shaders 1.1.8's screen effects to an NVForever code mod. It is not made or supported by the
Vegas Shaders, New Vegas Reloaded or NVForever projects. Please don't report its bugs to them.

Needs NVForever 0.10.1 or newer. No xNVSE, no DXVK, no `VegasShaders.dll`.

## Install

- **By hand:** put this folder at `Documents\My Games\NVForever\codemods\vegas-shaders-nvf\`
- **Mod Organizer 2:** in the mod's Data tree, put it at `NVForever\CodeMods\vegas-shaders-nvf\`

Then turn it on in the launcher's Code Mods page and accept its permissions. "Weather" is there because NVForever has no
read-only weather permission: the mod only reads it (indoors, under water, rain, fog distance) and never changes it.

Turn off NVForever's own **Sun shafts** if you leave God rays on, and its **Sharpening** if you turn this one's on.

## What is in it

| Effect | Default | Difference from Vegas Shaders |
|---|---|---|
| Near fog | on | Only the near haze layer, not the full volumetric fog. Fog colour follows the time of day, not the weather's own colours |
| God rays | on | One pass of 40 samples instead of three blurs; scaled down because the picture is already tone mapped |
| Sun glare | off | Cover is measured each frame and not eased over several |
| Depth of field | off | Focus follows the crosshair distance; one blur pass instead of six. On NVForever 0.10.1 it follows the middle of the picture, without easing |
| Sharpening | off | Both filters (standard and AMD CAS) |
| Water lens | on | The ripple is calculated instead of read from the texture |
| Low health look | off | Same maths |
| Film look (Cinema) | on | Grain is calculated instead of read from a texture; no letterbox bars |
| Colour grade (Coloring) | off | The Default preset only, no per-place presets. For `.cube` LUTs use NVForever's own visual presets |
| Image adjust | on, neutral | Same maths, with day, night and indoor values |

Defaults are the ones Vegas Shaders ships. Each setting's description names the Vegas Shaders key it comes from.

## 0.1.1 changes

The light mask needs both air and sun passes. If another mod leaves too few slots,
the port keeps fog available without writing the mask. Depth effects skip views without depth.
Autofocus resets when a save loads, low-health blur and dark edges work at zero grey,
and Image Adjust strength now controls saturation too.

## Limits

- NVForever runs at most four mod shaders at once, counted across all mods. This one uses two to four, depending on what is
  on: near fog 1, god rays or glare 1 more, focus / sharpening / lens effects 1, film look or grading 1.
  With the defaults it takes all four, so another shader mod will not fit beside it. Turning off Water on the lens frees one.
- The sun's path uses the Mojave climate (06:00 to 20:00). A mod with other sunrise times will put the rays slightly off.

`COMPATIBILITY.md` lists every Vegas Shaders effect and where it stands. Licence: GPL-3.0-or-later with the additional terms in
`LICENSE-VegasShaders.md`. Credits: `CREDITS.md`.
