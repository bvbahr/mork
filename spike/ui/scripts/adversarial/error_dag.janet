# Raises a small DAG: the host formats it with %q (depth 1024) for its error line, in C.
(var a [1])
(for i 0 40 (set a [a a]))
(defn ui [vm] (error a))
