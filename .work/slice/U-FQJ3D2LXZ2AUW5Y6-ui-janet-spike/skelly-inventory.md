# skelly's inventory UI: learnings for mork

Research only. Paths are under `/home/agent2/devel/skelly/packages/`. `IS` = `presentation/src/ui/inventoryScreen.ts`,
`CSS` = `presentation/src/ui/style.css`, `INV` = `engine/src/core/inventory.ts`, `OPT` = `engine/src/core/options.ts`.
No screenshots, snapshots or images of the inventory screen exist in the repo (checked all png/jpg/webp/gif); the only
trace is an optional debugging screenshot hook in `deadvox/test/browser/inventory-scroll.mjs:67,1275`. Nothing copied to
the scratchpad.

## 1. Layout

One HTML overlay, header + tabbed body + footer queue (IS:721-951). Tabs: items, skills, crafting, actions, and a
transient repair tab (`inventoryTabs.ts:1-38`). The Items tab is what mork wants.

Three columns, in this visual order **you | details | around**. The DOM order is you, splitter, around, details
(IS:788-883); CSS grid places details in column 3 (CSS:977-1066): `minmax(you-min, you-fr) 0.75rem splitter
minmax(0, details-width 20%) minmax(around-min, around-fr)`.

- **You** (IS:788-818): find field, two hand slots (dominant first), then every wear slot (head, back, ... a slot
  hides until occupied if content says `visibility: occupied`, IS:2006-2021). A worn container shows its pockets
  directly under its slot (`inv-worn` wraps slot + pockets, test at deadvox/test/inventoryScreen.test.ts:2476). Each
  pocket is a titled grid: `"<name> (<handling secs>)"` (IS:2163-2177).
- **Details** (IS:648-690, model IS:2267-2348): see below. It is the narrow middle column, deliberately the first to
  yield space (inventory-layout.md: "let it yield space before the panes are squeezed"; width 20% then 15% under 840px).
- **Around** (IS:829-882), top to bottom, nearest first: floor piles in reach (label "On floor, 1.2 m"), each pile's
  bags as their own sections; an empty "At feet" drop grid when no pile is at the feet (always a drop target); furniture
  in reach with its condition blip, distance, pockets; fitted vehicle containers; the opened vehicle's service sites.
  Unsearched furniture shows a "Search (N s)" button instead of contents; a search in progress shows "Searching".

**Vicinity gathering** is an engine query, not UI: `reach()` returns piles, furniture (incl. unsearched), vehicle
containers and workstations (engine/src/core/reach.ts:55-76, 272-330). Reach is a physical arm, not gaze: a clear line
from the chest, blocked by solid blocks and closed doors but not by a table (DESIGN.md:1768-1773, `clearLine`
reach.ts:114). Piles/furniture are sorted by distance; contents of unsearched furniture are never exposed (reach-options.md).
A snapshot is cached and never authoritative: commands recheck reach/ownership on completion (reach-options.md).
The UI only asks hooks `nearby()`, `containers()`, `reach()` (IS:147-199).

**Sizing and scrolling**
- Each pane scrolls vertically itself; grids render at full height and never scroll internally ("an inner scroller hides
  contents and makes the player scroll twice", inventory-layout.md; commits 0a0ab572e, 024497e27, owner ruling
  2026-10-16). A grid wider than its section scrolls the pane sideways. The wheel goes to the nearest region that can scroll.
- Draggable splitter between you and around (default 0.5; IS:981-1014, 2504-2517). Its clamp reads the panes' CSS
  min-widths so JS and CSS cannot disagree. Split is presentation-only, never saved/replayed.
- Around min width = widest container cap (`containerMaxWidthCells`, content tuning) + scrollbar gutter + padding, so a
  cap-wide container never needs horizontal scroll (CSS:983-989). Scrollbar width is measured with a hidden probe
  (IS:1039) because no CSS value reports it.
- Below 790px: the three panes stack in rows, splitter hidden (CSS:1044-1066).
- Selection is scrolled into view through every scrollable ancestor (IS:460-491, 1960-1976).

**Selected item details** (IS:2267-2485), top to bottom: category kicker, name (+ "xN" for stacks), condition blip with
the band word (the only place the word appears, see 3), description, "Inspect" lines, optional slots, "Where it can go".
Inspect lines are weight (stack and contents included), grid size, condition percent, stack limit, two-handed, food
calories/water, tool qualities, melee stats, light radius, wear slot + encumbrance, mod-supplied lines (`describe` hook:
freshness, charge), pocket sizes, contents line, work progress. Exact numbers live here; tiles show only name, count and
blip (DESIGN.md:1775-1779). Item descriptions describe the item, never its controls, since bindings change (DESIGN.md:1595).

**Interactions list ("Where it can go")** (IS:2323-2346, 541-556): `options(item, reach)` (OPT:565-590) gives one row
per destination: right hand, left hand, wear/sling, each own pocket, "drop here", "quick move", plus world-work options
(craft/disassemble). Each row is either a button with its handling time ("2.4 s"), or a dimmed non-button row with the
refusal reason in lower case. Rows that are merely obvious ("already in hand", "inside itself", "already wearing") are
filtered out instead of shown refused (OPT `OBVIOUS`, :586). The generic `use` option is filtered out: use goes through
hands (DESIGN.md:1589-1592: "The inventory screen must not provide a shortcut that bypasses handling").

Special cards: firearm attachment slots, each with candidates and refusal reasons (IS:2283-2299, 594-614); a device's
consumable (battery/canister) slot which is a real drop zone and drag source (IS:350, 2375); liquid reservoir line with a
Pour button, disabled with a title carrying the reason (IS:674-675); liquid recovery choices on disassembly.

## 2. Interaction model

- **Selection** is client state: `selected` item (IS:1118), `selectedContainer`, `targetKey`. Pointer press selects
  (IS:2544-2562). Q/E or arrows step through the visible matching items, then reachable containers (IS:1792-1811).
  Selection is presentation only, but "inspect" is recorded as a replay command the first time an item becomes
  selected, never on passive repaint (IS:2270-2276; inventory-layout.md).
- **Drag and drop** (IS:2519-2720): press selects and arms a drag; 5 px threshold; the original card stays in details
  during the drag (`card`) so the info does not jump. Ghost is a floating tile in a separate drag root. Hover finds
  `[data-target]` zones under the pointer, snaps to cell, asks `inventory.plan` for fit and reason, draws the preview.
  Drop commits through `tryQueue` -> `inventory.move` command; failure shows the reason (IS:2604-2608).
  Zones: hand, worn, pocket, pile, furniture cell, and service zones (reservoir, consumable slot).
  Dropping on an occupied cell swaps only when each fits the other's exact place; partial-stack moves keep the ordinary
  refusal; swaps are atomic (DESIGN.md:1786-1788; PR #638).
- **Rotate**: key `inventory.rotate` rotates the dragged ghost (re-centres the grab) or, with nothing dragged, re-places
  the selected item in place as a move to the same grid (IS:1402-1411, 1693-1700).
- **Quick move**: Take (`inventory.take`, tap) queues the whole stack into worn storage by container priority, preferring
  a compatible stack that takes the whole thing, else the first fitting pocket (`inventoryPocket` OPT:242-262).
  Hold Take = "take all like it": every item of the same category from piles, searched furniture and vehicle
  containers, batch-planned so later items see earlier ones (IS:1763-1790, INV `planBatch`:2048). Best-pocket picks
  the quickest pocket by handling time. There is **no shift-click** and no single-click-to-move: single click only selects.
- **Double-click** = wield-or-pocket (wield in main hand, else stow); refusal leaves the item where it is, no fallback
  destination (IS:1188-1205; CONTROLS.md:42).
- **Tap/hold gestures** (`PressHoldInput`, IS:1171-1180): one grammar, tap on release before the hold threshold, or hold
  for the second verb: Hands (hold = offhand), Take (hold = all like), Find (hold = clear), Put target (hold = select
  container). Gesture binds to the item selected at key-down, not at release (commit 3e11338f5; test :2143).
- **Put target**: containers in around have a checkbox; the checked one (else nearest in reach) receives "Put"
  (`putTargets` sorted by distance IS:1702-1760). The mouse path "drag to a container" and the keyboard path "P" share it.
- **Nested containers**: a bag on the floor, in furniture or a fitted vehicle part opens **in place** as its own
  section with its pockets in around (IS:524-539); a worn bag's pockets sit under its slot. There is no separate panel
  or window, no depth-first drilling. Nesting limits are engine rules: a soft bag nests only when empty, a hard case
  nests loaded one level (DESIGN.md:1507-1525).
- **Stacks**: identical stateless items stack; quick move reuses existing stacks before free pockets (fix 8e8e21479).
  **No UI to split a stack by count**: partial moves arise only from dropping (one "drop" moves `dropCount`: whole stack,
  or one carried stack of a stockpile stack, IS:1636-1652; INV:1494; commits 03609ffd0, edbbcb3ec after the owner dropped
  two sheet metals with one key press). Engine has `split` (INV:1647) for batch moves.
- **Pile pockets** (stockpiles, loose heaps) render as a **list of stacked rows**, not a grid; a drop onto a row targets
  that row's item (`ontoUid`), no invented coordinates (IS:2731-2741, 2186-2192; commit 602ea14e9; owner: "Players expect
  a pile to act like a pile"). Ground piles use packed CSS grid (`inv-grid-packed`, CSS:1214) so they flow like a heap.
- **Search/filter** (`inventoryFind.ts:1-17`): free text, accent-folded, every word must match part of the item's
  name, base name or content keywords. Non-matching items are **dimmed, not hidden** so positions, drop targets and
  pointer access stay stable (inventory-layout.md). If the selected item stops matching, selection jumps to the first
  match (IS:2218-2229). Find lives per panel (commits 5f3167394, a3e45cfd8); query clears on close (IS:1284).
- **Tabs** (`inventoryTabs.ts`): last-used tab remembered (not repair), tab state is runtime-only so layout prefs
  cannot change save/replay. Tab keys are reachable while moving, not mnemonic (inventory-layout.md).
- **Keyboard/controller**: everything is rebindable `inventory.*` commands in their own context (engine inputActions.ts:169-189).
  Separate **control focus** navigation (`control-previous/next/activate`, IS:1493-1526) walks buttons/inputs in DOM
  order, so a controller or keyboard can reach every button without item keys; refused buttons stay focusable so the
  reason can be read (CONTROLS.md; test :96). Item-view binding opens a modal 3D viewer, covers and `inert`s the screen.
- **Quickbar assign** keys 1-5 on selected item; refused for anything not on the person (4b64883ec), confirm notice only
  after the command applies (PR #635). Search key searches the next unsearched container.
- **Unconscious**: all `inventory.*` actions refuse with a reason (IS:1386-1400); pointer press also refuses.
- Redraw is keyed: a string of versions/selection/drag/piles/containers/body is compared each frame and the whole
  template re-rendered only on change (IS:1378-1383). Passive redraws must not manufacture commands (e9aad4af1).

## 3. Feedback

- **Fit preview**: the hovered zone gets `drop-ok`/`drop-no`, a preview rectangle sized to the item's footprint at the
  planned landing cell (the engine's plan may shift the spot: `plan.at`), plus a mark. Shape as well as colour:
  solid outline + check = will land; dashed red outline + cross = blocked (CSS:1335-1400; IS:2705-2719; test :871).
  Reason text is shown only on release (refusal notice), not while hovering (IS:2604-2608).
- **Refusals** are plain strings from the engine plan (`plan.reason`, built from `coreMessage` keys), shown via the
  diegetic refusal hook or notice. In the details list the reason sits inline on the dimmed row, which is the best
  pattern to carry. Nothing is hidden: refused options remain listed (except the obvious ones above).
- **Timed actions**: every move is a queued job with duration = handling time (per-cell + pocket reach + ground/wear
  constants, scaled by the Inventory Management skill; INV:2464-2503, weights are content). Queued moves transfer one at
  a time, are visible and interruptible, stop sprinting and slow walking (DESIGN.md:1744-1753). Footer queue
  (IS:953-979): "Doing next", numbered jobs each with a progress bar (`elapsed/duration`) and seconds, total "N s left,
  press <key> to stop". Items in the queue stay where they were until the job completes. The hands play a reach
  animation for any move from non-carried storage (42fc95d8b). Timed actions elsewhere share one centred ring (DESIGN.md:1757).
- **Handling time on tiles/rows**: pocket labels show their reach cost; options show the move's seconds; search shows
  its time. The tile itself shows name, count badge, picture, blip.
- **Weight/encumbrance**: header "Carrying 12.34 kg" (IS:758, 2106) and per-item weight in inspect. Pockets have no
  weight limit; total carried weight slows movement and costs stamina (DESIGN.md:1698-1700). Wearables show encumbrance.
  No bar, no thresholds on screen.
- **Condition**: colour blip from a content band table (word + colour), shown as the blip alone everywhere (tiles,
  container titles, lists) and as blip+word only in the selected card; never in tooltips (28607ee19, fc17ee6c6,
  INTERFACE.md:67-71; IS conditionMark). Percent is exact in inspect. Owner design: DayZ-inspired colours.
- **Tooltips**: native `title` on tiles ("Name (xN)"), plain text only; nothing that needs a blip. Details work by
  hover or focus (DESIGN.md:1779).
- **Names**: grid labels avoid ellipses and early word breaks, using a conservative glyph-width prediction
  (`inventoryGridName.ts`, DESIGN.md:1775-1779); tall items run text along the long edge (test :832).

## 4. What worked, what was weak or reversed

Worked (keep):
1. The three-column split with the item card in the middle: select anywhere, read, then act, with the destinations
   listed beside each other (you / card / around). The owner's "pretty good" verdict.
2. The card's "where it can go" list with time and inline reasons: one engine function (`options`) feeds both the
   mouse and the keys, so all paths agree.
3. Engine-owned plans for everything (`plan`, `planBatch`, `heldInPlace`): the UI never decides a refusal itself, so
   drag preview, click, key and replay never disagree. `heldInPlace` is a single "may this leave where it is" rule
   (buried, in work, fitted, trapped; INV:257-275) used by offer and completion alike (DESIGN.md:1481-1486).
4. Dim-not-hide find: stable positions and drop targets.
5. Put-target choice (checkbox, default nearest) so multi-container surroundings need no modal.
6. Tap/hold single grammar; double-click wield with no fallback.
7. One drop quantity for key, "drop here" and drag.
8. Condition as colour blip only (scan-friendly), word only in the card.

Weak or reworked (avoid or fix):
1. Fixed-height container grids with inner scroll were reversed to full height; pane scrolls (0a0ab572e). Do not
   nest scrollers.
2. Panes could be squeezed so a container's items were in DOM but not clickable; fix was min widths from the largest
   container, details yielding first, and a rule to test real hit-testing at a narrow viewport (inventory-layout.md).
3. A drop of a stockpile stack dropped everything that fit (owner bug 2026-11-17); drop quantity must be a defined
   engine notion, not "what fits".
4. Always-shown finger slot moved the pockets below it and broke drag tests (e45627526). Show slots only when
   occupied, or reserve fixed height. Layout shift under a drag is a bug.
5. Pile as a cell grid produced "many pockets for stacking items"; owner wanted one dynamic pocket rendered as a list
   (602ea14e9). A heap is a list, a container is a grid.
6. Compatible-stack preference was documented under the wrong action (711a42b8a): quick move stacks, best-pocket is
   fastest. Name semantics once.
7. Quickbar assignment of non-carried items silently overwrote the binding (4b64883ec).
8. Passive redraws repeated inspect commands; tutorial progress fired twice (e9aad4af1).
9. Find focus lost on container selection redraw (tests :2129); put-target checkbox swallowed inventory keys
   (97c8c9a0a, ed872a3cf, bd21635db). Whole-DOM re-render on every change fights focus; a retained-mode tree with stable
   ids (mork's Janet tree with ids) avoids this class of bug if focus is keyed by id.
10. Modal viewer must make the covered screen inert; middle-click autoscroll had to be suppressed (5d986466e).
11. Weaknesses visible in the code, not documented as bugs: no stack-count split UI; no shift-click; no weight bar or
    overweight warning; refusal reasons only visible on release during a drag; the details column is narrow (20%);
    the 2800-line screen mixes inventory, skills, crafting hosts, vehicles, liquids; DOM order differs from visual order.
12. Tests are the real spec: IS test file names read as a behaviour list (deadvox/test/inventoryScreen.test.ts).

## 5. Mapping to mork

Server-authoritative; the Janet UI emits intents and shows a view model. Current spike schema (`ui_tree.h`): `:window
:row :column :grid :child :separator :space :text :bar :button :slot :menu-item`, `:slot` with `:drag`, `:on-drop`
(script function returning an intent), `:on-click`, `:tooltip`, `:menu`, `:selected`, `:meter`, `:count`. The spike
`inventory.janet` already has slot grids, tooltip with condition bar, right-click menu, Use/Split/Drop buttons, bag
windows, and a details child panel in a small `:child`.

**View-model data from the server (read-only)**
- Hands, worn slots (with occupied-only visibility), each container's pockets and items (uid, name, count, category,
  condition band {word, colour, percent}, weight, size/footprint if grids stay 2-D, rotated, stack limit, keywords).
- Vicinity: piles in reach, searched/unsearched furniture, bag contents, vehicle containers, each with label and
  distance, already sorted. The server owns reach (clear-line rule) and search state; the UI never computes reach.
- Per selected item: inspect lines (preformatted by content text, not by the UI), description, the option list
  `{label, target, time, ok, reason}`, attachment slots with candidates and reasons, consumable slot, reservoir.
- Handling queue: jobs with label, elapsed, duration, total remaining. Carried weight. Needs line if shown.
- **Drop checks**: skelly asks the planner on hover. mork either (a) puts `plan(item, target) -> {ok, reason, landing}`
  in the shared Rust core so the client calls it locally (cheap, matches "shared core via cbindgen"), or (b) sends the
  server a hover probe. Without this there is no preview. Prefer (a) with the server re-validating on the intent.

**Intents (client -> server)**
`move {item, target, count?, at?, rotated?}`, `wield-or-pocket {item}`, `to-hands`, `wear/take-off`, `take-all-like {category}`,
`best-pocket`, `rotate`, `put {item, target-container}`, `search {entity}`, `cancel-handling`, `assign-quickbar {slot,item}`,
`inspect {item}` (once per selection change), `activate {item}`, `pour`, `load-consumable`, `unload-consumable`, `fit/remove-attachment`,
`craft/disassemble start`, `wait`. Intents are requests; the server re-plans and answers with a refusal string or a
queued job. A queued job is server state (survives the screen closing).

**Pure client state** (never sent): selected item, selected container / put-target choice, find query, open tab, splitter
ratio, drag state (grabbed item, rotate flag, hover target, last drop check), which bags are expanded (if mork opens
bags in place all are open, skelly has no toggle), scroll positions, focused control, viewer open. Selection must be
keyed by item uid and survive redraws; drop it only when the item leaves the view model.

**Schema nodes needed beyond spike/ui-janet** (concrete list)
1. **Three-pane layout**: a `:columns` / `:split` node with per-pane `:min-width`, `:weight`, optional draggable divider
   whose ratio is client state; each pane a `:child` scroll region. Today `:row` + `:child` cannot size weights or wrap.
   Also a narrow-viewport fallback (stack) or just a min window size.
2. **Selectable list row** (`:row-item`): icon/blip, name, count, secondary text (time, distance), `:selected`,
   `:dimmed` (find mismatch), `:on-click`, `:on-double-click`, `:drag`, `:on-drop`. Needed for pile/list pockets,
   search results, action rows. `:slot` is square-cell only.
3. **Footprint grid** (if mork keeps skelly's grid pockets): `:grid` with item rectangles of w x h cells at x,y, rotated,
   plus a **drop-preview overlay** `:preview {x y w h :ok bool}` and a mark (check/cross; solid vs dashed edge).
   If mork keeps slot grids (spike's model), only a per-slot ok/blocked highlight is needed, but the reason string must
   still be available. The decision slot-grid vs footprint-grid precedes the UI schema.
4. **Section / titled group** with collapse-free header: label, distance, condition blip, optional checkbox
   (`:check` node for "put target"), and a `:muted` empty-state line.
5. **Details panel pieces**: heading with kicker (category), name, `:blip` node (colour + optional word), description
   paragraph (wrapped `:text`), key/value line list, wrapped text with `:wrap`.
6. **Action row** `:action {label time reason :disabled}`: a button with a right-aligned time, or a dimmed row with the
   reason inline; keyboard-focusable even when disabled (skelly keeps refused rows focusable so reasons are readable).
   The spike `:button` has only label, tooltip and menu; add `:disabled` + `:reason` and `:detail` (right text).
7. **Progress bar with label and per-job rows** (`:bar` exists with a value and one string; a queue footer needs a row
   of `[n] label [bar] seconds` and a "stop" button): compose from existing nodes, check `:bar` width control.
8. **Text input** (`:input {:id :value :placeholder :on-change}`) for find, with focus requests (`:focus true` or
   id-keyed focus preserved across rebuilds) and clear-on-hold. The spike has none; a build-per-frame model must keep
   focus and caret by id, the exact bug class skelly kept hitting.
9. **Tabs** (`:tabs` with `:selected`, `:on-select`) and a **modal** node (inert background, focus trap) for an item viewer.
10. **Drag ghost + drag hover contract**: `:drag` value plus `:accepts` per target (a function of the dragged value
    returning `{ok reason at}`), called on hover not only on drop. Spike has `:on-drop` only (called on drop).
    Also a rotate-while-dragging key event and a drag-cancel (Escape/right-click).
11. **Tooltip/hover content** exists (`:tooltip`); add keyboard/controller "details on focus" since skelly says details
    must work by hover or focus. Here the details column fills that role.
12. **Keyboard/controller navigation**: focus order over interactive nodes by id, next/previous/activate commands, and
    "step selection" Q/E over items then containers. Needs a stable ordered list of interactive nodes from the build.
13. **Weight/encumbrance readout**: plain `:text`, optionally `:bar` with a threshold colour; not in skelly but mork's
    "no time compression" and MP make it cheap to add.
14. **Scroll-into-view of selection** (`:child` with `:scroll-to id`) and reliable nested scroll behaviour (single scroller per pane).

**Decisions to carry into mork's design**
- Keep: you | details | around; put-target by checkbox else nearest; dim-not-hide find; options list with time +
  inline reason; blip-only condition with word in the card; everything timed and queued server-side; tap/hold grammar;
  quick move prefers an existing stack; double-click wield-or-pocket with no fallback; piles as lists.
- Add (skelly lacks): stack-split by count (the spike already has "Split"); shift-click quick-move; weight bar;
  hover-time refusal reasons; a single-column fallback for narrow windows, tested with real hit-testing.
- Avoid: fixed-height scroll grids, layout shift while dragging, whole-tree rebuild that loses focus, any UI-side
  refusal logic, selection kept as object identity instead of uid.
- Make the spike's `:window` hold three `:child` panes with explicit weights first; it is the smallest step to the
  owner's layout and exposes every other missing node above.
