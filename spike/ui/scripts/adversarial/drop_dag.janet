# An :on-drop that returns a 2^40-leaf DAG built around an intent: printed cut at its budget,
# and not taken for an intent.
# client flags: --seconds 1 --drop a,b
# expect: ...
(var dag [:intent :move-item {:from [:pockets 0] :to [:pockets 1]}])
(loop [_ :range [0 40]] (set dag [dag dag]))

(defn ui [vm]
  [:window {:title "drop"}
   [:slot {:id :a :drag :payload}]
   [:slot {:id :b :on-drop (fn [from] dag)}]])
