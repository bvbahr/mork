-- Returns a number from the top level, not the table with `ui` that a script returns: the host must
-- say so, not read a field of it.
-- expect: returns no table with a function `ui`
return 5
