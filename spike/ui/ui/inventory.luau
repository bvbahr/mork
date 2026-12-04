--!strict
-- The player's inventory, written as a modder would: a few helpers that turn the view model into
-- UI nodes, and `ui`, which lays them out. Everything here is data the client draws; the only code
-- that runs on an event is an onDrop or an onChange.
--
-- Three panes, after skelly's screen: what is on the person, the selected item and where it can
-- go, and what is within reach around them. Each scrolls on its own, so nothing is cut off.

-- --- what the client gives and takes ---------------------------------------------------------------
-- The shapes of the view model it passes `ui`, of the intents a node emits and of the tree `ui`
-- returns. luau-analyze checks the script against them (scripts/analyze.sh).

type ContainerName = "hotbar" | "equipped" | "pockets" | "backpack" | "floor" | "crate"
type Category = "weapon" | "ammo" | "tool" | "food" | "medical" | "material" | "clothing" | "container"
type Refusal = "out-of-reach" | "not-worn-there" | "slot-taken" | "inside-itself" | "no-room"

type Stack = {kind: string, limit: number, pile: number}
type Item = {
    id: number, kind: string, name: string, short: string?, category: Category, count: number, weight: number,
    condition: number, w: number, h: number, stack: Stack?, opens: ContainerName?,
    x: number?, y: number?, rotated: boolean?,
}
-- An empty slot is `false`: a Luau array cannot hold a nil.
type SlotsContainer = {layout: "slots", columns: number, slots: {Item | false}, open: boolean}
type GridContainer = {layout: "grid", width: number, height: number, items: {Item}, open: boolean}
type PileContainer = {layout: "pile", capacity: number, rows: {Item}, open: boolean}
type Container = SlotsContainer | GridContainer | PileContainer
type MoveOption = {to: ContainerName, seconds: number, refusal: Refusal?}
type Move = {item: number, from: ContainerName, to: ContainerName, seconds: number, elapsed: number?}
type ViewModel = {
    player: string, items: number, health: number, healthMax: number, held: number, selected: number?,
    find: string, revision: number, options: {MoveOption}, moves: {Move},
    containers: {
        hotbar: SlotsContainer, equipped: SlotsContainer, pockets: GridContainer, backpack: GridContainer,
        floor: PileContainer, crate: GridContainer,
    },
}

type Place =
    {kind: "slot", container: ContainerName, index: number}
    | {kind: "item", id: number}
    | {kind: "cell", container: ContainerName, x: number, y: number, rotated: boolean?}
    | {kind: "pile", container: ContainerName}
    | {kind: "into", container: ContainerName}
-- The verbs that act on one place share a shape, as luau-analyze cannot tell apart two members of a
-- union that differ only in a string; `count` is for splitStack alone.
type Intent =
    {verb: "moveItem", from: Place, to: Place, read count: number?}
    | {verb: "quickMove" | "dropItem" | "useItem" | "selectItem" | "splitStack", at: Place, read count: number?}
    | {verb: "cancelMoves"}
    | {verb: "toggleContainer", id: ContainerName}
    | {verb: "find", text: string}

-- Where a drop lands, as onDrop's second argument; x, y and rotated only in an item grid.
type Where = {count: number, x: number?, y: number?, rotated: boolean?}
type Color = {number}
type Size = {number}

type Node = {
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

-- Places and intents are made by functions, as luau-analyze reads the strings of a table literal as
-- `string` unless the place it goes to says which they must be.
local function slotPlace(container: ContainerName, index: number): Place
    return {kind = "slot", container = container, index = index}
end

local function itemPlace(item: Item): Place
    return {kind = "item", id = item.id}
end

local function cellPlace(container: ContainerName, x: number, y: number, rotated: boolean?): Place
    return {kind = "cell", container = container, x = x, y = y, rotated = rotated}
end

local function pilePlace(container: ContainerName): Place
    return {kind = "pile", container = container}
end

local function intoPlace(container: ContainerName): Place
    return {kind = "into", container = container}
end

local function moveItem(from: Place, to: Place, count: number?): Intent
    return {verb = "moveItem", from = from, to = to, count = count}
end

local function quickMove(at: Place): Intent
    return {verb = "quickMove", at = at}
end

local function dropItem(at: Place): Intent
    return {verb = "dropItem", at = at}
end

local function useItem(at: Place): Intent
    return {verb = "useItem", at = at}
end

local function selectItem(at: Place): Intent
    return {verb = "selectItem", at = at}
end

local function splitStack(at: Place, count: number?): Intent
    return {verb = "splitStack", at = at, count = count}
end

local function toggleContainer(id: ContainerName): Intent
    return {verb = "toggleContainer", id = id}
end

local function cancelMoves(): Intent
    return {verb = "cancelMoves"}
end

local function findIntent(text: string): Intent
    return {verb = "find", text = text}
end

-- --- the look ------------------------------------------------------------------------------------

local categoryColors: {[Category]: Color} = {
    weapon = {168, 72, 62}, ammo = {176, 150, 70}, tool = {86, 118, 168}, food = {104, 148, 72},
    medical = {150, 158, 172}, material = {138, 114, 86}, clothing = {118, 94, 140}, container = {172, 132, 58},
}

local heading: Color = {214, 196, 150}
local dim: Color = {140, 140, 150}
local cellSize = 44
local slotSize = 46

local titles: {[ContainerName]: string} = {
    hotbar = "Hands and belt", equipped = "Worn", pockets = "Pockets", backpack = "Backpack",
    floor = "On the floor", crate = "Crate",
}

-- Why an item cannot go somewhere, as the core refuses it.
local refusals: {[Refusal]: string} = {
    ["out-of-reach"] = "out of reach", ["not-worn-there"] = "not worn", ["slot-taken"] = "slot taken",
    ["inside-itself"] = "inside itself", ["no-room"] = "no room",
}

-- --- items ---------------------------------------------------------------------------------------

local function itemKey(item: Item): string
    return "item-" .. item.id
end

local function usable(item: Item): boolean
    return item.category == "food" or item.category == "medical"
end

local function weightOf(item: Item): number
    return item.count * item.weight
end

-- Whether the item is what the find box looks for; `needle` is its text in lower case, or nil.
local function wanted(needle: string?, item: Item): boolean
    return needle == nil or string.find(string.lower(item.name), needle) ~= nil
end

local function itemTooltip(item: Item): {Node}
    return {
        {tag = "text", color = categoryColors[item.category], text = item.name},
        {tag = "text", color = dim, text = string.format("%.2f kg; double-click moves it across", weightOf(item))},
    }
end

local function menuItem(label: string, intent: Intent): Node
    return {tag = "menu-item", onClick = intent, label = label}
end

local function itemMenu(item: Item): {Node | false}
    local at = itemPlace(item)
    local opens = item.opens
    local n = item.count
    return {
        if usable(item) then menuItem("Use", useItem(at)) else false,
        if opens then menuItem("Open or close", toggleContainer(opens)) else false,
        if n > 1 then menuItem("Split in half", splitStack(at)) else false,
        if n > 1 then menuItem("Take one", splitStack(at, 1)) else false,
        menuItem("Drop", dropItem(at)),
    }
end

-- What every view of an item shares: its look, what it drags as, and what clicks do.
local function itemLook(tag: string, vm: ViewModel, needle: string?, item: Item): Node
    local opens = item.opens
    local at = itemPlace(item)
    return {
        tag = tag,
        id = itemKey(item),
        label = item.short or item.name,
        color = categoryColors[item.category],
        count = if item.stack then item.count else nil,
        meter = if item.condition < 1 then item.condition else nil,
        stack = item.stack,
        selected = item.id == vm.selected,
        dimmed = not wanted(needle, item),
        drag = at,
        -- A bag opens with a click; anything else is selected.
        onClick = if opens then toggleContainer(opens) else selectItem(at),
        onDoubleClick = quickMove(at),
        tooltip = itemTooltip(item),
        menu = itemMenu(item),
    }
end

local function moveTo(to: Place): (drag: Place, at: Where) -> Intent
    return function(drag: Place, at: Where): Intent
        return moveItem(drag, to, at.count)
    end
end

-- --- containers ----------------------------------------------------------------------------------

-- A slot of a container of slots, such as a worn one.
local function slot(vm: ViewModel, needle: string?, container: ContainerName, index: number, item: Item | false): Node
    local look: Node = if item then itemLook("slot", vm, needle, item) else {tag = "slot", id = container .. "-" .. index}
    look.size = slotSize
    look.onDrop = moveTo(slotPlace(container, index))
    if item then look.footprint = {item.w, item.h} end
    return look
end

local function slots(vm: ViewModel, needle: string?, name: ContainerName, held: SlotsContainer, columns: number): Node
    local cells: {Node | false} = {}
    for i, item in held.slots do
        table.insert(cells, slot(vm, needle, name, i - 1, item))
    end
    return {
        tag = "column",
        children = {
            {tag = "text", color = heading, text = titles[name]},
            {tag = "grid", id = name, columns = columns, children = cells},
        },
    }
end

local function gridItem(vm: ViewModel, needle: string?, item: Item): Node
    local look = itemLook("item", vm, needle, item)
    look.x, look.y, look.w, look.h, look.rotated = item.x, item.y, item.w, item.h, item.rotated
    return look
end

-- A container whose items lie in cells, each as large as it is.
local function grid(vm: ViewModel, needle: string?, name: ContainerName, c: GridContainer): Node
    local items: {Node | false} = {}
    for _, item in c.items do
        table.insert(items, gridItem(vm, needle, item))
    end
    return {
        tag = "column",
        children = {
            {tag = "text", color = heading, text = titles[name]},
            {
                tag = "item-grid", id = name, width = c.width, height = c.height, cell = cellSize,
                onDrop = function(drag: Place, at: Where): Intent
                    return moveItem(drag, cellPlace(name, at.x or 0, at.y or 0, at.rotated), at.count)
                end,
                children = items,
            },
        },
    }
end

-- What a pile's free row says: how many rows are left.
local function rowsFree(c: PileContainer): string
    local free = c.capacity - #c.rows
    if free > 0 then
        return string.format("%d of %d rows free", free, c.capacity)
    end
    return "no room for another row"
end

-- A heap on the ground: a row per stack, each named in full.
local function pile(vm: ViewModel, needle: string?, name: ContainerName, c: PileContainer): Node
    local entries: {Node | false} = {}
    for _, item in c.rows do
        local entry = itemLook("entry", vm, needle, item)
        entry.label = item.name
        entry.footprint = {item.w, item.h}
        table.insert(entries, entry)
    end
    return {
        tag = "column",
        children = {
            {tag = "text", color = heading, text = titles[name]},
            {
                tag = "pile", id = name, capacity = c.capacity, note = rowsFree(c),
                onDrop = moveTo(pilePlace(name)), children = entries,
            },
        },
    }
end

-- --- the selected item ---------------------------------------------------------------------------

local function everyItem(vm: ViewModel, onlyOnPerson: boolean): {Item}
    local found: {Item} = {}
    local containers: {Container} = {vm.containers.hotbar, vm.containers.equipped, vm.containers.pockets, vm.containers.backpack}
    if not onlyOnPerson then
        table.insert(containers, vm.containers.floor)
        table.insert(containers, vm.containers.crate)
    end
    for _, c in containers do
        if c.layout == "slots" then
            for _, item in c.slots do
                if item then table.insert(found, item) end
            end
        elseif c.layout == "grid" then
            table.move(c.items, 1, #c.items, #found + 1, found)
        else
            table.move(c.rows, 1, #c.rows, #found + 1, found)
        end
    end
    return found
end

local function itemById(vm: ViewModel, id: number?): Item?
    for _, item in everyItem(vm, false) do
        if item.id == id then return item end
    end
    return nil
end

-- A place it can go, with how long that takes; or, dimmed, why it cannot.
local function destination(item: Item, option: MoveOption): Node
    local refusal = option.refusal
    return {
        tag = "action",
        id = "to-" .. option.to,
        disabled = refusal ~= nil,
        detail = if refusal then refusals[refusal] else string.format("%.1f s", option.seconds),
        onClick = moveItem(itemPlace(item), intoPlace(option.to)),
        label = titles[option.to],
    }
end

local function action(id: string, label: string, intent: Intent): Node
    return {tag = "action", id = id, onClick = intent, label = label}
end

local function nothingSelected(): Node
    local lines: {Node | false} = {}
    for _, text in {"Nothing selected.", "Click an item to see", "where it can go.", "Double-click: across.", "Drag: anywhere.", "R turns, Shift halves."} do
        table.insert(lines, {tag = "text", color = dim, text = text})
    end
    return {tag = "column", children = lines}
end

local function details(vm: ViewModel): Node
    local item = itemById(vm, vm.selected)
    if not item then return nothingSelected() end
    local at = itemPlace(item)
    local n = item.count
    local opens = item.opens
    local stack = item.stack
    local color = categoryColors[item.category]
    local children: {Node | false} = {
        {tag = "text", color = color, text = item.name},
        {
            tag = "text", color = dim,
            text = item.category .. string.format(", %.2f kg, %d x %d", weightOf(item), item.w, item.h),
        },
        if stack then {tag = "text", text = string.format("%d here; a stack holds %d", n, stack.limit)} else false,
        {tag = "bar", value = item.condition, color = color, label = string.format("condition %.0f%%", 100 * item.condition)},
        {tag = "space", size = {0, 4}},
        {tag = "text", color = heading, text = "Move to"},
    }
    for _, option in vm.options do
        table.insert(children, destination(item, option))
    end
    table.insert(children, {tag = "space", size = {0, 4}})
    table.insert(children, {tag = "separator"})
    local use: Node | false = if usable(item) then action("act-use", "Use", useItem(at)) else false
    local split: Node | false = if n > 1 then action("act-split", "Split in half", splitStack(at)) else false
    local open: Node | false = if opens then action("act-open", "Open or close", toggleContainer(opens)) else false
    table.insert(children, use)
    table.insert(children, split)
    table.insert(children, open)
    table.insert(children, action("act-drop", "Drop", dropItem(at)))
    return {tag = "column", children = children}
end

-- --- moves ---------------------------------------------------------------------------------------

-- The moves under way, one at a time, and those waiting their turn.
local function moves(vm: ViewModel): Node | false
    if #vm.moves == 0 then return false end
    local children: {Node | false} = {}
    for _, m in vm.moves do
        local item = itemById(vm, m.item)
        local label = string.format("%s to %s", item and item.name or "?", titles[m.to])
        if m.elapsed then
            table.insert(children, {tag = "bar", elapsed = m.elapsed, duration = m.seconds, label = label})
        else
            table.insert(children, {tag = "bar", value = 0, label = label .. ", waiting"})
        end
    end
    table.insert(children, {tag = "button", id = "stop-moves", onClick = cancelMoves(), label = "Stop"})
    return {tag = "column", children = children}
end

-- --- the screen ----------------------------------------------------------------------------------

local function carriedWeight(vm: ViewModel): number
    local total = 0
    for _, item in everyItem(vm, true) do
        total += weightOf(item)
    end
    return total
end

local function person(vm: ViewModel, needle: string?): Node
    local c = vm.containers
    return {
        tag = "column",
        children = {
            {
                tag = "row", gap = 14,
                children = {
                    slots(vm, needle, "equipped", c.equipped, 1),
                    {
                        tag = "column",
                        children = {
                            grid(vm, needle, "pockets", c.pockets),
                            if c.backpack.open then grid(vm, needle, "backpack", c.backpack) else false,
                        },
                    },
                },
            },
            slots(vm, needle, "hotbar", c.hotbar, 8),
        },
    }
end

local function vicinity(vm: ViewModel, needle: string?): Node
    local c = vm.containers
    return {
        tag = "column",
        children = {pile(vm, needle, "floor", c.floor), {tag = "space", size = {0, 6}}, grid(vm, needle, "crate", c.crate)},
    }
end

local function ui(vm: ViewModel): Node
    -- The find text in lower case once a frame, for every item to be matched against.
    local needle = if vm.find ~= "" then string.lower(vm.find) else nil
    return {
        tag = "window", title = vm.player .. "'s inventory", id = "inventory", anchor = {0.5, 0.5}, fill = {0.94, 0.9},
        children = {
            {
                tag = "row", gap = 12,
                children = {
                    {tag = "input", id = "find", hint = "find an item", width = 220, onChange = findIntent},
                    {tag = "text", color = dim, text = string.format("%.1f kg carried", carriedWeight(vm))},
                },
            },
            {
                tag = "panes", id = "columns", footer = moves(vm),
                children = {
                    {tag = "pane", id = "person", weight = 5, children = {person(vm, needle)}},
                    {tag = "pane", id = "details", weight = 2.6, children = {details(vm)}},
                    {tag = "pane", id = "vicinity", weight = 3.4, children = {vicinity(vm, needle)}},
                },
            },
        },
    }
end

return {ui = ui}
