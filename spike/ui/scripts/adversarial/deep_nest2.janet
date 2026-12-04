# A 60000-deep array chain that fits under the soft limit: the GC marks it every frame, the walker
# meets it past its depth limit, and once a frame it is raised so %q prints it at depth 1024.
(var a @[:text "bottom"])
(for i 0 60000 (set a @[:window {:title "deep"} a]))
(var frame 0)
(defn ui [vm]
  (++ frame)
  (if (= frame 5) (error a))
  a)
