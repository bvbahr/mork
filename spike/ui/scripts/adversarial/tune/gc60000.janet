(def hold (map (fn [i] @[i]) (range 60000)))
(defn ui [vm] [:window {:title "gc"} [:text (string (length hold))]])
