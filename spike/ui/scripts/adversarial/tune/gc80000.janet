(def hold (map (fn [i] @[i]) (range 80000)))
(defn ui [vm] [:window {:title "gc"} [:text (string (length hold))]])
