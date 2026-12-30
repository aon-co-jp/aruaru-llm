import io
import os
import pathlib
import tarfile
import tempfile
import types
import unittest

import update


class UpdateTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        os.environ["ARUARU_HOME"] = self.dir.name

    def tearDown(self):
        self.dir.cleanup()
        del os.environ["ARUARU_HOME"]

    def release(self, tag):
        name = update.asset_name()
        return {"tag_name": tag, "assets": [{"name": name, "size": 1, "browser_download_url": "u", "digest": "d"}]}

    def fake_fetch(self, url, path, digest):
        with tarfile.open(path, "w:gz") as t:
            info = tarfile.TarInfo("aruaru-llm")
            t.addfile(info, io.BytesIO(b""))

    @unittest.skipUnless(os.name == "posix", "tar package")
    def test_switch_only_when_the_new_version_starts(self):
        self.assertIn("available", update.update_app(self.release("v1.0.0"), False))
        self.assertIsNone(update.current("app"))
        update.update_app(self.release("v1.0.0"), True, self.fake_fetch, lambda _: True)
        self.assertIn("kept", update.update_app(self.release("v1.1.0"), True, self.fake_fetch, lambda _: False))
        self.assertEqual(update.current("app").name, "v1.0.0")
        update.update_app(self.release("v1.2.0"), True, self.fake_fetch, lambda _: True)
        update.rollback("app")
        self.assertEqual(update.current("app").name, "v1.0.0")

    def test_download_requires_our_address_and_a_checksum(self):
        path = pathlib.Path(self.dir.name, "x")
        with self.assertRaises(ValueError):
            update.download("https://example.com/a", path, "sha256:00")
        with self.assertRaises(ValueError):
            update.download(f"https://github.com/{update.REPO}/releases/download/v1/a", path, None)

    def test_failed_library_install_keeps_current(self):
        pins = [({"name": "tokenizers", "import": "tokenizers"}, "1.0")]
        failed = lambda _: types.SimpleNamespace(returncode=1)
        self.assertIn("kept", update.update_libs(pins, True, failed))
        self.assertIsNone(update.current("libs"))

    def test_hardware_is_read_from_proc_and_dev(self):
        root = pathlib.Path(self.dir.name, "root")
        (root / "proc").mkdir(parents=True)
        (root / "dev" / "accel").mkdir(parents=True)
        (root / "proc" / "cpuinfo").write_text("flags\t: fpu avx2 fma\n")
        (root / "dev" / "accel" / "accel0").write_text("")
        found = update.hardware(root, lambda tool: "/x" if tool == "nvidia-smi" else None)
        self.assertEqual(found, {"cpu": ["avx2", "fma"], "gpu": ["nvidia"], "npu": ["accel0"]})


import hardware


class HardwareTest(unittest.TestCase):
    def test_flags_and_package_choice(self):
        self.assertEqual(hardware.cpu_features("flags\t\t: fpu avx2 fma xyz"), ["avx2", "fma"])
        hw = {"os": "Linux", "gpu": [{"vendor": "nvidia"}], "npu": []}
        self.assertEqual(hardware.onnxruntime_package(hw), "onnxruntime-gpu")
        self.assertEqual(hardware.onnxruntime_package({"os": "Linux", "gpu": [], "npu": ["intel_vpu"]}), "onnxruntime-openvino")
        self.assertEqual(hardware.onnxruntime_package({"os": "Linux", "gpu": [], "npu": []}), "onnxruntime")


if __name__ == "__main__":
    unittest.main()
