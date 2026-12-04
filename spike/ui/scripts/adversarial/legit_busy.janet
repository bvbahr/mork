# A well-behaved UI that spends a few ms per frame in script. Run it while the client is paused
# from outside (SIGSTOP/SIGCONT, standing in for a descheduled or swapping client): the watchdog
# measures wall time, so a pause that lands inside `ui` parks the UI until its file changes.
(defn ui [vm]
  (var total 0)
  (for i 0 200000 (+= total i))
  [:window {:title "busy"} [:text (string total)]])
