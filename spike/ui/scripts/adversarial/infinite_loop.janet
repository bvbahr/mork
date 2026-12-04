# Never returns from `ui`: its CPU budget must stop it within a window of frames.
# client flags: --seconds 1
# expect: `ui` was interrupted after
(defn ui [vm]
  (while true)
  [:window {:title "unreachable"}])
