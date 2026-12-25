"""Check the update schemas against the samples the crate writes, and against broken copies.

    cargo run -p faustian-update --example schema-samples -- OUT
    python3 crates/faustian-update/tests/schema_check.py schema OUT

Needs the `jsonschema` package (MIT). CI installs a pinned version in a venv.
"""

import copy
import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator

schema_dir, out = Path(sys.argv[1]), Path(sys.argv[2])


def validator(name):
    s = json.loads((schema_dir / name).read_text())
    Draft202012Validator.check_schema(s)
    return Draft202012Validator(s)


feed_v = validator("update-feed.v1.json")
keys_v = validator("update-keys.v1.json")
line_v = validator("update-progress.v1.json")

failures = []


def ok(v, doc, what):
    errs = list(v.iter_errors(doc))
    if errs:
        failures.append(f"{what}: should pass: {errs[0].message}")


def bad(v, doc, what):
    if v.is_valid(doc):
        failures.append(f"{what}: should fail")


feed = json.loads((out / "feed.json").read_text())
keys = json.loads((out / "keys.json").read_text())
ok(feed_v, feed, "feed sample")
ok(keys_v, keys, "keys sample")
lines = [json.loads(l) for l in (out / "progress.jsonl").read_text().splitlines() if l]
assert len(lines) >= 10, len(lines)
for i, l in enumerate(lines):
    ok(line_v, l, f"line {i} ({l['type']})")


def mutate(doc, f):
    d = copy.deepcopy(doc)
    f(d)
    return d


art = lambda d: d["releases"][0]["targets"]["darwin-arm64"]
for what, f in [
    ("no sig", lambda d: d.pop("sig")),
    ("v 2", lambda d: d.update(v=2)),
    ("channel beta", lambda d: d.update(channel="beta")),
    ("generated with offset", lambda d: d.update(generated="2027-02-01T12:00:00+01:00")),
    ("rollout 2", lambda d: d["releases"][0].update(rollout=2)),
    ("unknown target", lambda d: d["releases"][0]["targets"].update({"darwin-ppc": art(d)})),
    ("http url", lambda d: art(d).update(url="http://example.invalid/x.zip")),
    ("uppercase sha", lambda d: art(d).update(sha256="A" * 64)),
    ("size 0", lambda d: art(d).update(size=0)),
    ("delta without sha", lambda d: art(d)["deltas"][0].pop("sha256")),
    ("files without sha", lambda d: art(d)["files"].pop("sha256")),
    ("unknown kind", lambda d: art(d).update(kind="dmg")),
    ("bad version", lambda d: d["releases"][0].update(version="3.0")),
    ("extra member", lambda d: d.update(extra=1)),
    ("21 releases", lambda d: d.update(releases=d["releases"] * 11)),
    ("no seq", lambda d: d.pop("seq")),
    ("seq 0", lambda d: d.update(seq=0)),
    ("no expires", lambda d: d.pop("expires")),
    ("expires as a date", lambda d: d.update(expires="2027-03-03")),
]:
    bad(feed_v, mutate(feed, f), f"feed {what}")

for what, f in [
    ("no sig", lambda d: d.pop("sig")),
    ("serial 0", lambda d: d.update(serial=0)),
    ("bad notAfter", lambda d: d["keys"][0].update(notAfter="2028-6-30")),
    ("short key", lambda d: d["keys"][0].update(ed25519="AAAA")),
    ("no expires", lambda d: d.pop("expires")),
    ("expires as a date", lambda d: d.update(expires="2028-01-01")),
    ("no channels", lambda d: d["keys"][0].pop("channels")),
    ("no channel", lambda d: d["keys"][0].update(channels=[])),
    ("stable and preview", lambda d: d["keys"][0].update(channels=["stable", "preview"])),
    ("preview twice", lambda d: d["keys"][0].update(channels=["preview", "preview"])),
    ("unknown channel", lambda d: d["keys"][0].update(channels=["beta"])),
]:
    bad(keys_v, mutate(keys, f), f"keys {what}")

for what, l in [
    ("progress without total", {k: v for k, v in lines[2].items() if k != "total"}),
    ("error with ok true", dict(lines[-1], ok=True)),
    ("unknown type", dict(lines[2], type="update.other")),
    ("unknown phase", dict(lines[2], phase="sleeping")),
]:
    bad(line_v, l, f"line {what}")

if failures:
    print("\n".join(failures))
    sys.exit(1)
print(f"schema check: feed, keys and {len(lines)} lines pass; every broken copy fails")
