import csv, sys
def pct(v, q):
    if not v: return 0
    s = sorted(v); return s[min(len(s) - 1, int(len(s) * q))]
for path in sys.argv[1:]:
    rows = list(csv.DictReader(open(path)))
    stages = []
    for r in rows:
        if r["stage"] not in stages: stages.append(r["stage"])
    print(f"== {path.split('/')[-1]}  rows={len(rows)} stages={stages}")
    for stage in stages:
        rs = [r for r in rows if r["stage"] == stage][5:]
        if len(rs) < 50: continue
        iv = [int(r["interval_us"]) for r in rs]
        span = (int(rs[-1]["at_us"]) - int(rs[0]["at_us"])) / 1e6
        fps = (len(rs) - 1) / span if span > 0 else 0
        med = pct(iv, 0.5)
        late = sum(1 for x in iv if x > 2778 * 1.5)
        v8 = sum(1 for x in iv if x > 8333)
        worst_half = 1e9
        t0 = int(rs[0]["at_us"]); n = 0; j = 0
        import bisect
        ats = [int(r["at_us"]) for r in rs]
        i = 0
        while ats[i] + 500000 <= ats[-1]:
            k = bisect.bisect_left(ats, ats[i] + 500000)
            worst_half = min(worst_half, (k - i) / 0.5)
            i += max(1, (k - i) // 8)
        print(f"  [{stage}] {len(rs)} frames {span:.1f}s  fps {fps:.1f}  worst 0.5s fps {worst_half:.0f}  interval p50 {med} p99 {pct(iv,.99)} p99.9 {pct(iv,.999)} max {max(iv)}  >4.17ms {late}  >8.33ms {v8}")
        for col in ["image_wait_us", "show_us", "wake_us", "update_us", "draw_us", "render_us", "quads"]:
            v = [int(r[col]) for r in rs]
            print(f"      {col:14s} p50 {pct(v,.5):6d} p99 {pct(v,.99):6d} p99.9 {pct(v,.999):6d} max {max(v):7d}")
