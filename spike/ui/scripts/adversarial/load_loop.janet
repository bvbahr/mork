# Never finishes loading: the load budget must stop the top level, not just `ui`.
# client flags: --seconds 1
# expect: loading was interrupted after
(var n 0)
(while true (++ n))
(defn ui [vm] [:window {:title "unreachable"}])
