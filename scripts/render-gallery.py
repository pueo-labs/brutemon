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
        for tab in ("settings", "play", "appearance", "reactions", "achievements"):
            images[tab] = png(stage / f"start.{tab}.ppm", size)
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
