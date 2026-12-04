# The player's inventory, written as a modder would: a few helpers that turn the view model
# into UI nodes, and `ui`, which lays them out. Everything here is data the client draws; the
# only code that runs on an event is an :on-drop.
#
# Three columns, after skelly's screen: what is on the person, the selected item and what can be
# done with it, and what is within reach around them.

# --- the look ---------------------------------------------------------------------------------

(def category-colors
  {:weapon [168 72 62] :ammo [176 150 70] :tool [86 118 168] :food [104 148 72]
   :medical [150 158 172] :material [138 114 86] :clothing [118 94 140] :container [172 132 58]})

(def heading [214 196 150])
(def dim [140 140 150])
(def cell 34)

(def titles
  {:hotbar "Hands and belt" :equipped "Worn" :pockets "Pockets" :backpack "Backpack"
   :floor "On the floor" :crate "Crate"})

# --- items ------------------------------------------------------------------------------------

(defn item-key [item] (keyword "item-" (item :id)))
(defn at-item [item] {:item (item :id)})

# The first word, cut to what fits a slot.
(defn short-name [name]
  (var end 0)
  (loop [i :range [0 (min 8 (length name))] :until (= (name i) 32)]  # a space
    (set end (inc i)))
  (slice name 0 end))

(defn usable? [item] (or (= (item :category) :food) (= (item :category) :medical)))
(defn weight-of [item] (* (item :count) (item :weight)))

(defn item-tooltip [item]
  [[:text {:color (category-colors (item :category))} (item :name)]
   [:text {:color dim} (string (item :category)) (string/format ", %.2f kg" (weight-of item))]
   (when (item :stack)
     [:text (string/format "%d of %d in the stack" (item :count) (get-in item [:stack :limit]))])])

(defn item-menu [item]
  (def at (at-item item))
  (def n (item :count))
  [(when (usable? item) [:menu-item {:on-click [:intent :use-item {:at at}]} "Use"])
   (when (item :opens) [:menu-item {:on-click [:intent :toggle-container {:id (item :opens)}]} "Open or close"])
   (when (> n 1) [:menu-item {:on-click [:intent :split-stack {:at at}]} "Split in half"])
   (when (> n 1) [:menu-item {:on-click [:intent :split-stack {:at at :count 1}]} "Take one"])
   [:menu-item {:on-click [:intent :drop-item {:at at}]} "Drop"]])

# What every view of an item shares: its look, what it drags as, and what a click does.
(defn item-look [vm item]
  {:id (item-key item)
   :label (short-name (item :name))
   :color (category-colors (item :category))
   :count (when (item :stack) (item :count))
   :meter (when (< (item :condition) 1) (item :condition))
   :stack (item :stack)
   :selected (= (item :id) (vm :selected))
   :drag (at-item item)
   # A bag opens with a click; anything else is selected.
   :on-click (if (item :opens)
               [:intent :toggle-container {:id (item :opens)}]
               [:intent :select-item {:at (at-item item)}])
   :tooltip (item-tooltip item)
   :menu (item-menu item)})

# `base` with what `more` adds or changes.
(defn with [base more]
  (def out (table))
  (loop [[k v] :pairs base] (put out k v))
  (loop [[k v] :pairs more] (put out k v))
  out)

(defn move-to [to]
  (fn [drag at] [:intent :move-item {:from drag :to to :count (at :count)}]))

# --- containers -------------------------------------------------------------------------------

# A slot of a container of slots, such as a worn one.
(defn slot [vm container index item]
  (def place {:id (keyword container "-" index) :size 46 :on-drop (move-to [container index])})
  [:slot (if item
           (with (item-look vm item) (with place {:id (item-key item) :footprint [(item :w) (item :h)]}))
           place)])

(defn slots [vm name columns]
  (def c (get-in vm [:containers name]))
  (def held (c :slots))
  [:column
   [:text {:color heading} (titles name)]
   [:grid {:id name :columns columns}
    ;(seq [i :range [0 (length held)]] (slot vm name i (held i)))]])

(defn grid-item [vm item]
  [:item (with (item-look vm item)
                {:x (item :x) :y (item :y) :w (item :w) :h (item :h) :rotated (item :rotated)})])

# A container whose items lie in cells, each as large as it is.
(defn grid [vm name]
  (def c (get-in vm [:containers name]))
  [:column
   [:text {:color heading} (titles name)]
   [:item-grid {:id name :width (c :width) :height (c :height) :cell cell
                :on-drop (fn [drag at]
                           [:intent :move-item {:from drag :count (at :count)
                                                :to {:grid name :x (at :x) :y (at :y) :rotated (at :rotated)}}])}
    ;(seq [item :in (c :items)] (grid-item vm item))]])

# A pile pocket: one stack, as large as its pile limit.
(defn pile [vm name]
  (def stack (get-in vm [:containers name :stack]))
  [:column
   [:text {:color heading} (titles name)]
   [:pile {:id name :size [220 64]
           :label (if stack (stack :name) "nothing")
           :color (when stack (category-colors (stack :category)))
           :count (when stack (stack :count))
           :stack (when stack (stack :stack))
           :footprint (when stack [(stack :w) (stack :h)])
           :drag (when stack {:pile name})
           :on-drop (move-to {:pile name})
           :tooltip (when stack (item-tooltip stack))}]])

# --- the selected item ------------------------------------------------------------------------

(def on-person [:hotbar :equipped :pockets :backpack])

(defn every-item [vm &opt names]
  (def found @[])
  (each name (or names (keys (vm :containers)))
    (def c (get-in vm [:containers name]))
    (each item (or (c :slots) (c :items) [])
      (when item (array/push found item)))
    (when (c :stack) (array/push found (c :stack))))
  found)

(defn selected-item [vm]
  (find (fn [item] (= (item :id) (vm :selected))) (every-item vm)))

# A button for an action; one that cannot be done now is greyed, its tooltip saying why.
(defn action [id label intent why-not]
  [:button {:id id :disabled (not (nil? why-not)) :on-click intent
            :tooltip (when why-not [[:text why-not]])}
   label])

(defn details [vm]
  (def item (selected-item vm))
  [:child {:id :details :size [230 0] :border true}
   ;(if item
      (let [at (at-item item) n (item :count) color (category-colors (item :category))]
        [[:text {:color color} (item :name)]
         [:text {:color dim} (string (item :category))]
         [:separator]
         [:text (string/format "Weight  %.2f kg" (weight-of item))]
         (when (item :stack)
           [:text (string/format "Stack   %d of %d" n (get-in item [:stack :limit]))])
         [:text (string/format "Size    %d x %d" (item :w) (item :h))]
         [:bar {:value (item :condition) :size [200 14] :color color}
          (string/format "condition %.0f%%" (* 100 (item :condition)))]
         [:space {:size [0 6]}]
         (action :act-use "Use" [:intent :use-item {:at at}] (unless (usable? item) "Not food or medicine"))
         (action :act-split "Split in half" [:intent :split-stack {:at at}] (when (< n 2) "A single item"))
         (action :act-one "Take one" [:intent :split-stack {:at at :count 1}] (when (< n 2) "A single item"))
         (action :act-open "Open" [:intent :toggle-container {:id (item :opens)}]
                 (unless (item :opens) "Not a container"))
         (action :act-drop "Drop" [:intent :drop-item {:at at}] nil)])
      [[:text {:color dim} "Nothing selected."]
       [:text {:color dim} "Click an item to see it here;"]
       [:text {:color dim} "drag it to move it, R turns it,"]
       [:text {:color dim} "Shift takes half a stack."]])])

(defn carried-weight [vm]
  (reduce + 0 (map weight-of (every-item vm on-person))))

# --- the screen -------------------------------------------------------------------------------

(defn person [vm]
  [:column
   [:row {:gap 14}
    (slots vm :equipped 1)
    [:column
     (grid vm :pockets)
     (when (get-in vm [:containers :backpack :open]) (grid vm :backpack))]]
   (slots vm :hotbar 8)])

(defn vicinity [vm]
  [:column
   (pile vm :floor)
   [:space {:size [0 6]}]
   (grid vm :crate)])

(defn ui [vm]
  [:window {:title (string (vm :player) "'s inventory") :id :inventory :anchor [0.5 0.45]}
   [:row {:gap 16}
    (person vm)
    (details vm)
    (vicinity vm)]
   [:separator]
   [:text {:color dim} (string/format "%.1f kg carried" (carried-weight vm))]])
