# The nodes of the inventory's panes, piles, actions, inputs and timed bars with attributes of the
# wrong shape, out of range, or in places they cannot lie: each bad node draws as a red line and
# the rest still draw.
(def nan (/ 0 0))
(def inf (/ 1 0))

(def row [:entry {:id :fine :label "a row" :color [90 120 60] :count 3}])

(defn ui [vm]
  [[:window {:title "panes" :id :panes :fill [nan 2]}]
   [:window {:title "panes, bad" :id :panes-bad :fill [0.5 0.5]}
    [:panes {:id 42}]
    [:panes {:id :none}]
    [:panes {:id :strings} "a string" [:text "not a pane"]]
    [:panes {:id :many} ;(seq [i :range [0 9]] [:pane {:id (keyword "p" i)} "pane"])]
    [:panes {:id :weights :footer 42}
     [:pane {:id :w1 :weight nan} "nan"]
     [:pane {:id :w2 :weight -5} "negative, clamped"]
     [:pane {:id :w3 :weight inf} "infinite"]
     [:pane {:id :w4 :weight 1e9} "huge, clamped"]]
    [:panes {:id :footers :footer [[:text "fine"] 42 [:bogus] [:pane {:id :stray} "a pane in a footer"]]}
     [:pane {:id :f1} "beside a footer"]]
    [:pane {:id :lone} "outside :panes"]]
   [:window {:title "piles" :id :piles}
    [:pile {:id :no-capacity} row]
    [:pile {:id :over :capacity 1} row row]
    [:pile {:id :note :capacity 4 :note 42} row]
    [:pile {:id :nan :capacity nan :width inf} row]
    [:pile {:id :huge :capacity 1e9 :note "##hidden###id\0nul"} "a string row" [:text "a text row"]]
    [:pile {:id :outer :capacity 4}
     [:entry {:id :e1 :tooltip [:pile {:id :inner :capacity 2} row] :label "a pile in its tooltip"}]]
    [:pile {:id :bad-rows :capacity 8}
     [:entry {:id :e2 :stack {:kind 42 :limit 2}}]
     [:entry {:id :e3 :footprint [nan 0]}]
     [:entry {:id :e4 :label 42}]
     [:entry {:id :e5 :count -1 :meter inf :color "green"}]
     [:entry {:id :e2}]]
    [:entry {:id :lone-entry} "outside a :pile"]]
   [:window {:title "actions, inputs, bars" :id :leaves}
    [:action {:id :a1}]
    [:action {:id :a2 :detail 42} "a number detail"]
    [:action {:id :a3} "two" "labels"]
    [:action {:id :a4 :detail "##hidden###id\0nul" :disabled :yes} "###"]
    [:input {:id :i1 :hint 42}]
    [:input {:id :i2 :width nan}]
    [:input {:id :i3 :on-change :not-a-function}]
    # Past the inputs a list keeps text for.
    ;(seq [i :range [0 6]] [:input {:id (keyword "many" i) :hint (string "input " i)}])
    [:bar {:elapsed 1} "elapsed without a duration"]
    [:bar {:duration 2} "a duration without elapsed"]
    [:bar {:elapsed nan :duration nan} "nan"]
    [:bar {:elapsed inf :duration 0} "infinite, and no time at all"]
    [:bar {:elapsed -5 :duration 1e30} "negative, and longer than a day"]
    [:bar {:elapsed 0.5 :duration 1} "a timed bar with a label far longer than the bar it lies on, cut where it ends"]]])
