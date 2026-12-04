# Nests windows far past the walker's depth limit: the walk must stop at the limit with a bad
# node, and the C stack must not follow the tree down.
(defn ui [vm]
  (var tree [:text "the bottom"])
  (for depth 0 5000
    (set tree [:window {:title (string "depth " depth)} tree]))
  tree)
