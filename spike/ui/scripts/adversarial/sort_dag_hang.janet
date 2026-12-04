# Ordering instead of equality: `<` on equal tuple DAGs compares element by element in C.
# client flags: --seconds 1.5
# expect: abandoned its thread
(var a [1])
(var b [1])
(for i 0 64
  (set a [a a])
  (set b [b b]))
(defn ui [vm]
  (def less (< a b))
  [:window {:title (string "unreachable " less)}])
