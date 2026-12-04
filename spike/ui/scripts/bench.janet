# About the size of a full inventory: 200 items, each a line of text and a button, rebuilt every
# frame from the view model, for the first timing numbers.
(def item-count 200)

(defn ui [vm]
  (def window @[:window {:title (string "Bench " (vm :player))}])
  (for i 0 item-count
    (array/push window [:text "Item " (string i) " x" (string (+ 1 (% i 7)))])
    (array/push window [:button {:id (keyword "use-" i) :on-click [:intent :use-item {:slot i}]} "Use"]))
  window)
