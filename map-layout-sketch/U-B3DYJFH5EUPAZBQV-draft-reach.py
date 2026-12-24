"""Does a place's search for its links need more than the 24 squares around it?
1. No link spans three squares: least room, over the ends' spots, in the argument of the last look.
2. Could a place three squares off be the only one that rules out a pair at most two squares apart? Over a grid of spots for A
   and B, longer than such a place is far (2368 m): is there always a square within two of A whose place is nearer to both,
   wherever it stands in it? Told: the least room by which the best square does it."""
import numpy as np
S, M = 1024.0, 160.0
H = S - M
ok = 1e9
for bx in (3,):
    for ax in np.linspace(M, H, 45):
        for x in np.linspace(3*S+M, 3*S+H, 45):
            dx = x - ax
            # the far end's row: z apart from A up to 605 more than B, up to 704 from B
            zm = max(0.0, 2444.0**2 - dx*dx) ** 0.5
            if dx >= 2444: continue
            c = [S+M, S+H]
            ac = max(np.hypot(q-ax, min(zm, 605.0)+704) for q in c)
            bc = max(np.hypot(x-q, 704) for q in c)
            ok = min(ok, dx - max(ac, bc))
print('1. least room %.0f m' % ok)
g = np.linspace(M, H, 45)
worst = {}
for ix in range(0, 3):
    for iz in range(ix, 3):
        if (ix, iz) == (0, 0): continue
        AX, AZ, BX, BZ = np.meshgrid(g, g, g + ix*S, g + iz*S, indexing='ij', sparse=True)
        AB = np.sqrt((AX-BX)**2 + (AZ-BZ)**2)
        best = np.full(AB.shape, -1e9)
        for cx in range(-2, 3):
            for cz in range(-2, 3):
                if (cx, cz) in ((0, 0), (ix, iz)): continue
                far = np.zeros(AB.shape)
                for x in (cx*S+M, cx*S+H):
                    for z in (cz*S+M, cz*S+H):
                        far = np.maximum(far, np.maximum(np.sqrt((AX-x)**2+(AZ-z)**2), np.sqrt((BX-x)**2+(BZ-z)**2)))
                best = np.maximum(best, AB - far)
        long = AB > 2368
        if long.any():
            i = np.where(long, best, 1e9)
            k = np.unravel_index(i.argmin(), i.shape)
            print('2. B at', (ix, iz), 'least room %.0f m' % i.min(), 'at A', g[k[0]], g[k[1]], 'B', g[k[2]]+ix*S, g[k[3]]+iz*S, 'AB %.0f' % AB[k])
