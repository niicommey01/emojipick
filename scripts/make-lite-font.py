#!/usr/bin/env python3
"""Build a single-strike Apple Color Emoji font.

The full font carries eight bitmap strikes (20-96 px) and is ~111 MiB. Keeping
one strike (48 px by default) makes it ~14 MiB while preserving every glyph
and the morx table used for flags and family/ZWJ sequences.
"""
import argparse
import os
from fontTools.ttLib import TTFont


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("source")
    parser.add_argument("output")
    parser.add_argument("--ppem", type=int, default=48)
    args = parser.parse_args()

    font = TTFont(args.source)
    strikes = font["CBLC"].strikes
    data = font["CBDT"].strikeData
    sizes = [strike.bitmapSizeTable.ppemX for strike in strikes]
    if args.ppem not in sizes:
        raise SystemExit(f"no {args.ppem}px strike; available: {sizes}")

    keep = [index for index, size in enumerate(sizes) if size == args.ppem]
    font["CBLC"].strikes = [strikes[index] for index in keep]
    font["CBDT"].strikeData = [data[index] for index in keep]
    font.save(args.output)
    print(f"{args.output}: {os.path.getsize(args.output)} bytes "
          f"({args.ppem}px, all {font['maxp'].numGlyphs} glyphs)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
