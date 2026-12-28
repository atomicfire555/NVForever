# NV Destruction (`NVSE\Plugins\NVDestruction.dll`): what it does, for a build of our own

NV Destruction by Momus Digital (Nexus Mods `newvegas/mods/101160`, MIT, repository
`momusdigital/nv-destruction`) makes open-air cover breakable. It is an xNVSE plugin and
nothing else: no ESP, no models, no textures. NVForever loads no plugin's code
([extender-compat](extender-compat.md) §2), so with it installed nothing broke. This note is
what our own build goes by; how that is built is [breakable-cover](../design/breakable-cover.md).

**Provenance.** The mod's `TESTING.md` says its hooks were planned from the original game's
decompiled code. So none of its code was opened: no source file, header or test, and the
DLL was never disassembled [design: the clean-room rule of CONTRIBUTING.md, taken to cover
code written from decompiled code]. Read were, at version 2.1.0 (2026-12-27):

- `README.md`, `CHANGELOG.md`, `TESTING.md`: what a player sees.
- `NVDestruction.ini`: the settings, their defaults and the comments over them.
- `data/ammo.tsv`, `data/guns.tsv`, `data/explosions.tsv`: their headings and the comments
  over them. The rows are read at run time from the player's own install; none is copied
  into NVForever.

Everything below is [documented] by those files unless tagged otherwise.

## 1. What breaks, and how

- Cover outdoors. Containers, beds, doors and trees never break.
- Plank walls, barricades, fences, posts, signs, crates and barrels; sheet metal; RVs, buses,
  wrecks and cars; concrete, sandbags and rocks. By lists of model names in the settings file,
  and by the collision's material and size.
- A round leaves a hole of its width. A 5.56 goes through a plank wall and flies on; a 9 mm
  stops in the wood, but a few into one spot open it. The wood round a hole is weakened.
- Concrete and rock take chips from rifles and chunks from .45-70, .50, Gauss and explosives,
  and always keep their core. A pistol never chips a rock.
- Vehicles: rifle rounds go through, pistol rounds leave holes.
- A frag grenade within about 4 m blows a plank barricade apart; sandbags and cinder block
  need the charge against them. Blasts do not add up on fences and panels.
- Heavy melee breaks cover by the weapon's own damage: sledgehammers, power fists, super
  sledges, ballistic fists. Blades and fists do not.
- What nothing holds any more falls. A crate falls apart once 15 % of all its faces or 30 %
  of one is gone; a wall with 60 % of it gone is wrecked.
- Everyone sees and shoots through the openings, V.A.T.S. too, and enemies break cover by the
  same rules.
- Damage lasts while the place is loaded and three in-game days after. A loaded save has
  everything whole.

- Trailers, buses and wrecks come apart panel by panel along their rivet lines and dent before
  that; shacks, ramps and shelves sheet by sheet and board by board. A part with nothing under
  it falls; with enough of it down the rest comes down, a vehicle with its frame.
- Deathclaws, and people with a sledge or a power fist, break through to their target.
- Crates come apart into slats and wooden barrels into staves. Metal barrels dent, take holes
  and are knocked over. Boards and sheets that fell are holed and break again.
- Graffiti, posters and flat signs fall with the metal they are on, and what rests on
  something that goes falls with it.

Counts the README's toughness table gives, at toughness 1 (our tests hold to them): a door
barricade's board, 9 mm 16 and .50 3 rounds, sledgehammer 1; a bus panel, sledgehammer 4 and
super sledge 2; a shack's wall sheet, sledgehammer 2 and super sledge 1; a metal barrel torn apart, super
sledge 6 (4 at toughness 0.5, 10 at 2).

## 2. The settings file

`[section] key = value`, `;` and `#` for comments, a decimal comma as good as a point. The
keys NVForever reads, with their defaults, are the table in `crates/nvf-cover/src/settings.rs`;
those of parts that are not built are its `NOT_YET`, and the log names the ones a player has
switched on.

## 3. The tables

Tab separated, `#` comments first, then a heading line. A record is its plugin's file name and
its local FormID in hexadecimal (`file`, `local_id`).

| File | Columns used | Meaning |
|---|---|---|
| `ammo.tsv` | `class`, `energy_j`, `width_mm`, `heat` | A cartridge: class 0 (soft lead) to 6 (Gauss), muzzle energy in joules and width in millimetres of one pellet, whether it burns its way in |
| `guns.tsv` | the same | A gun whose shot its ammunition does not tell (energy weapons, special guns); it wins over the cartridge's row |
| `explosions.tsv` | `charge_kg` | An explosion as kilograms of TNT |

A gun, cartridge or explosion in none of them is estimated from the game's own damage and
radius (`nvf_cover::tables`) [design].

## 4. What was not looked at

How the mod itself cuts a mesh, spreads damage, finds what holds what up or moves its pieces.
Ours is worked out anew [design] and will not match it hole for hole.
