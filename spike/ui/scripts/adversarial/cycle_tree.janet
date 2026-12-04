# A mutable tree that contains itself, and a table attrs whose :title changes type: the walker must
# stop at its depth limit and report bad nodes, not loop.
(def root @[:window @{:title "cycle"}])
(array/push root root)
(array/push root @[:text "after the cycle"])
(defn ui [vm] root)
