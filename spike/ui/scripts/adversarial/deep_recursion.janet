# Recurses without end: the bounded fiber stack must turn it into a plain error.
(defn down [n] (+ 1 (down n)))
(defn ui [vm]
  (down 0)
  [:window {:title "unreachable"}])
