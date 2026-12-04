# A well-formed intent for places the model has no slot for: printed, then refused by the
# model, never written past its arrays.
# client flags: --seconds 1 --drop a,b
# expect: the model refused an intent
(defn ui [vm]
  [:window {:title "drop"}
   [:slot {:id :a :drag [:hotbar 39]}]
   [:slot {:id :b :on-drop (fn [from] [:intent :move-item {:from from :to [:hotbar 39]}])}]])
