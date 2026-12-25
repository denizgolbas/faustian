#!/usr/bin/env python3
"""A local deny.toml may not be looser than the root one.

    deny_policy.py ROOT_DENY.toml LOCAL_DENY.toml

Fails (exit 1) when the local `licenses.allow` has a licence the root list does not, or the local
file has a `licenses.exceptions` entry that plan/13 has not decided. Anything new needs an owner
decision in plan/13 first, then a line in EXCEPTIONS below.
"""
import re
import sys

# (crate, licence) pairs decided in plan/13-sahip-kararlari.md.
EXCEPTIONS = {
    ("target-lexicon", "Apache-2.0 WITH LLVM-exception"),  # 25 Dec: build-time only
    ("webpki-roots", "CDLA-Permissive-2.0"),  # 24 Dec: root certificate data
    ("webpki-root-certs", "CDLA-Permissive-2.0"),  # 24 Dec: root certificate data
    ("libfuzzer-sys", "NCSA"),  # 24 Dec: fuzz workspaces only
}


def strip_comment(line):
    out, quoted = [], False
    for ch in line:
        if ch == '"':
            quoted = not quoted
        if ch == "#" and not quoted:
            break
        out.append(ch)
    return "".join(out)


def parse(text):
    """The parts of a deny.toml this check needs, without tomllib (the runners differ in Python).

    Returns {"licenses": {"allow": [...], "exceptions": [{"crate": str, "allow": [...]}]}}.
    """
    allow, exceptions = [], []
    section, cur, in_allow = None, None, False
    for raw in text.splitlines():
        line = strip_comment(raw).strip()
        if not line:
            continue
        if line.startswith("["):
            section = line
            in_allow = False
            if line == "[[licenses.exceptions]]":
                cur = {"crate": None, "allow": []}
                exceptions.append(cur)
            continue
        if section == "[licenses]":
            if re.match(r"allow\s*=", line):
                in_allow = True
                line = line.split("=", 1)[1]
            if in_allow:
                allow += re.findall(r'"([^"]*)"', line)
                if "]" in line:
                    in_allow = False
        elif section == "[[licenses.exceptions]]" and cur is not None:
            if re.match(r"crate\s*=", line):
                cur["crate"] = re.findall(r'"([^"]*)"', line)[0]
            elif re.match(r"allow\s*=", line):
                cur["allow"] += re.findall(r'"([^"]*)"', line)
    return {"licenses": {"allow": allow, "exceptions": exceptions}}


def check(root, local):
    errors = []
    allowed = set(root.get("licenses", {}).get("allow", []))
    for lic in local.get("licenses", {}).get("allow", []):
        if lic not in allowed:
            errors.append(f"licence {lic!r} is in the local allow-list but not in the root deny.toml")
    for ex in local.get("licenses", {}).get("exceptions", []):
        for lic in ex.get("allow", []):
            if (ex.get("crate"), lic) not in EXCEPTIONS:
                errors.append(f"exception {ex.get('crate')!r} -> {lic!r} is not a plan/13 decision")
    return errors


def main(argv):
    with open(argv[1], encoding="utf-8") as f:
        root = parse(f.read())
    with open(argv[2], encoding="utf-8") as f:
        local = parse(f.read())
    if not root["licenses"]["allow"]:
        print(f"{argv[1]}: no licences.allow list found")
        return 1
    errors = check(root, local)
    for e in errors:
        print(f"{argv[2]}: {e}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
