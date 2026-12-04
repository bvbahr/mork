# Never returns from `ui`: the watchdog must stop it within about one frame.
(defn ui [vm]
  (while true)
  [:window {:title "unreachable"}])
