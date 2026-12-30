#!/usr/bin/env python3
"""Packs the headphone corrections of AutoEq (MIT, github.com/jaakkopasanen/AutoEq) into assets/phones.bin.
Usage: phones.py CHECKOUT, where results/**/*ParametricEQ.txt lie. One entry per headphone, from the most careful measurement.
Entry: length and name; preamp in 1/100 dB; number of filters; each: kind (0 bell, 1 low, 2 high shelf), Hz, 1/100 dB, Q/100."""
import os, re, struct, sys, unicodedata
root, best = sys.argv[1] + '/results', {}
ORDER = ['oratory1990', 'crinacle/GRAS', 'Rtings', 'crinacle/711', 'crinacle', 'Headphone.com', 'Innerfidelity', 'Super Review']
def rank(p):
    for i, o in enumerate(ORDER):
        if p.startswith(o): return i
    return len(ORDER)
bad = 0
for d, _, fs in os.walk(root):
    for f in fs:
        if not f.endswith(' ParametricEQ.txt'): continue
        name = f[:-len(' ParametricEQ.txt')].strip(); t = open(os.path.join(d, f), encoding='utf-8').read()
        pre = re.search(r'Preamp:\s*(-?[\d.]+)', t); fl = re.findall(r'ON (PK|LSC?|HSC?) Fc ([\d.]+) Hz Gain (-?[\d.]+) dB Q ([\d.]+)', t)
        if not pre or not fl or len(fl) > 12: bad += 1; continue
        k = (rank(os.path.relpath(d, root)), os.path.relpath(d, root)); key = name.lower()
        if key not in best or k < best[key][0]: best[key] = (k, name, float(pre[1]), fl)
plain = lambda s: unicodedata.normalize('NFKD', s).encode('ascii', 'ignore').decode().lower()
out = bytearray(); big = 0
for _, name, pre, fl in sorted(best.values(), key=lambda e: (plain(e[1]), e[1])):
    n = name.encode(); assert len(n) < 256
    out += bytes([len(n)]) + n + struct.pack('<hB', round(pre * 100), len(fl))
    for k, f, g, q in fl: big = max(big, abs(float(g))); out += struct.pack('<BHhH', {'P': 0, 'L': 1, 'H': 2}[k[0]], round(float(f)), round(float(g) * 100), round(float(q) * 100))
open(os.path.join(os.path.dirname(__file__), '..', 'assets', 'phones.bin'), 'wb').write(out)
print(len(best), 'headphones,', len(out), 'bytes,', bad, 'left out, strongest', big, 'dB, longest name', max(len(e[1]) for e in best.values()))
