# Control for window_leak: the same fifty windows every frame.
(defn ui [vm]
  [:window {:title "root"}
   ;(map (fn [i] [:window {:title (string "w-" i)} [:text "x"]]) (range 50))])
