"""Render allowlisted native fixtures to a new private review directory."""

import hashlib
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import zlib


ROOT = Path(__file__).resolve().parents[1]
SCENES = {
    "start::tests::render_lets_play_start_offscreen": ("START_PREVIEW", "start.ppm"),
    "tests::render_panels_offscreen": ("PANEL_PREVIEW", "panels"),
    "tests::render_show_offscreen": ("RENDER_DIR", "."),
    "story_view::tests::render_story_preview_offscreen": ("STORY_PREVIEW", "story.ppm"),
    "replay::tests::render_replay_offscreen": ("REPLAY_PREVIEW", "replay.ppm"),
}


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def landscape():
    """Original 40 by 36 sunset tiles. Takes no image, file or session input."""
    palette = [bytes.fromhex(c) for c in (
        "7465ad", "ac78b1", "ef9499", "ffc589", "fff2b0", "7e6098",
        "523f79", "343360", "27304f", "242541", "5181a7", "74b7bf",
    )]
    for y in range(36):
        line = bytearray()
        for x in range(40):
            color = min(3, y // 4)
            if (x - 26)**2 + (y - 10)**2 < 20:
                color = 4
            if (y == 6 and 4 <= x <= 12) or (y == 5 and 7 <= x <= 10) or (y == 9 and 30 <= x <= 36):
                color = 3
            if y >= min(9 + abs(x-9), 12 + abs(x-19), 10 + abs(x-37)):
                color = 5
            if y >= min(13 + abs(x-4)//2, 15 + abs(x-32)//2):
                color = 6
            if y >= 19:
                color = 10 if (x + y*3) % 11 > 2 else 11
                if abs(x-26) <= (y-15)//3 + y%3:
                    color = 3 if (x + y*2) % 5 else 4
            for center, top in ((4, 11), (10, 16), (15, 20), (34, 18), (39, 12)):
                if top <= y <= top+9 and abs(x-center) <= (y-top)//3:
                    color = 7
            if y >= min(21 + x//3, 32 - x//5):
                color = 8
            if y >= 30 + (x//4)%2 or (y >= 24 and abs(x-6) <= (y-24)//2):
                color = 9
            line.extend(palette[color]*12)
        yield from [bytes(line)]*12


def png(path, size, blank=None, crop=None):
    """Require exact P6 shape. Emit only RGB pixels without source metadata."""
    w, h = size
    header = f"P6\n{w} {h}\n255\n".encode()
    data = path.read_bytes()
    if not data.startswith(header) or len(data) != len(header) + 3*w*h:
        raise ValueError(f"Unexpected frame format in {path.name}")
    rgb = data[len(header):]
    rows = [rgb[i:i+3*w] for i in range(0, len(rgb), 3*w)]
    if blank:
        x, y = blank
        for row in rows[y:y+432]:
            if row[3*x:3*(x+480)] != bytes((35, 52, 74))*480:
                raise ValueError(f"Nonblank game frame in {path.name}")
        # Validate the whole placeholder before drawing over it, including
        # when exporting just the side panel.
        for i, line in enumerate(landscape(), y):
            rows[i] = rows[i][:3*x] + line + rows[i][3*(x+480):]
    if crop:
        x, y, w, h = crop
        rows = [row[3*x:3*(x+w)] for row in rows[y:y+h]]
    pixels = b"".join(b"\0" + row for row in rows)
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(pixels, 9)) + chunk(b"IEND", b""))


def main():
    scratch = ROOT / ".local"
    scratch.mkdir(exist_ok=True)
    out = Path(tempfile.mkdtemp(dir=scratch, prefix="gallery-"))
    env = {k: v for k, v in os.environ.items() if not k.startswith("POKEBRUTE_")}
    with tempfile.TemporaryDirectory(dir=out) as temp:
        stage = Path(temp)
        for test, (key, name) in SCENES.items():
            subprocess.run(
                ["cargo", "test", "--locked", "--features", "desktop", "--bin", "brutemon",
                 "desktop::" + test, "--", "--ignored", "--exact"],
                cwd=ROOT, check=True, env={**env, "POKEBRUTE_" + key: str(stage / name)},
            )
        size = (1120, 700)
        images = {"start": png(stage / "start.ppm", size)}
        for tab in ("progress", "confirm", "history", "custom", "eight", "modern", "families", "wada", "controls", "menu", "watch", "stats", "goal", "settings", "play", "appearance", "reactions", "achievements"):
            images[tab] = png(stage / f"start.{tab}.ppm", size)
        for tab in ("crew", "crew-ja", "menu-ja", "library-ja", "achievements-ja", "settings-ja", "controls-ja"):
            images[tab] = png(stage / f"start.{tab}.ppm", size)
        images["compact"] = png(stage / "start.compact.ppm", (760, 480))
        images["crew-compact-ja"] = png(stage / "start.crew-compact-ja.ppm", (760, 480))
        images["earned"] = png(stage / "start.earned.ppm", size)
        images["wall"] = png(stage / "show-wall-24.ppm", size)
        images["handoff"] = png(stage / "panels/tasks-crystal.ppm", size, (142, 152))
        images["starter-setup"] = png(stage / "panels/setup-crystal.ppm", size, (142, 152))
        images["starter-budget"] = png(stage / "panels/budget-crystal.ppm", size, (142, 152))
        images["replay"] = png(stage / "replay.ppm", (960, 680), (240, 101))
        images["story"] = png(stage / "story.ppm", (1280, 720))
        images["search"] = png(stage / "show-dot-map.ppm", size)
        for panel in ("tasks", "result"):
            images[panel] = png(stage / "panels" / f"{panel}-crystal.ppm", size,
                                (142, 152), (756, 76, 350, 610))
        for name, data in images.items():
            (out / f"{name}.png").write_bytes(data)
            print(hashlib.sha256(data).hexdigest(), name)
    print("Inspect before publishing:", out)


if __name__ == "__main__":
    main()
