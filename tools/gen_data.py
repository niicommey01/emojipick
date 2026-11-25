#!/usr/bin/env python3
"""Build data/emoji.json from Unicode, CLDR and iamcal/emoji-data."""

import argparse
import hashlib
import json
import os
import re
import sys
import urllib.request
import xml.etree.ElementTree as ET

EMOJI_TEST_URL = "https://unicode.org/Public/17.0.0/emoji/emoji-test.txt"
CLDR_URLS = [
    "https://raw.githubusercontent.com/unicode-org/cldr/release-48/common/annotations/en.xml",
    "https://raw.githubusercontent.com/unicode-org/cldr/release-48/common/annotationsDerived/en.xml",
]
IAMCAL_URL = "https://raw.githubusercontent.com/iamcal/emoji-data/master/emoji.json"
SKIN = range(0x1F3FB, 0x1F400)

TOKEN_RE = re.compile(r"[^a-z0-9]+")


def slugify_group(name: str) -> str:
    text = name.lower().replace("&", " ")
    return TOKEN_RE.sub("-", text).strip("-")


def parse_emoji_test(text: str) -> list[dict]:
    entries = []
    group = None
    order = 0
    for raw in text.splitlines():
        line = raw.strip()
        if line.startswith("# group:"):
            group = line.split(":", 1)[1].strip()
            continue
        if not line or line.startswith("#") or ";" not in line:
            continue
        codepoints, rest = line.split(";", 1)
        status = rest.split("#", 1)[0].strip()
        if status != "fully-qualified":
            continue
        if group == "Component":
            continue
        cps = [int(token, 16) for token in codepoints.split()]
        if any(cp in SKIN for cp in cps):
            continue
        entries.append(
            {
                "char": "".join(chr(cp) for cp in cps),
                "key": "-".join(f"{cp:04X}" for cp in cps),
                "group": group or "",
                "order": order,
            }
        )
        order += 1
    return entries


def parse_cldr(*xml_texts: str) -> dict:
    out: dict[str, dict] = {}
    for text in xml_texts:
        root = ET.fromstring(text)
        for annotation in root.iter("annotation"):
            cp = annotation.get("cp")
            if not cp:
                continue
            entry = out.setdefault(cp, {"name": None, "keywords": []})
            value = (annotation.text or "").strip()
            if annotation.get("type") == "tts":
                if entry["name"] is None:
                    entry["name"] = value
            else:
                entry["keywords"].extend(
                    part.strip() for part in value.split("|") if part.strip()
                )
    return out


def tokenize(text: str) -> list[str]:
    return [part for part in TOKEN_RE.split(text.lower()) if len(part) >= 2]


def merge(entries: list[dict], cldr: dict, iamcal: dict) -> list[dict]:
    merged = []
    for fallback_order, entry in enumerate(entries):
        char = entry["char"]
        annotation = cldr.get(char, {})
        source = iamcal.get(entry["key"], {})

        name = (annotation.get("name") or "").strip()
        if not name:
            name = source.get("name", "").replace("_", " ").strip().lower()

        keywords = list(annotation.get("keywords") or [])
        shortcodes = [code.lower() for code in source.get("short_names") or []]

        words = []
        seen = set()
        for token in tokenize(name):
            if token not in seen:
                seen.add(token)
                words.append(token)
        for keyword in keywords:
            for token in tokenize(keyword):
                if token not in seen:
                    seen.add(token)
                    words.append(token)

        merged.append(
            {
                "char": char,
                "name": name,
                "keywords": keywords,
                "shortcodes": shortcodes,
                "category": slugify_group(entry["group"]),
                "order": source.get("sort_order", fallback_order),
                "words": words,
            }
        )
    return merged


def fetch(url: str) -> tuple[bytes, str]:
    with urllib.request.urlopen(url, timeout=120) as response:
        data = response.read()
    return data, hashlib.sha256(data).hexdigest()


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="data/emoji.json")
    args = parser.parse_args()

    test_data, test_sha = fetch(EMOJI_TEST_URL)
    cldr_texts = []
    sources = {EMOJI_TEST_URL: test_sha}
    for url in CLDR_URLS:
        data, sha = fetch(url)
        cldr_texts.append(data.decode("utf-8"))
        sources[url] = sha
    iamcal_data, iamcal_sha = fetch(IAMCAL_URL)
    sources[IAMCAL_URL] = iamcal_sha

    entries = parse_emoji_test(test_data.decode("utf-8"))
    cldr = parse_cldr(*cldr_texts)
    iamcal = {item["unified"].upper(): item for item in json.loads(iamcal_data)}
    emoji = merge(entries, cldr, iamcal)

    dataset = {
        "meta": {
            "unicode": "17.0",
            "cldr": "release-48",
            "count": len(emoji),
            "sources": sources,
        },
        "emoji": emoji,
    }

    parent = os.path.dirname(os.path.abspath(args.out))
    os.makedirs(parent, exist_ok=True)
    tmp = args.out + ".tmp"
    with open(tmp, "w", encoding="utf-8") as handle:
        json.dump(dataset, handle, ensure_ascii=False, indent=1)
        handle.write("\n")
    os.replace(tmp, args.out)
    print(f"wrote {len(emoji)} emoji to {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
