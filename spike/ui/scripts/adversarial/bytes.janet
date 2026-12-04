# Bytes ImGui sees: NULs inside text, invalid UTF-8, ImGui's own ## and ### id syntax, % signs,
# an empty button label, colliding button ids, a long line, and an empty keyword tag.
(def long (string/join (map (fn [i] "0123456789") (range 100000)) ""))
(defn ui [vm]
  [:window {:title "%s%n%p ##x"}
   [:text "nul:\0:after" "\xff\xfe\xc0\x80 bad utf8" "%s %n %999999d"]
   [:button {:id :same :on-click :a} ""]
   [:button {:id :same :on-click :b} "##"]
   [:button {:id "" :on-click :c} "###"]
   [:button {:id "\0" :on-click :d} "%s"]
   [:text long]
   [(keyword "")]
   [:window {:title "###"} [:text "triple"]]
   [:window {:title "%s%n%p ##x"} [:text "same title nested in itself"]]])
