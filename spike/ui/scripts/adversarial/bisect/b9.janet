(def long (string/join (map (fn [i] "0123456789") (range 100000)) ""))
(defn ui [vm] [:window {:title "t"} [:text long]])
