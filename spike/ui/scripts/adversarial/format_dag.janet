# string/format %n on a small DAG: one C call that prints 2^40 leaves until the pool runs out, or
# past its interrupt, whichever comes first.
# client flags: --seconds 1.5
# expect: ui script:
(var a [1])
(for i 0 40 (set a [a a]))
(defn ui [vm]
  (string/format "%n" a)
  [:window {:title "unreachable"}])
