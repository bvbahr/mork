# Calls the whitelisted macros as functions over every verb and modifier, not just the audit's
# one sample each, and lists the function values their expansions carry.
(defn hunt [x found]
  (case (type x)
    :cfunction (put found (describe x) true)
    :function (put found (describe x) true)
    :tuple (each y x (hunt y found))
    :array (each y x (hunt y found))
    :struct (each k (keys x) (hunt k found) (hunt (get x k) found))
    nil)
  found)

(def found @{})
(each head ['[x :range [0 3]] '[x :range-to [0 3]] '[x :down [3 0]] '[x :down-to [3 0]]
            '[x :keys {}] '[x :pairs {}] '[x :in []] '[x :iterate nil]
            '[:repeat 3] '[:let [a 1]] '[:when true] '[:unless false] '[:while true]
            '[:until false] '[:before 1] '[:after 1]]
  (hunt (loop head 'x) found)
  (hunt (seq head 'x) found))
(hunt (defn 'f "doc" '[x] 'x) found)
(hunt (defn 'f '[& xs] 'x) found)
(hunt (case 1 1 2 3) found)
(hunt (cond 1 2) found)
(hunt (each 'x 'y) found)
(hunt (for 'i 0 1 'i) found)

(defn ui [vm]
  [:window {:title "macro verbs"}
   [:text (string/join (sorted (keys found)) " ")]])
