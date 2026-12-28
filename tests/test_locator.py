import unittest

from greek_nt_finder import Locator
from greek_nt_finder.locator import letters, ranges

FIRST = "Εν αρχη ην ο λογος και ο λογος ην προς τον θεον και θεος ην ο λογος"
SECOND = "παντα δι αυτου εγενετο και χωρις αυτου εγενετο ουδε εν ο γεγονεν"
THIRD = "οτι ο νομος δια μωυσεως εδοθη η χαρις και η αληθεια δια ιησου χριστου εγενετο"


class ReferenceTest(unittest.TestCase):
    def setUp(self):
        self.index = Locator([((4, 1, 1), FIRST), ((4, 1, 2), "ουτος ην εν αρχη προς τον θεον"),
                              ((4, 1, 3), SECOND), ((4, 1, 17), THIRD)])

    def test_search_forms(self):
        self.assertEqual(letters("Ἰησοῦς ϗ Χρι\nστὸϲ"), "ιησουσκαιχριστοσ")
        self.assertEqual(letters("ι̅υ χυ", expand=True), "ιησουχριστου")

    def test_partial_verses_and_different_spelling(self):
        text = "ο λογος ην προς τον θν και θς ην ο λογος ουτος ην εν αρχη προς τον θν παντα δι αυτου εγαινετο"
        self.assertEqual(self.index.locate(text)["references"], ["John 1:1–3"])

    def test_omission_and_discontinuous_readings(self):
        text = FIRST + SECOND + "σχολιον" * 30 + THIRD
        self.assertEqual(self.index.locate(text)["references"], ["John 1:1", "John 1:3", "John 1:17"])

    def test_short_verse_omitted(self):
        loc = Locator([((4, 1, 1), FIRST), ((4, 1, 2), "εδακρυσεν"), ((4, 1, 3), SECOND)])
        self.assertEqual(loc.locate(FIRST + SECOND)["references"], ["John 1:1", "John 1:3"])

    def test_short_boundary_fragment(self):
        result = self.index.locate("θεον " + SECOND)
        self.assertEqual(result["references"], ["John 1:2–3"])
        self.assertEqual(result["fragments"], ["John 1:2"])

    def test_no_evidence(self):
        for text in ["", "και ειπεν", "σημειωσις" * 70]:
            self.assertEqual(self.index.locate(text)["references"], [])

    def test_identical_passages(self):
        loc = Locator([((1, 1, 1), FIRST), ((2, 1, 1), FIRST)])
        result = loc.locate(FIRST)
        self.assertCountEqual(result["references"] + result["alternatives"], ["Matthew 1:1", "Mark 1:1"])

    def test_passage_order(self):
        self.assertEqual(self.index.locate(THIRD + FIRST)["references"], ["John 1:17", "John 1:1"])

    def test_explicit_numbering_gaps(self):
        ids = [(5, 8, 35), (5, 8, 36), (5, 8, 38), (5, 9, 1), (5, 9, 2)]
        self.assertEqual(ranges(ids, {(5, 8, 40)}), ["Acts 8:35–36", "Acts 8:38", "Acts 9:1–2"])
        self.assertEqual(ranges(ids, {(5, 8, 38)}), ["Acts 8:35–36", "Acts 8:38–9:2"])


if __name__ == "__main__":
    unittest.main()
