# Inputs that come and go every frame under new ids, beside one the player types into: the texts
# of those gone are let go for the new ones, and the typed text stays with its own input.
# client flags: --type kept,typed
(var frame 0)

(defn ui [vm]
  (++ frame)
  [:window {:title "inputs" :id :inputs}
   [:input {:id :kept :hint "typed into" :on-change (fn [text] nil)}]
   ;(seq [i :range [0 3]] [:input {:id (keyword "churn" frame "-" i) :hint "comes and goes"}])])
