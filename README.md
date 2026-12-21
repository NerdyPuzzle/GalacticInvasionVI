# GalacticInvasionVI

A native Direct3D 12 + ViceHook **Death Star Orbital Superlaser** mod for **GTA 6 (1.0.2.1)**.

Press `/` during live gameplay — no camera cutscenes — to summon a full 3D Death Star rising into the sky over Vice City, casting a real 3D sun-aligned eclipse shadow across the skyline, charging its volumetric superlaser, and obliterating the city with synchronized explosions, shockwaves, and audio.

## Features
- **Full 3D In-Engine D3D12 Rendering:** Renders a 33,447-triangle 3D Death Star mesh with custom HLSL 5.0 shaders directly on the game's live D3D12 command list (compatible with DLSS, Ray Reconstruction, and Frame Generation, with zero camera lag via `slSetConstants` and GPU-thread QPC animation).
- **1080p Depth-Occluded Behind World Geometry:** Uses GTA 6's live Reverse-Z scene depth buffer with Joint Bilateral Depth Upsampling so the Death Star stays cleanly behind every skyscraper, far skyline LOD, tree, vehicle, and player model with zero edge outlines.
- **Real 3D Sun-Aligned Shadow & Solar Eclipse:** Reads GTA 6's live engine `g_sunDirection` / `g_moonDirection` directly from memory to match lighting and cast an accurate 3D ray-sphere shadow and solar eclipse whenever the Death Star crosses between the sun and Vice City.
- **3D Volumetric Superlaser & Planetary Detonation:** 8 dish-rim tributary beams converging into a rotating plasma focal core, 3-layer main superlaser beam, traveling Mach rings, expanding 3D fireball dome, and synchronized in-world GTA 6 explosions, vehicle/ped shockwaves, dynamic green/orange lighting, wind, and subtle camera shake.
- **Authentic Synchronized Audio:** Custom-mixed Imperial March arrival + Death Star superlaser charge/fire + planetary detonation audio track (`death_star_seq.wav`).

## Controls
- **`/`** (main keyboard `/` or Numpad `/`): Start the Death Star sequence in front of your current camera direction.
- Press **`/`** again mid-sequence to cancel and restore normal state cleanly.

## Requirements
- GTA 6 (Series X `1.0.2.1`) running on a PC compatibility layer / fork with **ViceHook** (`ViceHook.dll`) enabled (e.g. VIctory Bogdy, LMB, Vodka, or other compatible forks).

## Installation
1. Download this repository (or grab `mods/death-star.asi` and the `mods/death-star/` folder).
2. Copy **both** `death-star.asi` and the `death-star/` folder into your loader's `mods/` directory (next to `ViceHook.dll` / your other `.asi` mods):
   ```text
   <mods-folder>/
   ├── death-star.asi
   └── death-star/
       ├── death_star.ds1m
       ├── death_star_seq.wav
       ├── ds_dish.raw
       └── ds_hull.raw
   ```
3. Launch the game and press `/` outdoors.

> **Tip:** Face toward the sun (morning or afternoon works best) before pressing `/` to watch the Death Star rise directly across the sun and cast a full solar eclipse shadow over Vice City.

## Building from Source
Requires the Rust toolchain (`rustc`, MSVC x86_64 target) on Windows — zero external Cargo dependencies:

```powershell
rustc --edition 2021 --crate-type cdylib -C opt-level=3 -C lto=thin src/death_star.rs -o mods/death-star.asi
```

## Project Structure
- `src/death_star.rs` — ViceHook script thread, live GTA 6 engine sun/moon reader, QPC choreography, native explosions/lighting/audio triggers.
- `src/d3d12_renderer.rs` — Streamline (`slSetConstants` / `slSetTagForFrame`) + swapchain present-barrier D3D12 hooks and multi-pass 3D renderer.
- `src/shaders.rs` — Embedded HLSL 5.0 shaders (Joint Bilateral Depth Upsampling, 3D ray-sphere shadow/eclipse, Death Star PBR/IBL, volumetric superlaser beams & fireball).
- `src/d3d12_ffi.rs` — Lightweight raw Win32/D3D12 COM vtable FFI bindings.
- `mods/` — Prebuilt `death-star.asi` and packaged runtime mesh/textures/audio assets.
