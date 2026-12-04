# Defines a macro without defmacro: `def` is a special form and honours :macro metadata. The
# macro returns a code DAG (2^24 call nodes from 24 tuples), which the compiler walks in C.
# client flags: --seconds 1
# Memory or CPU, whichever limit the build reaches first, must stop it while loading.
# expect: ui script: loading
(def blow :macro
  (fn [n]
    (var form 1)
    (for i 0 n (set form ['+ form form]))
    form))
(def x (blow 24))
(defn ui [vm] [:window {:title "unreachable"} [:text (string x)]])
