#!/usr/bin/env python3
"""Generate a Fcitx5 Quick Phrase table from data/emoji.json.

Keys are single tokens because Fcitx's Quick Phrase loader splits each line at
the first whitespace. Shortcodes, CLDR keywords and name words all become
prefix-searchable aliases for the emoji.
"""
import argparse
import json
import re

TOKEN = re.compile(r"[^a-z0-9_]+")


def normalize(text: str) -> str:
    return TOKEN.sub("_", text.lower()).strip("_")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--data", default="data/emoji.json")
    parser.add_argument("--out", default="data/emojipick.mb")
    args = parser.parse_args()

    dataset = json.load(open(args.data, encoding="utf-8"))
    pairs = set()
    for emoji in dataset["emoji"]:
        keys = set()
        for value in emoji.get("shortcodes", []):
            key = normalize(value)
            if len(key) >= 2:
                keys.add(key)
        for value in emoji.get("keywords", []):
            for token in re.split(r"[^a-z0-9]+", value.lower()):
                if len(token) >= 2:
                    keys.add(token)
        for token in re.split(r"[^a-z0-9]+", emoji["name"].lower()):
            if len(token) >= 2:
                keys.add(token)
        for key in keys:
            pairs.add((key, emoji["char"]))

    with open(args.out, "w", encoding="utf-8") as handle:
        for key, char in sorted(pairs):
            handle.write(f"{key} {char}\n")
    print(f"wrote {len(pairs)} keys to {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
