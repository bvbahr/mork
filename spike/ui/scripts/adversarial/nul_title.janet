# A window title that starts with a NUL byte: a non-empty Janet string, an empty C string.
(defn ui [vm] [:window {:title "\0visible to janet only"} [:text "hi"]])
