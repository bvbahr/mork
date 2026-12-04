# The always-on HUD: health, the hotbar with the held item, and the keys. It is bare, so it
# draws over the world without a frame of its own.

(def health-color [186 58 52])
(def dim [150 150 160])

(defn held-item [vm]
  (get-in vm [:containers :hotbar :slots (vm :held)]))

(defn hotbar [vm]
  (def slots (get-in vm [:containers :hotbar :slots]))
  [:row {:gap 4}
   ;(seq [i :range [0 (length slots)]]
      (def item (slots i))
      [:slot {:id (keyword "hud-" i) :size 36
              :label (when item (slice (item :name) 0 (min 4 (length (item :name)))))
              :color (when item [90 96 110])
              :count (when item (item :count))
              :selected (= i (vm :held))}])])

(defn ui [vm]
  (def held (held-item vm))
  [:window {:title "HUD" :id :hud :bare true :anchor [0 1] :offset [16 -16]}
   [:bar {:value (/ (vm :health) (vm :health-max)) :color health-color :size [300 16]}
    (string/format "%d / %d" (vm :health) (vm :health-max))]
   (hotbar vm)
   [:text "Held: " (if held (held :name) "nothing")]
   [:text {:color dim} "[I] inventory   [1-8] hold"]])
