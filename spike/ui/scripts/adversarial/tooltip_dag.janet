# Tooltips and menus sharing one subtree 2^30 times, under far more windows than there are
# slots: the walk spends its node budget on the copies and stops; ImGui sees at most the slots.
(var shared [:text "leaf"])
(loop [_ :range [0 30]]
  (set shared [:column {:tooltip [shared shared]} [:button {:menu [shared shared]} "b"]]))

(defn ui [vm]
  (seq [i :range [0 50]]
    [:window {:title (string "window " i)}
     [:slot {:id :s :tooltip shared :menu shared}]]))
