#!/usr/bin/env python3
"""Prints the numbers of the S3 runs as Markdown tables.

    summary.py <runs dir> [<origin dir>]

Reads <runs dir>/<run>/report.json (written by faustian-s3-chats) and, when given,
<origin dir>/origin-dns.json (written by origin-dns.ps1). Only prints: it never fails a job.
"""
import json
import os
import sys


def load(path):
    try:
        with open(path, encoding="utf-8-sig") as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def row(*cells):
    print("| " + " | ".join("" if c is None else str(c) for c in cells) + " |")


def table(head):
    row(*head)
    row(*["---"] * len(head))


def spread(s):
    if not s or not s.get("n"):
        return "-"
    return f"{s['p50']} / {s['p95']} / {s['max']} (n={s['n']})"


def checks(name, report):
    passed = sum(1 for c in report["checks"] if c["pass"])
    print(f"\n#### {name}: {passed}/{len(report['checks'])} checks, pass={report['pass']}, {report['ran_ms']} ms\n")
    for c in report["checks"]:
        if not c["pass"]:
            print(f"- FAIL {c['name']}: `{json.dumps(c['detail'], ensure_ascii=False)[:400]}`")


def render(d):
    table(["island", "hello ms", "page first paint ms", "chat drawn ms", "page draw ms", "nodes", "errors", "warnings"])
    for i in d["islands"]:
        t, r = i["times"], i["report"]
        notes = r.get("notes", [])
        errors = [n for n in notes if n["kind"] != "console.warn"]
        row(i["island"], t["hello_ms"], t["page_first_paint_ms"], t["chat_drawn_ms"], t["page_draw_ms"],
            r.get("nodes"), len(errors), len(notes) - len(errors))
    kinds = {}
    for i in d["islands"]:
        for n in i["report"].get("notes", []):
            key = (i["island"].split()[0], n["kind"], n["msg"][:90], n["src"][-60:])
            kinds[key] = kinds.get(key, 0) + 1
    for s in d.get("shell_states", []):
        for n in s.get("new_notes", []):
            key = ("shell: " + s["state"], n["kind"], n["msg"][:90], n["src"][-60:])
            kinds[key] = kinds.get(key, 0) + 1
    if kinds:
        print()
        table(["where", "kind", "message", "source", "count"])
        for (where, kind, msg, src), n in sorted(kinds.items()):
            row(where, kind, f"`{msg}`", f"`{src}`", n)
    states = d.get("shell_states", [])
    if states:
        bad = [s["state"] for s in states if s.get("new_notes")]
        print(f"\nshell states sent: {len(states)}; with notes: {len(bad)} ({', '.join(bad)})")


def stream(d):
    table(["chat", "updates sent / planned", "chars/s", "apply lag ms p50 / p95 / max", "page handler ms p50 / p95 / max",
           "frames", "frame period ms", "frame p95 ms", "frame max ms", "dropped"])
    for c in d["chats"]:
        f = c.get("frames") or {}
        row(c["chat"], f"{c['updates_sent']} / {c['updates_planned']}", c["chars_per_second"], spread(c["apply_lag_ms"]),
            spread(c["page_handler_ms"]), f.get("frames"), f.get("period_ms"), f.get("p95_ms"), f.get("max_ms"), f.get("dropped"))
    print(f"\nchats that kept up (p95 lag at most {d.get('kept_up_means_p95_lag_ms_at_most')} ms): "
          f"{d.get('chats_that_kept_up')} of {len(d['chats'])}; last answers {d.get('answers_after_ms')} ms after the last update")


def switch(d):
    table(["island", "first in process", "hello ms", "sys.ready ms", "page first paint ms", "chat drawn ms", "painted ms", "page draw ms"])
    for t in d["first_paint"]:
        row(t["island"], t["first_in_process"], t["hello_ms"], t["sys_ready_ms"], t["page_first_paint_ms"],
            t["chat_drawn_ms"], t["painted_ms"], t["page_draw_ms"])
    print()
    table(["frozen to live, cycle", "create call ms", "hello ms", "chat drawn ms", "painted ms", "input ms"])
    for t in d["frozen_to_live"]:
        row(t["cycle"], t["create_call_ms"], t["hello_ms"], t["chat_drawn_ms"], t["painted_ms"], t["input_ms"])
    print(f"\nfrozen to live, to input (ms) p50 / p95 / max: {spread(d['frozen_to_live_ms'])}; "
          f"hidden to shown (ms): {spread(d['hidden_to_shown_ms'])}; budget B2 {d['budget_b2_ms']} ms (R-mac)")


def scroll(d):
    s = d["scroll"]
    idle = d.get("idle_frames") or {}
    load = s.get("load_all") or {}
    print(f"items {d['items']}; full update {d['full_update_bytes']} bytes; chat drawn after {d['first_draw']['chat_drawn_ms']} ms "
          f"(page draw {d['first_draw']['page_draw_ms']} ms); going to the top drew {load.get('drawn')} items in {load.get('ms')} ms "
          f"({load.get('frames')} frames); document nodes after: {s.get('nodes')}; scroll height {s.get('scroll_height')} px; "
          f"speed {s.get('px_per_second')} px/s\n")
    table(["phase", "items drawn", "travelled px", "frames", "period ms", "p95 ms", "max ms", "dropped", "long frames",
           "over 1.5 x 16.7 ms", "over 1.5 x 8.3 ms"])
    for name, p in (("idle, 2 s", idle), ("last items drawn", s.get("tail") or {}), ("whole chat drawn", s.get("whole") or {})):
        row(name, p.get("drawn"), p.get("travelled_px"), p.get("frames"), p.get("period_ms"), p.get("p95_ms"), p.get("max_ms"),
            p.get("dropped"), p.get("long_frames"), p.get("over_16_7_ms"), p.get("over_8_3_ms"))


def memory(d):
    print(f"sharing: {d['sharing']}; {d.get('chat_items')} items per chat; settle {d['settle_ms']} ms; metric(s): "
          f"{', '.join(d['steps'][-1]['memory']['metrics'])}\n")
    table(["step", "total MB", "app MB", "engine MB", "web MB", "web processes", "browser MB", "GPU MB", "network MB", "helper MB", "processes"])
    for s in d["steps"]:
        m = s["memory"]
        row(s["step"], m["total_mb"], m["app_mb"], m["engine_mb"], m["web_mb"], m["web_processes"], m["browser_mb"],
            m["gpu_mb"], m["network_mb"], m["helper_mb"], m["processes"])
    print()
    table(["chat", "new web processes", "their MB", "total grew MB"])
    for c in d["per_chat"]:
        row(c["chat"], len(c["new_web_processes"]), c["their_mb"], c["total_grew_mb"])
    c5 = d.get("chats5")
    if c5:
        m, b = c5["steady"], c5["budget"]
        print(f"\nchats-5, steady after {c5['steady_ms']} ms: app {m['app_mb']} MB (budget {b['app_mb']}), "
              f"islands {m['engine_mb']} MB (budget {b['islands_mb']}), together {m['total_mb']} MB; "
              f"hub ({b['hub_mb']}) and faustian-mcp ({b['mcp_mb']}) are budget only, not measured; B14 {b['b14_total_mb']} MB")


def origin(d):
    passes = [p for p in ("strict", "open", "planted", "pages") if d.get(p)]
    table(["pass", "island names looked up", "os control seen", "engine control seen", "planted name seen", "capture", "app"])
    for name in passes:
        m = d[name]
        row(name, ", ".join(m.get("island_names_looked_up") or []) or "none", m["os_control_seen"], m["engine_control_seen"],
            m.get("planted_seen"), f"pktmon started {m['pktmon_started']}, pcapng {m.get('pcap_bytes')} bytes",
            f"exit {m['exit']}, checks pass={m.get('report_pass')}")
    print()
    table(["pass", "island", "origin", "page works", "hello ms", "own WebSocket", "planted fetch", "CSP reports"])
    for name in passes:
        for c in d[name].get("islands") or []:
            ws, planted = c.get("own_socket"), c.get("planted")
            row(name, c["kind"], c["origin"], c["works"], c["hello_ms"], f"{ws['outcome']} ({ws['ms']} ms)" if ws else "-",
                f"{planted['outcome']} ({planted['ms']} ms)" if planted else "-", "; ".join(c.get("csp") or []))
    print()
    table(["pass", "first chat island tried", "kept", "kept for Domain=localhost", "shell island found", "second chat island found"])
    for name in passes:
        k = d[name].get("cookies")
        if k:
            row(name, "; ".join(k.get("first_chat_island_tried") or []), k.get("first_chat_island_kept"),
                k.get("kept_for_parent_domain_localhost"), repr(k.get("shell_island_found")), repr(k.get("second_chat_island_found")))
    print(f"\nplanted name: `{d.get('planted_name')}`; problems: {d.get('problems')}")


def origin_run(d):
    table(["island", "origin", "works", "hello ms", "cookies found before setting", "cookies kept"])
    for c in d["islands"]:
        page = c.get("page") or {}
        row(c["kind"], c["expected_origin"], c["works"], c["hello_ms"], repr(page.get("cookies_before")), repr(page.get("cookies_after")))


PRINTERS = {"render": render, "stream": stream, "switch": switch, "scroll": scroll, "memory": memory, "origin": origin_run}


def main():
    runs = sys.argv[1]
    for name in sorted(os.listdir(runs)) if os.path.isdir(runs) else []:
        report = load(os.path.join(runs, name, "report.json"))
        if not report:
            if os.path.isdir(os.path.join(runs, name)):
                print(f"\n#### {name}: no report")
            continue
        checks(name, report)
        printer = PRINTERS.get(report["scenario"])
        if printer and report.get("data"):
            try:
                printer(report["data"])
            except (KeyError, TypeError, IndexError) as e:
                print(f"(could not print {name}: {e!r})")
    if len(sys.argv) > 2:
        dns = load(os.path.join(sys.argv[2], "origin-dns.json"))
        print("\n#### origin experiment (DNS)\n")
        if dns:
            origin(dns)
        else:
            print("no origin-dns.json")


if __name__ == "__main__":
    main()
