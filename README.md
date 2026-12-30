# GTX 10 Upscale Pack

**A one-pass FP32 spatial upscaler for Le Mans Ultimate.** Designed for Pascal-class GPUs with Direct3D 11. Two shader modes, no frame generation, no temporal history and no game plugin.

[Download the Windows x64 EXE](https://raw.githubusercontent.com/hidsp/gtx10-upscale-pack/9638294c496e3686ed398b931639425653f9fbf2/GTX10-Upscale-Pack.exe) · [Release notes and checksums](https://github.com/hidsp/gtx10-upscale-pack/releases/tag/v0.1.0) · [Shader source](src/spatial.hlsl) · [Validation](VERIFICATION.md)

> **Experimental preview.** Windows Graphics Capture can introduce latency or conflict with an anti-cheat policy. There is no approval from EAC, the developer or other games. Only use capture where expressly permitted. For racing, start with native output or driver scaling if available. The program and its shaders are unsigned.

![Synthetic 900p to 1080p test with dashboard text and curb lines](evaluation/comparison-1600.png)

The crop above is a synthetic comparison from the CPU reference. See the [Direct3D results](VERIFICATION.md) for a separate shader run.

## Use

1. On a Windows 10 22H2 or Windows 11 x64 system with Direct3D feature level 11.0, use a single SDR monitor. Start LMU normally through Steam. Choose a smaller window, for example 1600 × 900 on a 1920 × 1080 display. Use a permitted practice environment.
2. Run the EXE outside the game directory. Choose **Fast** or **Balanced**. Select **Start** and read the permission prompt.
3. After confirming, focus the LMU window within 15 seconds. The program uses a separate nonactivating output window. Keep the original game focused. No mouse remapping is performed.
4. **Stop with Ctrl + Alt + F10** or switch away from the game. Stop before using menus or resizing. Close the utility before opening another game.

There is no installer, driver, background service or startup task. No game files are changed. Only one capture session can run. The tool accepts the foreground executable names `Le Mans Ultimate.exe` and `LeMansUltimate.exe`. This name check is a scope filter, not an identity guarantee. The program creates a capture item for that window only. It stops on loss of focus, minimization, a changed frame size or a frame timeout. It never switches to a different target automatically.

If the image remains black, controls lose focus, the hotkey cannot register or protection rejects the program, **stop and close it**. Keep security features enabled. Exclusive fullscreen, HDR, protected surfaces, multiple adapters and multi-monitor setups are outside the tested scope. The Windows capture border may remain visible.

## Two filters

| Filter | Bilinear samples per output pixel | What it does |
|---|---:|---|
| Fast | 1 | Shifts the sample position according to pixel phase for slightly sharper transitions |
| Balanced | 5 | Adds two outer samples on each axis, with a soft limit on high-contrast detail |

Both modes fold the positive inner pair of a Catmull-Rom kernel into hardware bilinear filtering. For fractional source position `t`, define `a = 0.5 t (1 - t)`. The center shifts by `a (2t - 1) / (1 + a)`. Balanced estimates the outer lobes separately on both axes and omits the cross term. This is an approximation. It preserves flat colors and uses a shared RGB gain to limit halos. No Tensor Cores or FP16 throughput assumption is required.

The renderer requests a two-buffer WGC pool, uses a one-slot notification queue, prefers a newer frame if one is waiting and skips a busy presentation. D3D11 directly samples a compatible surface. Otherwise it uses one GPU-local copy into a reusable texture. There is no CPU readback in the live path. Presented frames can still wait for the desktop compositor. An extra refresh costs 16.67 ms at 60 Hz. A smaller source only improves end-to-end delay if render-time savings exceed the added work and waiting.

**No measured advantage over NVIDIA Image Scaling is claimed.** Neither a real GTX 10 card nor a live LMU capture session was available for validation. A lower shader sample count alone does not establish a faster complete pipeline.

## Build

In a Visual Studio x64 developer shell with Rust and the Windows SDK installed, run the following.

```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc
cargo test --locked --release --target x86_64-pc-windows-msvc
```

The published preview is a Linux cross-build. See [reproduction steps](VERIFICATION.md), [third-party notices](THIRD_PARTY.txt), [Windows capture documentation](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture) and [EAC support](https://www.easy.ac/support/articles). This is an independent community project.
