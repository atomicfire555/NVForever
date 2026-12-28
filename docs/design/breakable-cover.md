# Breakable cover

NVForever's own build of the mod NV Destruction, for players who have it in their Data
folder. What the mod does, and where that is known from:
[spec-notes/nv-destruction](../spec-notes/nv-destruction.md). Everything here is [design].

It is on when the plugin or its settings file is in Data and `bEnabled` is not 0, and off
otherwise. There is no row in NVForever's settings: the mod's own file is the settings page,
and it is read again when it changes.

## 1. Parts

| Where | What |
|---|---|
| `crates/nvf-cover` | Plain rules and geometry, no game and no renderer: `geom` cuts triangle meshes, `settings` and `tables` read the mod's files, `kinds` says what breaks and as what, `cover` is one object and what a hit does to it |
| `nvf_play::cover` | The game's side: hits in, collision, rounds that fly on, falling bodies, how long damage lasts |
| `nvf_play::phys` (`cut.rs`) | Collision in place of a model's, for as long as it is cut |
| `nvf_play::combat` | Notes every hit on a placed object (`Combat::cover`) and lets a round fly on (`Combat::go_on`) |
| `nvforever` `cover_draw.rs` | The drawn meshes, cut on worker threads, and the falling parts |

## 2. An object

An object is looked at the first time something hits it: its collision, all in the model's
own space, as one mesh, its materials and its model's path say what it is (`kinds::make_of`),
or why it never breaks (one log line). There are three forms:

- **A wall** (`Form::Panel`): one flat side, cut right through.
- **Hollow** (`Form::Shell`: crates, barrels, vehicles): six sides, each a skin.
- **Solid** (`Form::Lump`: concrete, rock, solid wood): craters, and always a core.

A side is a grid of patches a hand's breadth wide with shared, slightly crooked corners, so
that the edge of an opening looks torn and neighbouring patches still meet exactly. Each patch
has a strength. A round takes some from the patch it meets and, in wood, less from those
about it; at none the patch is gone.

After patches went, what no longer reaches the ground through patches that can carry it comes
off as one part and falls. A wall past `fWrecked` comes down whole, a crate past its shares
falls apart.

**Two kinds of change.** A bullet hole is drawn, and changes no collision: it is a few
millimetres wide. An opening (a gone patch) is cut out of the collision as well, so rounds,
sight, V.A.T.S. and bodies pass it with no rule of their own. That is why a wall under fire
costs next to nothing until a patch goes.

## 3. Rounds that fly on

A round that struck a placed object is kept with its hit while cover breaks. If it goes
through (`Cover::goes_through`: its class, the thickness on its line, what is left of its
energy), it is put back in flight behind the object with the share of its blow it has left
(`Projectile::power`, which scales its damage), and hits what is next as any shot does. A
vehicle's sides are met one by one, so somebody inside is hit through the near one.

## 4. Cutting a mesh

`geom::cut_hole` and `geom::cut_patches` clip triangles against prisms and close the cut with
walls between the surfaces they find, so that a board shows its thickness; a sheet with no
back gets a small folded edge. Texture coordinates, normals, tangents and colours are carried
over, and the walls take the texture beside them. The same code cuts drawn and collision
meshes.

Drawn meshes are on the GPU alone. The first hit on a model has a worker thread prepare it
again with its arrays kept; the holes are then cut in one after another and kept
(`Drawn::holed`), and the openings are cut from that each time, since they grow. The object
keeps its look until the new meshes are in.

## 5. Falling parts

Each is one box of the physics about the part, standing as the part stood, pushed the way of
what broke it. It meets the world and other bodies, not the characters, and no round. At most
`iMaxPieces` lie about; the farthest from the player go first.

## 6. Not built

- Sheet-metal shacks and shelves (they stay whole), and RVs coming apart panel by panel along
  their rivets with a frame that comes down: a vehicle gets holes and openings only.
- Dents, graffiti that goes with its wall, dust and sounds of a collapse, the camera shake.
- Loose things that rest on what falls: they wake only when something touches them.
- Deathclaws and people with sledges breaking through cover.
- Paths through a new opening: people shoot and see through it, their ways are the navmesh's.
- The distant (LOD) version of an object is never cut.
- Co-op: each game breaks what its own player's and its own people's shots hit.
