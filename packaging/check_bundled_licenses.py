"""Fails if a wheel bundles a library that THIRD_PARTY_LICENSES doesn't name."""

import re
import sys
import zipfile
from pathlib import Path

NOTICES = Path(__file__).with_name("THIRD_PARTY_LICENSES")
# auditwheel renames `libxcb.so.1` to `libxcb-<8 hex digits>.so.1`.
HASH = re.compile(r"-[0-9a-f]{8}(?=\.so)")


def unlisted_libraries(wheel, notices):
    """Returns the bundled libraries of `wheel` that no `Bundles:` line in `notices` names."""
    listed = {
        name.strip()
        for line in notices.splitlines()
        if line.startswith("Bundles:")
        for name in line.removeprefix("Bundles:").split(",")
    }
    with zipfile.ZipFile(wheel) as archive:
        bundled = {
            HASH.sub("", member.rsplit("/", 1)[-1])
            for member in archive.namelist()
            if ".libs/" in member
        }
    return sorted(bundled - listed)


def main():
    """Checks the wheel named on the command line, and exits with an error if it fails."""
    missing = unlisted_libraries(sys.argv[1], NOTICES.read_text(encoding="utf-8"))
    if missing:
        sys.exit(f"Add the license of these libraries to {NOTICES.name}: {', '.join(missing)}")


if __name__ == "__main__":
    main()
