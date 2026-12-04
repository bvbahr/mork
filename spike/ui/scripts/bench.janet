# About the size of a full inventory: 200 items, each a line of text and a button, rebuilt every
# frame from the view model, for the first timing numbers. scripts/bench.luau does the same work in
# the same places: the text is joined here, and each button has its own intent.
(def item-count 200)

(defn use [id]
  [:intent :use-item {:at {:item id}}])

(defn ui [vm]
  (def window @[:window {:title (string "Bench " (vm :player))}])
  (for i 0 item-count
    (array/push window [:text (string "Item " i " x" (+ 1 (% i 7)))])
    (array/push window [:button {:id (keyword "use-" i) :on-click (use i)} "Use"]))
  window)
