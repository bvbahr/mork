# Fifty windows with fresh titles every frame. ImGui never forgets a window, so each title costs
# client memory outside the script pool, for the life of the client.
(var n 0)
(defn ui [vm]
  (++ n)
  [:window {:title "root"}
   ;(map (fn [i] [:window {:title (string n "-" i)} [:text "x"]]) (range 50))])
