-- A window titled "": passes the walker's string check, then hits IM_ASSERT(name[0] != '\0') in
-- ImGui::Begin, which is live in this build.
return {ui = function(vm) return {tag = "window", title = "", children = {{tag = "text", text = "hi"}}} end}
