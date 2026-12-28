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
| `crates/nvf-cover` | Plain rules and geometry, no game and no renderer: `geom` cuts triangle meshes, `settings` and `tables` read the mod's files, `kinds` says what breaks and as what, `cover` is one object and what a hit does to it, `built` finds the sheets and boards a thing is made of, `plates` gives each its health |
| `nvf_play::cover` | The game's side: hits in, collision, rounds that fly on, falling bodies, how long damage lasts |
| `nvf_play::phys` (`cut.rs`) | Collision in place of a model's, for as long as it is cut |
| `nvf_play::combat` | Notes every hit on a placed object (`Combat::cover`) and lets a round fly on (`Combat::go_on`) |
| `nvforever` `cover_draw.rs` | The drawn meshes, cut on worker threads, and the falling parts |
| `nvforever` `cover_breakers.rs` | Deathclaws and people with sledges on their way through cover |

## 2. An object

An object is looked at the first time something hits it: its collision, all in the model's
own space, as one mesh, its materials and its model's path say what it is (`kinds::make_of`),
or why it never breaks (one log line). There are four forms:

- **A wall** (`Form::Panel`): one flat side, cut right through.
- **Hollow** (`Form::Shell`: crates, barrels, vehicles): six sides, each a skin.
- **Put together** (`Form::Built`: shacks, shelves, ramps, door barricades, boxcar and junk
  walls): sheets and boards, each a side of its own (§2a).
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

### 2a. Things of many parts

`built::slabs` finds the parts in the collision mesh: what hangs together and is flat is one
sheet, board or post, and a mesh that is all one is taken apart along its flat faces. What
lies on a bigger part and wholly within it (a batten) goes with it. A vehicle of `[RVs]
sModels` keeps its six sides, each divided into panels of about 3 square metres.

Every part has the health its settings give it, by its size (`plates`). A round takes its
damage off it and leaves its hole; a swing breaks wood where it lands and dents metal
(`geom::dented`: the triangles there are made smaller, then pushed in); a blast takes what the
charge and the distance give, and leaves nothing of a part within `fObliterateKPa`. At no
health the part comes off in one. A part cut in two drops the smaller stretch.

What holds what up is found once, from which parts touch: a part stands while others that
reach no higher than it lead from it to the ground. A shack's ground is its deck, which never
breaks. Boards nailed over a door hold by themselves unless `[Planks] bCollapse` is 1. With
`fCollapseShare` of it down, the rest comes down, a vehicle with its frame in stretches of
about 3 m; and a shack with the trailers under it.

A part that comes off whole is taken out of the drawn mesh with everything that lies wholly in
its box (rivets, strips), so it falls as the sheet it is drawn as; what reaches out of the box
is cut.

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

A part that lands is heard and throws up dust: the impact effects of the weapon the settings
name (`[Creatures] iWeapon`, the super sledge) for its material and for dirt, at most four a
frame. It shakes the view a little by its weight, its speed and how near it is.

## 6. Breaking through

A creature that strikes with its own body and has a word of `[Creatures] sModels` in its
skeleton's path or its name, and a person with a heavy melee weapon drawn, come through cover
to their target (`cover_breakers.rs`). In a fight outdoors, with the target within `fLook` and
no nearer for `fStallSecs`, nine rays feel out what lies straight ahead, as wide and as high
as the body. Cover that breaks: it goes straight at it (`PostKind::Breach`, a post reached in
a straight line and not by the navmesh) and strikes it every `fSwingSecs` where it is in the
way. A clear way: it goes straight through. Anything else in the way, or 40 seconds without a
gap: it leaves it alone for a while and fights as before. Its body is the physics' all the
time, so it passes only what is really open.

A melee blow that finds its target out of reach strikes the cover in front of it as well.

## 7. Not built

- Graffiti, posters and flat signs that go with the wall they are on, and beds, boxes and
  other placed things that rest on what falls (loose ones wake and drop).
- Crates and barrels come apart into their sides, not into slats and staves; metal barrels are
  dented and holed but not knocked over.
- Fallen parts are not shot or broken again.
- Paths through a new opening for everybody else: they shoot and see through it, their ways
  are the navmesh's.
- The distant (LOD) version of an object is never cut.
- Co-op: each game breaks what its own player's and its own people's shots hit.
