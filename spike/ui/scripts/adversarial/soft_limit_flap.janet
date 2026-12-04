# About 3.5 MiB live and 4.8 MiB of garbage a frame: live stays well under the 8 MiB soft limit,
# but live plus one frame of garbage crosses it, so every frame is interrupted and fails.
# client flags: --seconds 1
(def hold (map (fn [i] @[i]) (range 40000)))
(defn ui [vm]
  (range 600000)
  [:window {:title "flap"} [:text (string (length hold))]])
