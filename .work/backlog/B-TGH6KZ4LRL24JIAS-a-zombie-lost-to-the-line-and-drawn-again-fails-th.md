---
created: 2027-01-02
---

# B-TGH6KZ4LRL24JIAS A zombie lost to the line and drawn again fails the edge check, though nothing in the code is at fault

## Why
`hordes.edge.rtt100` flies a player at a horde over a link that loses one datagram in fifty, and fails if a zombie is drawn for the first time under 88 m. In 3 of 110 flights on the new ground it failed on zombies that the client had known: three turns in a row that told of them were lost, they ran out, and the fourth turn drew them again, 9 to 11 at once. Every turn had been sent. By the count of datagrams that many flights are to be expected, on the old ground as on the new one (0 of 36 there). So a whole load run can come out broken by the line alone, and it has no cause in the code to look for.

A plain wider limit would hide what the check is for: a zombie that was never told of in time.

## Done-when
- A zombie drawn again is judged by itself, and no longer as a first sight. It is excused only if at least three turns that told of it were sent, none more than 15 ticks after the last, and none of them was heard. One turn not sent fails the flight.
- What was lost is read off the line (the link that loses the datagrams notes them), and not guessed from what the client shows.
- All that came back through the same lost datagrams count as one, and a flight has at most one such.
- First sights are judged as today, and 88 m stays the floor of every one.
- A sender that leaves out a turn on purpose turns the check red.

## Notes
TODO
