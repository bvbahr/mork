# A click intent that is a small DAG: the host formats it with %n (no truncation, depth 1024).
# client flags: --click boom
(var a [:intent])
(for i 0 40 (set a [a a]))
(defn ui [vm]
  [:window {:title "intent"} [:button {:id :boom :on-click a} "Boom"]])
