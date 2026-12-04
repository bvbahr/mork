# Holds many small live objects just under the soft limit and does almost nothing per frame: the
# forced full collection at every frame's end re-marks all of them, every frame, unwatched.
# client flags: --seconds 1
(def hold (map (fn [i] @[i]) (range 110000)))
(defn ui [vm] [:window {:title "gc"} [:text (string (length hold))]])
