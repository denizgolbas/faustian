#!/usr/bin/env python3
"""A local deny.toml may not be looser than the root one: default deny, compared by meaning.

    deny_policy.py ROOT_DENY.toml LOCAL_DENY.toml

Both files are parsed with `tomllib` (Python 3.11+; the script stops if it is missing, it never
guesses), so quoting, spacing, inline tables and quoted keys cannot hide anything. Every key of the
local file must be one this script knows, and each is checked for what it can loosen:

- `licenses.allow` is a subset of the root's; each `licenses.exceptions` pair (crate, licence) is
  in the root file or in EXCEPTIONS (the plan/13 decisions);
- `licenses.clarify`, `graph.exclude`, `bans.skip`, `bans.skip-tree`, `advisories.ignore`,
  `sources.allow-registry`, `sources.allow-git`: every entry is also in the root file (the root has
  none of the first five, so a local file may not use them);
- `licenses.private.ignore`, `bans.allow-wildcard-paths`, `graph.all-features`: not loosened;
- `licenses.confidence-threshold`, `bans.multiple-versions`, `bans.wildcards`,
  `sources.unknown-*`, `advisories.yanked`: at least as strict as the root's;
- an unknown section or key is an error, not ignored.

Anything new needs an owner decision in plan/13 first, then a line in EXCEPTIONS below.
"""
import json
import sys

try:
    import tomllib
except ImportError:  # pragma: no cover
    sys.exit("deny_policy.py needs Python 3.11+ (tomllib); refusing to parse TOML by hand")

# (crate, licence) pairs decided in plan/13-sahip-kararlari.md.
EXCEPTIONS = {
    ("target-lexicon", "Apache-2.0 WITH LLVM-exception"),  # 25 Dec: build-time only
    ("webpki-roots", "CDLA-Permissive-2.0"),  # 24 Dec: root certificate data
    ("webpki-root-certs", "CDLA-Permissive-2.0"),  # 24 Dec: root certificate data
    ("libfuzzer-sys", "NCSA"),  # 24 Dec: fuzz workspaces only
}

# cargo-deny's own defaults, used when the root file does not set the key.
STRICT = {"allow": 0, "warn": 1, "deny": 2}
DEFAULTS = {
    ("bans", "multiple-versions"): "warn",
    ("bans", "wildcards"): "allow",
    ("sources", "unknown-registry"): "warn",
    ("sources", "unknown-git"): "warn",
    ("advisories", "yanked"): "warn",
}


def canon(entry):
    """A list entry as a comparable string (tables compare by content, `reason` is only a note)."""
    if isinstance(entry, dict):
        entry = {k: v for k, v in entry.items() if k != "reason"}
    return json.dumps(entry, sort_keys=True)


def subset_of_root(local, root, section, key, what, errors):
    allowed = {canon(e) for e in root.get(section, {}).get(key, [])}
    for e in local.get(section, {}).get(key, []):
        if canon(e) not in allowed:
            errors.append(f"{section}.{key}: {canon(e)} is not in the root deny.toml ({what})")


def check(root, local):
    errors = []

    def table(doc, name):
        v = doc.get(name, {})
        return v if isinstance(v, dict) else {}

    known = {
        "graph": {"all-features", "exclude"},
        "licenses": {"version", "confidence-threshold", "allow", "exceptions", "clarify", "private",
                     "unused-allowed-license", "deny"},
        "bans": {"multiple-versions", "wildcards", "allow-wildcard-paths", "skip", "skip-tree", "deny", "allow"},
        "sources": {"unknown-registry", "unknown-git", "allow-registry", "allow-git"},
        "advisories": {"version", "yanked", "ignore"},
    }
    for section, value in local.items():
        if section not in known or not isinstance(value, dict):
            errors.append(f"unknown section [{section}]")
            continue
        for key in value:
            if key not in known[section]:
                errors.append(f"unknown key {section}.{key}")

    lic, rlic = table(local, "licenses"), table(root, "licenses")
    for l in lic.get("allow", []):
        if l not in rlic.get("allow", []):
            errors.append(f"licenses.allow: {l!r} is not in the root allow-list")
    root_ex = {(e.get("crate"), l) for e in rlic.get("exceptions", []) for l in e.get("allow", [])}
    for e in lic.get("exceptions", []):
        extra = set(e) - {"crate", "allow"}
        if extra:
            errors.append(f"licenses.exceptions: unknown keys {sorted(extra)}")
        for l in e.get("allow", []):
            if (e.get("crate"), l) not in EXCEPTIONS | root_ex:
                errors.append(f"licenses.exceptions: {e.get('crate')!r} -> {l!r} is not a plan/13 decision")
    subset_of_root(local, root, "licenses", "clarify", "a clarification can relabel a crate's licence", errors)
    if "version" in lic and lic["version"] != rlic.get("version"):
        errors.append("licenses.version differs from the root")
    if lic.get("confidence-threshold", 1.0) < rlic.get("confidence-threshold", 0.8):
        errors.append("licenses.confidence-threshold is lower than the root's")
    priv, rpriv = table(lic, "private"), table(rlic, "private")
    for k, v in priv.items():
        if k != "ignore" or v != rpriv.get("ignore", False):
            errors.append(f"licenses.private.{k} differs from the root (own crates must be checked)")

    gr, rgr = table(local, "graph"), table(root, "graph")
    if "all-features" in gr and not gr["all-features"] and rgr.get("all-features"):
        errors.append("graph.all-features is false but the root checks all features")
    subset_of_root(local, root, "graph", "exclude", "an excluded crate is not checked", errors)

    bans, rbans = table(local, "bans"), table(root, "bans")
    for key in ("multiple-versions", "wildcards"):
        if key in bans and STRICT.get(bans[key], -1) < STRICT[rbans.get(key, DEFAULTS[("bans", key)])]:
            errors.append(f"bans.{key} = {bans[key]!r} is less strict than the root")
    if bans.get("allow-wildcard-paths") and not rbans.get("allow-wildcard-paths"):
        errors.append("bans.allow-wildcard-paths is looser than the root")
    for key in ("skip", "skip-tree"):
        subset_of_root(local, root, "bans", key, "a skipped crate is not checked", errors)

    src, rsrc = table(local, "sources"), table(root, "sources")
    for key in ("unknown-registry", "unknown-git"):
        if key in src and STRICT.get(src[key], -1) < STRICT[rsrc.get(key, DEFAULTS[("sources", key)])]:
            errors.append(f"sources.{key} = {src[key]!r} is less strict than the root")
    for key in ("allow-registry", "allow-git"):
        subset_of_root(local, root, "sources", key, "another source is another trust root", errors)

    adv, radv = table(local, "advisories"), table(root, "advisories")
    if "yanked" in adv and STRICT.get(adv["yanked"], -1) < STRICT[radv.get("yanked", DEFAULTS[("advisories", "yanked")])]:
        errors.append(f"advisories.yanked = {adv['yanked']!r} is less strict than the root")
    subset_of_root(local, root, "advisories", "ignore", "an ignored advisory is not reported", errors)
    return errors


def main(argv):
    with open(argv[1], "rb") as f:
        root = tomllib.load(f)
    with open(argv[2], "rb") as f:
        local = tomllib.load(f)
    if not root.get("licenses", {}).get("allow"):
        print(f"{argv[1]}: no licenses.allow list found")
        return 1
    errors = check(root, local)
    for e in errors:
        print(f"{argv[2]}: {e}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
