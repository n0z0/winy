"""Lists the libraries a release is built with, as CycloneDX JSON on stdout: sbom.py <version> <folder with the source>.
Read from the two Cargo.lock files, which fix every version and checksum. They also name libraries that only other systems or
the build itself need: a lock file does not tell those apart, and too many is the safe side here."""
import json
import pathlib
import sys
import tomllib
import uuid

version, root = sys.argv[1], pathlib.Path(sys.argv[2])
seen = {}
for lock in ("Cargo.lock", "plugins/rust-search/Cargo.lock"):
    for p in tomllib.loads((root / lock).read_text(encoding="utf-8"))["package"]:
        if "source" not in p:
            continue  # part of Winy
        purl = f"pkg:cargo/{p['name']}@{p['version']}"
        c = {"type": "library", "bom-ref": purl, "name": p["name"], "version": p["version"], "purl": purl}
        if "checksum" in p:
            c["hashes"] = [{"alg": "SHA-256", "content": p["checksum"]}]
        seen[purl] = c
# GitHub takes no list without a serial number. This one is the same for the same version and libraries
serial = uuid.uuid5(uuid.NAMESPACE_URL, "\n".join(["https://github.com/n0z0/winy", version, *sorted(seen)]))
json.dump({
    "bomFormat": "CycloneDX",
    "specVersion": "1.5",
    "serialNumber": f"urn:uuid:{serial}",
    "version": 1,
    "metadata": {"component": {"type": "application", "bom-ref": "winy", "name": "Winy", "version": version.lstrip("v")}},
    "components": [seen[k] for k in sorted(seen)],
}, sys.stdout, indent=1)
