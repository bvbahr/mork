# Uses whitelisted macros the way their docs show: seq, and loop with :when. Their expansions name
# `as-macro`, a symbol off the whitelist, which the audit (functions only) does not see.
(defn ui [vm]
  (def evens (seq [i :range [0 6] :when (even? i)] (string i)))
  [:window {:title "seq"} [:text ;evens]])
