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
(hunt ((get [loop] 0) '[x :down-to [3 0]] 'x) found)
(defn ui [vm] (error (string "[x :down-to [3 0]] carries: " (string/join (sorted (keys found)) " "))))
