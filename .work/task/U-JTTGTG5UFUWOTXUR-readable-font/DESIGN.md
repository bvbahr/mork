# task/readable-font: design

The owner cannot read the client's text (2026-12-09) and asked for Intel One Mono. Before this task, the
status text and crosshair used sokol debugtext (its 8x8 KC85/3 bitmap font) and the UI used Dear ImGui's
default font. At the owner's request, both now use Intel One Mono through Dear ImGui. Readability in play
awaits the owner's judgement.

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
fetched by scripts/deps.sh into the third-party store (scripts/env.sh), never committed. Intel One Mono's repository
keeps its release fonts in its tree (fonts/intel-one-mono-ttf/ at tag V1.5.0, commit
40cd758a4a4f0178ef22d1f98837734325c4ab07), so it is one more line there, and git's object hashes pin
the bytes. The tree also holds about 38 MiB of UFO sources in 28,000 files, which a shallow fetch
would bring into the store whenever the pin changes. So a deps.pin line may name the paths it needs
after the commit; deps.sh then fetches without blobs and checks out only those paths (a sparse
checkout), about a second on a runner. The paths name the store's folder with the commit
(env.sh's dep_dir), so a change of them alone is a new folder. Lines without paths are fetched
whole, as before.
Nothing binary is committed (no decision allows it); the asset packs' route (tools/assets,
skelly-release.json) is for skelly's art and stays theirs.

## 3. How it reaches the client and the bundle

The build turns the pinned TTF into a generated C array (scripts/embed.sh, into the third-party store,
keyed by the font's bytes, never committed) and links it into every binary that draws text: client-window and ui-test, in the
linux, asan and windows variants alike, so the windows job carries it with no runtime path. Dear
ImGui's own fonts are compiled out (`IMGUI_DISABLE_DEFAULT_FONT`), so the binary holds one font.
ImGui reads it in place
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

## 5. Memory: a fixed glyph set, and the draw heap's floor, re-derived and tested

`MIN_UI_HEAP_KIB` (512) bounded the script heap and the draw heap alike, the draw heap for
ProggyClean's atlas. With a TTF the atlas is ImGui's dynamic one: RGBA32 (sokol_imgui takes no
other), 512x128 to start and grown by doubling as glyphs are rasterised, the old texture alive while
the new one is made. Left to load glyphs as text asks for them, it would grow with every new
character a script writes, without bound, and a full draw heap aborts; a texture made mid-play also
goes against the static-allocation cornerstone (D-PSG42SGCEEZ762OS). A cap on the texture would not
do: a glyph that no longer packs trips an assertion in ImGui, which the build keeps.

So the client declares the glyphs it draws (client/src/ui_render.c, `UI_GLYPHS`): printable Latin-1
(U+0020-007E, U+00A0-00FF), the ellipsis ImGui cuts text with (U+2026), and the replacement
character (U+FFFD). It covers the base mod, the content's texts and the status text, which are
ASCII today, and the Latin-1 a player's name or a server's text may carry. Every other codepoint is
excluded from the font (`GlyphExcludeRanges`, the set's complement), and `ui_render_configure`
bakes the whole set at the text's size before the first frame. The text has one size and one
density (the window is not high-DPI), so nothing bakes again: a character outside the set draws
U+FFFD, and only marks ImGui's glyph index, which ends at U+FFFF with 16-bit characters. The set is
the client's, not content's: a set a mod declares belongs with a font a mod chooses (Out).

Its size depends on the text size, which is content, so the two floors part:

- the script heap keeps `MIN_UI_HEAP_KIB`'s Luau reasoning, renamed `MIN_UI_SCRIPT_HEAP_KIB`;
- the draw heap gets `MIN_UI_DRAW_HEAP_KIB`, measured: Dear ImGui's context and the atlas at
  `MAX_UI_TEXT_PX` with the set baked, every base screen drawn and text from outside the set
  drawn to the index's end, rounded up with margin: 2048 KiB,
  against a peak of 1363 KiB in CI 48214697718 (linux and asan alike).

Both numbers reach the C header (capi/src/settings.rs, asserted equal to the core's), and ui-test
draws all that in a draw heap of exactly the floor, checks that the atlas changes no more after
the first frame, and prints the peak, which scripts/ui-test.sh shows on success too; so the two
cannot drift apart (PILLARS.md: where two files must agree, a test says so).

## Out

A font chosen by a mod (a TTF in content, read through the core), and the glyph set a mod declares
with it, are not this task: the owner named one font. They are backlog candidates.
