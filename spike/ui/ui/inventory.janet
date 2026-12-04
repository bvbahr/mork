# The player's inventory, written as a modder would: a few helpers that turn the view model
# into UI nodes, and `ui`, which lays them out. Everything here is data the client draws; the
# only code that runs on an event is an :on-drop or an :on-change.
#
# Three panes, after skelly's screen: what is on the person, the selected item and where it can
# go, and what is within reach around them. Each scrolls on its own, so nothing is cut off.

# --- the look ---------------------------------------------------------------------------------

(def category-colors
  {:weapon [168 72 62] :ammo [176 150 70] :tool [86 118 168] :food [104 148 72]
   :medical [150 158 172] :material [138 114 86] :clothing [118 94 140] :container [172 132 58]})

(def heading [214 196 150])
(def dim [140 140 150])
(def cell 44)
(def slot-size 46)

(def titles
  {:hotbar "Hands and belt" :equipped "Worn" :pockets "Pockets" :backpack "Backpack"
   :floor "On the floor" :crate "Crate"})

# Why an item cannot go somewhere, as the core refuses it.
(def refusals
  {:out-of-reach "out of reach" :not-worn-there "not worn" :slot-taken "slot taken"
   :inside-itself "inside itself" :no-room "no room"})

# --- items ------------------------------------------------------------------------------------

(defn item-key [item] (keyword "item-" (item :id)))
(defn at-item [item] {:item (item :id)})

(defn usable? [item] (or (= (item :category) :food) (= (item :category) :medical)))
(defn weight-of [item] (* (item :count) (item :weight)))

# Whether the item is what the find box looks for; `needle` is its text in lower case, or nil.
(defn wanted? [needle item]
  (or (nil? needle) (not (nil? (string/find needle (string/ascii-lower (item :name)))))))

(defn item-tooltip [item]
  [[:text {:color (category-colors (item :category))} (item :name)]
   [:text {:color dim} (string/format "%.2f kg; double-click moves it across" (weight-of item))]])

(defn item-menu [item]
  (def at (at-item item))
  (def n (item :count))
  [(when (usable? item) [:menu-item {:on-click [:intent :use-item {:at at}]} "Use"])
   (when (item :opens) [:menu-item {:on-click [:intent :toggle-container {:id (item :opens)}]} "Open or close"])
   (when (> n 1) [:menu-item {:on-click [:intent :split-stack {:at at}]} "Split in half"])
   (when (> n 1) [:menu-item {:on-click [:intent :split-stack {:at at :count 1}]} "Take one"])
   [:menu-item {:on-click [:intent :drop-item {:at at}]} "Drop"]])

# What every view of an item shares: its look, what it drags as, and what clicks do.
(defn item-look [vm item]
  {:id (item-key item)
   :label (or (item :short) (item :name))
   :color (category-colors (item :category))
   :count (when (item :stack) (item :count))
   :meter (when (< (item :condition) 1) (item :condition))
   :stack (item :stack)
   :selected (= (item :id) (vm :selected))
   :dimmed (not (wanted? (vm :needle) item))
   :drag (at-item item)
   # A bag opens with a click; anything else is selected.
   :on-click (if (item :opens)
               [:intent :toggle-container {:id (item :opens)}]
               [:intent :select-item {:at (at-item item)}])
   :on-double-click [:intent :quick-move {:at (at-item item)}]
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
  (def place {:id (keyword container "-" index) :size slot-size :on-drop (move-to [container index])})
  [:slot (if item
           (with (item-look vm item) (with place {:id (item-key item) :footprint [(item :w) (item :h)]}))
           place)])

(defn slots [vm name columns]
  (def held (get-in vm [:containers name :slots]))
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

# What a pile's free row says: how many rows are left.
(defn rows-free [c]
  (def free (- (c :capacity) (length (c :rows))))
  (if (> free 0)
    (string/format "%d of %d rows free" free (c :capacity))
    "no room for another row"))

# A heap on the ground: a row per stack, each named in full.
(defn pile [vm name]
  (def c (get-in vm [:containers name]))
  [:column
   [:text {:color heading} (titles name)]
   [:pile {:id name :capacity (c :capacity) :note (rows-free c) :on-drop (move-to {:pile name})}
    ;(seq [item :in (c :rows)]
       [:entry (with (item-look vm item) {:label (item :name) :footprint [(item :w) (item :h)]})])]])

# --- the selected item ------------------------------------------------------------------------

(def on-person [:hotbar :equipped :pockets :backpack])

(defn every-item [vm &opt names]
  (def found @[])
  (each name (or names (keys (vm :containers)))
    (def c (get-in vm [:containers name]))
    (each item (or (c :slots) (c :items) (c :rows))
      (when item (array/push found item))))
  found)

(defn item-by-id [vm id]
  (find (fn [item] (= (item :id) id)) (every-item vm)))

# A place it can go, with how long that takes; or, dimmed, why it cannot.
(defn destination [item option]
  (def refusal (option :refusal))
  [:action {:id (keyword "to-" (option :to))
            :disabled (not (nil? refusal))
            :detail (if refusal (refusals refusal) (string/format "%.1f s" (option :seconds)))
            :on-click [:intent :move-item {:from (at-item item) :to {:into (option :to)}}]}
   (titles (option :to))])

(defn details [vm]
  (def item (item-by-id vm (vm :selected)))
  (if item
    (let [at (at-item item) n (item :count) color (category-colors (item :category))]
      [:column
       [:text {:color color} (item :name)]
       [:text {:color dim} (string (item :category))
        (string/format ", %.2f kg, %d x %d" (weight-of item) (item :w) (item :h))]
       (when (item :stack)
         [:text (string/format "%d here; a stack holds %d" n (get-in item [:stack :limit]))])
       [:bar {:value (item :condition) :color color}
        (string/format "condition %.0f%%" (* 100 (item :condition)))]
       [:space {:size [0 4]}]
       [:text {:color heading} "Move to"]
       ;(map (fn [option] (destination item option)) (vm :options))
       [:space {:size [0 4]}]
       [:separator]
       (when (usable? item) [:action {:id :act-use :on-click [:intent :use-item {:at at}]} "Use"])
       (when (> n 1) [:action {:id :act-split :on-click [:intent :split-stack {:at at}]} "Split in half"])
       (when (item :opens) [:action {:id :act-open :on-click [:intent :toggle-container {:id (item :opens)}]} "Open or close"])
       [:action {:id :act-drop :on-click [:intent :drop-item {:at at}]} "Drop"]])
    [:column
     [:text {:color dim} "Nothing selected."]
     [:text {:color dim} "Click an item to see"]
     [:text {:color dim} "where it can go."]
     [:text {:color dim} "Double-click: across."]
     [:text {:color dim} "Drag: anywhere."]
     [:text {:color dim} "R turns, Shift halves."]]))

# --- moves ------------------------------------------------------------------------------------

# The moves under way, one at a time, and those waiting their turn.
(defn moves [vm]
  (def queued (vm :moves))
  (unless (empty? queued)
    [:column
     ;(seq [m :in queued]
        (def item (item-by-id vm (m :item)))
        (def label (string/format "%s to %s" (if item (item :name) "?") (titles (m :to))))
        (if (m :elapsed)
          [:bar {:elapsed (m :elapsed) :duration (m :seconds)} label]
          [:bar {:value 0} (string label ", waiting")]))
     [:button {:id :stop-moves :on-click [:intent :cancel-moves {}]} "Stop"]]))

# --- the screen -------------------------------------------------------------------------------

(defn carried-weight [vm]
  (reduce + 0 (map weight-of (every-item vm on-person))))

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

(defn ui [view]
  # The find text in lower case once a frame, for every item to be matched against.
  (def find-text (view :find))
  (def vm (with view {:needle (unless (empty? find-text) (string/ascii-lower find-text))}))
  [:window {:title (string (vm :player) "'s inventory") :id :inventory :anchor [0.5 0.5] :fill [0.94 0.9]}
   [:row {:gap 12}
    [:input {:id :find :hint "find an item" :width 220 :on-change (fn [text] [:intent :find {:text text}])}]
    [:text {:color dim} (string/format "%.1f kg carried" (carried-weight vm))]]
   [:panes {:id :columns :footer (moves vm)}
    [:pane {:id :person :weight 5} (person vm)]
    [:pane {:id :details :weight 2.6} (details vm)]
    [:pane {:id :vicinity :weight 3.4} (vicinity vm)]]])
