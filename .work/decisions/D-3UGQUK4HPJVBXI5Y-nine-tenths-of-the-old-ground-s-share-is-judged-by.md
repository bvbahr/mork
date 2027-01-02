---
status: accepted
date: 2027-01-02
read_if:
  - a run of l512 fails by its share of mobs stepped in full
  - you change how mobs step or perceive, the sim's reach, or where l512 stands
  - you set a floor for a figure of a measured run that swings by chance
refs:
  - server/tests/support/world.rs#SITES_SHARE_LEAST
---

# D-3UGQUK4HPJVBXI5Y Nine tenths of the old ground's share is judged by means, and one run of l512 by a floor of its own

## Context
The design of the new ground asks that `l512`, 504 mobs of which most are past the sim's reach, steps at least nine tenths of the old ground's share of them in full. A trial of the new ground had stepped a sixth fewer, so a tick looked cheap that had done less.

## Decision
Nine tenths stays the condition, and is judged by the means of four runs of each ground, taken in turns on the reference machine. A single run has a floor of its own, which only catches the trial's fault: two swings above the trial's 0.147, which is also two swings under the condition's own bound.

## Why
The first floor was nine tenths of one run on the old ground, 0.1574. A good ground then failed about three runs in ten: eight players jump to and fro on slopes in real time, drift up to ten metres, and whoever gets into another chunk turns whole strips of mobs on or off. One run swings by about 0.0025. Counting for longer doesn't help, as the swing is the same over 1,000 ticks and over 4,000.

## Consequences
- One run no longer sees a loss of 10 to 13 %. So the means are compared again at each merge that changes how mobs step or perceive, the sim's reach, or where `l512` stands. The old ground's mean is 0.1750.
- The new ground came to 0.1587 on 2027-01-02, 0.907 of the old one. That is uncertain by about 0.008, so there is roughly a one in five chance that the true share is a little under nine tenths. Over 4,000 ticks the two grounds are alike (0.99): the new one is short only while the hunters gather.
