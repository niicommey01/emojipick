import unittest

from gen_data import merge, parse_cldr, parse_emoji_test, slugify_group

EMOJI_TEST = """# group: Smileys & Emotion
# subgroup: face-smiling
1F602 ; fully-qualified # 😂 E0.6 face with tears of joy
1F3FB ; component # 🏻 E1.0 light skin tone
1F9D1 200D 1F4BB ; fully-qualified # 🧑‍💻 E12.1 technologist
# group: Flags
1F1F3 1F1EC ; fully-qualified # 🇳🇬 E2.0 flag: Nigeria
"""


class GenDataTest(unittest.TestCase):
    def test_parse_skips_components_but_keeps_zwj(self):
        entries = parse_emoji_test(EMOJI_TEST)
        chars = [e["char"] for e in entries]
        self.assertEqual(chars, ["😂", "🧑‍💻", "🇳🇬"])

    def test_slugify_group(self):
        self.assertEqual(slugify_group("Smileys & Emotion"), "smileys-emotion")
        self.assertEqual(slugify_group("Food & Drink"), "food-drink")

    def test_merge_uses_cldr_name_and_keywords(self):
        entries = parse_emoji_test(EMOJI_TEST)
        cldr = parse_cldr(
            '<ldml><annotations>'
            '<annotation cp="😂" type="tts">face with tears of joy</annotation>'
            '<annotation cp="😂">face | joy | laugh | tear</annotation>'
            "</annotations></ldml>"
        )
        merged = merge(entries, cldr, {})
        joy = next(e for e in merged if e["char"] == "😂")
        self.assertEqual(joy["name"], "face with tears of joy")
        self.assertIn("laugh", joy["keywords"])
        self.assertIn("laugh", joy["words"])


if __name__ == "__main__":
    unittest.main()
