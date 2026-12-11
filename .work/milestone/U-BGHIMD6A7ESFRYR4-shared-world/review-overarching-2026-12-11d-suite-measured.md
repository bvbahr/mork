### The counted suite run for review 38's range

`mise run suite-measure 3a8cfb16` (main at review 38's range end), on the measuring host, 2026-12-11; exit 0:

```
the suite took 130 s of its 151 s budget
the run held /home/agent1/scratch/mork/measure.lock exclusively
other processes used 3.7 % of the machine's CPU during the run; a run counts with at most 7 %
governor powersave
```

It counts, and answers review 38's finding 4: gate-startup's seven measurement-glue cases did not move the suite; review 37's counted run at 33816538 took 132 s.
