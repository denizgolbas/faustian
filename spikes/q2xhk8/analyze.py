#!/usr/bin/env python3
"""S17: turn probe results into the tables used in RAPOR.md.

    analyze.py <results-dir>

<results-dir>/<node>/results.jsonl  one dial report per line
<results-dir>/<node>/listen.log     the node's listener stderr ("net: {...}")
Prints Markdown on stdout and writes <results-dir>/summary.json.
"""

import json
import sys
from pathlib import Path


def load(root: Path):
    dials, nets = [], {}
    for d in sorted(p for p in root.iterdir() if p.is_dir()):
        res = d / "results.jsonl"
        if res.exists():
            for line in res.read_text().splitlines():
                line = line.strip()
                if line.startswith("{"):
                    try:
                        dials.append(json.loads(line))
                    except json.JSONDecodeError:
                        pass
        for name in ("listen.log", "container.log"):
            log = d / name
            if log.exists():
                for line in log.read_text(errors="replace").splitlines():
                    if line.startswith("net: ") and d.name not in nets:
                        try:
                            nets[d.name] = json.loads(line[5:])
                        except json.JSONDecodeError:
                            pass
    return dials, nets


def f(x, nd=0):
    if x is None:
        return "–"
    return f"{x:.{nd}f}"


def pair_key(a, b):
    return " ↔ ".join(sorted((a, b)))


def nat_label(n):
    if not n:
        return "?"
    if not n.get("udp_v4") and not n.get("udp_v6"):
        return "UDP yok"
    mv = n.get("mapping_varies_v4")
    if mv is True:
        return "zor NAT (hedefe göre değişen eşleme)"
    if mv is False:
        return "kolay NAT (sabit eşleme)"
    return "eşleme bilinmiyor"


def main():
    root = Path(sys.argv[1])
    dials, nets = load(root)
    out = []
    p = out.append

    p("### Düğümler\n")
    p("| Düğüm | UDP v4 | UDP v6 | NAT | Tercih edilen röle |")
    p("|---|---|---|---|---|")
    for node in sorted(nets):
        n = nets[node] or {}
        relay = (n.get("preferred_relay") or "–").replace("https://", "").rstrip("./")
        p(f"| {node} | {n.get('udp_v4')} | {n.get('udp_v6')} | {nat_label(n)} | {relay} |")

    all_mesh = [d for d in dials if d.get("kind") == "mesh"]
    # A dial whose peer never published an address means the peer process was
    # not running yet (harness timing), not that iroh failed. Count apart.
    absent = [
        d for d in all_mesh
        if "No addressing information" in ((d.get("report") or {}).get("error") or "")
    ]
    mesh = [d for d in all_mesh if d not in absent]
    p("\n### Örgü aramaları (her yön ayrı)\n")
    p("| Kimden → kime | Bağlanma ms | İlk yol | Doğrudana geçiş ms | Doğrudan payı | En uzun boşluk ms | RTT p50 doğrudan / röle ms | Hata |")
    p("|---|---|---|---|---|---|---|---|")
    pairs = {}
    for d in sorted(mesh, key=lambda d: (d["from"], d["to"])):
        r = d.get("report") or {}
        s = r.get("summary") or {}
        ok = r.get("connect_ms") is not None and s
        direct = s.get("time_to_direct_ms") is not None if s else False
        k = pair_key(d["from"], d["to"])
        e = pairs.setdefault(k, {"dials": 0, "ok": 0, "direct": 0, "ttd": []})
        e["dials"] += 1
        e["ok"] += 1 if ok else 0
        e["direct"] += 1 if direct else 0
        if direct:
            e["ttd"].append(s["time_to_direct_ms"])
        rd = (s.get("rtt_direct") or {}).get("p50") if s else None
        rr = (s.get("rtt_relay") or {}).get("p50") if s else None
        err = (r.get("error") or "").replace("|", "/")[:60]
        p(
            f"| {d['from']} → {d['to']} | {f(r.get('connect_ms'))} | {s.get('first_path', '–') if s else '–'} "
            f"| {f(s.get('time_to_direct_ms')) if s else '–'} | {f(s.get('direct_share'), 2) if s else '–'} "
            f"| {f(s.get('max_gap_ms')) if s else '–'} | {f(rd, 1)} / {f(rr, 1)} | {err} |"
        )

    p("\n### Çiftler (iki yön birlikte)\n")
    p("| Çift | Arama | Bağlandı | Doğrudan | Doğrudana geçiş ms (en kısa) |")
    p("|---|---|---|---|---|")
    n_pairs = n_conn = n_direct = 0
    for k in sorted(pairs):
        e = pairs[k]
        n_pairs += 1
        n_conn += 1 if e["ok"] else 0
        n_direct += 1 if e["direct"] else 0
        p(f"| {k} | {e['dials']} | {e['ok']} | {e['direct']} | {f(min(e['ttd'])) if e['ttd'] else '–'} |")

    ttd_all = sorted(
        (d["report"]["summary"]["time_to_direct_ms"])
        for d in mesh
        if (d.get("report") or {}).get("summary")
        and d["report"]["summary"].get("time_to_direct_ms") is not None
    )
    connect_all = sorted(
        d["report"]["connect_ms"] for d in mesh if (d.get("report") or {}).get("connect_ms") is not None
    )

    def pct(v, q):
        if not v:
            return None
        i = q * (len(v) - 1)
        lo, hi = int(i), min(int(i) + 1, len(v) - 1)
        return v[lo] + (v[hi] - v[lo]) * (i - lo)

    n_dials = len(mesh)
    n_dials_direct = sum(
        1
        for d in mesh
        if (d.get("report") or {}).get("summary")
        and d["report"]["summary"].get("time_to_direct_ms") is not None
    )
    p("\n### Özet\n")
    p(f"- Çift: {n_pairs}; bağlanan çift: {n_conn}; doğrudan yol bulunan çift: {n_direct} "
      f"(**%{100 * n_direct / max(n_pairs, 1):.0f}**)")
    p(f"- Yönlü arama: {n_dials}; doğrudana geçen: {n_dials_direct} (%{100 * n_dials_direct / max(n_dials, 1):.0f})")
    p(f"- Eş henüz çalışmadığı için sayılmayan arama: {len(absent)}")
    p(f"- Bağlanma süresi p50 / p95: {f(pct(connect_all, .5))} / {f(pct(connect_all, .95))} ms")
    p(f"- Doğrudana geçiş p50 / p95: {f(pct(ttd_all, .5))} / {f(pct(ttd_all, .95))} ms")

    other = [d for d in dials if d.get("kind") != "mesh"]
    if other:
        p("\n### Geçiş ve röle denemeleri\n")
        p("| Tür | Kimden → kime | Kancalar (ms) | Yol değişimleri (ms → yol) | 30 ms üstü boşluklar (ms @ ms) | En uzun boşluk ms | Gönderilen / dönen | RTT p50 doğrudan / röle |")
        p("|---|---|---|---|---|---|---|---|")
        for d in other:
            r = d.get("report") or {}
            s = r.get("summary") or {}
            hooks = ", ".join(f"{h['t_ms']:.0f}{'' if h['ok'] else '!'}" for h in r.get("hooks", []))
            sw = ", ".join(f"{x['t_ms']:.0f}→{x['to']}" for x in s.get("switches", []))
            gaps = ", ".join(f"{g['gap_ms']:.0f}@{g['t_ms']:.0f}" for g in s.get("gaps", []))
            rd = (s.get("rtt_direct") or {}).get("p50")
            rr = (s.get("rtt_relay") or {}).get("p50")
            err = r.get("error")
            p(
                f"| {d['kind']} | {d['from']} → {d['to']} | {hooks or '–'} | {sw or '–'} | {gaps or '–'} "
                f"| {f(s.get('max_gap_ms'))} | {s.get('sent', '–')} / {s.get('received', '–')} "
                f"| {f(rd, 1)} / {f(rr, 1)}{' · hata: ' + err if err else ''} |"
            )

    summary = {
        "pairs": n_pairs,
        "pairs_connected": n_conn,
        "pairs_direct": n_direct,
        "dials": n_dials,
        "dials_direct": n_dials_direct,
        "dials_peer_absent": len(absent),
        "connect_ms_p50": pct(connect_all, 0.5),
        "connect_ms_p95": pct(connect_all, 0.95),
        "time_to_direct_ms_p50": pct(ttd_all, 0.5),
        "time_to_direct_ms_p95": pct(ttd_all, 0.95),
        "nodes": nets,
    }
    (root / "summary.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False))
    print("\n".join(out))


if __name__ == "__main__":
    main()
