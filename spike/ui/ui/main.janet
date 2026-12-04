# The spike's UI: a function of the view model to a tree the client draws.

(defn ui [vm]
  [:window {:title "Inventory"}
   [:text "Player: " (vm :player)]
   [:text "Items: " (string (vm :items))]
   [:button {:id :drop :on-click [:intent :drop-item {:slot 3}]} "Drop"]])
