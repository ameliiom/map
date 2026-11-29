# Map

A minimap and a world map for [Horizon](https://playhorizon.dev) (Minecraft: Java Edition 26.3 in Rust), in Minecraft's own look: a bevelled minimap that turns with you, every creature as its own face, waypoints and death points, a full-screen world map of everywhere you have been. English and Arabic; Arabic mirrors every screen.

## What it shows
- **Minimap**: square or circle, rotating or north-locked, zoom 1–6, compass letters, the faces of nearby players (mobs and items too with **Mobs on the minimap**; darker below you), waypoints (clamped to the edge when far), coordinates and optional biome, dimension, time and light. It sits top left in English and Arabic alike: the top right is the game's, for effect icons and toasts. Team's cards stack under it.
- **World map** (`M`): explored ground on black, cursor coordinates and biome, zoom, waypoints as pennants, a right-click menu in the game's own panel (create waypoint, teleport when allowed, export PNG).
- **Waypoints**: one kind, one list. `R` makes one where you stand at once, named and coloured for you, and the action bar says so (or **Create Waypoint** in the map's right-click menu); `N` opens the list, where you edit, hide and delete them. Death points are made by dying. In the world a waypoint is the same marker as a Team ping: the game's locator dot in its colour, its name over it, the distance under it.
- **With [Team](https://github.com/ameliiom/team)** (0.3 or later, optional): each friend's face on both maps (on the edge of the minimap when far) and every ping as a pennant in its owner's colour, with a sword for danger and the block for loot. Friends are Team's alone: Map's radar then shows no player dots, so a friend has one look.
- **Shared ground** (0.4): what either of you explored shows on both maps. Each surface chunk your map sees goes to the server, which keeps it with the world (`map-shared-ground.bin` in the world folder, at most 16,384 chunks, the oldest go first) and sends each player only the chunks others explored and they haven't had yet, in the dimension they are in. A friend's chunk only fills ground your own map has never seen; what you saw yourself stays. Needs Map on the host of the shared world and on both players; ground explored before 0.4 isn't shared.
- **Shared waypoints** (0.5): the waypoints you make and your death points show on your friends' minimap and world map, in your colour (Team's colour for you when Team is installed, light blue otherwise), with nobody pressing anything: sharing is automatic (0.5.1 removed the old Share button, chat link words and Ctrl+V paste). Edits and deletes follow. Only you change your waypoints: a friend sees them but can't edit them. Each set has its own switch in the set list (**Shared With Friends: On/Off**, on by default), and the setting **Share waypoints with friends** turns the whole thing off. The host's world keeps them (`map-shared-points.txt`, at most 256 waypoints a player), so a friend who joins later or rejoins sees them all, and changes travel as deltas.
- Cave view, light overlay (on the world map's ground near you), PNG export.
- **Beds, pets and discoveries** (0.7): on both players' minimap and world map, in the owner's colour, each a pennant (a square on the minimap) holding its item:
  - every player's **bed** (their respawn point); it moves when they sleep somewhere else;
  - every **tamed pet** where it was last seen, even far away and unloaded, so a dog left in a cave is found again; it goes when the pet dies;
  - every **site** either of you entered first: a village, a desert or jungle temple, an igloo, a witch hut, a pillager outpost, a woodland mansion, an ocean monument, a stronghold, trial chambers, an ancient city. The action bar tells both players who found what, and both earn Exploration experience in [Skills](https://github.com/ameliiom/skills) (Map's statistic `map:discoveries`, a source Map adds to the Exploration tree).
  The host's world keeps them with the shared waypoints (`map-shared-points.txt`). Nobody edits them.
- **Ores you saw** (0.7): ores open to air (a cave wall, a ravine, a lake bed; never buried ones) in the chunks within 4 of you show on the world map as small item icons, one per kind per chunk. The right-click menu's **Ores** row picks all, one kind or none; **Create Waypoint** on one marks it. Kept per world in Map's folder (`ores/`).
- **Light marks in the world** (with [Skills](https://github.com/ameliiom/skills) 0.2.1 or later, optional): unlock **Spawn Sight** in the Mining tree (or switch on **All comforts without Skills**), and while you hold a torch the light overlay's rule is drawn on the ground around you too: a red cross where the light is 0 (monsters spawn), yellow where it is still low. Same settings as the overlay (light source, min, max, colour); its own switch **Light marks in the world**.

![Light marks](docs/light-marks.png)

## Settings
One home: **Options > Mods > Map**, with only what a player changes: on/off, size, shape, zoom, rotation, cave view, opacity, coordinates, light overlay and marks, death points, waypoints in the world, sharing with friends, mobs on the minimap, all comforts without Skills. Keys: `M` world map, `N` waypoints, `R` new waypoint; each key closes what it opened.

## Map icons
Every creature on the maps has an icon of one size. Map draws it from the creature's own model: the front of its head with whatever stands on it. A resource pack or a mod can supply its own icon instead, for any entity of any namespace:

```
assets/<namespace>/textures/map/icons/<entity>.png
assets/<namespace>/textures/map/icons/<entity>/<variant>.png
```

`<entity>` is the entity type's path (`pig` for `minecraft:pig`, `frost_wolf` for `acme:frost_wolf`). `<variant>` is the name of the texture the entity is drawn with (`cold_cow`), and it is used first when it exists. Use a square image such as 8×8 or 16×16. Map scales it to the icon box and draws the black outline itself.

## Install
Needs [Kit](https://github.com/ameliiom/kit) 0.1.3 or later, the shared code of these mods, installed the same way (`kit.hmod`, `mod.kit:true`).

1. Copy `map.hmod` into `%APPDATA%\horizon\horizon-native-mods\`.
2. Add the line `mod.map:true` to `%APPDATA%\horizon\horizon-mods.txt`.
3. Build: in the launcher's Mods page press **Build**, or run `horizon-launcher native-build --instance horizon --trust-native-code`. Needs launcher 0.2.82 or later. A native mod runs with your rights: install it only from a source you trust.

Built for Horizon Nightly `f037744` (2026-11-21).

## Build
```powershell
cargo horizon-mod build
```
The source package is `target\horizon-mod\map.hmod`; the launcher compiles it (step 3 above).

## Licence
GPL-3.0-only, see [LICENSE](LICENSE) and [NOTICE](NOTICE). Adapted from [trail](https://github.com/groznen95/trailgrid) by groznen95, itself derived from Minimap, Worldmap and waypoints reworked by daniliammo and Gurov08ruS. Its look follows Xaero's Minimap and World Map, studied from the running mods; no code or assets from them are included. Not affiliated with Xaero or the Horizon project.
