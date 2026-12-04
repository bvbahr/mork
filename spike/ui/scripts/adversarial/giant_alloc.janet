# Asks for about 800 MB in one request, past the whole script block: no interrupt can stop a single
# request, so the pool must unwind to the host, which throws the VM away.
# expect: exhausted the
(defn ui [vm]
  (range 100000000)
  [:window {:title "unreachable"}])
