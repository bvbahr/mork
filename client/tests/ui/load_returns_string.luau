-- Returns a string, whose fields a read would look up through the string metatable: the result is
-- read raw, and only when it is a table.
-- expect: error returns no table with a function `ui`
return "ui"
