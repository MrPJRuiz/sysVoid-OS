#!/usr/bin/env python3
"""Fetch exact vendor firmware for offline parser qualification, never device execution."""
import argparse
import base64
import hashlib
import json
import urllib.request
from pathlib import Path

REVISION = "6a0152a5d1a9d7699e13ca7ed81df2caa1262a77"
ROOT = "https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/" + REVISION
ASSETS = {
    "rtl8126a-2.fw": (29248, "116cda08c1d4c323e2cf02a037d4070858e4a426"),
    "rtl8126a-3.fw": (13232, "561bd5e0d47001752e0c1519478c1c0ef5ec517f"),
}


def get(name, size, blob):
    with urllib.request.urlopen(ROOT + "/rtl_nic/" + name + "?format=TEXT", timeout=30) as response:
        encoded = response.read(128 * 1024 + 1)
    if len(encoded) > 128 * 1024:
        raise ValueError("oversize upstream response")
    data = base64.b64decode(b"".join(encoded.split()), validate=True)
    if len(data) != size:
        raise ValueError("firmware size mismatch")
    git_object = b"blob " + str(size).encode("ascii") + b"\0" + data
    if hashlib.sha1(git_object).hexdigest() != blob:
        raise ValueError("firmware blob mismatch")
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    args.directory.mkdir(parents=True, exist_ok=False)
    records = []
    for name, (size, blob) in ASSETS.items():
        data = get(name, size, blob)
        (args.directory / name).write_bytes(data)
        records.append({"name": name, "bytes": size, "git_blob": blob,
                        "sha256": hashlib.sha256(data).hexdigest()})
    (args.directory / "manifest.json").write_text(json.dumps({
        "revision": REVISION, "source": ROOT, "assets": records,
        "scope": "offline parser qualification only; no hardware execution",
    }, indent=2) + "\n")
    print("Fetched two exact upstream firmware blobs for validation")


if __name__ == "__main__":
    main()
