#!/usr/bin/env python3
"""Draws the benchmark charts from docs/data/bench.csv (standard library only).

Columns: engine,players,round,seconds,boardhash,peak_mb
"""
import csv, math, pathlib

HERE = pathlib.Path(__file__).parent
COLORS = {'rust': '#2a78d6', 'bbp': '#eb6834'}
NAMES = {'rust': 'Ason-Chess-Engine (Rust)', 'bbp': 'bbpPairings (C++)'}
W, H, L, R, T, B = 720, 420, 70, 190, 56, 56
RACE = 1000  # players in the real-time race

# Plain CSS animation and hover: both work when the file is opened or embedded
# as an object; inside an <img> (GitHub) only the animation runs.
STYLE = """<style>
.line { stroke-dasharray: 1; animation: draw 1.8s ease-out both; }
.dot { opacity: 0; animation: show .3s forwards; }
.tip { opacity: 0; font-weight: 600; fill: #0b0b0b; paint-order: stroke; stroke: #fcfcfb; stroke-width: 4px; }
.dot:hover .tip { opacity: 1; }
@keyframes draw { from { stroke-dashoffset: 1; } to { stroke-dashoffset: 0; } }
@keyframes show { to { opacity: 1; } }
@media (prefers-reduced-motion: reduce) { .line { animation: none; } .dot { animation: none; opacity: 1; } }
</style>"""

rows = list(csv.DictReader(open(HERE.parent / 'data' / 'bench.csv')))


def chart(name, title, value, unit, ticks):
    series = {}
    for row in rows:
        series.setdefault(row['engine'], {}).setdefault(int(row['players']), []).append(float(row[value]))
    xs = sorted({n for s in series.values() for n in s})
    lo, hi = math.log10(ticks[0]), math.log10(ticks[-1])
    x = lambda n: L + (W - L - R) * (math.log2(n) - math.log2(xs[0])) / (math.log2(xs[-1]) - math.log2(xs[0]))
    y = lambda v: H - B - (H - T - B) * (math.log10(max(v, ticks[0])) - lo) / (hi - lo)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" font-family="system-ui,sans-serif" font-size="12">',
           STYLE,
           f'<rect width="{W}" height="{H}" fill="#fcfcfb"/>',
           f'<text x="{L}" y="24" font-size="15" font-weight="600" fill="#0b0b0b">{title}</text>',
           f'<text x="{L}" y="42" fill="#52514e">{unit}, log scale</text>']
    for tick in ticks:
        out.append(f'<line x1="{L}" x2="{W - R}" y1="{y(tick):.1f}" y2="{y(tick):.1f}" stroke="#e4e3df"/>')
        out.append(f'<text x="{L - 8}" y="{y(tick) + 4:.1f}" text-anchor="end" fill="#52514e">{tick:g}</text>')
    for n in xs:
        out.append(f'<text x="{x(n):.1f}" y="{H - B + 18}" text-anchor="middle" fill="#52514e">{n:,}</text>')
    out.append(f'<text x="{(L + W - R) / 2}" y="{H - 14}" text-anchor="middle" fill="#52514e">players</text>')
    ends = []
    for engine, data in series.items():
        points = [(x(n), y(max(v))) for n, v in sorted(data.items())]
        path = ' '.join(f'{a:.1f},{b:.1f}' for a, b in points)
        out.append(f'<polyline class="line" pathLength="1" points="{path}" fill="none" stroke="{COLORS[engine]}" stroke-width="2"/>')
        for i, ((a, b), (n, v)) in enumerate(zip(points, sorted(data.items()))):
            out.append(f'<g class="dot" style="animation-delay:{0.2 + 1.6 * i / max(len(points) - 1, 1):.2f}s">'
                       f'<circle cx="{a:.1f}" cy="{b:.1f}" r="4" fill="{COLORS[engine]}" stroke="#fcfcfb" stroke-width="2"/>'
                       f'<circle cx="{a:.1f}" cy="{b:.1f}" r="12" fill="transparent"/>'
                       f'<text class="tip" x="{a:.1f}" y="{b - 10:.1f}" text-anchor="middle">{max(v):.3g} {unit}</text>'
                       f'<title>{NAMES[engine]}, {n:,} players: {max(v):.3g} {unit}</title></g>')
        ends.append([points[-1][1], points[-1][0], engine, max(data[max(data)])])
    ends.sort()
    last = -100
    for py, px, engine, v in ends:
        ty = max(py, last + 30)
        last = ty
        out.append(f'<circle cx="{px + 14:.1f}" cy="{ty:.1f}" r="4" fill="{COLORS[engine]}"/>')
        out.append(f'<text x="{px + 24:.1f}" y="{ty + 1:.1f}" fill="#0b0b0b">{NAMES[engine]}</text>')
        out.append(f'<text x="{px + 24:.1f}" y="{ty + 15:.1f}" fill="#52514e">{v:.3g}</text>')
    (HERE / name).write_text('\n'.join(out + ['</svg>']))


chart('time.svg', 'Slowest round, by field size', 'seconds', 'seconds', [0.001, 0.01, 0.1, 1, 10, 100])
chart('memory.svg', 'Peak memory, by field size', 'peak_mb', 'MB', [1, 10, 100, 1000, 10000])


def race():
    """Both engines pair the same round; the bars fill in the measured time."""
    n = max(int(r['players']) for r in rows if int(r['players']) <= RACE)
    times = {e: max(float(r['seconds']) for r in rows if r['engine'] == e and int(r['players']) == n) for e in NAMES}
    slowest = max(times.values())
    cycle = slowest + 3
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} 190" font-family="system-ui,sans-serif" font-size="13">',
           f'<rect width="{W}" height="190" fill="#fcfcfb"/>',
           f'<text x="24" y="28" font-size="15" font-weight="600" fill="#0b0b0b">Pairing one round, {n:,} players, in real time</text>',
           f'<text x="24" y="46" fill="#52514e">slowest round of each engine on the same machine</text><style>']
    for engine, seconds in times.items():
        end = 100 * seconds / cycle
        out.append(f'#{engine} {{ animation: {engine} {cycle:.3f}s linear infinite; }} '
                   f'@keyframes {engine} {{ 0% {{ width: 0 }} {end:.2f}% {{ width: 520px }} 100% {{ width: 520px }} }}')
    out.append('</style>')
    for i, (engine, seconds) in enumerate(times.items()):
        y = 68 + i * 56
        out.append(f'<text x="24" y="{y + 12}" fill="#0b0b0b">{NAMES[engine]}: {seconds:.3g} s</text>')
        out.append(f'<rect x="24" y="{y + 20}" width="520" height="16" rx="4" fill="#eceae5"/>')
        out.append(f'<rect id="{engine}" x="24" y="{y + 20}" width="520" height="16" rx="4" fill="{COLORS[engine]}"/>')
    (HERE / 'race.svg').write_text('\n'.join(out + ['</svg>']))


race()
