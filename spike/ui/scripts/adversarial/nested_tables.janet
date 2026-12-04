# Tables inside one another past what ImGui's scratch for nested tables holds: :panes in panes,
# :grid in grids, both mixed, and tables in a footer and a tooltip under tables. The ones past the
# cap draw as red lines and nothing else breaks.
# client flags: --hover deep-button

(defn panes-in-panes [depth]
  (if (= depth 0)
    "the innermost pane"
    [:panes {:id (keyword "p" depth) :footer [:text "footer " (string depth)]}
     [:pane {:id :a} (panes-in-panes (dec depth))]
     [:pane {:id :b} "beside"]]))

(defn grid-in-grids [depth]
  (if (= depth 0)
    "the innermost cell"
    [:grid {:id (keyword "g" depth) :columns 2} (grid-in-grids (dec depth)) "cell"]))

(defn ui [vm]
  [[:window {:title "panes" :id :panes :size [600 400]} (panes-in-panes 12)]
   [:window {:title "grids" :id :grids} (grid-in-grids 12)]
   [:window {:title "mixed" :id :mixed :size [600 400]}
    [:panes {:id :outer}
     [:pane {:id :left} (grid-in-grids 10)]
     [:pane {:id :right}
      [:panes {:id :inner :footer (grid-in-grids 10)}
       [:pane {:id :deep}
        [:grid {:id :g :columns 1}
         [:button {:id :deep-button :tooltip (grid-in-grids 10)} "hover"]]]]]]]])
