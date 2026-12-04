--!strict
-- The always-on HUD: health, the hotbar with the held item, and the keys. It is bare, so it draws
-- over the world without a frame of its own.

-- Only what this script reads of the view model, and of the tree it returns; the inventory's script
-- types the whole of both.
type Item = {name: string, count: number}
type ViewModel = {health: number, healthMax: number, held: number, containers: {hotbar: {slots: {Item | false}}}}
type Color = {number}
type Node = {
    tag: string,
    id: string?, title: string?, bare: boolean?, anchor: {number}?, offset: {number}?, size: number | {number} | nil,
    gap: number?, text: string?, label: string?, color: Color?, value: number?, count: number?, selected: boolean?,
    children: {Node}?,
}

local healthColor: Color = {186, 58, 52}
local dim: Color = {150, 150, 160}

local function heldItem(vm: ViewModel): Item | false
    return vm.containers.hotbar.slots[vm.held + 1]
end

local function hotbar(vm: ViewModel): Node
    local cells: {Node} = {}
    for i, item in vm.containers.hotbar.slots do
        table.insert(cells, {
            tag = "slot", id = "hud-" .. (i - 1), size = 36,
            label = item and string.sub(item.name, 1, 4) or nil,
            color = item and {90, 96, 110} or nil,
            count = item and item.count or nil,
            selected = i - 1 == vm.held,
        })
    end
    return {tag = "row", gap = 4, children = cells}
end

local function ui(vm: ViewModel): Node
    local held = heldItem(vm)
    return {
        tag = "window", title = "HUD", id = "hud", bare = true, anchor = {0, 1}, offset = {16, -16},
        children = {
            {
                tag = "bar", value = vm.health / vm.healthMax, color = healthColor, size = {300, 16},
                label = string.format("%d / %d", vm.health, vm.healthMax),
            },
            hotbar(vm),
            {tag = "text", text = "Held: " .. (if held then held.name else "nothing")},
            {tag = "text", color = dim, text = "[I] inventory   [1-8] hold"},
        },
    }
end

return {ui = ui}
