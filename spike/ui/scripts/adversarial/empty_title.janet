# A window titled "": passes the walker's string check, then hits IM_ASSERT(name[0] != '\0') in
# ImGui::Begin, which is live in this build.
(defn ui [vm] [:window {:title ""} [:text "hi"]])
