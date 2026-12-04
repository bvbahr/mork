# Every node kind with every attribute in the wrong shape, out of range, or carrying ids ImGui
# would read: each bad node draws as a red line and the rest still draw.
(def nan (/ 0 0))
(def inf (/ 1 0))

(defn ui [vm]
  [[:window {:title "bad attributes" :anchor [nan 2] :offset [inf 0]}]
   [:window {:title "sizes" :size [-5 1e30]}]
   [:window {:title "schema###stolen" :id :schema}
    [:grid {:columns 0} "zero columns"]
    [:grid {:columns 1e9} "a billion columns"]
    [:grid {:columns nan} "nan columns"]
    [:grid {:columns 3 :id 42} "a number id"]
    [:child {:id :c :size [nan nan]}]
    [:row {:gap -10} "negative" "gap"]
    [:row {:gap inf} "infinite" "gap"]
    [:space {:size "big"}]
    [:bar {:value 7} "value over 1"]
    [:bar {:value nan :color [999 -1 0]} "nan bar"]
    [:bar "one" "two"]
    [:text {:color [1 2 3 4 5]} "five channels"]
    [:text {:color "red"} "a string colour"]
    [:slot {:id :s1 :size 1e9 :count -5 :meter 2}]
    [:slot {:id :s2 :label 42}]
    [:slot {:id :s3 :label "##hidden###id\0nul and far too long for a slot"}]
    [:slot {:id :s4 :on-drop :not-a-function}]
    [:slot {:id :s4}]
    [:slot {:id :s5 :tooltip 42 :menu "nope"}]
    [:slot {:id :s6 :tooltip [[:text "fine"] 42 [:bogus]]}]
    [:menu-item "outside a menu"]
    [:menu-item {:id :m} "a" "b"]
    [:button {:id :b :menu [[:menu-item "##" ] [:menu-item {:id :b} "the button's id"]]} "###"]
    [:separator {:anything [1 2 3]} "ignored children"]
    # Last, as they are clamped to the largest extent and push the rest off screen.
    [:child {:id :c2 :size [1e9 -1e9] :border :yes} "huge child"]
    [:space {:size [1e30 1e30]}]]])
