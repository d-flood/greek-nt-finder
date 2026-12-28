import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from greek_nt_finder import Locator, find_references

JOHN = "Ἐν ἀρχῇ ἦν ὁ λόγος,\nκαὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος."
MATTHEW = "Βίβλος γενέσεως Ἰησοῦ χριστοῦ, υἱοῦ Δαυίδ, υἱοῦ Ἀβραάμ."


def cli(*args, text=""):
    return subprocess.run([sys.executable, "-m", "greek_nt_finder", *args],
                          input=text, capture_output=True, text=True)


class TextTest(unittest.TestCase):
    def test_edition(self):
        index = Locator()
        self.assertEqual(len(index.refs), 7953)
        self.assertEqual({book for book, _, _ in index.refs}, set(range(1, 28)))

    def test_repeated_calls(self):
        self.assertEqual(find_references(JOHN), "John 1:1")
        self.assertEqual(find_references(MATTHEW), "Matthew 1:1")
        self.assertEqual(find_references(""), "")

    def test_stdin(self):
        result = cli(text=JOHN + "\n" + MATTHEW)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "John 1:1\nMatthew 1:1\n")

    def test_file(self):
        with TemporaryDirectory() as folder:
            path = Path(folder) / "sample.txt"
            path.write_text(JOHN, encoding="utf-8")
            result = cli(str(path))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "John 1:1\n")

    def test_no_match(self):
        result = cli(text="και ειπεν")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, "")

    def test_missing_file(self):
        with TemporaryDirectory() as folder:
            result = cli(str(Path(folder) / "absent.txt"))
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
