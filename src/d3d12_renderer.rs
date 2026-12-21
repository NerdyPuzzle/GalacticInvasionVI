//! In-Engine 3D D3D12 Renderer via Streamline `slSetTagForFrame` (ZERO Present/Queue hooks!).
//!
//! Hooks `slSetTagForFrame` (`sl.interposer.dll + 0x0077b0`) where victory-amd.exe hands us on
//! its OWN open `ID3D12GraphicsCommandList*`:
//!   - `buf_type = 0` (kBufferTypeDepth):        1120x624 R32G8X24_TYPELESS real GTA 6 scene depth!
//!   - `buf_type = 2` (kBufferTypeHUDLessColor): 1920x1080 R8G8B8A8_UNORM pre-UI scene color!
//!
//! Records all 3D passes (Eclipse Shadow, 33,447-tri 3D Death Star occluded behind buildings/trees/Jason,
//! 3D volumetric superlaser beams, and 3D planetary fireball wall) directly onto victory-amd.exe's
//! open command list, BEFORE UI and BEFORE XeMFG 4x — zero separate queues, zero fences, zero 0x887A002B!

#![allow(non_snake_case, dead_code, static_mut_refs)]

use core::ffi::c_void;
use core::ptr;
use core::slice;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::d3d12_ffi::*;
use crate::shaders::SHADER_SRC;
use crate::{log_msg, Quat, Vec3};

const PAGE_READWRITE: u32 = 0x04;
const PAGE_EXECUTE_READ: u32 = 0x20;
const PAGE_EXECUTE_READWRITE: u32 = 0x40;
const MEM_COMMIT: u32 = 0x1000;
const MEM_RESERVE: u32 = 0x2000;
const MEM_FREE: u32 = 0x10000;

#[repr(C)]
struct MemoryBasicInformation {
    base_address: usize,
    allocation_base: usize,
    allocation_protect: u32,
    partition_id: u16,
    _pad0: u16,
    region_size: usize,
    state: u32,
    protect: u32,
    mem_type: u32,
    _pad1: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleA(lpModuleName: *const u8) -> HMODULE;
    fn LoadLibraryA(lpLibFileName: *const u8) -> HMODULE;
    fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *const c_void;
    fn GetCurrentProcess() -> *mut c_void;
    fn VirtualAlloc(lpAddress: *mut c_void, dwSize: usize, flAllocationType: u32, flProtect: u32) -> *mut c_void;
    fn VirtualProtect(lpAddress: *mut c_void, dwSize: usize, flNewProtect: u32, lpflOldProtect: *mut u32) -> BOOL;
    fn VirtualQuery(lpAddress: *const c_void, lpBuffer: *mut MemoryBasicInformation, dwLength: usize) -> usize;
    fn FlushInstructionCache(hProcess: *mut c_void, lpBaseAddress: *const c_void, dwSize: usize) -> BOOL;
    fn Sleep(dwMilliseconds: u32);
}

// Verified RVAs & 15-byte non-RIP-relative prologues in Bogdy's sl.interposer.dll (v2.4.1)
const SL_RVA_SET_TAG_FOR_FRAME: usize = 0x0077B0;
const SL_PROLOGUE_SET_TAG: [u8; 15] = [
    0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8], rbx
    0x48, 0x89, 0x6C, 0x24, 0x10, // mov [rsp+16], rbp
    0x48, 0x89, 0x74, 0x24, 0x18, // mov [rsp+24], rsi
];

const SL_RVA_SET_CONSTANTS: usize = 0x0078F0;
const SL_PROLOGUE_SET_CONSTANTS: [u8; 15] = [
    0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8], rbx
    0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+16], rsi
    0x57,                         // push rdi
    0x48, 0x83, 0xEC, 0x20,       // sub rsp, 0x20
];

// Verified Bogdy v2.5.0 MAIN swapchain present final-barrier call site (`0x4f6630`):
//   0x4fb030: mov rcx, qword ptr [rbx]             ; 48 8b 0b
//   0x4fb033: mov rax, qword ptr [rcx]             ; 48 8b 01
//   0x4fb036: lea r8, [rbp + 0xd30]                ; 4c 8d 85 30 0d 00 00  (&D3D12_RESOURCE_BARRIER: backbuffer -> PRESENT)
//   0x4fb03d: mov edx, 1                           ; ba 01 00 00 00
//   0x4fb042: call qword ptr [rax + 0xd0]          ; ff 90 d0 00 00 00     (6 bytes -> patched to E8 <rel32> 90!)
const BOGDY_RVA_MAIN_SIG: usize = 0x4FB030;
const BOGDY_RVA_MAIN_CALL: usize = 0x4FB042;
const BOGDY_MAIN_SIG: [u8; 24] = [
    0x48, 0x8B, 0x0B,
    0x48, 0x8B, 0x01,
    0x4C, 0x8D, 0x85, 0x30, 0x0D, 0x00, 0x00,
    0xBA, 0x01, 0x00, 0x00, 0x00,
    0xFF, 0x90, 0xD0, 0x00, 0x00, 0x00,
];

// Verified Bogdy v2.5.0 SECONDARY swapchain present final-barrier call site (`0x575ad0`):
//   0x576556: lea rdx, [rbp + 0x98]     ; 48 8d 95 98 00 00 00  (&D3D12_RESOURCE_BARRIER: backbuffer -> PRESENT)
//   0x57655d: mov r8d, 1                ; 41 b8 01 00 00 00
//   0x576563: call 0xcda630             ; e8 c8 40 76 00        (ResourceBarrier wrapper; Close() follows immediately!)
const BOGDY_RVA_PRESENT_SIG: usize = 0x576556;
const BOGDY_RVA_PRESENT_CALL: usize = 0x576563;
const BOGDY_RVA_RESOURCE_BARRIER_FN: usize = 0xCDA630;
const BOGDY_PRESENT_SIG: [u8; 18] = [
    0x48, 0x8D, 0x95, 0x98, 0x00, 0x00, 0x00,
    0x41, 0xB8, 0x01, 0x00, 0x00, 0x00,
    0xE8, 0xC8, 0x40, 0x76, 0x00,
];

// ---- Shared Render Snapshot ----
#[derive(Clone, Copy)]
pub struct RenderSnapshot {
    pub active: bool,
    pub start_qpc: f64,
    pub anchor_pos: Vec3,
    pub anchor_fwd: Vec3,
    pub anchor_right: Vec3,
    pub t: f32,
    pub eclipse: f32,
    pub charge: f32,
    pub fire: f32,
    pub beam_progress: f32,
    pub boom: f32,
    pub flash: f32,
    pub fade_out: f32,
    pub cam_pos: Vec3,
    pub cam_right: Vec3,
    pub cam_up: Vec3,
    pub cam_fwd: Vec3,
    pub tan_half_fov: f32,
    pub ds_center: Vec3,
    pub ds_radius: f32,
    pub ds_rot: Quat,
    pub impact_pos: Vec3,
    pub fireball_radius: f32,
    pub shock_radius: f32,
    pub sun_dir: Vec3,
    pub sun_color: [f32; 3],
    pub day_factor: f32,
}

impl Default for RenderSnapshot {
    fn default() -> Self {
        Self {
            active: false,
            start_qpc: 0.0,
            anchor_pos: Vec3::new(0.0, 0.0, 0.0),
            anchor_fwd: Vec3::new(0.0, 1.0, 0.0),
            anchor_right: Vec3::new(1.0, 0.0, 0.0),
            t: 0.0, eclipse: 0.0, charge: 0.0, fire: 0.0, beam_progress: 0.0, boom: 0.0, flash: 0.0, fade_out: 1.0,
            cam_pos: Vec3::new(0.0, 0.0, 0.0),
            cam_right: Vec3::new(1.0, 0.0, 0.0),
            cam_up: Vec3::new(0.0, 0.0, 1.0),
            cam_fwd: Vec3::new(0.0, 1.0, 0.0),
            tan_half_fov: 0.5,
            ds_center: Vec3::new(0.0, 12000.0, 4000.0),
            ds_radius: 2200.0,
            ds_rot: Quat::identity(),
            impact_pos: Vec3::new(0.0, 320.0, 0.0),
            fireball_radius: 0.0,
            shock_radius: 0.0,
            sun_dir: Vec3::new(0.52, -0.36, 0.77),
            sun_color: [1.14, 1.08, 1.00],
            day_factor: 1.0,
        }
    }
}

static RENDER_ACTIVE: AtomicBool = AtomicBool::new(false);
static RENDER_SNAP: Mutex<RenderSnapshot> = Mutex::new(RenderSnapshot {
    active: false,
    start_qpc: 0.0,
    anchor_pos: Vec3 { x: 0.0, y: 0.0, z: 0.0, w: 0.0 },
    anchor_fwd: Vec3 { x: 0.0, y: 1.0, z: 0.0, w: 0.0 },
    anchor_right: Vec3 { x: 1.0, y: 0.0, z: 0.0, w: 0.0 },
    t: 0.0, eclipse: 0.0, charge: 0.0, fire: 0.0, beam_progress: 0.0, boom: 0.0, flash: 0.0, fade_out: 1.0,
    cam_pos: Vec3 { x: 0.0, y: 0.0, z: 0.0, w: 0.0 },
    cam_right: Vec3 { x: 1.0, y: 0.0, z: 0.0, w: 0.0 },
    cam_up: Vec3 { x: 0.0, y: 0.0, z: 1.0, w: 0.0 },
    cam_fwd: Vec3 { x: 0.0, y: 1.0, z: 0.0, w: 0.0 },
    tan_half_fov: 0.5,
    ds_center: Vec3 { x: 0.0, y: 12000.0, z: 4000.0, w: 0.0 },
    ds_radius: 2200.0,
    ds_rot: Quat { x: 0.0, y: 0.0, z: 0.0, w: 1.0 },
    impact_pos: Vec3 { x: 0.0, y: 320.0, z: 0.0, w: 0.0 },
    fireball_radius: 0.0,
    shock_radius: 0.0,
    sun_dir: Vec3 { x: 0.52, y: -0.36, z: 0.77, w: 0.0 },
    sun_color: [1.14, 1.08, 1.00],
    day_factor: 1.0,
});
static ASSET_DIR: Mutex<PathBuf> = Mutex::new(PathBuf::new());

pub fn set_asset_dir(p: PathBuf) {
    if let Ok(mut g) = ASSET_DIR.lock() { *g = p; }
}

pub fn publish_snapshot(snap: RenderSnapshot) {
    if let Ok(mut g) = RENDER_SNAP.lock() { *g = snap; }
    RENDER_ACTIVE.store(snap.active, Ordering::Release);
}

// ---- Constant Buffer (256 bytes) ----
#[repr(C, align(256))]
#[derive(Clone, Copy)]
struct DrawCB {
    cam_pos: [f32; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    cam_fwd: [f32; 4],
    proj_params: [f32; 4],
    obj_pos_rad: [f32; 4],
    obj_x: [f32; 4],
    obj_y: [f32; 4],
    obj_z: [f32; 4],
    sun_dir_int: [f32; 4],
    color_a: [f32; 4],
    color_b: [f32; 4],
    dish_world: [f32; 4],
    screen_info: [f32; 4],
    env_light: [f32; 4], // xyz = real GTA 6 time-of-day sun/moon color, w = day_factor (0..1)
    shadow_dir: [f32; 4], // xyz = normalized 3D shadow-casting light dir through Death Star, w = fade_out
}
const _: () = assert!(core::mem::size_of::<DrawCB>() == 256);

struct GpuMesh {
    vb: *mut c_void,
    ib: *mut c_void,
    vbv: D3D12_VERTEX_BUFFER_VIEW,
    ibv: D3D12_INDEX_BUFFER_VIEW,
    index_count: u32,
}

const FRAME_SLOTS: usize = 6; // generous ring so in-flight frames never collide
const MAX_DRAWS_PER_FRAME: usize = 128;
const CB_FRAME_BYTES: usize = MAX_DRAWS_PER_FRAME * 256;

struct InEngineRenderer {
    device: *mut c_void,
    root_sig: *mut c_void,
    pso_eclipse: *mut c_void,
    pso_death_star: *mut c_void,
    pso_laser: *mut c_void,
    pso_fireball: *mut c_void,
    rtv_format: u32,

    frame_slot: usize,
    rtv_heap: *mut c_void,
    dsv_heap: *mut c_void,
    srv_heap: *mut c_void, // t0=color_copy, t1=tex_hull, t2=tex_dish, t3=scene_depth_copy
    srv_inc: usize,

    cb_buf: *mut c_void,
    cb_mapped: *mut u8,
    cb_gpu_base: u64,

    // Color-buffer-sized private targets (works even when HUDLess lacks ALLOW_RENDER_TARGET!)
    width: u32,
    height: u32,
    color_copy: *mut c_void,
    render_out: *mut c_void,
    depth_buf: *mut c_void,

    // Captured GTA 6 scene depth copy (t3)
    scene_depth_copy: *mut c_void,
    scene_depth_w: u32,
    scene_depth_h: u32,
    scene_depth_typeless_fmt: u32,
    has_scene_depth: bool,

    // Static textures (upload buffers kept alive cleanly so zero fence stall!)
    tex_hull: *mut c_void,
    tex_dish: *mut c_void,
    upload_keep: Vec<*mut c_void>,

    // Static 3D meshes
    mesh_ds: GpuMesh,
    mesh_cyl: GpuMesh,
    mesh_sphere: GpuMesh,
    mesh_torus: GpuMesh,

    dish_dir: Vec3,
    dish_pit_proj: f32,
    dish_rim_proj: f32,
    dish_rim_rad: f32,
}

unsafe impl Send for InEngineRenderer {}

static RENDERER: Mutex<Option<InEngineRenderer>> = Mutex::new(None);
static RENDERER_FAILED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
struct SlLiveCamera {
    valid: bool,
    pos: Vec3,
    right: Vec3,
    up: Vec3,
    fwd: Vec3,
    inv_tan_x: f32,
    inv_tan_y: f32,
    near_z: f32,
    aspect: f32,
}

static SL_LIVE_CAM: Mutex<SlLiveCamera> = Mutex::new(SlLiveCamera {
    valid: false,
    pos: Vec3 { x: 0.0, y: 0.0, z: 0.0, w: 0.0 },
    right: Vec3 { x: 1.0, y: 0.0, z: 0.0, w: 0.0 },
    up: Vec3 { x: 0.0, y: 0.0, z: 1.0, w: 0.0 },
    fwd: Vec3 { x: 0.0, y: 1.0, z: 0.0, w: 0.0 },
    inv_tan_x: 1.0,
    inv_tan_y: 1.77,
    near_z: 0.15,
    aspect: 1.7777,
});

static HOOKS_INSTALLED: AtomicBool = AtomicBool::new(false);
static ORIG_SL_SET_TAG: AtomicUsize = AtomicUsize::new(0);
static ORIG_SL_SET_CONSTANTS: AtomicUsize = AtomicUsize::new(0);
static ORIG_RESOURCE_BARRIER_FN: AtomicUsize = AtomicUsize::new(0);
static VICTORY_DEVICE: AtomicUsize = AtomicUsize::new(0);
static LOGGED_TAG_MASK: AtomicU32 = AtomicU32::new(0);
static LOGGED_CONST_ONCE: AtomicBool = AtomicBool::new(false);
static LOGGED_PRESENT_ONCE: AtomicBool = AtomicBool::new(false);
static LOGGED_DRAW_ONCE: AtomicBool = AtomicBool::new(false);

type FnSlSetTagForFrame = unsafe extern "system" fn(*const c_void, *const c_void, *const SlResourceTag, u32, *mut c_void) -> i32;
type FnSlSetConstants = unsafe extern "system" fn(*const u8, *const c_void, *const c_void) -> i32;
type FnBogdyResourceBarrier = unsafe extern "system" fn(*mut c_void, *const D3D12_RESOURCE_BARRIER, usize);

fn depth_typeless_and_srv(fmt: u32) -> Option<(u32, u32)> {
    match fmt {
        DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_R32_TYPELESS | DXGI_FORMAT_R32_FLOAT => {
            Some((DXGI_FORMAT_R32_TYPELESS, DXGI_FORMAT_R32_FLOAT))
        }
        DXGI_FORMAT_D32_FLOAT_S8X24_UINT | DXGI_FORMAT_R32G8X24_TYPELESS | DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS => {
            Some((DXGI_FORMAT_R32G8X24_TYPELESS, DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS))
        }
        DXGI_FORMAT_D24_UNORM_S8_UINT | DXGI_FORMAT_R24G8_TYPELESS | DXGI_FORMAT_R24_UNORM_X8_TYPELESS => {
            Some((DXGI_FORMAT_R24G8_TYPELESS, DXGI_FORMAT_R24_UNORM_X8_TYPELESS))
        }
        DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_R16_TYPELESS | DXGI_FORMAT_R16_UNORM => {
            Some((DXGI_FORMAT_R16_TYPELESS, DXGI_FORMAT_R16_UNORM))
        }
        _ => None,
    }
}

fn srv_format_for_color(fmt: u32) -> u32 {
    fmt
}

// Hook 0 (`slSetConstants` in sl.interposer.dll):
// Captures GTA 6's EXACT per-frame GPU camera basis (`cameraPos/Right/Up/Fwd`, `cameraViewToClip`, `cameraNear`)
// for the exact frame being presented — ZERO frame lag when turning the camera!
unsafe extern "system" fn hooked_sl_set_constants(
    values: *const u8,
    frame: *const c_void,
    viewport: *const c_void,
) -> i32 {
    if !values.is_null() {
        let rf = |off: usize| ptr::read_unaligned(values.add(off) as *const f32);
        let m00 = rf(0x020).abs();
        let m11 = rf(0x034).abs();
        let pos = Vec3::new(rf(0x178), rf(0x17C), rf(0x180));
        let up = Vec3::new(rf(0x184), rf(0x188), rf(0x18C));
        let right = Vec3::new(rf(0x190), rf(0x194), rf(0x198));
        let fwd = Vec3::new(rf(0x19C), rf(0x1A0), rf(0x1A4));
        let near_z = rf(0x1A8);
        let fov_rad = rf(0x1B0);
        let aspect_in = rf(0x1B4);

        let inv_tan_y = if m11 > 0.1 && m11 < 20.0 {
            m11
        } else if fov_rad > 0.05 && fov_rad < 3.0 {
            1.0 / (fov_rad * 0.5).tan().max(0.05)
        } else {
            0.0
        };
        let aspect = if aspect_in > 0.5 && aspect_in < 5.0 {
            aspect_in
        } else if m00 > 0.05 && inv_tan_y > 0.1 {
            inv_tan_y / m00
        } else {
            16.0 / 9.0
        };
        let inv_tan_x = if m00 > 0.05 && m00 < 20.0 {
            m00
        } else {
            inv_tan_y / aspect
        };

        let ok = inv_tan_y > 0.1
            && inv_tan_x > 0.05
            && fwd.len_sq() > 0.5
            && right.len_sq() > 0.5
            && up.len_sq() > 0.5
            && pos.x.is_finite()
            && pos.y.is_finite()
            && pos.z.is_finite();

        if ok {
            let cam = SlLiveCamera {
                valid: true,
                pos,
                right: right.norm(),
                up: up.norm(),
                fwd: fwd.norm(),
                inv_tan_x,
                inv_tan_y,
                near_z: if near_z > 0.01 && near_z < 5.0 { near_z } else { 0.15 },
                aspect,
            };
            if let Ok(mut g) = SL_LIVE_CAM.lock() {
                *g = cam;
            }
            if !LOGGED_CONST_ONCE.swap(true, Ordering::Relaxed) {
                log_msg(&format!(
                    "slSetConstants ZERO-LAG camera LIVE: pos=({:.1},{:.1},{:.1}) fwd=({:.2},{:.2},{:.2}) right=({:.2},{:.2},{:.2}) up=({:.2},{:.2},{:.2}) m00={:.3} m11={:.3} near={:.3}",
                    cam.pos.x, cam.pos.y, cam.pos.z,
                    cam.fwd.x, cam.fwd.y, cam.fwd.z,
                    cam.right.x, cam.right.y, cam.right.z,
                    cam.up.x, cam.up.y, cam.up.z,
                    cam.inv_tan_x, cam.inv_tan_y, cam.near_z
                ));
            }
        }
    }

    let orig: FnSlSetConstants = core::mem::transmute(ORIG_SL_SET_CONSTANTS.load(Ordering::Acquire));
    orig(values, frame, viewport)
}

// Hook 1 (`slSetTagForFrame` in sl.interposer.dll):
// Captures `buf_type == 0` (1120x624 real GTA 6 scene depth) into `scene_depth_copy` on every active frame!
unsafe extern "system" fn hooked_sl_set_tag_for_frame(
    frame: *const c_void,
    viewport: *const c_void,
    tags: *const SlResourceTag,
    num_tags: u32,
    cmd_buffer: *mut c_void,
) -> i32 {
    if !tags.is_null() && num_tags > 0 && num_tags <= 32 && !cmd_buffer.is_null() {
        let mut depth_tag: Option<(*mut c_void, u32)> = None;

        for i in 0..(num_tags as usize) {
            let tag = &*tags.add(i);
            if tag.resource.is_null() { continue; }
            let res = &*tag.resource;
            if res.native.is_null() { continue; }

            if tag.buf_type < 16 {
                let bit = 1u32 << tag.buf_type;
                if (LOGGED_TAG_MASK.fetch_or(bit, Ordering::Relaxed) & bit) == 0 {
                    let desc = res_get_desc(res.native);
                    log_msg(&format!(
                        "SL tag buf_type={} {}x{} fmt={} state=0x{:X} flags=0x{:X}",
                        tag.buf_type, desc.width, desc.height, desc.format, res.state, desc.flags
                    ));
                }
            }

            if tag.buf_type == 0 && res.state != u32::MAX {
                depth_tag = Some((res.native, res.state));
            }
        }

        if RENDER_ACTIVE.load(Ordering::Acquire) && !RENDERER_FAILED.load(Ordering::Relaxed) {
            if let Some((d_res, d_state)) = depth_tag {
                if let Ok(mut guard) = RENDERER.lock() {
                    if let Some(r) = guard.as_mut() {
                        r.capture_depth_on_cmdlist(cmd_buffer, d_res, d_state);
                    }
                }
            }
        }
    }

    let orig: FnSlSetTagForFrame = core::mem::transmute(ORIG_SL_SET_TAG.load(Ordering::Acquire));
    orig(frame, viewport, tags, num_tags, cmd_buffer)
}

// Shared live backbuffer draw invoked from BOTH Bogdy present hooks (main `0x4fb042` & fallback `0x576563`).
unsafe fn on_live_present_backbuffer(
    site_tag: &'static str,
    cl: *mut c_void,
    barriers: *const D3D12_RESOURCE_BARRIER,
    num_barriers: usize,
) {
    if cl.is_null() || barriers.is_null() || num_barriers != 1 {
        return;
    }
    let b = &*barriers;
    let backbuffer = b.transition.p_resource;
    let state_before = b.transition.state_before;

    if !LOGGED_PRESENT_ONCE.swap(true, Ordering::Relaxed) && !backbuffer.is_null() {
        let desc = res_get_desc(backbuffer);
        log_msg(&format!(
            "Present backbuffer hook LIVE ({}): {}x{} fmt={} state_before=0x{:X} flags=0x{:X}",
            site_tag, desc.width, desc.height, desc.format, state_before, desc.flags
        ));
    }

    if !backbuffer.is_null() && RENDER_ACTIVE.load(Ordering::Acquire) && !RENDERER_FAILED.load(Ordering::Relaxed) {
        if let Ok(mut guard) = RENDERER.lock() {
            if guard.is_none() {
                let vdev = VICTORY_DEVICE.load(Ordering::Acquire) as *mut c_void;
                if !vdev.is_null() {
                    let bdesc = res_get_desc(backbuffer);
                    match InEngineRenderer::create(vdev, cl, bdesc.width as u32, bdesc.height, bdesc.format) {
                        Ok(r) => {
                            log_msg(&format!(
                                "In-Engine Backbuffer 3D renderer ready ({}x{}, fmt={}, tris=33447)",
                                r.width, r.height, r.rtv_format
                            ));
                            *guard = Some(r);
                        }
                        Err(e) => {
                            log_msg(&format!("InEngineRenderer init failed: {}", e));
                            RENDERER_FAILED.store(true, Ordering::Release);
                        }
                    }
                }
            }

            if let Some(r) = guard.as_mut() {
                if let Ok(snap_g) = RENDER_SNAP.lock() {
                    if snap_g.active {
                        let mut snap = *snap_g;
                        drop(snap_g);
                        // Re-evaluate Death Star trajectory & phase curves on the GPU present thread using exact live QPC!
                        // Eliminates 100% of async script-thread jitter/stutter!
                        if snap.start_qpc > 0.0 {
                            let live_t = ((crate::qpc_now() - snap.start_qpc) as f32).clamp(0.0, crate::TOTAL_DUR);
                            let ev = crate::eval_sequence(live_t, snap.anchor_pos, snap.anchor_fwd, snap.anchor_right, snap.impact_pos);
                            snap.t = ev.t;
                            snap.eclipse = ev.eclipse;
                            snap.charge = ev.charge;
                            snap.fire = ev.fire;
                            snap.beam_progress = ev.beam_progress;
                            snap.boom = ev.boom;
                            snap.flash = ev.flash;
                            snap.fade_out = ev.fade_out;
                            snap.ds_center = ev.ds_center;
                            snap.ds_radius = ev.ds_radius;
                            snap.ds_rot = ev.ds_rot;
                            snap.fireball_radius = ev.fireball_radius;
                            snap.shock_radius = ev.shock_radius;
                        }
                        r.render_into_color_on_cmdlist(cl, backbuffer, state_before, &snap);
                        if !LOGGED_DRAW_ONCE.swap(true, Ordering::Relaxed) {
                            log_msg(&format!(
                                "First 3D Death Star frame drawn onto LIVE backbuffer ({}, has_depth={}, depth={}x{}, cam=({:.1},{:.1},{:.1}) fwd=({:.2},{:.2},{:.2}) ds=({:.0},{:.0},{:.0}) r={:.0})",
                                site_tag, r.has_scene_depth, r.scene_depth_w, r.scene_depth_h,
                                snap.cam_pos.x, snap.cam_pos.y, snap.cam_pos.z,
                                snap.cam_fwd.x, snap.cam_fwd.y, snap.cam_fwd.z,
                                snap.ds_center.x, snap.ds_center.y, snap.ds_center.z, snap.ds_radius
                            ));
                        }
                    }
                }
            }
        }
    }
}

// Hook 2A (`victory-amd.exe + 0x4FB042` — MAIN present path, standard ID3D12GraphicsCommandList::ResourceBarrier ABI):
unsafe extern "system" fn hooked_main_present_barrier(
    cl: *mut c_void,
    num_barriers: u32,
    barriers: *const D3D12_RESOURCE_BARRIER,
) {
    on_live_present_backbuffer("main-0x4FB042", cl, barriers, num_barriers as usize);
    if !cl.is_null() && !barriers.is_null() && num_barriers > 0 {
        cmd_barriers(cl, slice::from_raw_parts(barriers, num_barriers as usize));
    }
}

// Hook 2B (`victory-amd.exe + 0x576563` — secondary present path, Bogdy wrapper ABI):
unsafe extern "system" fn hooked_present_barrier(
    cl: *mut c_void,
    barriers: *const D3D12_RESOURCE_BARRIER,
    num_barriers: usize,
) {
    on_live_present_backbuffer("fallback-0x576563", cl, barriers, num_barriers);
    let orig: FnBogdyResourceBarrier = core::mem::transmute(ORIG_RESOURCE_BARRIER_FN.load(Ordering::Acquire));
    orig(cl, barriers, num_barriers);
}

// ---- Clean W^X 14-byte detour & near-±2GB trampoline allocator ----
unsafe fn write_abs_jmp14(dst: *mut u8, target: usize) {
    let mut buf = [0u8; 14];
    buf[0] = 0xFF;
    buf[1] = 0x25;
    buf[6..14].copy_from_slice(&(target as u64).to_le_bytes());
    ptr::copy_nonoverlapping(buf.as_ptr(), dst, 14);
}

unsafe fn alloc_near_page(anchor: usize) -> *mut u8 {
    let min_addr = anchor.saturating_sub(0x7000_0000).max(0x10000);
    let max_addr = anchor.saturating_add(0x7000_0000);
    let mut probe = (anchor & !0xFFFF) + 0x10000;
    for dir in 0..2 {
        if dir == 1 {
            probe = (anchor & !0xFFFF).saturating_sub(0x10000);
        }
        while probe >= min_addr && probe <= max_addr {
            let mut mbi: MemoryBasicInformation = core::mem::zeroed();
            if VirtualQuery(probe as *const c_void, &mut mbi, core::mem::size_of::<MemoryBasicInformation>()) == 0 {
                break;
            }
            if mbi.state == MEM_FREE && mbi.region_size >= 0x10000 {
                let cand = if dir == 0 {
                    (mbi.base_address + 0xFFFF) & !0xFFFF
                } else {
                    (mbi.base_address + mbi.region_size - 0x10000) & !0xFFFF
                };
                if cand >= min_addr && cand <= max_addr {
                    let p = VirtualAlloc(cand as *mut c_void, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) as *mut u8;
                    if !p.is_null() {
                        return p;
                    }
                }
            }
            if dir == 0 {
                let next = mbi.base_address.saturating_add(mbi.region_size);
                if next <= probe { break; }
                probe = next;
            } else {
                if mbi.base_address < 0x10000 { break; }
                probe = mbi.base_address - 0x10000;
            }
        }
    }
    ptr::null_mut()
}

pub unsafe extern "system" fn streamline_hook_thread(_param: *mut c_void) -> u32 {
    if HOOKS_INSTALLED.load(Ordering::Acquire) {
        return 0;
    }

    let bogdy = GetModuleHandleA(b"victory-amd.exe\0".as_ptr()) as usize;
    let vodka = GetModuleHandleA(b"vodka.exe\0".as_ptr()) as usize;

    let mut game_dev: *mut c_void = ptr::null_mut();
    let mut sl_base: usize = 0;

    for _ in 0..400 {
        if game_dev.is_null() {
            if bogdy != 0 {
                let p = *((bogdy + 0x13F_4C08) as *const usize);
                if p > 0x10000 { game_dev = p as *mut c_void; }
            } else if vodka != 0 {
                let p = *((vodka + 0x1B1_7848) as *const usize);
                if p > 0x10000 { game_dev = p as *mut c_void; }
            }
        }
        if sl_base == 0 {
            sl_base = GetModuleHandleA(b"sl.interposer.dll\0".as_ptr()) as usize;
        }
        if !game_dev.is_null() && sl_base != 0 {
            break;
        }
        Sleep(100);
    }

    if game_dev.is_null() {
        log_msg(&format!("Hook wait failed (dev=0x{:X} sl=0x{:X})", game_dev as usize, sl_base));
        return 0;
    }
    VICTORY_DEVICE.store(game_dev as usize, Ordering::Release);

    // 1. Install Streamline `slSetConstants` (0-frame-lag camera) & `slSetTagForFrame` (real 1120x624 depth) hooks
    if sl_base != 0 {
        let addr_const = sl_base + SL_RVA_SET_CONSTANTS;
        if slice::from_raw_parts(addr_const as *const u8, SL_PROLOGUE_SET_CONSTANTS.len()) == SL_PROLOGUE_SET_CONSTANTS {
            let page = VirtualAlloc(ptr::null_mut(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) as *mut u8;
            if !page.is_null() {
                ptr::copy_nonoverlapping(SL_PROLOGUE_SET_CONSTANTS.as_ptr(), page, SL_PROLOGUE_SET_CONSTANTS.len());
                write_abs_jmp14(page.add(SL_PROLOGUE_SET_CONSTANTS.len()), addr_const + SL_PROLOGUE_SET_CONSTANTS.len());
                ORIG_SL_SET_CONSTANTS.store(page as usize, Ordering::Release);
                let mut old_p: u32 = 0;
                if VirtualProtect(page as *mut c_void, 4096, PAGE_EXECUTE_READ, &mut old_p) != 0 {
                    FlushInstructionCache(GetCurrentProcess(), page as *const c_void, 4096);
                    let mut old: u32 = 0;
                    if VirtualProtect(addr_const as *mut c_void, SL_PROLOGUE_SET_CONSTANTS.len(), PAGE_EXECUTE_READWRITE, &mut old) != 0 {
                        write_abs_jmp14(addr_const as *mut u8, hooked_sl_set_constants as *const () as usize);
                        *((addr_const + 14) as *mut u8) = 0x90;
                        let mut unused: u32 = 0;
                        VirtualProtect(addr_const as *mut c_void, SL_PROLOGUE_SET_CONSTANTS.len(), old, &mut unused);
                        FlushInstructionCache(GetCurrentProcess(), addr_const as *const c_void, SL_PROLOGUE_SET_CONSTANTS.len());
                        log_msg(&format!("Hooked slSetConstants at 0x{:X} for zero-lag GPU camera", addr_const));
                    }
                }
            }
        } else {
            log_msg("slSetConstants prologue mismatch");
        }

        let addr_tag = sl_base + SL_RVA_SET_TAG_FOR_FRAME;
        if slice::from_raw_parts(addr_tag as *const u8, SL_PROLOGUE_SET_TAG.len()) == SL_PROLOGUE_SET_TAG {
            let page = VirtualAlloc(ptr::null_mut(), 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) as *mut u8;
            if !page.is_null() {
                ptr::copy_nonoverlapping(SL_PROLOGUE_SET_TAG.as_ptr(), page, SL_PROLOGUE_SET_TAG.len());
                write_abs_jmp14(page.add(SL_PROLOGUE_SET_TAG.len()), addr_tag + SL_PROLOGUE_SET_TAG.len());
                ORIG_SL_SET_TAG.store(page as usize, Ordering::Release);
                let mut old_p: u32 = 0;
                if VirtualProtect(page as *mut c_void, 4096, PAGE_EXECUTE_READ, &mut old_p) != 0 {
                    FlushInstructionCache(GetCurrentProcess(), page as *const c_void, 4096);
                    let mut old: u32 = 0;
                    if VirtualProtect(addr_tag as *mut c_void, SL_PROLOGUE_SET_TAG.len(), PAGE_EXECUTE_READWRITE, &mut old) != 0 {
                        write_abs_jmp14(addr_tag as *mut u8, hooked_sl_set_tag_for_frame as *const () as usize);
                        *((addr_tag + 14) as *mut u8) = 0x90;
                        let mut unused: u32 = 0;
                        VirtualProtect(addr_tag as *mut c_void, SL_PROLOGUE_SET_TAG.len(), old, &mut unused);
                        FlushInstructionCache(GetCurrentProcess(), addr_tag as *const c_void, SL_PROLOGUE_SET_TAG.len());
                        log_msg(&format!("Hooked slSetTagForFrame at 0x{:X} for scene depth", addr_tag));
                    }
                }
            }
        } else {
            log_msg("slSetTagForFrame prologue mismatch (depth occlusion unavailable)");
        }
    }

    // 2. Patch BOTH Bogdy present backbuffer barrier sites:
    //    - 2A: MAIN present path (`victory-amd.exe + 0x4FB042`, 6-byte `call [rax+0xd0]` -> `E8 rel32; 90`)
    //    - 2B: Fallback present path (`victory-amd.exe + 0x576563`, 5-byte `call 0xcda630` -> `E8 rel32`)
    if bogdy != 0 {
        let mut any_ok = false;

        let main_sig_addr = bogdy + BOGDY_RVA_MAIN_SIG;
        let main_call_addr = bogdy + BOGDY_RVA_MAIN_CALL;
        if slice::from_raw_parts(main_sig_addr as *const u8, BOGDY_MAIN_SIG.len()) == BOGDY_MAIN_SIG {
            let tramp = alloc_near_page(main_call_addr + 5);
            if !tramp.is_null() {
                let delta = (tramp as isize) - ((main_call_addr + 5) as isize);
                if delta >= i32::MIN as isize && delta <= i32::MAX as isize {
                    write_abs_jmp14(tramp, hooked_main_present_barrier as *const () as usize);
                    let mut old_p: u32 = 0;
                    if VirtualProtect(tramp as *mut c_void, 4096, PAGE_EXECUTE_READ, &mut old_p) != 0 {
                        FlushInstructionCache(GetCurrentProcess(), tramp as *const c_void, 4096);
                        let mut old: u32 = 0;
                        if VirtualProtect(main_call_addr as *mut c_void, 6, PAGE_EXECUTE_READWRITE, &mut old) != 0 {
                            let rel32 = (delta as i32).to_le_bytes();
                            *(main_call_addr as *mut u8) = 0xE8;
                            ptr::copy_nonoverlapping(rel32.as_ptr(), (main_call_addr + 1) as *mut u8, 4);
                            *((main_call_addr + 5) as *mut u8) = 0x90;
                            let mut unused: u32 = 0;
                            VirtualProtect(main_call_addr as *mut c_void, 6, old, &mut unused);
                            FlushInstructionCache(GetCurrentProcess(), main_call_addr as *const c_void, 6);
                            any_ok = true;
                            log_msg(&format!(
                                "Hooked Bogdy MAIN present barrier at 0x{:X} -> tramp 0x{:X} (dev=0x{:X})",
                                main_call_addr, tramp as usize, game_dev as usize
                            ));
                        }
                    }
                }
            }
        } else {
            log_msg("Bogdy MAIN present barrier signature mismatch at 0x4FB030");
        }

        let sig_addr = bogdy + BOGDY_RVA_PRESENT_SIG;
        let call_addr = bogdy + BOGDY_RVA_PRESENT_CALL;
        if slice::from_raw_parts(sig_addr as *const u8, BOGDY_PRESENT_SIG.len()) == BOGDY_PRESENT_SIG {
            let tramp = alloc_near_page(call_addr + 5);
            if !tramp.is_null() {
                let delta = (tramp as isize) - ((call_addr + 5) as isize);
                if delta >= i32::MIN as isize && delta <= i32::MAX as isize {
                    ORIG_RESOURCE_BARRIER_FN.store(bogdy + BOGDY_RVA_RESOURCE_BARRIER_FN, Ordering::Release);
                    write_abs_jmp14(tramp, hooked_present_barrier as *const () as usize);
                    let mut old_p: u32 = 0;
                    if VirtualProtect(tramp as *mut c_void, 4096, PAGE_EXECUTE_READ, &mut old_p) != 0 {
                        FlushInstructionCache(GetCurrentProcess(), tramp as *const c_void, 4096);
                        let mut old: u32 = 0;
                        if VirtualProtect(call_addr as *mut c_void, 5, PAGE_EXECUTE_READWRITE, &mut old) != 0 {
                            let rel32 = (delta as i32).to_le_bytes();
                            *(call_addr as *mut u8) = 0xE8;
                            ptr::copy_nonoverlapping(rel32.as_ptr(), (call_addr + 1) as *mut u8, 4);
                            let mut unused: u32 = 0;
                            VirtualProtect(call_addr as *mut c_void, 5, old, &mut unused);
                            FlushInstructionCache(GetCurrentProcess(), call_addr as *const c_void, 5);
                            any_ok = true;
                            log_msg(&format!(
                                "Hooked Bogdy fallback present barrier at 0x{:X} -> tramp 0x{:X}",
                                call_addr, tramp as usize
                            ));
                        }
                    }
                }
            }
        }

        if any_ok {
            HOOKS_INSTALLED.store(true, Ordering::Release);
        }
    }
    0
}

// ---- GPU Resource Creation & Procedural 3D Meshes ----
unsafe fn compile_hlsl(d3dc: FnD3DCompile, ep: &[u8], target: &[u8]) -> Result<*mut c_void, String> {
    let mut code = ptr::null_mut();
    let mut err = ptr::null_mut();
    let hr = d3dc(
        SHADER_SRC.as_ptr() as *const c_void, SHADER_SRC.len(),
        b"death_star.hlsl\0".as_ptr(), ptr::null(), ptr::null(),
        ep.as_ptr(), target.as_ptr(), 1 << 15, 0, &mut code, &mut err,
    );
    if !succeeded(hr) || code.is_null() {
        let mut msg = format!("hr=0x{:08X}", hr as u32);
        if !err.is_null() {
            let p = blob_ptr(err) as *const u8;
            let sz = blob_size(err);
            msg.push_str(": ");
            msg.push_str(core::str::from_utf8(slice::from_raw_parts(p, sz)).unwrap_or(""));
            com_release(err);
        }
        return Err(msg);
    }
    if !err.is_null() { com_release(err); }
    Ok(code)
}

unsafe fn create_upload_buffer(dev: *mut c_void, bytes: &[u8]) -> Result<*mut c_void, &'static str> {
    let heap = D3D12_HEAP_PROPERTIES { r#type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        width: bytes.len().max(256) as u64, height: 1, depth_or_array_size: 1, mip_levels: 1,
        format: DXGI_FORMAT_UNKNOWN, sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
        layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, flags: D3D12_RESOURCE_FLAG_NONE, ..Default::default()
    };
    let res = dev_create_committed_resource(dev, &heap, &desc, D3D12_RESOURCE_STATE_GENERIC_READ, ptr::null());
    if res.is_null() { return Err("CreateCommittedResource(upload) failed"); }
    let dst = res_map(res);
    if dst.is_null() { com_release(res); return Err("Map(upload) failed"); }
    ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
    res_unmap(res);
    Ok(res)
}

unsafe fn make_gpu_mesh(dev: *mut c_void, verts: &[u8], stride: u32, indices: &[u32]) -> Result<GpuMesh, &'static str> {
    let vb = create_upload_buffer(dev, verts)?;
    let ib_bytes = slice::from_raw_parts(indices.as_ptr() as *const u8, indices.len() * 4);
    let ib = create_upload_buffer(dev, ib_bytes)?;
    Ok(GpuMesh {
        vb, ib,
        vbv: D3D12_VERTEX_BUFFER_VIEW { buffer_location: res_gpu_va(vb), size_in_bytes: verts.len() as u32, stride_in_bytes: stride },
        ibv: D3D12_INDEX_BUFFER_VIEW { buffer_location: res_gpu_va(ib), size_in_bytes: (indices.len() * 4) as u32, format: DXGI_FORMAT_R32_UINT },
        index_count: indices.len() as u32,
    })
}

fn build_cylinder_mesh() -> (Vec<[f32; 8]>, Vec<u32>) {
    let (segs, rings) = (32u32, 24u32);
    let mut verts = Vec::with_capacity(((segs + 1) * (rings + 1)) as usize);
    let mut idx = Vec::with_capacity((segs * rings * 6) as usize);
    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let (sa, ca) = (u * std::f32::consts::TAU).sin_cos();
            verts.push([ca, v, sa, ca, 0.0, sa, u, v]);
        }
    }
    let row = segs + 1;
    for r in 0..rings {
        for s in 0..segs {
            let a = r * row + s;
            idx.extend_from_slice(&[a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    (verts, idx)
}

fn build_sphere_mesh() -> (Vec<[f32; 8]>, Vec<u32>) {
    let (slices, stacks) = (40u32, 24u32);
    let mut verts = Vec::with_capacity(((slices + 1) * (stacks + 1)) as usize);
    let mut idx = Vec::with_capacity((slices * stacks * 6) as usize);
    for st in 0..=stacks {
        let v = st as f32 / stacks as f32;
        let (sp, cp) = (v * std::f32::consts::PI).sin_cos();
        for sl in 0..=slices {
            let u = sl as f32 / slices as f32;
            let (st_, ct) = (u * std::f32::consts::TAU).sin_cos();
            let (x, y, z) = (sp * ct, sp * st_, cp);
            verts.push([x, y, z, x, y, z, u, v]);
        }
    }
    let row = slices + 1;
    for st in 0..stacks {
        for sl in 0..slices {
            let a = st * row + sl;
            idx.extend_from_slice(&[a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    (verts, idx)
}

fn build_torus_mesh() -> (Vec<[f32; 8]>, Vec<u32>) {
    let (maj, min, r_tube) = (48u32, 16u32, 0.14f32);
    let mut verts = Vec::with_capacity(((maj + 1) * (min + 1)) as usize);
    let mut idx = Vec::with_capacity((maj * min * 6) as usize);
    for i in 0..=maj {
        let u = i as f32 / maj as f32;
        let (sa, ca) = (u * std::f32::consts::TAU).sin_cos();
        for j in 0..=min {
            let v = j as f32 / min as f32;
            let (sb, cb) = (v * std::f32::consts::TAU).sin_cos();
            let rr = 1.0 + r_tube * cb;
            verts.push([rr * ca, rr * sa, r_tube * sb, cb * ca, cb * sa, sb, u, v]);
        }
    }
    let row = min + 1;
    for i in 0..maj {
        for j in 0..min {
            let a = i * row + j;
            idx.extend_from_slice(&[a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    (verts, idx)
}

unsafe fn upload_raw_rgba_tex(
    dev: *mut c_void, cl: *mut c_void, path: &PathBuf,
    srv_cpu: D3D12_CPU_DESCRIPTOR_HANDLE, uploads: &mut Vec<*mut c_void>,
) -> Result<*mut c_void, String> {
    let bytes = fs::read(path).map_err(|e| format!("read {:?}: {}", path, e))?;
    if bytes.len() < 8 { return Err("raw tex too small".into()); }
    let w = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
    let h = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let pixels = &bytes[8..];
    let row_bytes = (w as usize) * 4;
    let row_pitch = (row_bytes + 255) & !255;
    if pixels.len() < row_bytes * (h as usize) { return Err("raw tex truncated".into()); }

    let def_heap = D3D12_HEAP_PROPERTIES { r#type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let tex_desc = D3D12_RESOURCE_DESC {
        dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        width: w as u64, height: h, depth_or_array_size: 1, mip_levels: 1,
        format: DXGI_FORMAT_R8G8B8A8_UNORM, sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
        layout: D3D12_TEXTURE_LAYOUT_UNKNOWN, flags: D3D12_RESOURCE_FLAG_NONE, ..Default::default()
    };
    let tex = dev_create_committed_resource(dev, &def_heap, &tex_desc, D3D12_RESOURCE_STATE_COPY_DEST, ptr::null());
    if tex.is_null() { return Err("CreateCommittedResource(tex) failed".into()); }

    let up_heap = D3D12_HEAP_PROPERTIES { r#type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
    let up_desc = D3D12_RESOURCE_DESC {
        dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        width: (row_pitch * (h as usize)) as u64, height: 1, depth_or_array_size: 1, mip_levels: 1,
        format: DXGI_FORMAT_UNKNOWN, sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
        layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, flags: D3D12_RESOURCE_FLAG_NONE, ..Default::default()
    };
    let up = dev_create_committed_resource(dev, &up_heap, &up_desc, D3D12_RESOURCE_STATE_GENERIC_READ, ptr::null());
    if up.is_null() { com_release(tex); return Err("CreateCommittedResource(up) failed".into()); }
    let dst = res_map(up);
    if dst.is_null() { com_release(up); com_release(tex); return Err("Map(up) failed".into()); }
    for y in 0..(h as usize) {
        ptr::copy_nonoverlapping(pixels.as_ptr().add(y * row_bytes), dst.add(y * row_pitch), row_bytes);
    }
    res_unmap(up);

    let dst_loc = D3D12_TEXTURE_COPY_LOCATION { p_resource: tex, r#type: 0, _pad: 0, u: D3D12_TEXTURE_COPY_LOCATION_UNION { subresource_index: 0 } };
    let src_loc = D3D12_TEXTURE_COPY_LOCATION {
        p_resource: up, r#type: 1, _pad: 0,
        u: D3D12_TEXTURE_COPY_LOCATION_UNION {
            placed_footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                offset: 0,
                footprint: D3D12_SUBRESOURCE_FOOTPRINT { format: DXGI_FORMAT_R8G8B8A8_UNORM, width: w, height: h, depth: 1, row_pitch: row_pitch as u32 },
                _pad: 0,
            },
        },
    };
    cmd_copy_texture_region(cl, &dst_loc, &src_loc);
    cmd_barriers(cl, &[transition_barrier(tex, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)]);

    let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
        format: DXGI_FORMAT_R8G8B8A8_UNORM, view_dimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        shader_4_component_mapping: D3D12_SHADER_COMPONENT_MAPPING_DEFAULT, most_detailed_mip: 0, mip_levels: 1, ..Default::default()
    };
    dev_create_srv(dev, tex, &srv_desc, srv_cpu);
    uploads.push(up);
    Ok(tex)
}

impl InEngineRenderer {
    unsafe fn create(dev: *mut c_void, cl: *mut c_void, width: u32, height: u32, rtv_format: u32) -> Result<Self, String> {
        let add_ref: unsafe extern "system" fn(*mut c_void) -> u32 = core::mem::transmute(*vtbl(dev).add(1));
        add_ref(dev);

        let d3d12_dll = LoadLibraryA(b"d3d12.dll\0".as_ptr());
        let d3dc_dll = LoadLibraryA(b"d3dcompiler_47.dll\0".as_ptr());
        if d3d12_dll.is_null() || d3dc_dll.is_null() {
            return Err("d3d12.dll or d3dcompiler_47.dll missing".into());
        }
        let ser_rs: FnD3D12SerializeRootSignature = core::mem::transmute(GetProcAddress(d3d12_dll, b"D3D12SerializeRootSignature\0".as_ptr()));
        let d3dc: FnD3DCompile = core::mem::transmute(GetProcAddress(d3dc_dll, b"D3DCompile\0".as_ptr()));

        let srv_range = D3D12_DESCRIPTOR_RANGE {
            range_type: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            num_descriptors: 4, base_shader_register: 0, register_space: 0, offset_in_descriptors_from_table_start: 0,
        };
        let params = [
            D3D12_ROOT_PARAMETER {
                parameter_type: D3D12_ROOT_PARAMETER_TYPE_CBV, _pad: 0,
                u: D3D12_ROOT_PARAMETER_UNION { descriptor: D3D12_ROOT_DESCRIPTOR { shader_register: 0, register_space: 0 } },
                shader_visibility: D3D12_SHADER_VISIBILITY_ALL, _pad2: 0,
            },
            D3D12_ROOT_PARAMETER {
                parameter_type: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE, _pad: 0,
                u: D3D12_ROOT_PARAMETER_UNION { descriptor_table: D3D12_ROOT_DESCRIPTOR_TABLE { num_descriptor_ranges: 1, _pad: 0, p_descriptor_ranges: &srv_range } },
                shader_visibility: D3D12_SHADER_VISIBILITY_PIXEL, _pad2: 0,
            },
        ];
        let samplers = [
            D3D12_STATIC_SAMPLER_DESC {
                filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
                address_u: D3D12_TEXTURE_ADDRESS_MODE_WRAP, address_v: D3D12_TEXTURE_ADDRESS_MODE_WRAP, address_w: D3D12_TEXTURE_ADDRESS_MODE_WRAP,
                mip_lod_bias: 0.0, max_anisotropy: 1, comparison_func: 0, border_color: 0, min_lod: 0.0, max_lod: 1000.0,
                shader_register: 0, register_space: 0, shader_visibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
            D3D12_STATIC_SAMPLER_DESC {
                filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
                address_u: D3D12_TEXTURE_ADDRESS_MODE_CLAMP, address_v: D3D12_TEXTURE_ADDRESS_MODE_CLAMP, address_w: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
                mip_lod_bias: 0.0, max_anisotropy: 1, comparison_func: 0, border_color: 0, min_lod: 0.0, max_lod: 1000.0,
                shader_register: 1, register_space: 0, shader_visibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
            D3D12_STATIC_SAMPLER_DESC {
                filter: D3D12_FILTER_MIN_MAG_MIP_POINT,
                address_u: D3D12_TEXTURE_ADDRESS_MODE_CLAMP, address_v: D3D12_TEXTURE_ADDRESS_MODE_CLAMP, address_w: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
                mip_lod_bias: 0.0, max_anisotropy: 1, comparison_func: 0, border_color: 0, min_lod: 0.0, max_lod: 1000.0,
                shader_register: 2, register_space: 0, shader_visibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
        ];
        let rs_desc = D3D12_ROOT_SIGNATURE_DESC {
            num_parameters: params.len() as u32, _pad0: 0, p_parameters: params.as_ptr(),
            num_static_samplers: samplers.len() as u32, _pad1: 0, p_static_samplers: samplers.as_ptr(),
            flags: D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT, _pad2: 0,
        };
        let mut rs_blob = ptr::null_mut();
        let mut rs_err = ptr::null_mut();
        let hr = ser_rs(&rs_desc, 1, &mut rs_blob, &mut rs_err);
        if !rs_err.is_null() { com_release(rs_err); }
        if !succeeded(hr) || rs_blob.is_null() { return Err(format!("SerializeRootSignature hr=0x{:08X}", hr as u32)); }
        let root_sig = dev_create_root_signature(dev, rs_blob);
        com_release(rs_blob);
        if root_sig.is_null() { return Err("CreateRootSignature failed".into()); }

        let vs_full = compile_hlsl(d3dc, b"VS_Fullscreen\0", b"vs_5_0\0")?;
        let ps_ecli = compile_hlsl(d3dc, b"PS_Eclipse\0", b"ps_5_0\0")?;
        let vs_ds   = compile_hlsl(d3dc, b"VS_DeathStar\0", b"vs_5_0\0")?;
        let ps_ds   = compile_hlsl(d3dc, b"PS_DeathStar\0", b"ps_5_0\0")?;
        let vs_vol  = compile_hlsl(d3dc, b"VS_Volumetric\0", b"vs_5_0\0")?;
        let ps_las  = compile_hlsl(d3dc, b"PS_LaserBeam\0", b"ps_5_0\0")?;
        let ps_fire = compile_hlsl(d3dc, b"PS_Fireball\0", b"ps_5_0\0")?;

        let make_bc = |b: *mut c_void| D3D12_SHADER_BYTECODE { p_shader_bytecode: blob_ptr(b), bytecode_length: blob_size(b) };
        let empty_bc = D3D12_SHADER_BYTECODE { p_shader_bytecode: ptr::null(), bytecode_length: 0 };

        let opaque_blend = || { let mut bd = D3D12_BLEND_DESC::default(); bd.render_target[0].render_target_write_mask = 0xF; bd };
        let alpha_blend = || {
            let mut bd = D3D12_BLEND_DESC::default();
            bd.render_target[0] = D3D12_RENDER_TARGET_BLEND_DESC {
                blend_enable: 1, logic_op_enable: 0,
                src_blend: D3D12_BLEND_SRC_ALPHA, dest_blend: D3D12_BLEND_INV_SRC_ALPHA, blend_op: D3D12_BLEND_OP_ADD,
                src_blend_alpha: D3D12_BLEND_ONE, dest_blend_alpha: D3D12_BLEND_ZERO, blend_op_alpha: D3D12_BLEND_OP_ADD,
                logic_op: 0, render_target_write_mask: 0xF, _pad: [0; 3],
            };
            bd
        };
        let additive_blend = || {
            let mut bd = D3D12_BLEND_DESC::default();
            bd.render_target[0] = D3D12_RENDER_TARGET_BLEND_DESC {
                blend_enable: 1, logic_op_enable: 0,
                src_blend: D3D12_BLEND_ONE, dest_blend: D3D12_BLEND_ONE, blend_op: D3D12_BLEND_OP_ADD,
                src_blend_alpha: D3D12_BLEND_ONE, dest_blend_alpha: D3D12_BLEND_ONE, blend_op_alpha: D3D12_BLEND_OP_ADD,
                logic_op: 0, render_target_write_mask: 0xF, _pad: [0; 3],
            };
            bd
        };
        let rast_none = D3D12_RASTERIZER_DESC { fill_mode: D3D12_FILL_MODE_SOLID, cull_mode: D3D12_CULL_MODE_NONE, depth_clip_enable: 1, ..Default::default() };

        let mut rtv_formats = [0u32; 8];
        rtv_formats[0] = rtv_format;

        let mut pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            p_root_signature: root_sig,
            vs: make_bc(vs_full), ps: make_bc(ps_ecli), ds: empty_bc, hs: empty_bc, gs: empty_bc,
            stream_output: D3D12_STREAM_OUTPUT_DESC::default(),
            blend_state: opaque_blend(), sample_mask: u32::MAX, rasterizer_state: rast_none,
            depth_stencil_state: D3D12_DEPTH_STENCIL_DESC::default(),
            input_layout: D3D12_INPUT_LAYOUT_DESC { p_input_element_descs: ptr::null(), num_elements: 0, _pad: 0 },
            ib_strip_cut_value: 0, primitive_topology_type: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            num_render_targets: 1, rtv_formats, dsv_format: DXGI_FORMAT_D32_FLOAT,
            sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
            node_mask: 0, _pad_cache: 0, cached_pso: D3D12_CACHED_PIPELINE_STATE::default(), flags: 0, _pad_end: 0,
        };
        let (pso_eclipse, hr1) = dev_create_graphics_pso(dev, &pso_desc);
        if pso_eclipse.is_null() { return Err(format!("PSO eclipse hr=0x{:08X}", hr1 as u32)); }

        let ds_layout = [
            D3D12_INPUT_ELEMENT_DESC { semantic_name: b"POSITION\0".as_ptr(), semantic_index: 0, format: DXGI_FORMAT_R32G32B32_FLOAT, input_slot: 0, aligned_byte_offset: 0, input_slot_class: 0, instance_data_step_rate: 0 },
            D3D12_INPUT_ELEMENT_DESC { semantic_name: b"NORMAL\0".as_ptr(), semantic_index: 0, format: DXGI_FORMAT_R32G32B32_FLOAT, input_slot: 0, aligned_byte_offset: 12, input_slot_class: 0, instance_data_step_rate: 0 },
            D3D12_INPUT_ELEMENT_DESC { semantic_name: b"TEXCOORD\0".as_ptr(), semantic_index: 0, format: DXGI_FORMAT_R32G32_FLOAT, input_slot: 0, aligned_byte_offset: 24, input_slot_class: 0, instance_data_step_rate: 0 },
            D3D12_INPUT_ELEMENT_DESC { semantic_name: b"TEXCOORD\0".as_ptr(), semantic_index: 1, format: DXGI_FORMAT_R32_FLOAT, input_slot: 0, aligned_byte_offset: 32, input_slot_class: 0, instance_data_step_rate: 0 },
        ];
        pso_desc.vs = make_bc(vs_ds);
        pso_desc.ps = make_bc(ps_ds);
        pso_desc.blend_state = alpha_blend();
        pso_desc.depth_stencil_state = D3D12_DEPTH_STENCIL_DESC {
            depth_enable: 1, depth_write_mask: 1, depth_func: D3D12_COMPARISON_FUNC_GREATER_EQUAL, ..Default::default()
        };
        pso_desc.input_layout = D3D12_INPUT_LAYOUT_DESC { p_input_element_descs: ds_layout.as_ptr(), num_elements: ds_layout.len() as u32, _pad: 0 };
        let (pso_death_star, hr2) = dev_create_graphics_pso(dev, &pso_desc);
        if pso_death_star.is_null() { return Err(format!("PSO ds hr=0x{:08X}", hr2 as u32)); }

        let vol_layout = [
            D3D12_INPUT_ELEMENT_DESC { semantic_name: b"POSITION\0".as_ptr(), semantic_index: 0, format: DXGI_FORMAT_R32G32B32_FLOAT, input_slot: 0, aligned_byte_offset: 0, input_slot_class: 0, instance_data_step_rate: 0 },
            D3D12_INPUT_ELEMENT_DESC { semantic_name: b"NORMAL\0".as_ptr(), semantic_index: 0, format: DXGI_FORMAT_R32G32B32_FLOAT, input_slot: 0, aligned_byte_offset: 12, input_slot_class: 0, instance_data_step_rate: 0 },
            D3D12_INPUT_ELEMENT_DESC { semantic_name: b"TEXCOORD\0".as_ptr(), semantic_index: 0, format: DXGI_FORMAT_R32G32_FLOAT, input_slot: 0, aligned_byte_offset: 24, input_slot_class: 0, instance_data_step_rate: 0 },
        ];
        pso_desc.vs = make_bc(vs_vol);
        pso_desc.ps = make_bc(ps_las);
        pso_desc.blend_state = additive_blend();
        // Disable internal DS depth test on laser/fireball so the green beams, emitter orbs, and focal core
        // ALWAYS render cleanly IN FRONT OF the Death Star dish (real world buildings/trees/Jason still occlude via tex_depth!)
        pso_desc.depth_stencil_state = D3D12_DEPTH_STENCIL_DESC::default();
        pso_desc.input_layout = D3D12_INPUT_LAYOUT_DESC { p_input_element_descs: vol_layout.as_ptr(), num_elements: vol_layout.len() as u32, _pad: 0 };
        let (pso_laser, hr3) = dev_create_graphics_pso(dev, &pso_desc);
        if pso_laser.is_null() { return Err(format!("PSO laser hr=0x{:08X}", hr3 as u32)); }

        pso_desc.ps = make_bc(ps_fire);
        let (pso_fireball, hr4) = dev_create_graphics_pso(dev, &pso_desc);
        if pso_fireball.is_null() { return Err(format!("PSO fireball hr=0x{:08X}", hr4 as u32)); }

        for b in [vs_full, ps_ecli, vs_ds, ps_ds, vs_vol, ps_las, ps_fire] { com_release(b); }

        let rtv_heap = dev_create_descriptor_heap(dev, &D3D12_DESCRIPTOR_HEAP_DESC {
            r#type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, num_descriptors: 1, flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE, node_mask: 0,
        });
        let dsv_heap = dev_create_descriptor_heap(dev, &D3D12_DESCRIPTOR_HEAP_DESC {
            r#type: D3D12_DESCRIPTOR_HEAP_TYPE_DSV, num_descriptors: 1, flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE, node_mask: 0,
        });
        let srv_heap = dev_create_descriptor_heap(dev, &D3D12_DESCRIPTOR_HEAP_DESC {
            r#type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, num_descriptors: 4, flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, node_mask: 0,
        });
        let srv_inc = dev_get_descriptor_inc(dev, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);

        let cb_heap = D3D12_HEAP_PROPERTIES { r#type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
        let cb_desc = D3D12_RESOURCE_DESC {
            dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            width: (FRAME_SLOTS * CB_FRAME_BYTES) as u64, height: 1, depth_or_array_size: 1, mip_levels: 1,
            format: DXGI_FORMAT_UNKNOWN, sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
            layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR, flags: D3D12_RESOURCE_FLAG_NONE, ..Default::default()
        };
        let cb_buf = dev_create_committed_resource(dev, &cb_heap, &cb_desc, D3D12_RESOURCE_STATE_GENERIC_READ, ptr::null());
        if cb_buf.is_null() { return Err("CreateCommittedResource(CB) failed".into()); }
        let cb_mapped = res_map(cb_buf);
        let cb_gpu_base = res_gpu_va(cb_buf);

        let asset_dir = ASSET_DIR.lock().map(|g| g.clone()).unwrap_or_default();
        let ds_bytes = fs::read(asset_dir.join("death_star.ds1m")).map_err(|e| format!("read death_star.ds1m: {}", e))?;
        if ds_bytes.len() < 36 || &ds_bytes[0..4] != b"DS1M" { return Err("invalid death_star.ds1m".into()); }
        let vcount = u32::from_le_bytes(ds_bytes[4..8].try_into().unwrap()) as usize;
        let icount = u32::from_le_bytes(ds_bytes[8..12].try_into().unwrap()) as usize;
        let rf = |off: usize| f32::from_le_bytes(ds_bytes[off..off + 4].try_into().unwrap());
        let dish_dir = Vec3::new(rf(12), rf(16), rf(20)).norm();
        let dish_pit_proj = rf(24);
        let dish_rim_proj = rf(28);
        let dish_rim_rad = rf(32);

        let vb_start = 36;
        let vb_len = vcount * 36;
        let ib_start = vb_start + vb_len;
        let ds_indices: Vec<u32> = (0..icount)
            .map(|i| u32::from_le_bytes(ds_bytes[ib_start + i * 4..ib_start + i * 4 + 4].try_into().unwrap()))
            .collect();
        let mesh_ds = make_gpu_mesh(dev, &ds_bytes[vb_start..vb_start + vb_len], 36, &ds_indices).map_err(|e| e.to_string())?;

        let (cyl_v, cyl_i) = build_cylinder_mesh();
        let mesh_cyl = make_gpu_mesh(dev, slice::from_raw_parts(cyl_v.as_ptr() as *const u8, cyl_v.len() * 32), 32, &cyl_i).map_err(|e| e.to_string())?;
        let (sph_v, sph_i) = build_sphere_mesh();
        let mesh_sphere = make_gpu_mesh(dev, slice::from_raw_parts(sph_v.as_ptr() as *const u8, sph_v.len() * 32), 32, &sph_i).map_err(|e| e.to_string())?;
        let (tor_v, tor_i) = build_torus_mesh();
        let mesh_torus = make_gpu_mesh(dev, slice::from_raw_parts(tor_v.as_ptr() as *const u8, tor_v.len() * 32), 32, &tor_i).map_err(|e| e.to_string())?;

        // Record texture uploads straight onto victory-amd.exe's open cmd_list! Keep upload buffers alive (zero fence wait!).
        let srv_base = heap_cpu_start(srv_heap);
        let mut uploads = Vec::new();
        let tex_hull = upload_raw_rgba_tex(
            dev, cl, &asset_dir.join("ds_hull.raw"),
            D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_base.ptr + srv_inc * 1 }, &mut uploads,
        )?;
        let tex_dish = upload_raw_rgba_tex(
            dev, cl, &asset_dir.join("ds_dish.raw"),
            D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_base.ptr + srv_inc * 2 }, &mut uploads,
        )?;

        // Initial 1x1 dummy depth at slot 3 until first buf_type=0 copy runs
        let def_heap = D3D12_HEAP_PROPERTIES { r#type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let dummy_d_desc = D3D12_RESOURCE_DESC {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: 1, height: 1, depth_or_array_size: 1, mip_levels: 1,
            format: DXGI_FORMAT_R32_TYPELESS, sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
            layout: D3D12_TEXTURE_LAYOUT_UNKNOWN, flags: D3D12_RESOURCE_FLAG_NONE, ..Default::default()
        };
        let dummy_d = dev_create_committed_resource(dev, &def_heap, &dummy_d_desc, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, ptr::null());
        let dummy_d_srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
            format: DXGI_FORMAT_R32_FLOAT, view_dimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            shader_4_component_mapping: D3D12_SHADER_COMPONENT_MAPPING_DEFAULT, most_detailed_mip: 0, mip_levels: 1, ..Default::default()
        };
        dev_create_srv(dev, dummy_d, &dummy_d_srv, D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_base.ptr + srv_inc * 3 });

        let mut r = Self {
            device: dev, root_sig, pso_eclipse, pso_death_star, pso_laser, pso_fireball, rtv_format,
            frame_slot: 0, rtv_heap, dsv_heap, srv_heap, srv_inc,
            cb_buf, cb_mapped, cb_gpu_base,
            width: 0, height: 0, color_copy: ptr::null_mut(), render_out: ptr::null_mut(), depth_buf: ptr::null_mut(),
            scene_depth_copy: dummy_d, scene_depth_w: 1, scene_depth_h: 1, scene_depth_typeless_fmt: DXGI_FORMAT_R32_TYPELESS, has_scene_depth: false,
            tex_hull, tex_dish, upload_keep: uploads,
            mesh_ds, mesh_cyl, mesh_sphere, mesh_torus,
            dish_dir, dish_pit_proj, dish_rim_proj, dish_rim_rad,
        };
        r.ensure_color_targets(width, height, rtv_format)?;
        Ok(r)
    }

    unsafe fn ensure_color_targets(&mut self, w: u32, h: u32, fmt: u32) -> Result<(), String> {
        if self.width == w && self.height == h && !self.color_copy.is_null() && !self.render_out.is_null() {
            return Ok(());
        }
        let def_heap = D3D12_HEAP_PROPERTIES { r#type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };

        let copy_desc = D3D12_RESOURCE_DESC {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: w as u64, height: h, depth_or_array_size: 1, mip_levels: 1,
            format: fmt, sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
            layout: D3D12_TEXTURE_LAYOUT_UNKNOWN, flags: D3D12_RESOURCE_FLAG_NONE, ..Default::default()
        };
        let color_copy = dev_create_committed_resource(self.device, &def_heap, &copy_desc, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, ptr::null());
        if color_copy.is_null() { return Err("CreateCommittedResource(color_copy) failed".into()); }
        let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
            format: srv_format_for_color(fmt), view_dimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            shader_4_component_mapping: D3D12_SHADER_COMPONENT_MAPPING_DEFAULT, most_detailed_mip: 0, mip_levels: 1, ..Default::default()
        };
        dev_create_srv(self.device, color_copy, &srv_desc, heap_cpu_start(self.srv_heap));

        let out_desc = D3D12_RESOURCE_DESC {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: w as u64, height: h, depth_or_array_size: 1, mip_levels: 1,
            format: fmt, sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
            layout: D3D12_TEXTURE_LAYOUT_UNKNOWN, flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET, ..Default::default()
        };
        let render_out = dev_create_committed_resource(self.device, &def_heap, &out_desc, D3D12_RESOURCE_STATE_COPY_SOURCE, ptr::null());
        if render_out.is_null() { return Err("CreateCommittedResource(render_out) failed".into()); }
        dev_create_rtv(self.device, render_out, ptr::null(), heap_cpu_start(self.rtv_heap));

        let dsv_res_desc = D3D12_RESOURCE_DESC {
            dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            width: w as u64, height: h, depth_or_array_size: 1, mip_levels: 1,
            format: DXGI_FORMAT_D32_FLOAT, sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
            layout: D3D12_TEXTURE_LAYOUT_UNKNOWN, flags: D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL, ..Default::default()
        };
        let clear = D3D12_CLEAR_VALUE { format: DXGI_FORMAT_D32_FLOAT, depth: 0.0, stencil: 0, _pad: [0; 11] };
        let depth_buf = dev_create_committed_resource(self.device, &def_heap, &dsv_res_desc, D3D12_RESOURCE_STATE_DEPTH_WRITE, &clear);
        if depth_buf.is_null() { return Err("CreateCommittedResource(depth_buf) failed".into()); }
        let dsv_desc = D3D12_DEPTH_STENCIL_VIEW_DESC {
            format: DXGI_FORMAT_D32_FLOAT, view_dimension: D3D12_DSV_DIMENSION_TEXTURE2D, flags: 0, mip_slice: 0, _pad: [0; 2],
        };
        dev_create_dsv(self.device, depth_buf, &dsv_desc, heap_cpu_start(self.dsv_heap));

        self.color_copy = color_copy;
        self.render_out = render_out;
        self.depth_buf = depth_buf;
        self.width = w;
        self.height = h;
        Ok(())
    }

    unsafe fn capture_depth_on_cmdlist(&mut self, cl: *mut c_void, depth_res: *mut c_void, orig_state: u32) {
        let desc = res_get_desc(depth_res);
        let Some((typeless_fmt, srv_fmt)) = depth_typeless_and_srv(desc.format) else { return; };
        let w = desc.width as u32;
        let h = desc.height;
        if w < 64 || h < 64 { return; }

        if self.scene_depth_w != w || self.scene_depth_h != h || self.scene_depth_typeless_fmt != typeless_fmt || !self.has_scene_depth {
            let def_heap = D3D12_HEAP_PROPERTIES { r#type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
            let cdesc = D3D12_RESOURCE_DESC {
                dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                width: w as u64, height: h, depth_or_array_size: 1, mip_levels: 1,
                format: typeless_fmt, sample_desc: DXGI_SAMPLE_DESC { count: 1, quality: 0 },
                layout: D3D12_TEXTURE_LAYOUT_UNKNOWN, flags: D3D12_RESOURCE_FLAG_NONE, ..Default::default()
            };
            let copy = dev_create_committed_resource(self.device, &def_heap, &cdesc, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, ptr::null());
            if copy.is_null() { return; }
            let srv_base = heap_cpu_start(self.srv_heap);
            let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                format: srv_fmt, view_dimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                shader_4_component_mapping: D3D12_SHADER_COMPONENT_MAPPING_DEFAULT, most_detailed_mip: 0, mip_levels: 1, ..Default::default()
            };
            dev_create_srv(self.device, copy, &srv_desc, D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_base.ptr + self.srv_inc * 3 });
            self.scene_depth_copy = copy;
            self.scene_depth_w = w;
            self.scene_depth_h = h;
            self.scene_depth_typeless_fmt = typeless_fmt;
            self.has_scene_depth = true;
            log_msg(&format!("Bound REAL GTA 6 scene depth ({}x{}, fmt={} -> srv={})", w, h, desc.format, srv_fmt));
        }

        if (orig_state & D3D12_RESOURCE_STATE_COPY_SOURCE) == 0 {
            cmd_barriers(cl, &[
                transition_barrier(depth_res, orig_state, D3D12_RESOURCE_STATE_COPY_SOURCE),
                transition_barrier(self.scene_depth_copy, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
            ]);
        } else {
            cmd_barriers(cl, &[
                transition_barrier(self.scene_depth_copy, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
            ]);
        }
        cmd_copy_resource(cl, self.scene_depth_copy, depth_res);
        if (orig_state & D3D12_RESOURCE_STATE_COPY_SOURCE) == 0 {
            cmd_barriers(cl, &[
                transition_barrier(depth_res, D3D12_RESOURCE_STATE_COPY_SOURCE, orig_state),
                transition_barrier(self.scene_depth_copy, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),
            ]);
        } else {
            cmd_barriers(cl, &[
                transition_barrier(self.scene_depth_copy, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),
            ]);
        }
    }

    unsafe fn render_into_color_on_cmdlist(&mut self, cl: *mut c_void, color_res: *mut c_void, orig_state: u32, snap: &RenderSnapshot) {
        let cdesc = res_get_desc(color_res);
        let w = cdesc.width as u32;
        let h = cdesc.height;
        if w == 0 || h == 0 || cdesc.format != self.rtv_format {
            return;
        }
        if self.ensure_color_targets(w, h, cdesc.format).is_err() {
            return;
        }

        // 1. Copy color_res -> color_copy (t0), prepare render_out (RTV)
        let need_src_bar = (orig_state & D3D12_RESOURCE_STATE_COPY_SOURCE) == 0;
        if need_src_bar {
            cmd_barriers(cl, &[
                transition_barrier(color_res, orig_state, D3D12_RESOURCE_STATE_COPY_SOURCE),
                transition_barrier(self.color_copy, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
                transition_barrier(self.render_out, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET),
            ]);
        } else {
            cmd_barriers(cl, &[
                transition_barrier(self.color_copy, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
                transition_barrier(self.render_out, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET),
            ]);
        }
        cmd_copy_resource(cl, self.color_copy, color_res);
        cmd_barriers(cl, &[
            transition_barrier(self.color_copy, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),
        ]);

        // 2. Render Eclipse + Real 3D Depth-Occluded Death Star + 3D Volumetric Superlaser + 3D Fireball into render_out
        let rtv_cpu = heap_cpu_start(self.rtv_heap);
        let dsv_cpu = heap_cpu_start(self.dsv_heap);
        let vp = D3D12_VIEWPORT {
            top_left_x: 0.0, top_left_y: 0.0, width: w as f32, height: h as f32, min_depth: 0.0, max_depth: 1.0,
        };
        let sc = D3D12_RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
        cmd_rs_viewports(cl, &vp);
        cmd_rs_scissors(cl, &sc);
        cmd_clear_dsv(cl, dsv_cpu, 0.0);
        cmd_om_set_rts(cl, &rtv_cpu, &dsv_cpu);
        cmd_set_descriptor_heaps(cl, self.srv_heap);
        cmd_set_graphics_root_sig(cl, self.root_sig);
        cmd_set_graphics_root_table(cl, 1, heap_gpu_start(self.srv_heap));
        cmd_ia_topology(cl, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

        // Use Streamline's EXACT per-frame GPU camera (`slSetConstants`) for ZERO camera lag!
        // Falls back cleanly to ViceHook's snapshot camera if Streamline constants aren't populated.
        let mut cam_pos = snap.cam_pos;
        let mut cam_right = snap.cam_right;
        let mut cam_up = snap.cam_up;
        let mut cam_fwd = snap.cam_fwd;
        let mut aspect = (w as f32 / h as f32).max(0.5);
        let mut inv_tan_y = 1.0 / snap.tan_half_fov.max(0.15);
        let mut inv_tan_x = inv_tan_y / aspect;
        let mut near_z = 0.15f32;

        if let Ok(sl_c) = SL_LIVE_CAM.lock() {
            if sl_c.valid {
                cam_right = sl_c.right;
                cam_up = sl_c.up;
                cam_fwd = sl_c.fwd;
                inv_tan_x = sl_c.inv_tan_x;
                inv_tan_y = sl_c.inv_tan_y;
                aspect = sl_c.aspect;
                near_z = sl_c.near_z;
                if sl_c.pos.sub(snap.cam_pos).len_sq() < 250.0 * 250.0 {
                    cam_pos = sl_c.pos;
                }
            }
        }

        let slot = self.frame_slot;
        self.frame_slot = (self.frame_slot + 1) % FRAME_SLOTS;
        let frame_cb_off = slot * CB_FRAME_BYTES;
        let mut draw_idx: usize = 0;

        let ds_ax = snap.ds_rot.rotate_vec(Vec3::new(1.0, 0.0, 0.0));
        let ds_ay = snap.ds_rot.rotate_vec(Vec3::new(0.0, 1.0, 0.0));
        let ds_az = snap.ds_rot.rotate_vec(Vec3::new(0.0, 0.0, 1.0));
        let dish_dir_w = snap.ds_rot.rotate_vec(self.dish_dir).norm();
        // Place dish rim & pit emitters slightly proud of the concave dish surface so beams always shine in front!
        let dish_rim_center = snap.ds_center.add(dish_dir_w.scale((self.dish_rim_proj + 0.03) * snap.ds_radius));
        let dish_pit_world = snap.ds_center.add(dish_dir_w.scale((self.dish_pit_proj + 0.04) * snap.ds_radius));
        let focal_pos = snap.ds_center.add(dish_dir_w.scale(1.44 * snap.ds_radius));
        let sun_dir = snap.sun_dir.norm();

        // Use the EXACT real live GTA 6 sun direction for 3D ray-sphere shadow casting!
        // Shadow only falls on buildings/ground/player where the Death Star physically blocks the sun!
        let shadow_light_dir = sun_dir;

        let base_cb = DrawCB {
            cam_pos: [cam_pos.x, cam_pos.y, cam_pos.z, snap.t],
            cam_right: [cam_right.x, cam_right.y, cam_right.z, snap.eclipse],
            cam_up: [cam_up.x, cam_up.y, cam_up.z, snap.charge],
            cam_fwd: [cam_fwd.x, cam_fwd.y, cam_fwd.z, snap.fire],
            proj_params: [inv_tan_x, inv_tan_y, near_z, aspect],
            obj_pos_rad: [snap.ds_center.x, snap.ds_center.y, snap.ds_center.z, snap.ds_radius],
            obj_x: [ds_ax.x * snap.ds_radius, ds_ax.y * snap.ds_radius, ds_ax.z * snap.ds_radius, snap.boom],
            obj_y: [ds_ay.x * snap.ds_radius, ds_ay.y * snap.ds_radius, ds_ay.z * snap.ds_radius, snap.flash],
            obj_z: [ds_az.x * snap.ds_radius, ds_az.y * snap.ds_radius, ds_az.z * snap.ds_radius, 0.0],
            sun_dir_int: [sun_dir.x, sun_dir.y, sun_dir.z, snap.fade_out],
            color_a: [snap.impact_pos.x, snap.impact_pos.y, snap.impact_pos.z, 1.0],
            color_b: [0.10, 1.0, 0.36, 1.0],
            dish_world: [focal_pos.x, focal_pos.y, focal_pos.z, self.dish_rim_rad * snap.ds_radius],
            screen_info: [
                1.0 / w as f32,
                1.0 / h as f32,
                if self.has_scene_depth { 1.0 } else { 0.0 },
                if self.has_scene_depth && self.scene_depth_w > 0 { (w as f32) / (self.scene_depth_w as f32) } else { 1.0 },
            ],
            env_light: [snap.sun_color[0], snap.sun_color[1], snap.sun_color[2], snap.day_factor],
            shadow_dir: [shadow_light_dir.x, shadow_light_dir.y, shadow_light_dir.z, snap.fade_out],
        };

        let mut push_cb = |cb: &DrawCB| -> Option<u64> {
            if draw_idx >= MAX_DRAWS_PER_FRAME { return None; }
            let off = frame_cb_off + draw_idx * 256;
            ptr::copy_nonoverlapping(cb as *const DrawCB as *const u8, self.cb_mapped.add(off), 256);
            draw_idx += 1;
            Some(self.cb_gpu_base + off as u64)
        };

        // PASS 1: Photographic Eclipse Shadow + Atmospheric Scatter
        if let Some(va) = push_cb(&base_cb) {
            cmd_set_pso(cl, self.pso_eclipse);
            cmd_set_graphics_root_cbv(cl, 0, va);
            cmd_draw(cl, 3, 1, 0, 0);
        }

        // PASS 2: Real 3D Death Star Mesh — SKY-ONLY behind buildings, trees, cars, and Jason!
        if snap.fade_out > 0.005 {
            if let Some(va) = push_cb(&base_cb) {
                cmd_set_pso(cl, self.pso_death_star);
                cmd_set_graphics_root_cbv(cl, 0, va);
                cmd_ia_vb(cl, &self.mesh_ds.vbv);
                cmd_ia_ib(cl, &self.mesh_ds.ibv);
                cmd_draw_indexed(cl, self.mesh_ds.index_count, 1, 0, 0, 0);
            }
        }

        let draw_beam_cyl = |cl: *mut c_void, push_cb: &mut dyn FnMut(&DrawCB) -> Option<u64>, a: Vec3, b: Vec3, radius: f32, mode: f32, intensity: f32, col_a: [f32; 4], col_b: [f32; 4]| {
            let dir = b.sub(a);
            let len = dir.len();
            if len < 0.5 || intensity <= 0.005 { return; }
            let axis_y = dir.scale(1.0 / len);
            let mut ref_v = Vec3::new(0.0, 0.0, 1.0);
            if axis_y.dot(ref_v).abs() > 0.92 { ref_v = Vec3::new(1.0, 0.0, 0.0); }
            let axis_x = axis_y.cross(ref_v).norm();
            let axis_z = axis_x.cross(axis_y).norm();
            let mut cb = base_cb;
            cb.obj_pos_rad = [a.x, a.y, a.z, radius];
            cb.obj_x = [axis_x.x * radius, axis_x.y * radius, axis_x.z * radius, snap.boom];
            cb.obj_y = [dir.x, dir.y, dir.z, snap.flash];
            cb.obj_z = [axis_z.x * radius, axis_z.y * radius, axis_z.z * radius, mode];
            cb.sun_dir_int[3] = intensity * snap.fade_out;
            cb.color_a = col_a;
            cb.color_b = col_b;
            if let Some(va) = push_cb(&cb) {
                cmd_set_graphics_root_cbv(cl, 0, va);
                cmd_draw_indexed(cl, self.mesh_cyl.index_count, 1, 0, 0, 0);
            }
        };

        let draw_vol_mesh = |cl: *mut c_void, mesh: &GpuMesh, push_cb: &mut dyn FnMut(&DrawCB) -> Option<u64>, pos: Vec3, ax: Vec3, ay: Vec3, az: Vec3, mode: f32, intensity: f32, col_a: [f32; 4], col_b: [f32; 4]| {
            if intensity <= 0.005 { return; }
            let mut cb = base_cb;
            cb.obj_pos_rad = [pos.x, pos.y, pos.z, ax.len()];
            cb.obj_x = [ax.x, ax.y, ax.z, snap.boom];
            cb.obj_y = [ay.x, ay.y, ay.z, snap.flash];
            cb.obj_z = [az.x, az.y, az.z, mode];
            cb.sun_dir_int[3] = intensity * snap.fade_out;
            cb.color_a = col_a;
            cb.color_b = col_b;
            if let Some(va) = push_cb(&cb) {
                cmd_set_graphics_root_cbv(cl, 0, va);
                cmd_ia_vb(cl, &mesh.vbv);
                cmd_ia_ib(cl, &mesh.ibv);
                cmd_draw_indexed(cl, mesh.index_count, 1, 0, 0, 0);
            }
        };

        let mut dish_ref = Vec3::new(0.0, 0.0, 1.0);
        if dish_dir_w.dot(dish_ref).abs() > 0.92 { dish_ref = Vec3::new(1.0, 0.0, 0.0); }
        let dish_u = dish_dir_w.cross(dish_ref).norm();
        let dish_v = dish_dir_w.cross(dish_u).norm();
        let rim_r = self.dish_rim_rad * 0.92 * snap.ds_radius;

        let emerald_hot = [0.75, 1.0, 0.85, 1.0];
        let emerald_mid = [0.12, 1.0, 0.36, 1.0];
        let emerald_deep = [0.04, 0.85, 0.28, 1.0];

        // PASS 3A: Real 3D Volumetric Superlaser Beams (depth-tested against real GTA 6 world!)
        let active_laser = snap.charge > 0.005 || snap.fire > 0.005;
        if active_laser {
            cmd_set_pso(cl, self.pso_laser);
            cmd_ia_vb(cl, &self.mesh_cyl.vbv);
            cmd_ia_ib(cl, &self.mesh_cyl.ibv);

            let trib_power = (snap.charge * 1.15).max(snap.fire * 1.25).clamp(0.0, 1.35);
            for k in 0..8usize {
                let ig_t = 16.4 + (k as f32) * 0.28;
                let k_on = ((snap.t - ig_t) / 0.55).clamp(0.0, 1.0);
                if k_on <= 0.01 { continue; }
                let ang = (k as f32) * std::f32::consts::FRAC_PI_4 + 0.2;
                let (sa, ca) = ang.sin_cos();
                let emit_pos = dish_rim_center.add(dish_u.scale(ca * rim_r)).add(dish_v.scale(sa * rim_r));
                let reach = ((snap.t - ig_t) / 0.40).clamp(0.0, 1.0);
                let end_p = emit_pos.lerp(focal_pos, reach);
                let r_core = snap.ds_radius * (0.0055 + 0.0105 * trib_power) * k_on;
                draw_beam_cyl(cl, &mut push_cb, emit_pos, end_p, r_core, 0.0, 1.05 * k_on * trib_power, emerald_hot, emerald_mid);
                draw_beam_cyl(cl, &mut push_cb, emit_pos, end_p, r_core * 2.5, 1.0, 0.72 * k_on * trib_power, emerald_mid, emerald_deep);
            }

            if snap.charge > 0.25 || snap.fire > 0.01 {
                let p_ax = ((snap.charge - 0.25) / 0.75).clamp(0.0, 1.0).max(snap.fire);
                let r_ax = snap.ds_radius * (0.009 + 0.015 * p_ax);
                draw_beam_cyl(cl, &mut push_cb, dish_pit_world, focal_pos, r_ax, 0.0, 1.15 * p_ax, emerald_hot, emerald_mid);
                draw_beam_cyl(cl, &mut push_cb, dish_pit_world, focal_pos, r_ax * 2.4, 1.0, 0.80 * p_ax, emerald_mid, emerald_deep);
            }

            if snap.fire > 0.005 && snap.beam_progress > 0.005 {
                let beam_end = focal_pos.lerp(snap.impact_pos, snap.beam_progress.clamp(0.0, 1.0));
                let pulse = 1.0 + 0.08 * (snap.t * 32.0).sin();
                let f = snap.fire;
                draw_beam_cyl(cl, &mut push_cb, focal_pos, beam_end, 16.0 * f * pulse, 0.0, 1.35 * f, emerald_hot, emerald_mid);
                draw_beam_cyl(cl, &mut push_cb, focal_pos, beam_end, 38.0 * f * pulse, 1.0, 0.95 * f, emerald_mid, emerald_deep);
                draw_beam_cyl(cl, &mut push_cb, focal_pos, beam_end, 92.0 * f, 2.0, 0.55 * f, emerald_mid, emerald_deep);
            }
        }

        // PASS 3B: Real 3D Focal Core, Emitter Orbs, Rotating Rings, Mach Rings & Planetary Fireball Wall
        if active_laser || snap.fireball_radius > 1.0 || snap.shock_radius > 1.0 {
            cmd_set_pso(cl, self.pso_fireball);

            if active_laser {
                let orb_pow = (snap.charge * 1.1).max(snap.fire).clamp(0.0, 1.3);
                for k in 0..8usize {
                    let ig_t = 16.4 + (k as f32) * 0.28;
                    let k_on = ((snap.t - ig_t) / 0.35).clamp(0.0, 1.0);
                    if k_on <= 0.01 { continue; }
                    let ang = (k as f32) * std::f32::consts::FRAC_PI_4 + 0.2;
                    let (sa, ca) = ang.sin_cos();
                    let emit_pos = dish_rim_center.add(dish_u.scale(ca * rim_r)).add(dish_v.scale(sa * rim_r));
                    let r_orb = snap.ds_radius * (0.015 + 0.020 * orb_pow) * k_on;
                    draw_vol_mesh(cl, &self.mesh_sphere, &mut push_cb, emit_pos, Vec3::new(r_orb, 0.0, 0.0), Vec3::new(0.0, r_orb, 0.0), Vec3::new(0.0, 0.0, r_orb), 0.0, 1.1 * k_on * orb_pow, emerald_hot, emerald_mid);
                }

                let core_p = ((snap.t - 17.6) / 8.8).clamp(0.0, 1.0).max(snap.fire);
                if core_p > 0.01 {
                    let pulse = 1.0 + 0.12 * (snap.t * 22.0).sin();
                    let r_core = snap.ds_radius * (0.018 + 0.062 * core_p) * pulse;
                    draw_vol_mesh(cl, &self.mesh_sphere, &mut push_cb, focal_pos, Vec3::new(r_core, 0.0, 0.0), Vec3::new(0.0, r_core, 0.0), Vec3::new(0.0, 0.0, r_core), 0.0, 1.3 * core_p, emerald_hot, emerald_mid);
                    let r_halo = r_core * 2.1;
                    draw_vol_mesh(cl, &self.mesh_sphere, &mut push_cb, focal_pos, Vec3::new(r_halo, 0.0, 0.0), Vec3::new(0.0, r_halo, 0.0), Vec3::new(0.0, 0.0, r_halo), 0.0, 0.62 * core_p, emerald_mid, emerald_deep);
                    let r_bloom = r_core * 4.0;
                    draw_vol_mesh(cl, &self.mesh_sphere, &mut push_cb, focal_pos, Vec3::new(r_bloom, 0.0, 0.0), Vec3::new(0.0, r_bloom, 0.0), Vec3::new(0.0, 0.0, r_bloom), 0.0, 0.24 * core_p, emerald_mid, emerald_deep);

                    for ri in 0..3usize {
                        let spin = snap.t * (2.6 + ri as f32 * 1.4) + ri as f32 * 2.1;
                        let tilt = 0.55 + ri as f32 * 0.65;
                        let q = Quat::from_axis_angle(dish_dir_w, spin).mul(Quat::from_axis_angle(dish_u, tilt));
                        let rr = r_core * (1.45 + ri as f32 * 0.42);
                        draw_vol_mesh(cl, &self.mesh_torus, &mut push_cb, focal_pos, q.rotate_vec(Vec3::new(rr, 0.0, 0.0)), q.rotate_vec(Vec3::new(0.0, rr, 0.0)), q.rotate_vec(Vec3::new(0.0, 0.0, rr * 0.42)), 1.0, 0.85 * core_p, emerald_hot, emerald_mid);
                    }
                }

                if snap.fire > 0.05 && snap.beam_progress > 0.2 {
                    let bdir = snap.impact_pos.sub(focal_pos).norm();
                    let mut bref = Vec3::new(0.0, 0.0, 1.0);
                    if bdir.dot(bref).abs() > 0.92 { bref = Vec3::new(1.0, 0.0, 0.0); }
                    let bu = bdir.cross(bref).norm();
                    let bv = bdir.cross(bu).norm();
                    for mi in 0..5usize {
                        let phase = ((snap.t * 2.4 + mi as f32 * 0.2) % 1.0) * snap.beam_progress;
                        let rp = focal_pos.lerp(snap.impact_pos, phase);
                        let rad = (48.0 + phase * 55.0) * snap.fire;
                        draw_vol_mesh(cl, &self.mesh_torus, &mut push_cb, rp, bu.scale(rad), bv.scale(rad), bdir.scale(rad * 0.35), 1.0, 0.9 * snap.fire * (1.0 - phase * 0.35), emerald_hot, emerald_mid);
                    }
                }
            }

            if snap.fireball_radius > 1.0 {
                let r = snap.fireball_radius;
                let boom_fade = if snap.t > 40.5 { ((44.5 - snap.t) / 4.0).clamp(0.0, 1.0) } else { 1.0 };
                let orange_hot = [1.0, 0.85, 0.45, 1.0];
                let orange_deep = [1.0, 0.26, 0.04, 1.0];
                draw_vol_mesh(cl, &self.mesh_sphere, &mut push_cb, snap.impact_pos, Vec3::new(r, 0.0, 0.0), Vec3::new(0.0, r, 0.0), Vec3::new(0.0, 0.0, r * 0.82), 2.0, 1.15 * boom_fade, emerald_hot, orange_deep);
                let r_in = r * 0.62;
                draw_vol_mesh(cl, &self.mesh_sphere, &mut push_cb, snap.impact_pos.add(Vec3::new(0.0, 0.0, r * 0.12)), Vec3::new(r_in, 0.0, 0.0), Vec3::new(0.0, r_in, 0.0), Vec3::new(0.0, 0.0, r_in * 1.15), 0.0, 0.95 * boom_fade, orange_hot, emerald_mid);
                let plume_r = (r * 0.34).min(380.0);
                let plume_h = (r * 1.35).min(1400.0);
                draw_vol_mesh(cl, &self.mesh_sphere, &mut push_cb, snap.impact_pos.add(Vec3::new(0.0, 0.0, plume_h * 0.45)), Vec3::new(plume_r, 0.0, 0.0), Vec3::new(0.0, plume_r, 0.0), Vec3::new(0.0, 0.0, plume_h * 0.55), 2.0, 0.88 * boom_fade, emerald_hot, orange_deep);
            }

            if snap.shock_radius > 1.0 {
                let sr = snap.shock_radius;
                let boom_fade = if snap.t > 40.5 { ((44.5 - snap.t) / 4.0).clamp(0.0, 1.0) } else { 1.0 };
                let ring_col_a = if snap.boom > 0.35 { [1.0, 0.88, 0.55, 1.0] } else { emerald_hot };
                let ring_col_b = if snap.boom > 0.35 { [1.0, 0.32, 0.05, 1.0] } else { emerald_mid };
                let ring_z = (sr * 0.22).clamp(18.0, 260.0);
                draw_vol_mesh(cl, &self.mesh_torus, &mut push_cb, snap.impact_pos.add(Vec3::new(0.0, 0.0, 12.0)), Vec3::new(sr, 0.0, 0.0), Vec3::new(0.0, sr, 0.0), Vec3::new(0.0, 0.0, ring_z), 1.0, 1.15 * boom_fade, ring_col_a, ring_col_b);
                let sr2 = sr * 0.72;
                draw_vol_mesh(cl, &self.mesh_torus, &mut push_cb, snap.impact_pos.add(Vec3::new(0.0, 0.0, 35.0)), Vec3::new(sr2, 0.0, 0.0), Vec3::new(0.0, sr2, 0.0), Vec3::new(0.0, 0.0, ring_z * 1.4), 1.0, 0.85 * boom_fade, [1.0, 0.92, 0.65, 1.0], [1.0, 0.28, 0.04, 1.0]);
            }
        }

        // 3. Copy render_out -> color_res and restore color_res to exact orig_state (skip no-op barrier if already COPY_DEST!)
        let src_state_now = if need_src_bar { D3D12_RESOURCE_STATE_COPY_SOURCE } else { orig_state };
        cmd_barriers(cl, &[
            transition_barrier(self.render_out, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE),
            transition_barrier(color_res, src_state_now, D3D12_RESOURCE_STATE_COPY_DEST),
        ]);
        cmd_copy_resource(cl, color_res, self.render_out);
        if orig_state != D3D12_RESOURCE_STATE_COPY_DEST {
            cmd_barriers(cl, &[
                transition_barrier(color_res, D3D12_RESOURCE_STATE_COPY_DEST, orig_state),
            ]);
        }
    }
}
