"""Run inside the documentation virtual environment with its resolved dependencies."""
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from pypdf import PdfReader, PdfWriter
from reportlab.pdfgen.canvas import Canvas

prepend_cover = runpy.run_path(str(Path(__file__).resolve().parents[1] / "build-publications.py"))["prepend_cover"]


class Cover:
    kind = "Manual"
    lang = "IT"

    def cover(self, canvas, document):
        canvas.drawString(72, 720, "Copertina")


class PublicationTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name)
        self.output = self.directory / "manual.pdf"
        body = Canvas(str(self.output))
        body.drawString(72, 720, "Capitolo")
        body.save()
        self.original = self.output.read_bytes()

    def test_cover_order_and_existing_neighbor(self):
        neighbor = self.directory / "manual.partial.pdf"
        neighbor.write_bytes(b"untouched")
        prepend_cover(Cover(), self.output)
        result = PdfReader(self.output)
        self.assertEqual([p.extract_text().strip() for p in result.pages], ["Copertina", "Capitolo"])
        self.assertEqual(result.metadata.title, "Multi Backup Manual IT")
        self.assertEqual(neighbor.read_bytes(), b"untouched")
        self.assertEqual(set(self.directory.iterdir()), {neighbor, self.output})

    def test_interrupted_write(self):
        def fail(stream):
            stream.write(b"incomplete")
            raise OSError("interrupted")

        with patch.object(PdfWriter, "write", side_effect=fail), self.assertRaises(OSError):
            prepend_cover(Cover(), self.output)
        self.assertEqual(self.original, self.output.read_bytes())
        self.assertEqual(list(self.directory.iterdir()), [self.output])

    def test_rejected_replace(self):
        with patch("os.replace", side_effect=PermissionError), self.assertRaises(PermissionError):
            prepend_cover(Cover(), self.output)
        self.assertEqual(self.original, self.output.read_bytes())
        self.assertEqual(list(self.directory.iterdir()), [self.output])


if __name__ == "__main__":
    unittest.main()
