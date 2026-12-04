# Uses `try`, whose expansion carries fiber/new: it is off the whitelist, so loading must fail.
(defn ui [vm]
  (try
    (error "caught")
    ([err] [:window {:title "escaped"} [:text err]])))
