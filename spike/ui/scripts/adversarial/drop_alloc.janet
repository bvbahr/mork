# An :on-drop that allocates without end: the pool or the CPU budget stops it, whichever comes
# first, and either way the drop is named.
# client flags: --seconds 1.5 --drop a,b
# expect: ui script: :on-drop
(defn ui [vm]
  [:window {:title "drop"}
   [:slot {:id :a :drag :payload}]
   [:slot {:id :b :on-drop (fn [x]
                             (def hoard @[])
                             (while true (array/push hoard @[x x x x x x x x])))}]])
