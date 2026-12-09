# task/readable-font: design

The owner cannot read the client's text (2026-12-09) and asked for Intel One Mono. Today the client
draws text two ways: the window's status text and crosshair through sokol debugtext's 8x8 KC85/3
bitmap font (client/src/window_main.c), the UI through Dear ImGui on its default bitmap font.

## 1. One way of drawing text: Dear ImGui

Every text the client draws goes through Dear ImGui, in one font loaded once into ImGui's atlas.
The status text and the crosshair are drawn on ImGui's background draw list, so they sit behind the
UI's windows as they did behind them under debugtext. sokol debugtext leaves the client (its include
in client/vendor/sokol_impl.c too).

Weighed against it:
- debugtext with a TTF: it takes 8x8 bitmap fonts only, so it cannot show Intel One Mono at all.
- fontstash beside debugtext, or beside ImGui: a second text path, a second atlas and a second
  glyph cache for one font, which is the two-ways problem this task removes.
- the status text as an ImGui window: a window takes focus, padding and a title bar the status
  text never wants; the background draw list is ImGui's own place for text over the scene.

The ImGui frame the UI owns (client/src/ui_window.c) stays open past `ui_window_update` for the
status text, and `ui_window_flush` closes it outside any pass. The text lands in a small module of
its own (client/src/screen_text.c), so window_main.c only says what the lines are and stays apart
from the camera work other branches do there.

Not an owner fork: the unit's first criterion already asks for one font and one way.

## 2. How the font arrives: client/deps.pin, sparse

client/deps.pin is the repo's way for third-party sources: a git repository at a pinned commit,
fetched by scripts/deps.sh into the build folder, never committed. Intel One Mono's repository
keeps its release fonts in its tree (fonts/intel-one-mono-ttf/ at tag V1.5.0, commit
40cd758a4a4f0178ef22d1f98837734325c4ab07), so it is one more line there, and git's object hashes pin
the bytes. The tree also holds about 38 MiB of UFO sources in 28,000 files, which a shallow fetch
would bring every run, CI's included (deps are not cached there). So a deps.pin line may name the
paths it needs after the commit; deps.sh then fetches without blobs and checks out only those paths
(a sparse checkout), about a second on a runner. Lines without paths are fetched whole, as now.
Nothing binary is committed (no decision allows it); the asset packs' route (tools/assets,
skelly-release.json) is for skelly's art and stays theirs.

## 3. How it reaches the client and the bundle

The build turns the pinned TTF into a generated C array (scripts/embed.sh, under the build folder,
never committed) and links it into every binary that draws text: client-window and ui-test, in the
linux, asan and windows variants alike, so the windows job carries it with no runtime path. Dear
ImGui's own default font is embedded the same way. ImGui reads it in place
(`FontDataOwnedByAtlas` false), so the 149 KB of font data stays out of the UI's draw heap.

The SIL OFL asks that the licence travel with the font: the build copies the font's OFL.txt beside
the binaries of every variant (`IntelOneMono-OFL.txt`), and scripts/bundle.sh ships it beside
them in the bundle.

## 4. Size: content, 18 px

The text size is a look value a player or a modder may want different, so it is content:
`look.text_px` in ui.json (core/src/content/ui.rs, UiLookContent), beside the UI's other lengths in
pixels, carried to the client in `MorkUiLook::text`. One font at one size serves the UI and the
status text. Bounds: at least 9 px, Intel's own floor for screen text; at most `MAX_UI_TEXT_PX`
(48), which the draw heap's floor is sized for (below).

The base set takes 18 px at both 720p and 1080p, as every UI length is in pixels, not scaled with
the window. At 720p that is about 40 lines of height and the longest status line (about 60
characters at 0.6 em) about 650 px wide; at 1080p the same text takes a smaller share of the
screen. The old text was a 12 px cell of an 8x8 bitmap.

## 5. Memory: the draw heap's floor, re-derived and tested

`MIN_UI_HEAP_KIB` (512) bounded the script heap and the draw heap alike, the draw heap for
ProggyClean's atlas. With a TTF the atlas is ImGui's dynamic one: RGBA32 (sokol_imgui takes no
other), 512x128 to start and grown by doubling as glyphs at the text size are rasterised, the old
texture alive while the new one is made, plus stb_truetype's working memory. Its size depends on
the text size, which is content, so the two floors part:

- the script heap keeps `MIN_UI_HEAP_KIB`'s Luau reasoning, renamed `MIN_UI_SCRIPT_HEAP_KIB`;
- the draw heap gets `MIN_UI_DRAW_HEAP_KIB`, measured: Dear ImGui's context and the atlas at
  `MAX_UI_TEXT_PX` with every base screen drawn, rounded up with margin: 4096 KiB, against a peak
  of 357 KiB read in CI.

Both numbers reach the C header (capi/src/settings.rs, asserted equal to the core's), and ui-test
draws the base screens at `MAX_UI_TEXT_PX` in a draw heap of exactly the floor, so the two cannot
drift apart (PILLARS.md: where two files must agree, a test says so).

## Out

A font chosen by a mod (a TTF in content, read through the core) is not this task: the owner named
one font. It is a backlog candidate.
