# The player's inventory, written as a modder would: a few helpers that turn the view model
# into UI nodes, and `ui`, which lays them out. Everything here is data the client draws; the
# only code that runs on an event is a slot's :on-drop.

# --- the look ---------------------------------------------------------------------------------

(def category-colors
  {:weapon [168 72 62] :tool [86 118 168] :food [104 148 72] :medical [150 158 172]
   :material [138 114 86] :clothing [118 94 140] :container [172 132 58]})

(def heading [214 196 150])
(def dim [140 140 150])

(def container-titles
  {:hotbar "Hotbar" :equipped "Worn" :pockets "Pockets" :backpack "Backpack" :pouch "Pouch"})

# --- items ------------------------------------------------------------------------------------

(defn slot-id [container index] (keyword container "-" index))

# The first word, cut to what fits a slot.
(defn short-name [name]
  (var end 0)
  (loop [i :range [0 (min 8 (length name))] :until (= (name i) 32)]  # a space
    (set end (inc i)))
  (slice name 0 end))

(defn usable? [item] (or (= (item :category) :food) (= (item :category) :medical)))

(defn item-tooltip [item]
  [[:text {:color (category-colors (item :category))} (item :name)]
   [:text {:color dim} (string (item :category))
    (string/format ", %.2f kg" (* (item :count) (item :weight)))]
   (when (> (item :max-stack) 1)
     [:text (string/format "%d of %d in the stack" (item :count) (item :max-stack))])
   [:bar {:value (item :condition) :size [180 14] :color (category-colors (item :category))}
    (string/format "condition %.0f%%" (* 100 (item :condition)))]])

(defn item-actions [at item]
  [(when (usable? item) [:menu-item {:on-click [:intent :use-item {:at at}]} "Use"])
   (when (item :opens)
     [:menu-item {:on-click [:intent :toggle-container {:id (item :opens)}]} "Open or close"])
   (when (> (item :count) 1) [:menu-item {:on-click [:intent :split-stack {:at at}]} "Split stack"])
   [:menu-item {:on-click [:intent :drop-item {:at at}]} "Drop"]])

# A slot of a container: what it holds, and where things dragged onto it go.
(defn slot [vm container index item]
  (def at [container index])
  [:slot {:id (slot-id container index)
          :size 56
          :label (when item (short-name (item :name)))
          :color (when item (category-colors (item :category)))
          :count (when item (item :count))
          :meter (when (and item (< (item :condition) 1)) (item :condition))
          :selected (= at (vm :selected))
          :drag (when item at)
          :on-drop (fn [from] [:intent :move-item {:from from :to at}])
          # A bag opens with a click; anything else is selected.
          :on-click (if (and item (item :opens))
                      [:intent :toggle-container {:id (item :opens)}]
                      [:intent :select-slot {:at at}])
          :tooltip (when item (item-tooltip item))
          :menu (when item (item-actions at item))}])

# --- containers -------------------------------------------------------------------------------

(defn container [vm name &opt columns]
  (def c (get-in vm [:containers name]))
  (def slots (c :slots))
  [:column
   [:text {:color heading} (container-titles name)]
   [:grid {:id name :columns (or columns (c :columns))}
    ;(seq [i :range [0 (length slots)]] (slot vm name i (slots i)))]])

# A bag the player opened: a window of its own beside the inventory.
(defn bag-window [vm name offset]
  (when (get-in vm [:containers name :open])
    [:window {:title (container-titles name) :id name :anchor [1 0.5] :offset offset}
     (container vm name)]))

# --- the selected item ------------------------------------------------------------------------

(defn selected-item [vm]
  (def at (vm :selected))
  (when at (get-in vm [:containers (at 0) :slots (at 1)])))

(defn details [vm]
  (def item (selected-item vm))
  (def at (vm :selected))
  [:child {:id :details :size [0 64] :border true}
   ;(if item
      [[:row {:gap 12}
        [:text {:color (category-colors (item :category))} (item :name)]
        [:text {:color dim} (string/format "x%d  %.2f kg  %.0f%%" (item :count)
                                           (* (item :count) (item :weight)) (* 100 (item :condition)))]]
       [:row {:gap 6}
        (when (usable? item) [:button {:id :use :on-click [:intent :use-item {:at at}]} "Use"])
        (when (> (item :count) 1) [:button {:id :split :on-click [:intent :split-stack {:at at}]} "Split"])
        [:button {:id :drop :on-click [:intent :drop-item {:at at}]} "Drop"]]]
      [[:text {:color dim} "Click an item to select it; drag it to move it; right-click for more."]])])

(defn total-weight [vm]
  (var sum 0)
  (each c (values (vm :containers))
    (each item (c :slots)
      (when item (+= sum (* (item :count) (item :weight))))))
  sum)

# --- the screen -------------------------------------------------------------------------------

(defn ui [vm]
  [[:window {:title (string (vm :player) "'s inventory") :id :inventory :anchor [0.28 0.4]}
    [:row {:gap 18}
     (container vm :equipped 1)
     (container vm :pockets)]
    [:separator]
    (container vm :hotbar)
    [:space {:size [0 4]}]
    (details vm)
    [:text {:color dim}
     (string/format "%d items, %.1f kg" (vm :items) (total-weight vm))]]
   (bag-window vm :backpack [-24 -120])
   (bag-window vm :pouch [-24 160])])
