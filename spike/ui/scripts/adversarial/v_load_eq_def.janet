# client flags: --seconds 1.5
# expect: abandoned its thread
(var a [1]) (var b [1]) (for i 0 64 (set a [a a]) (set b [b b]))
(def r (= a b))
(defn ui [vm] [:window {:title (string r)}])
