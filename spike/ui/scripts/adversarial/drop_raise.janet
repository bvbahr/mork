# An :on-drop that raises with a value too big to print: the error is reported within its
# budget, and nothing is emitted.
# client flags: --seconds 1 --drop a,b
# expect: :on-drop raised
(var dag [:x])
(loop [_ :range [0 40]] (set dag [dag dag]))

(defn ui [vm]
  [:window {:title "drop"}
   [:slot {:id :a :drag :payload}]
   [:slot {:id :b :on-drop (fn [from] (error [:refused from dag]))}]])
