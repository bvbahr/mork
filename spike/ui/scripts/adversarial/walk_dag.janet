# A tree of ~100 tuples that shares its subtrees: 8 children per level, 10 levels, so the walker
# visits 8^10 (about a billion) nodes. The script returns in microseconds; the walk is not watched.
(var node [:text "leaf"])
(for level 0 10
  (def title (string "level " level))
  (set node [:window {:title title} node node node node node node node node]))
(defn ui [vm] node)
