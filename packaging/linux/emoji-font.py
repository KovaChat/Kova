#!/usr/bin/env python3
import subprocess
import sys
import tempfile
from pathlib import Path

from fontTools.ttLib import TTFont

FAMILY = "Kova Emoji"
OUTPUT = Path(__file__).resolve().parents[2] / "assets/fonts/KovaEmoji.ttf"
EMOTICONS = range(0x1F600, 0x1F650)
SYMBOLS = range(0x2000, 0x10000)
GEOMETRIC = {0x25AA, 0x25AB, 0x25B6, 0x25C0, 0x25FB, 0x25FC, 0x25FD, 0x25FE}
KEYCAPS = {0x20E3, 0x23, 0x2A, *range(0x30, 0x3A)}
JOINERS = {0x20, 0x200D, 0xFE0F}


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: emoji-font.py <NotoColorEmoji.ttf> <NotoSansSymbols-Regular.ttf>")
    color, symbols = sys.argv[1:]
    covered = set(TTFont(symbols).getBestCmap())
    emoji = {
        code
        for code in TTFont(color).getBestCmap()
        if code in EMOTICONS or code in SYMBOLS or code > 0xFFFF and code in covered
    }
    unicodes = emoji - GEOMETRIC | KEYCAPS | JOINERS
    with tempfile.TemporaryDirectory() as folder:
        subset = Path(folder) / "subset.ttf"
        subprocess.run(
            [
                "pyftsubset",
                color,
                "--unicodes=" + ",".join(f"{code:x}" for code in sorted(unicodes)),
                "--layout-features=*",
                "--no-hinting",
                "--name-IDs=*",
                f"--output-file={subset}",
            ],
            check=True,
        )
        font = TTFont(subset)
    blank = font.getBestCmap()[0x20]
    for table in font["cmap"].tables:
        if table.format in (4, 12):
            table.cmap[ord("m")] = blank
    for record in font["name"].names:
        if record.nameID in (1, 4, 16):
            record.string = FAMILY
        elif record.nameID in (3, 6):
            record.string = FAMILY.replace(" ", "")
    font.save(OUTPUT)
    print(f"{OUTPUT}: {len(unicodes)} characters, {OUTPUT.stat().st_size} bytes")


main()
