# string/format %n on a small DAG: one C call that prints 2^40 leaves until the pool runs out.
(var a [1])
(for i 0 40 (set a [a a]))
(defn ui [vm]
  (string/format "%n" a)
  [:window {:title "unreachable"}])
