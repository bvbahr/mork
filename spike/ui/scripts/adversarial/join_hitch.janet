# Bulk C work under the soft limit, every frame: one string/join of ~6 MiB from one 6 KiB piece.
# Each frame's script time should show whether one C call alone can exceed the 16 ms budget.
(def piece (string/join (map (fn [i] "x") (range 6000)) ""))
(def pieces (map (fn [i] piece) (range 1000)))
(defn ui [vm]
  (string/join pieces "")
  [:window {:title "join"} [:text "ok"]])
