"""Generates the application icon.

Draws the artwork once at high resolution, then exports it as

  assets/icon.png   - 256x256 preview
  assets/icon.ico   - multi size icon for the executable
  assets/icon.rgba  - raw RGBA bytes, used for the window icon at runtime

Run with:  python tools/make_icon.py
"""

import struct
from pathlib import Path

from PIL import Image, ImageDraw

CANVAS = 1024
SIZES = [16, 24, 32, 48, 64, 128, 256]
OUT = Path(__file__).resolve().parent.parent / "assets"

# Colours.
GRAD_TOP = (0x5B, 0x7C, 0xEA)
GRAD_BOTTOM = (0x25, 0x37, 0x8F)
FOLDER_BACK = (0xE0, 0x98, 0x16)
FOLDER_FRONT = (0xFF, 0xC9, 0x3C)
LOCK = (0xFF, 0xFF, 0xFF)
LOCK_EDGE = (0x1A, 0x26, 0x6E)


def draw_art():
    """Draws the icon at CANVAS resolution and returns an RGBA image."""
    s = CANVAS
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))

    # Rounded square background with a vertical gradient.
    gradient = Image.new("RGB", (1, s))
    for y in range(s):
        t = y / (s - 1)
        gradient.putpixel(
            (0, y),
            tuple(
                round(top + (bottom - top) * t)
                for top, bottom in zip(GRAD_TOP, GRAD_BOTTOM)
            ),
        )
    gradient = gradient.resize((s, s))
    mask = Image.new("L", (s, s), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, s - 1, s - 1), radius=190, fill=255)
    img.paste(gradient, (0, 0), mask)

    draw = ImageDraw.Draw(img)

    # Folder: tab, back panel, front panel.
    draw.rounded_rectangle((150, 236, 452, 352), radius=26, fill=FOLDER_BACK)
    draw.rounded_rectangle((150, 300, 880, 782), radius=34, fill=FOLDER_BACK)
    draw.rounded_rectangle((126, 392, 898, 800), radius=46, fill=FOLDER_FRONT)

    # Padlock, outlined so that it stays readable on the amber folder.
    draw.arc((612, 512, 788, 688), 180, 360, fill=LOCK_EDGE, width=68)
    draw.arc((628, 528, 772, 672), 180, 360, fill=LOCK, width=52)
    draw.rounded_rectangle((576, 552, 824, 800), radius=48, fill=LOCK_EDGE)
    draw.rounded_rectangle((594, 570, 806, 782), radius=34, fill=LOCK)

    # Keyhole.
    draw.ellipse((682, 640, 718, 676), fill=LOCK_EDGE)
    draw.rounded_rectangle((692, 670, 708, 722), radius=8, fill=LOCK_EDGE)

    return img


def ico_entry(image):
    """Encodes an image as a 32 bit BMP entry for use inside an .ico file."""
    w, h = image.size
    rgba = image.convert("RGBA").tobytes()

    # XOR bitmap: bottom up rows of BGRA.
    xor = bytearray()
    for y in range(h - 1, -1, -1):
        row = rgba[(y * w) * 4 : (y * w + w) * 4]
        for x in range(w):
            r, g, b, a = row[x * 4 : x * 4 + 4]
            xor += bytes((b, g, r, a))

    # AND mask: 1 bit per pixel, bottom up, rows padded to 4 bytes.
    mask = bytearray()
    for y in range(h - 1, -1, -1):
        bits = bytearray((w + 31) // 32 * 4)
        for x in range(w):
            a = rgba[(y * w + x) * 4 + 3]
            if a == 0:
                bits[x // 8] |= 0x80 >> (x % 8)
        mask += bits

    header = struct.pack(
        "<IiiHHIIiiII",
        40,  # header size
        w,  # width
        h * 2,  # height of the XOR bitmap plus the AND mask
        1,  # planes
        32,  # bits per pixel
        0,  # no compression
        len(xor),  # image size
        0,  # pixels per meter, horizontal
        0,  # pixels per meter, vertical
        0,  # no colour palette
        0,  # no important colours
    )
    return bytes(header) + bytes(xor) + bytes(mask)


def write_ico(images):
    """Writes a classic .ico file holding one BMP entry per size."""
    entries = [(size, ico_entry(image)) for size, image in images]

    offset = 6 + 16 * len(entries)
    directory = struct.pack("<HHH", 0, 1, len(entries))
    for size, data in entries:
        directory += struct.pack(
            "<BBBBHHII",
            0 if size >= 256 else size,
            0 if size >= 256 else size,
            0,
            0,
            1,
            32,
            len(data),
            offset,
        )
        offset += len(data)

    with open(OUT / "icon.ico", "wb") as file:
        file.write(directory)
        for _, data in entries:
            file.write(data)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    art = draw_art()

    png = art.resize((256, 256), Image.LANCZOS)
    png.save(OUT / "icon.png")

    with open(OUT / "icon.rgba", "wb") as file:
        file.write(png.convert("RGBA").tobytes())

    write_ico([(size, art.resize((size, size), Image.LANCZOS)) for size in SIZES])

    print(f"wrote {OUT / 'icon.png'}, {OUT / 'icon.ico'} and {OUT / 'icon.rgba'}")


if __name__ == "__main__":
    main()
