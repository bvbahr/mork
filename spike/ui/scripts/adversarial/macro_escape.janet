# Takes the whitelisted macros apart, as one can with `try` to reach fiber/new, and collects every
# function their expansions carry. The audit at VM start should leave only whitelisted ones, so
# this ends in its own error listing what it reached.
(defn hunt [x found]
  (case (type x)
    :cfunction (array/push found x)
    :function (array/push found x)
    :tuple (each y x (hunt y found))
    :array (each y x (hunt y found))
    :struct (each k (keys x) (hunt k found) (hunt (get x k) found))
    nil)
  found)

(def macros [defn let when unless cond case and or each for loop seq -> ->> ++ +=])
(def samples
  [['f '[x] 'x] ['[a 1] 'a] [true 1] [false 1] [true 1] [1 1 :a] [1 2] [1 2]
   ['x '[1] 'x] ['i 0 3 'i] ['[x :in [1]] 'x] ['[x :in [1]] 'x] [1 '(+ 2)] [1 '(+ 2)] ['x] ['x 2]])

(def found @[])
(for i 0 (length macros)
  (hunt ((get macros i) ;(get samples i)) found))

(defn ui [vm]
  (error (string "no escape; the macros carry only " (string/join (map describe found) " "))))
