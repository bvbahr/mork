# Probe: how `=` behaves on equal tuple DAGs of growing depth.
(defn dag [n leaf]
  (var t leaf)
  (for i 0 n (set t (tuple t t)))
  t)
(def a (dag 22 (tuple 1)))
(def b (dag 22 (tuple 1)))
(def c (dag 22 @[1]))
(def d (dag 22 @[1]))
(defn ui [vm]
  [:window {:title "eq"}
   [:text (string "a=b " (= a b) " c=d " (= c d) " same-leaf " (= a a))]])
