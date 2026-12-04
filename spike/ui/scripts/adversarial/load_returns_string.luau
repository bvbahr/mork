-- Returns a string, which has a metatable that a read of a field would go through: the result is
-- read raw, and only when it is a table.
-- expect: returns no table with a function `ui`
return "ui"
