from __future__ import annotations

import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path


CI_SCRIPTS = Path(__file__).resolve().parents[1] / "ci"
sys.path.insert(0, str(CI_SCRIPTS))

import check_release_assets  # noqa: E402


class CheckReleaseAssetsTests(unittest.TestCase):
    def test_ci_asset_set_contains_only_windows_packages(self) -> None:
        catalog = check_release_assets.artifact_catalog
        package_native = check_release_assets.package_native
        self.assertEqual(
            {target for target, _ in catalog.packages("main-snapshot")},
            set(package_native.CI_TARGETS),
        )
        self.assertEqual(
            {target for target, _ in catalog.packages("2.1.3")},
            set(package_native.TARGETS),
        )
        self.assertEqual(
            check_release_assets.expected_artifacts("main-snapshot"),
            {
                "NyaTerm_main-snapshot_windows_x64_portable.zip",
                "NyaTerm_main-snapshot_windows_x64-setup.exe",
                "NyaTerm_main-snapshot_windows_arm64_portable.zip",
                "NyaTerm_main-snapshot_windows_arm64-setup.exe",
            },
        )

    def test_snapshot_label_accepts_exact_set_and_rejects_drift(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            for name in check_release_assets.expected_artifacts("main-snapshot"):
                (directory / name).touch()
            args = [
                "--dist",
                str(directory),
                "--version",
                "2.0.0",
                "--artifact-version",
                "main-snapshot",
            ]
            self.assertEqual(check_release_assets.main(args), 0)

            (directory / "unexpected.zip").touch()
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(check_release_assets.main(args), 1)
            (directory / "unexpected.zip").unlink()

            next(directory.iterdir()).unlink()
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(check_release_assets.main(args), 1)


if __name__ == "__main__":
    unittest.main()
