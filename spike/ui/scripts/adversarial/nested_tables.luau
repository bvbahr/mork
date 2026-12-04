-- Tables inside one another past what ImGui's scratch for nested tables holds: panes in panes,
-- grids in grids, both mixed, and tables in a footer and a tooltip under tables. The ones past the
-- cap draw as red lines and nothing else breaks.
-- client flags: --hover deep-button
local function panesInPanes(depth: number): any
    if depth == 0 then return "the innermost pane" end
    return {tag = "panes", id = "p" .. depth, footer = {tag = "text", text = "footer " .. depth}, children = {
        {tag = "pane", id = "a", children = {panesInPanes(depth - 1)}},
        {tag = "pane", id = "b", children = {"beside"}},
    }}
end

local function gridInGrids(depth: number): any
    if depth == 0 then return "the innermost cell" end
    return {tag = "grid", id = "g" .. depth, columns = 2, children = {gridInGrids(depth - 1), "cell"}}
end

local function ui(vm)
    return {
        {tag = "window", title = "panes", id = "panes", size = {600, 400}, children = {panesInPanes(12)}},
        {tag = "window", title = "grids", id = "grids", children = {gridInGrids(12)}},
        {tag = "window", title = "mixed", id = "mixed", size = {600, 400}, children = {
            {tag = "panes", id = "outer", children = {
                {tag = "pane", id = "left", children = {gridInGrids(10)}},
                {tag = "pane", id = "right", children = {
                    {tag = "panes", id = "inner", footer = gridInGrids(10), children = {
                        {tag = "pane", id = "deep", children = {
                            {tag = "grid", id = "g", columns = 1, children = {
                                {tag = "button", id = "deep-button", tooltip = gridInGrids(10), label = "hover"},
                            }},
                        }},
                    }},
                }},
            }},
        }},
    }
end
return {ui = ui}
