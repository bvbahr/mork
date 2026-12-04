# Keeps everything it allocates: the soft limit must interrupt it, and the heap still over the
# limit after a collection must get the VM thrown away.
# client flags: --seconds 1
# expect: ui script: `ui`
(def hoard @[])
(defn ui [vm]
  (while true (array/push hoard (range 1000)))
  [:window {:title "unreachable"}])
