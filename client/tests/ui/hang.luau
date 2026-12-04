-- Hangs inside one C call (the tests' own `hang`), where no interrupt reaches: the host must
-- abandon its thread and keep the last list up, greyed out.
-- expect: abandoned
local function ui(vm)
    if vm.revision > 5 then (hang :: any)() end
    return {tag = "window", title = "about to hang"}
end
return {ui = ui}
