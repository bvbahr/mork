-- Titles and labels Dear ImGui would assert on or misread: empty, starting with a NUL, all id
-- marker. Each is drawn with a placeholder.
-- expect: list
local function ui(vm)
    return {
        {tag = "window", title = "", children = {{tag = "button", id = "a", label = ""}}},
        {tag = "window", title = "\0visible to Luau only", children = {{tag = "button", id = "b", label = "\0"}}},
        {tag = "window", title = "###", children = {{tag = "button", id = "c", label = "##"}}},
    }
end
return {ui = ui}
