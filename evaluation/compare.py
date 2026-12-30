"""Generate the test input, or compare the render-test outputs with NumPy."""

import argparse
from quality import HERE, Image, rgb, predict, metrics, np

parser = argparse.ArgumentParser()
parser.add_argument("--prepare", action="store_true")
args = parser.parse_args()
target = Image.open(HERE / "target.png").convert("RGB")
src = target.resize((1600, 900), Image.Resampling.LANCZOS)
if args.prepare:
    (HERE / "input.bgra").write_bytes(src.convert("RGBA").tobytes("raw", "BGRA"))
else:
    for mode in ("fast", "balanced"):
        frame = Image.frombytes(
            "RGBA", target.size, (HERE / (mode + ".bgra")).read_bytes(), "raw", "BGRA"
        ).convert("RGB")
        expected = predict(rgb(src), target.size, mode)
        delta = np.abs(rgb(frame) - expected) * 255
        print(
            f"{mode}: mean absolute difference {delta.mean():.4f}, 99th percentile {np.quantile(delta, 0.99):.4f} / 255"
        )
        print("PSNR, SSIM, edge gradient:", metrics(rgb(target), rgb(frame)))
        assert np.mean(delta) < 1 and np.quantile(delta, 0.99) < 3
