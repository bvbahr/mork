"""Adds up the seeds' check outputs: sum.py <folder> <seeds>."""
import re, sys

folder, seeds = sys.argv[1], [int(s) for s in sys.argv[2].split(',')]
texts = {s: open(f'{folder}/{s}.txt').read() for s in seeds}
print('incomplete:', [s for s, t in texts.items() if 'complete' not in t.split()[-1:]])


def col(name, pattern, fold=sum):
    rows = {s: [tuple(map(float, g if isinstance(g, tuple) else (g,))) for g in re.findall(pattern, t, re.M)] for s, t in texts.items()}
    none = [s for s, r in rows.items() if not r]
    flat = [r for rs in rows.values() for r in rs]
    worst = ''
    if fold is not sum:
        worst = {s: r[0] for s, r in rows.items() if r}
    out = [round(fold(c), 3) for c in zip(*flat)] if flat else 'nothing'
    print(f'{name}: {out}', worst, f'missing {none}' if none else '')


N = r'(-?[\d.]+(?:e\d+)?)'
col('1 other roads of, nodes of, border nodes of', rf'^1 agreement: roads other {N} of {N}, nodes other {N} of {N}, border nodes other {N} of {N}')
col('2 off the net, places after refusals', rf'^2 joined after refusals: \d+ nets, off the largest {N}', max)
col('2 before', rf'^2 joined: \d+ nets, off the largest {N}', max)
col('3 overlap', rf'^3 corridors: {N} pairs')
col('3 longest link', rf'longest link {N} m', max)
col('3 narrowest angle', rf'narrowest angle {N}', min)
col('4 slope', rf'^4 slope: {N} of')
col('ride worst, faster worst', rf'^5 ride: .* worst {N} g; .* {N}$', max)
col('tightest bend', rf'^  tightest bend {N} m', min)
col('corner median p90 worst places', rf'^  a main road.* median {N}, p90 {N}, worst {N} deg, over {N}', max)
col('corner p90 least', rf'^  a main road.* median {N}, p90 {N}, worst', min)
col('11 over, of, roads', rf'^11 grade: {N} of {N} facets of {N}')
col('11 worst by', rf'the worst by {N} %; \d+ over what', max)
col('11 over 1.06', rf'the worst by .*; {N} over what')
col('12 across', rf'^12 cross-fall: {N} of {N}')
col('12 worst', rf'^12 .* over 6 %, the worst {N} %', max)
col('12 shared bad', rf'share: (\d+), bad {N}')
col('26 in bore, across mouth, bent', rf'^26 floor facets: {N} with a corner in a tunnel, {N} of them across a mouth.* {N} not straight')
col('13 too deep of, deep', rf'^13 earthworks: {N} of {N} tread nodes .*2.7 m, {N} over its cut')
col('13 deepest cut, fill, far from mouth', rf'the deepest {N} m, the highest fill {N} m; over 18.7 m at most {N} m', max)
col('14 cut, shared, apart', rf'^14 treads: {N} nodes .*; {N} nodes on two.*ground, {N} over')
col('18 on treads', rf'^18 on treads {N} facets over 50 deg; within 24 m of a tread {N} of {N} over 50 deg, {N} without')
col('15', rf'^15 cut-off: roads {N} of {N} nodes.*places {N} of {N}')
col('16', rf'^16 \S+(?: borders)?: {N} of {N} nodes')
col('17 pairs, no way, asphalt, some, broken', rf'^17 town pairs: {N} asked for, {N} with no way in the window, {N} asphalt all along, {N} some road all along, {N} broken')
col('17 drive', rf'^17 the same pairs one can drive between by some road: {N} of {N}')
col('17 detour', rf'the way {N} times', max)
col('17 detour least', rf'the way {N} times', min)
for k in ('towns', 'villages', 'farms'):
    col(f'18 {k} shut of, ways', rf'^18 {k}: {N} of {N} shut.* in, {N} of {N} ways shut; {N} of {N} pad facets')
    col(f'18 {k} cut median p90 most', rf'^18 {k}: .*fill median {N} p90 {N} most {N} m', max)
col('steep walks', r'^18 (?:farmland|wooded hills|gullies|crags|mountains): facets .* stopped (\d+) of (\d+)')
col('31 lone, on a km2 least', rf'^31 seed \d+: {N} lone buildings, {N} on', min)
col('31 most', rf'^31 seed \d+: {N} lone buildings, {N} on', max)
col('32 door, 33 on a road', rf'^32 .* by {N} m at most; 33 .* mouth {N}', max)
col('30b link, reserve', rf'^30b .* at least {N} m to another link.*wanted\), {N} m to a place', min)
col('30b tunnel', rf'\(15\), (\d+\.\d) m to another road', min)
col('30b other when asked again', rf'asked again {N} of {N}')
col('30b shared, close mouths', rf'met in it: {N} tunnels and links.*apart, {N} tunnels')
col('30b tightest bend', rf'the tightest bend {N} m', min)
col('29 tunnels, roads, km', rf'^29 tunnels {N} in {N} roads, {N} km')
col('29 least', rf'least {N} most {N} m; ', min)
col('29 most, on a road', rf'most {N} m; \d+ under 30 m; on one road at most {N} of them, {N} m', max)
col('29 under 30 m', rf'most \S+ m; {N} under 30 m')
col('30 nearest place, in underground', rf'^30 seed \d+: .* within {N} m of', min)
col('30 in underground', rf"underground {N}, the least")
col('25 tunnels, m, shut of, by mouth', rf'^25 seed \d+: {N} tunnels, {N} m; {N} of {N} points in the way, {N} of')
col('26 samples across, of, steep', rf'^26 floor: over 6 % across {N} of {N}, .*too steep along {N}')
col('27 thin of', rf'^27 cover: under 4 m {N} of {N}')
col('27 least', rf'^27 .* the least {N} m', min)
col('24 broken', rf'^24 .* {N} main roads {N} asphalt all along, {N} some road, {N} broken')
