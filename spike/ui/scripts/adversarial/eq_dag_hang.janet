# client flags: --seconds 1.5
# expect: abandoned its thread
# Two structurally equal tuple DAGs of distinct identity (130 tuples, a few KiB): `=` walks every
# path (2^64) inside one C call, with no allocation, so neither the watchdog's interrupt nor the
# pool can stop it. The result must be used, or the compiler drops the pure `=`.
(var a [1])
(var b [1])
(for i 0 64
  (set a [a a])
  (set b [b b]))

(defn ui [vm]
  (def same (= a b))
  [:window {:title (string "unreachable " same)}])
