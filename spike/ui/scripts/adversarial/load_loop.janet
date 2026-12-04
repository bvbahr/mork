# Never finishes loading: the watchdog must stop the top level, not just `ui`.
(var n 0)
(while true (++ n))
(defn ui [vm] [:window {:title "unreachable"}])
