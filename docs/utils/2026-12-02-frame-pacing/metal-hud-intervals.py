import re, sys
for path in sys.argv[1:]:
    pairs = []; batches = []
    for line in open(path, errors="replace"):
        m = re.search(r"metal-HUD: (.*)$", line)
        if not m: continue
        f = [x for x in m.group(1).strip().split(",") if x != ""]
        vals = [float(x) for x in f[3:]]
        b = [(vals[i], vals[i + 1]) for i in range(0, len(vals) - 1, 2)]
        pairs += b; batches.append(b)
    if not pairs:
        print("==", path.split("/")[-1], "no HUD lines"); continue
    iv = [p[0] for p in pairs]; gpu = sorted(p[1] for p in pairs)
    n = len(iv)
    def share(lo, hi): return sum(1 for x in iv if lo <= x < hi) * 100.0 / n
    quant = sum(1 for x in iv if abs(x / 8.3333 - round(x / 8.3333)) < 0.04 and x > 7) * 100.0 / n
    print(f"== {path.split('/')[-1]}  frames {n}  shown/s {1000 * n / sum(iv):.1f}  mean {sum(iv) / n:.2f}ms")
    print(f"   interval <7ms {share(0, 7):.1f}%  7-10ms {share(7, 10):.1f}%  10-15ms {share(10, 15):.1f}%  15-20ms {share(15, 20):.1f}%  >=20ms {share(20, 1e9):.1f}%   on the 8.33ms grid {quant:.1f}%   max {max(iv):.1f}ms")
    print(f"   gpu ms p50 {gpu[n // 2]:.2f} p99 {gpu[int(n * .99)]:.2f} max {gpu[-1]:.2f}")
    modes = []
    for b in batches:
        g = sum(1 for x, _ in b if abs(x / 8.3333 - round(x / 8.3333)) < 0.04 and x > 7) / max(1, len(b))
        modes.append("C" if g > 0.8 else ("D" if g < 0.2 else "m"))
    print("   batches (C on refresh grid, D off grid, m mixed):", "".join(modes))
