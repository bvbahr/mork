--!strict
-- What the client gives a UI script and takes back, written once for every script: the view model
-- `ui` is passed (view_model_luau_push in src/view_model_luau.c), the intents a node emits
-- (intent_read_luau in the same file) and the tree `ui` returns (src/ui_tree.c, src/ui_items.c and
-- the rest of the builder). A script takes its types from here with
--     local types = require("@mork/types")
-- (the client's `require` gives back an empty table: the types are for luau-analyze, scripts/analyze.sh,
-- which fails a script that reads the view model or builds a node otherwise).

export type ContainerName = "hotbar" | "equipped" | "pockets" | "backpack" | "floor" | "crate"
export type Category = "weapon" | "ammo" | "tool" | "food" | "medical" | "material" | "clothing" | "container"
export type Refusal = "out-of-reach" | "not-worn-there" | "slot-taken" | "inside-itself" | "no-room"

export type Stack = {kind: string, limit: number, pile: number}
export type Item = {
    id: number, kind: string, name: string, short: string?, category: Category, count: number, weight: number,
    condition: number, w: number, h: number, stack: Stack?, opens: ContainerName?,
    x: number?, y: number?, rotated: boolean?,
}
-- An empty slot is `false`: a Luau array cannot hold a nil.
export type SlotsContainer = {layout: "slots", columns: number, slots: {Item | false}, open: boolean}
export type GridContainer = {layout: "grid", width: number, height: number, items: {Item}, open: boolean}
export type PileContainer = {layout: "pile", capacity: number, rows: {Item}, open: boolean}
export type Container = SlotsContainer | GridContainer | PileContainer
export type MoveOption = {to: ContainerName, seconds: number, refusal: Refusal?}
export type Move = {item: number, from: ContainerName, to: ContainerName, seconds: number, elapsed: number?}
export type ViewModel = {
    player: string, items: number, health: number, healthMax: number, held: number, selected: number?,
    find: string, revision: number, options: {MoveOption}, moves: {Move},
    containers: {
        hotbar: SlotsContainer, equipped: SlotsContainer, pockets: GridContainer, backpack: GridContainer,
        floor: PileContainer, crate: GridContainer,
    },
}

export type Place =
    {kind: "slot", container: ContainerName, index: number}
    | {kind: "item", id: number}
    | {kind: "cell", container: ContainerName, x: number, y: number, rotated: boolean?}
    | {kind: "pile", container: ContainerName}
    | {kind: "into", container: ContainerName}
-- The verbs that act on one place share a shape, as luau-analyze cannot tell apart two members of a
-- union that differ only in a string; `count` is for splitStack alone.
export type Intent =
    {verb: "moveItem", from: Place, to: Place, read count: number?}
    | {verb: "quickMove" | "dropItem" | "useItem" | "selectItem" | "splitStack", at: Place, read count: number?}
    | {verb: "cancelMoves"}
    | {verb: "toggleContainer", id: ContainerName}
    | {verb: "find", text: string}

-- Where a drop lands, as onDrop's second argument; x, y and rotated only in an item grid.
export type Where = {count: number, x: number?, y: number?, rotated: boolean?}
export type Color = {number}
export type Size = {number}

export type Node = {
    tag: string,
    id: string?, title: string?, anchor: Size?, offset: Size?, size: number | Size | nil, fill: Size?, bare: boolean?,
    gap: number?, columns: number?, width: number?, height: number?, cell: number?, weight: number?,
    capacity: number?, footer: Node | {Node} | false?,
    text: string?, label: string?, detail: string?, hint: string?, note: string?, color: Color?,
    value: number?, elapsed: number?, duration: number?,
    disabled: boolean?, selected: boolean?, dimmed: boolean?, rotated: boolean?,
    count: number?, meter: number?, x: number?, y: number?, w: number?, h: number?,
    stack: Stack?, footprint: Size?, drag: Place?,
    tooltip: {Node}?, menu: {Node | false}?,
    onClick: Intent?, onDoubleClick: Intent?, onDrop: ((drag: Place, at: Where) -> Intent)?,
    onChange: ((text: string) -> Intent)?,
    children: {Node | false}?,
}

-- What a script returns: it ends with `local script: types.Script = {ui = ui}; return script`, so
-- that a `ui` typed against a view model of its own, which the client does not pass, fails to check.
export type Script = {ui: (ViewModel) -> Node}

return {}
