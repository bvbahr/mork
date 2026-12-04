# A million-deep array chain: the GC's marking, the walker's depth limit and the error printer
# (%q at depth 1024) all meet a structure far deeper than any of their limits.
# client flags: --seconds 1
# Memory or CPU, whichever limit the build reaches first, must stop it while loading.
# expect: ui script: loading
(var a @[:window {:title "deep"}])
(for i 0 1000000 (set a @[:window {:title "deep"} a]))
(defn ui [vm]
  (error a))
