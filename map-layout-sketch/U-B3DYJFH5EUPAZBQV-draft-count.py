"""Main roads that break off, by option: count.py <file name with {} for the seed> <seeds of the sheet> / the others."""
import re, sys

SHEET = {5, 9, 14}
for name in sys.argv[2:]:
    sums = {True: [0, 0, 0, 0], False: [0, 0, 0, 0]}
    links = {}
    for seed in map(int, sys.argv[1].split(',')):
        try:
            text = open(name.replace('{}', str(seed))).read()
        except OSError:
            print('missing', seed, name)
            continue
        m = re.search(r'^24 seed \d+: of (\d+) main roads (\d+) asphalt all along, (\d+) some road, (\d+) broken', text, re.M)
        for i in range(4):
            sums[seed in SHEET][i] += int(m[i + 1])
        # Each broken link's reason for its least kind.
        for link in re.split(r'^seed ', text, flags=re.M)[1:]:
            lines = [l for l in link.split('\n')[1:] if l.startswith('    ')]
            key = (seed, re.search(r'link (.*?) sizes', link)[1])
            last = lines[-1] if lines else ''
            why = ('over the land' if 'over the land' in last else 'off its places false' if 'places false' in last else
                   'too thin or short' if 'no tunnel, or' in last else 'too long' if 'too long' in last else
                   'apart in height' if 'apart in height' in last else 'ground too low for a mouth' if 'no bore' in last else
                   'no mouth near' if 'no mouth within' in last else 'other: ' + last)
            links[key] = why
    counts = {}
    for w in links.values():
        counts[w] = counts.get(w, 0) + 1
    print(name.split('/')[-1], 'sheet', sums[True], 'others', sums[False], '(asked, asphalt, some, broken);', len(links), 'broken links:', counts)
