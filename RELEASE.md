# GTX 10 Upscale Pack 0.1.0

[**Download EXE**](https://raw.githubusercontent.com/hidsp/gtx10-upscale-pack/9638294c496e3686ed398b931639425653f9fbf2/GTX10-Upscale-Pack.exe) · [**Portable ZIP**](https://raw.githubusercontent.com/hidsp/gtx10-upscale-pack/9638294c496e3686ed398b931639425653f9fbf2/GTX10-Upscale-Pack-v0.1.0-win64.zip) · [SHA-256 checksums](https://raw.githubusercontent.com/hidsp/gtx10-upscale-pack/9638294c496e3686ed398b931639425653f9fbf2/SHA256SUMS.txt)

[Source and usage](https://github.com/hidsp/gtx10-upscale-pack/tree/v0.1.0) · [Verification report](https://github.com/hidsp/gtx10-upscale-pack/blob/v0.1.0/VERIFICATION.md)

**Windows x64 · Experimental preview for Le Mans Ultimate**

Download **GTX10-Upscale-Pack.exe**. Use a lower-resolution SDR game window. Confirm the capture prompt and focus LMU within 15 seconds. **Ctrl + Alt + F10** stops scaling.

- Fast uses one hardware-filtered sample. Balanced uses five.
- One FP32 spatial pass, no history buffers or frame generation.
- Window-only capture, direct D3D11 sampling when supported, GPU-local copy fallback.
- No installer or game files. Exit before running another game.

Four tests passed under Wine. The synthetic D3D11 900p to 1080p render produced 35.864 dB PSNR and 0.989242 SSIM in Balanced mode. This is image quality on a test pattern. Native WGC, Pascal timing and anti-cheat compatibility have not been verified. Capture may add latency. Use only where permitted. Do not disable any protection.

The executable is unsigned. The ZIP includes the app, documentation, shader and third-party notices. Verify the download with `Get-FileHash .\GTX10-Upscale-Pack.exe -Algorithm SHA256` and the release checksum file.
