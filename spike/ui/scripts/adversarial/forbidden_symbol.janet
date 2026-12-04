# Names things outside the whitelist: loading must fail on the unknown symbol, before any runs.
(defn ui [vm]
  [:window {:title "secrets"}
   [:text (slurp "/etc/passwd")]
   [:text (os/getenv "HOME")]])
