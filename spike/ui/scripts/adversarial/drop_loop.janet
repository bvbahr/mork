# An :on-drop that never returns: it runs inside the budgeted frame, so the interrupt stops it,
# and the message names the drop rather than `ui`.
# client flags: --seconds 1.5 --drop a,b
# expect: :on-drop was interrupted after
(defn ui [vm]
  [:window {:title "drop"}
   [:slot {:id :a :drag :payload}]
   [:slot {:id :b :on-drop (fn [x] (while true))}]])
