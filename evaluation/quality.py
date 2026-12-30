"""Numerical reference for the two FP32 shaders. Only used for offline tests."""

from pathlib import Path
import csv
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter

HERE = Path(__file__).parent


def rgb(image):
    return np.asarray(image, dtype=np.float32) / 255


def predict(src, dimensions, mode):
    width, height = dimensions
    h, w, _ = src.shape

    def axis(p, n, m):
        x = (p.astype(np.float32) + 0.5) * (n / m) - 0.5
        b = np.floor(x)
        t = x - b
        a = 0.5 * t * (1 - t)
        center = x if mode == "linear" else x + (2 * t - 1) * a / (1 + a)
        return b, t[..., None], a[..., None], center

    def sample(x, y):
        x = np.clip(x, 0, w - 1)
        y = np.clip(y, 0, h - 1)
        i, j = x.astype(int), y.astype(int)
        k, l = np.minimum(i + 1, w - 1), np.minimum(j + 1, h - 1)
        sx = (x - np.floor(x))[..., None]
        sy = (y - np.floor(y))[..., None]
        return (src[j, i] * (1 - sx) + src[j, k] * sx) * (1 - sy) + (
            src[l, i] * (1 - sx) + src[l, k] * sx
        ) * sy

    x, tx, ax, cx = axis(np.arange(width)[None, :], w, width)
    out = np.empty((height, width, 3), np.float32)
    for row in range(0, height, 80):
        y, ty, ay, cy = axis(np.arange(row, min(height, row + 80))[:, None], h, height)
        c = sample(cx, cy)
        if mode == "balanced":
            dx = c - ((1 - tx) * sample(x - 1, cy) + tx * sample(x + 2, cy))
            dy = c - ((1 - ty) * sample(cx, y - 1) + ty * sample(cx, y + 2))
            f = (ax * dx + ay * dy) * 1.25
            c = np.clip(
                c + f / (1 + 4 * np.max(np.abs(f), axis=2, keepdims=True)), 0, 1
            )
        out[row : row + 80] = c
    return out


def metrics(target, out):
    def y(a):
        return 0.25 * a[..., 0] + 0.5 * a[..., 1] + 0.25 * a[..., 2]

    def blur(a):
        return gaussian_filter(a, 1.5, radius=5, mode="reflect")

    def gradient(a):
        return np.hypot(*np.gradient(a[520:1000, 90:850]))

    x, z = y(target), y(out)
    mx, mz = blur(x), blur(z)
    vx = np.maximum(0, blur(x * x) - mx * mx)
    vz = np.maximum(0, blur(z * z) - mz * mz)
    cov = blur(x * z) - mx * mz
    score = (
        (2 * mx * mz + 0.01**2)
        * (2 * cov + 0.03**2)
        / ((mx * mx + mz * mz + 0.01**2) * (vx + vz + 0.03**2))
    )
    edges = gradient(x)
    mask = edges > 0.15
    return [
        round(float(-10 * np.log10(np.mean((target - out) ** 2))), 3),
        round(float(score.mean()), 6),
        round(float(100 * gradient(z)[mask].mean() / edges[mask].mean()), 2),
    ]


def run():
    base = Image.open(HERE / "target.png").convert("RGB")
    original = rgb(base)
    flat = np.full((17, 27, 3), 0.47, np.float32)
    for mode in ["fast", "balanced"]:
        assert np.allclose(predict(flat, (43, 30), mode), 0.47, atol=2e-6)
        tiny = original[:32, :32]
        assert np.allclose(predict(tiny, (32, 32), mode), tiny, atol=2e-6)
    table = []
    for size in [(1600, 900), (1440, 810), (1280, 720)]:
        src = rgb(base.resize(size, Image.Resampling.LANCZOS))
        chart = Image.new("RGB", (4 * 340, 328), "#101927")
        draw = ImageDraw.Draw(chart)
        for i, mode in enumerate(["reference", "linear", "fast", "balanced"]):
            result = original if i == 0 else predict(src, base.size, mode)
            if i:
                values = metrics(original, result)
                print(size, mode, values)
                table.append([size[0], size[1], mode, *values])
            if i == 1:
                floor = values
            if i > 1:
                assert values[0] > floor[0] and values[2] > floor[2]
            image = Image.fromarray((result * 255 + 0.5).astype("uint8"))
            draw.text(
                (i * 340 + 10, 9),
                mode.title(),
                font=ImageFont.load_default(size=20),
                fill="#55e4b7",
            )
            chart.paste(image.crop((30, 30, 362, 140)), (i * 340 + 4, 42))
            chart.paste(image.crop((348, 645, 680, 811)), (i * 340 + 4, 157))
        chart.save(HERE / f"comparison-{size[0]}.png")
    with (HERE / "metrics.csv").open("w", newline="") as file:
        csv.writer(file, lineterminator="\n").writerows(
            [
                ["width", "height", "filter", "psnr_db", "ssim_y", "edge_gradient_pct"],
                *table,
            ]
        )


if __name__ == "__main__":
    run()
