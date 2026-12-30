# Shader validation

## Direct3D 11 run

A Windows x64 test binary ran under Wine 12.0-rc2 with software rendering on Linux. It compiled the embedded HLSL using the D3DCompiler interface, rendered a synthetic 1600 × 900 BGRA8 texture into a 1920 × 1080 D3D11 target and read back only the test framebuffer. The input was downsampled with Lanczos from the [synthetic target](evaluation/target.png). The live executable never runs that readback code.

| Mode | PSNR RGB, dB | SSIM Y | Edge gradient retained | Mean absolute difference vs FP32 CPU, 8-bit levels |
|---|---:|---:|---:|---:|
| Fast | 34.473 | 0.986197 | 84.81% | 0.0344 |
| Balanced | 35.864 | 0.989242 | 93.04% | 0.0501 |

Four Windows-targeted tests passed, including executable-name filtering, window geometry, shader compilation and an optional synthetic render. The separate comparison script checks that the mean absolute deviation from NumPy is below one 8-bit level and the 99th percentile below three levels. A fractional viewport origin initially caused a one-pixel shift. The renderer now rounds the viewport and uses integer offsets.

## Numerical reference

[Metrics table](evaluation/metrics.csv) · [900p crops](evaluation/comparison-1600.png) · [810p crops](evaluation/comparison-1440.png) · [720p crops](evaluation/comparison-1280.png)

The CPU reference tests flat-color preservation, exact native-scale texel alignment and image quality at three input sizes. SSIM uses a Gaussian window of 11 × 11, sigma 1.5, on Y = 0.25R + 0.5G + 0.25B. The edge measure compares mean gradient magnitude on strong reference edges in the curb region. Oversharpening can increase it. This single test pattern cannot predict temporal shimmer, wet track detail or controller latency.

## Reproduction

Use an x64 Windows developer shell with MSVC, Windows SDK, Rust and Python. Python is only needed for test images. Run from the repository root.

```powershell
python -m pip install -r evaluation/requirements.txt
python evaluation/quality.py
python evaluation/compare.py --prepare
cargo test --locked --release --target x86_64-pc-windows-msvc --features render-test
python evaluation/compare.py
```

The Linux cross-build used Rust 1.90.0 and LLVM-MinGW. With the x86_64-w64-mingw32 tool prefix on PATH, use the commands below. The render test also needs a graphics-capable display, Wine and the fixture prepared above.

```sh
rustup target add x86_64-pc-windows-gnullvm
cargo build --locked --release --target x86_64-pc-windows-gnullvm
CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUNNER=wine LIBGL_ALWAYS_SOFTWARE=1 cargo test --locked --release --target x86_64-pc-windows-gnullvm --features render-test
python evaluation/compare.py
```

The release also remapped local compiler paths and used static runtime linking. The GUI launch and cancel path were checked under Wine. Windows Graphics Capture, hardware timing, game input focus and anti-cheat compatibility still need native Windows testing. Report any issues with OS build, driver, source size, display size and chosen mode. Do not post personal data or screenshots containing account details.
