(def hold (map (fn [i] @[i]) (range 40000)))
(defn ui [vm] (range 200000) [:window {:title "flap"} [:text (string (length hold))]])
