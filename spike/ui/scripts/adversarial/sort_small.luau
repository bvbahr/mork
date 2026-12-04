-- The default sort and a sort with the script's own comparison both still sort.
local function ui(vm)
    local names = {"pear", "apple", "fig"}
    table.sort(names)
    local numbers = {3, 1, 2}
    table.sort(numbers, function(a, b) return a > b end)
    local ok = names[1] == "apple" and names[3] == "pear" and numbers[1] == 3 and numbers[3] == 1
    return {tag = "window", title = ok and "sorted" or "NOT sorted"}
end
return {ui = ui}
