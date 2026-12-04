-- A window title that starts with a NUL byte: a non-empty Luau string, an empty C string.
return {ui = function(vm) return {tag = "window", title = "\0visible to luau only", children = {{tag = "text", text = "hi"}}} end}
