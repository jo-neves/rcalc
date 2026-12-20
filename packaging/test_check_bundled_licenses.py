import tempfile
import unittest
import zipfile
from pathlib import Path

from check_bundled_licenses import unlisted_libraries


class UnlistedLibraries(unittest.TestCase):
    def wheel(self, *members):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        path = Path(directory.name) / "a.whl"
        with zipfile.ZipFile(path, "w") as archive:
            for member in members:
                archive.writestr(member, "")
        return path

    def test_reports_bundled_libraries_missing_from_the_notices(self):
        wheel = self.wheel(
            "rcalc_gui.libs/libxcb-aabc4890.so.1",
            "rcalc_gui.libs/libxkbcommon-x11-18144e84.so.0",
            "rcalc_gui.scripts/rcalc",
        )
        notices = "== libxcb ==\nBundles: libxcb.so.1\n"
        self.assertEqual(unlisted_libraries(wheel, notices), ["libxkbcommon-x11.so.0"])

    def test_accepts_a_wheel_whose_libraries_are_all_listed(self):
        wheel = self.wheel("rcalc_gui.libs/libxcb-aabc4890.so.1")
        self.assertEqual(unlisted_libraries(wheel, "Bundles: libxcb.so.1\n"), [])


if __name__ == "__main__":
    unittest.main()
