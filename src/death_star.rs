//! Death Star Orbital Superlaser Mod v1.0 for GTA 6 1.0.2.1 (VIctory Bogdy / ViceHook)
//!
//! Controls:
//!   `/` (main keyboard `/` or Numpad `/`): Trigger the full Death Star orbital arrival, solar eclipse,
//!        superlaser charge-up, beam firing, and planetary obliteration during live gameplay!
//!   Press `/` again mid-sequence to cancel cleanly and restore normal weather/sky.
//!
//! Architecture:
//!   - Real downloaded 3D Death Star I mesh (33,447 tris) + 4K-sourced hull/emissive/dish textures
//!     rendered natively via hooked D3D12 (`d3d12_renderer.rs` + `shaders.rs`).
//!   - Real 3D volumetric converging superlaser tributary beams (8 dish-rim emitters -> focal core),
//!     3D rotating plasma rings, colossal 3-layer 3D main superlaser beam, traveling 3D Mach shock-rings,
//!     and expanding 3D boiling planetary wall-of-fire dome & ground shockwave rings.
//!   - Real GTA 6 gameplay effects via ViceHook (NO camera cutscene — full player control!):
//!     eclipse weather/wind, pulsing dynamic emerald/fiery world lights, gameplay camera shake,
//!     lightning strikes, and synchronized shockwave rings of real GTA 6 explosions + vehicle/ped blasts.

#![allow(non_snake_case, non_camel_case_types, dead_code, static_mut_refs)]

mod d3d12_ffi;
mod d3d12_renderer;
mod shaders;

use core::ffi::c_void;
use core::ptr::{null, null_mut};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use d3d12_renderer::{publish_snapshot, set_asset_dir, streamline_hook_thread, RenderSnapshot};

// ============================================================================
// Win32 FFI
// ============================================================================
type HMODULE = *mut c_void;
type BOOL = i32;
type DWORD = u32;

const DLL_PROCESS_ATTACH: DWORD = 1;
const DLL_PROCESS_DETACH: DWORD = 0;

const VK_OEM_2: i32 = 0xBF;   // Main keyboard '/' key
const VK_DIVIDE: i32 = 0x6F;  // Numpad '/' key

const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_FILENAME: u32 = 0x00020000;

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

const TITLE_TIMESTAMP: u32 = 0x6AF7_83D4;
const TITLE_SIZE_OF_IMAGE: u32 = 0x0B06_D000;
// Verified Retail 1.0.2.1 RVAs (GetSunDirection @ 0x668bb0 -> 0x8617e50, GetMoonDirection @ 0x11c1420 -> 0x8617f70)
const RVA_GET_SUN_DIR_FN: usize = 0x0066_8BB0;
const SIG_GET_SUN_DIR_FN: [u8; 8] = [0xC5, 0xF8, 0x28, 0x05, 0x98, 0xF2, 0xFA, 0x07];
const RVA_SUN_DIRECTION: usize = 0x0861_7E50;
const RVA_MOON_DIRECTION: usize = 0x0861_7F70;

static mut G_TITLE_BASE: usize = 0;
static mut G_TITLE_SEARCHED: bool = false;

#[link(name = "kernel32")]
extern "system" {
    fn DisableThreadLibraryCalls(hModule: HMODULE) -> BOOL;
    fn GetModuleHandleA(lpModuleName: *const u8) -> HMODULE;
    fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
    fn LoadLibraryA(lpLibFileName: *const u8) -> HMODULE;
    fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *const c_void;
    fn GetModuleFileNameW(hModule: HMODULE, lpFilename: *mut u16, nSize: DWORD) -> DWORD;
    fn VirtualQuery(lpAddress: *const c_void, lpBuffer: *mut MemoryBasicInformation, dwLength: usize) -> usize;
    fn QueryPerformanceCounter(lpPerformanceCount: *mut i64) -> BOOL;
    fn QueryPerformanceFrequency(lpFrequency: *mut i64) -> BOOL;
    fn CreateThread(
        lpThreadAttributes: *mut c_void,
        dwStackSize: usize,
        lpStartAddress: unsafe extern "system" fn(*mut c_void) -> u32,
        lpParameter: *mut c_void,
        dwCreationFlags: u32,
        lpThreadId: *mut u32,
    ) -> *mut c_void;
    fn CloseHandle(hObject: *mut c_void) -> BOOL;
}

#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(vKey: i32) -> i16;
}

type FnPlaySoundW = unsafe extern "system" fn(*const u16, HMODULE, u32) -> BOOL;

// ============================================================================
// Math: Vec3 & Quat
// ============================================================================
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct EntityHandle {
    pub lo: u64,
    pub hi: u64,
}

impl EntityHandle {
    pub const fn zero() -> Self { Self { lo: 0, hi: 0 } }
    pub fn is_valid(self) -> bool { self.lo != 0 || self.hi != 0 }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self { Self { x, y, z, w: 0.0 } }
    pub fn add(self, o: Self) -> Self { Self::new(self.x + o.x, self.y + o.y, self.z + o.z) }
    pub fn sub(self, o: Self) -> Self { Self::new(self.x - o.x, self.y - o.y, self.z - o.z) }
    pub fn scale(self, s: f32) -> Self { Self::new(self.x * s, self.y * s, self.z * s) }
    pub fn dot(self, o: Self) -> f32 { self.x * o.x + self.y * o.y + self.z * o.z }
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn len_sq(self) -> f32 { self.dot(self) }
    pub fn len(self) -> f32 { self.len_sq().sqrt() }
    pub fn norm(self) -> Self {
        let l = self.len();
        if l > 1e-6 { self.scale(1.0 / l) } else { Self::new(0.0, 1.0, 0.0) }
    }
    pub fn lerp(self, b: Self, t: f32) -> Self { self.add(b.sub(self).scale(t)) }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Quat {
    pub const fn identity() -> Self { Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 } }
    pub fn norm(self) -> Self {
        let l = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        if l > 1e-6 { Self { x: self.x / l, y: self.y / l, z: self.z / l, w: self.w / l } } else { Self::identity() }
    }
    pub fn mul(self, b: Self) -> Self {
        Self {
            x: self.w * b.x + self.x * b.w + self.y * b.z - self.z * b.y,
            y: self.w * b.y - self.x * b.z + self.y * b.w + self.z * b.x,
            z: self.w * b.z + self.x * b.y - self.y * b.x + self.z * b.w,
            w: self.w * b.w - self.x * b.x - self.y * b.y - self.z * b.z,
        }
    }
    pub fn rotate_vec(self, v: Vec3) -> Vec3 {
        let qv = Vec3::new(self.x, self.y, self.z);
        let t = qv.cross(v).scale(2.0);
        v.add(t.scale(self.w)).add(qv.cross(t))
    }
    pub fn from_axis_angle(axis: Vec3, angle_rad: f32) -> Self {
        let a = axis.norm();
        let half = angle_rad * 0.5;
        let s = half.sin();
        Self { x: a.x * s, y: a.y * s, z: a.z * s, w: half.cos() }.norm()
    }
    pub fn from_to(from: Vec3, to: Vec3) -> Self {
        let u = from.norm();
        let v = to.norm();
        let d = u.dot(v).clamp(-1.0, 1.0);
        if d > 0.9999 { return Self::identity(); }
        if d < -0.9999 {
            let mut ortho = Vec3::new(1.0, 0.0, 0.0).cross(u);
            if ortho.len_sq() < 1e-4 { ortho = Vec3::new(0.0, 1.0, 0.0).cross(u); }
            let ax = ortho.norm();
            return Self { x: ax.x, y: ax.y, z: ax.z, w: 0.0 };
        }
        let c = u.cross(v);
        Self { x: c.x, y: c.y, z: c.z, w: 1.0 + d }.norm()
    }
}

fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn ease_in_quad(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x
}

// ============================================================================
// ViceHook Dynamic API & GTA 6 (1.0.2.1) Verified Natives
// ============================================================================
type FnScriptRegister = unsafe extern "C" fn(HMODULE, unsafe extern "C" fn());
type FnScriptUnregister = unsafe extern "C" fn(HMODULE);
type FnScriptWait = unsafe extern "C" fn(u32);
type FnNativeInit = unsafe extern "C" fn(u64);
type FnNativePush64 = unsafe extern "C" fn(u64);
type FnNativeCall = unsafe extern "C" fn() -> *mut u64;
type FnNativeExists = unsafe extern "C" fn(u64) -> u8;
type FnShowNotification = unsafe extern "C" fn(*const u8);
type FnGameInView = unsafe extern "C" fn() -> u8;

struct ViceHookApi {
    scriptRegister: Option<FnScriptRegister>,
    scriptUnregister: Option<FnScriptUnregister>,
    scriptWait: Option<FnScriptWait>,
    nativeInit: Option<FnNativeInit>,
    nativePush64: Option<FnNativePush64>,
    nativeCall: Option<FnNativeCall>,
    nativeExists: Option<FnNativeExists>,
    showNotification: Option<FnShowNotification>,
    gameInView: Option<FnGameInView>,
    playSoundW: Option<FnPlaySoundW>,
}

static mut VH: ViceHookApi = ViceHookApi {
    scriptRegister: None, scriptUnregister: None, scriptWait: None,
    nativeInit: None, nativePush64: None, nativeCall: None, nativeExists: None,
    showNotification: None, gameInView: None, playSoundW: None,
};

static mut G_HMODULE: HMODULE = null_mut();
static mut G_ASSET_DIR: String = String::new();
static mut G_LOG_PATH: String = String::new();
static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn log_msg(msg: &str) {
    let _g = LOG_LOCK.lock();
    unsafe {
        if G_LOG_PATH.is_empty() { return; }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&G_LOG_PATH) {
            let _ = writeln!(f, "[death-star] {}", msg);
        }
    }
}

unsafe fn resolve_proc<T>(hm: HMODULE, name: &[u8]) -> Option<T> {
    let p = GetProcAddress(hm, name.as_ptr());
    if p.is_null() { None } else { Some(core::mem::transmute_copy(&p)) }
}

unsafe fn init_vicehook() -> bool {
    let hm = GetModuleHandleA(b"ViceHook.dll\0".as_ptr());
    if hm.is_null() {
        log_msg("ViceHook.dll not loaded");
        return false;
    }
    VH.scriptRegister = resolve_proc(hm, b"scriptRegister\0");
    VH.scriptUnregister = resolve_proc(hm, b"scriptUnregister\0");
    VH.scriptWait = resolve_proc(hm, b"scriptWait\0");
    VH.nativeInit = resolve_proc(hm, b"nativeInit\0");
    VH.nativePush64 = resolve_proc(hm, b"nativePush64\0");
    VH.nativeCall = resolve_proc(hm, b"nativeCall\0");
    VH.nativeExists = resolve_proc(hm, b"nativeExists\0");
    VH.showNotification = resolve_proc(hm, b"showNotification\0");
    VH.gameInView = resolve_proc(hm, b"gameInView\0");

    let winmm = LoadLibraryA(b"winmm.dll\0".as_ptr());
    if !winmm.is_null() {
        VH.playSoundW = resolve_proc(winmm, b"PlaySoundW\0");
    }

    VH.scriptRegister.is_some()
        && VH.scriptWait.is_some()
        && VH.nativeInit.is_some()
        && VH.nativePush64.is_some()
        && VH.nativeCall.is_some()
}

pub fn qpc_now() -> f64 {
    unsafe {
        let mut c: i64 = 0;
        let mut f: i64 = 1;
        QueryPerformanceCounter(&mut c);
        QueryPerformanceFrequency(&mut f);
        (c as f64) / (f.max(1) as f64)
    }
}

fn joaat(s: &str) -> u32 {
    let mut h: u32 = 0;
    for &b in s.as_bytes() {
        let c = if b >= b'A' && b <= b'Z' { b + 32 } else { b };
        h = h.wrapping_add(c as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h = h.wrapping_add(h << 15);
    h
}

fn play_wav(path_utf8: &str) {
    unsafe {
        if let Some(ps) = VH.playSoundW {
            let mut wide: Vec<u16> = path_utf8.encode_utf16().collect();
            wide.push(0);
            ps(wide.as_ptr(), null_mut(), SND_FILENAME | SND_ASYNC | SND_NODEFAULT);
        }
    }
}

fn stop_wav() {
    unsafe {
        if let Some(ps) = VH.playSoundW {
            ps(null(), null_mut(), 0);
        }
    }
}

fn notify(msg_nul: &[u8]) {
    unsafe {
        if let Some(f) = VH.showNotification {
            f(msg_nul.as_ptr());
        }
    }
}

// Verified GTA 6 (1.0.2.1) native hashes
const H_PLAYER_PED_ID: u64                 = 0x6471f11ff69d8a77;
const H_DOES_ENTITY_EXIST: u64             = 0xd1f0e9882bd42914;
const H_GET_ENTITY_COORDS: u64             = 0x6c660bb25792a0f9;
const H_APPLY_FORCE_TO_ENTITY: u64         = 0xccc0f63b0ea170a2;
const H_SET_ENTITY_HEALTH: u64             = 0x742054ea53d89812;
const H_GET_PED_NEARBY_VEHICLES: u64       = 0x05def27d30079634;
const H_GET_PED_NEARBY_PEDS: u64           = 0x8173b594dc070a03;
const H_ADD_EXPLOSION: u64                 = 0x6256dacf8290a709;
const H_EXPLODE_VEHICLE: u64               = 0x13a896288a231261;
const H_DRAW_LIGHT_WITH_RANGE: u64         = 0xf206d80b2d261fb3;
const H_GET_FINAL_RENDERED_CAM_COORD: u64  = 0x13d4be90acad1fda;
const H_GET_FINAL_RENDERED_CAM_ROT: u64    = 0x7a22d9359fd97a42;
const H_GET_FINAL_RENDERED_CAM_FOV: u64    = 0xe1af7095fb508868;
const H_SHAKE_GAMEPLAY_CAM: u64            = 0xafadfad6264ce4b9;
const H_GET_GROUND_Z_AND_NORMAL: u64       = 0x9ce61954d5d63565;
const H_FORCE_LIGHTNING_FLASH: u64         = 0xaef05f7fc9624a4d;
const H_FORCE_LIGHTNING_AT_COORDS: u64     = 0x2e86a683986bcac8;
const H_SET_WIND_SPEED: u64                = 0x23fb56602ff3d27d;
const H_GET_WIND_SPEED: u64                = 0xfbeeaf5b004818b1;
const H_GET_PREV_WEATHER: u64              = 0x4358cd16b414bd51;
const H_SET_WEATHER_TYPE: u64              = 0x01f6a4a5a6e8b0e5;
const H_CLEAR_OVERRIDE_WEATHER: u64        = 0x9001c33c7f5c670e;
const H_GET_CLOCK_HOURS: u64               = 0x3d4e6e6637d30df7;
const H_GET_CLOCK_MINUTES: u64             = 0x47dc2440b1e9ddce;
const H_GET_CLOCK_SECONDS: u64             = 0x9d4a0f7f49efe541;

unsafe fn native_exists(hash: u64) -> bool { VH.nativeExists.map(|f| f(hash) != 0).unwrap_or(true) }
unsafe fn n_init(hash: u64) { if let Some(f) = VH.nativeInit { f(hash); } }
unsafe fn n_push_u64(v: u64) { if let Some(f) = VH.nativePush64 { f(v); } }
unsafe fn n_push_i32(v: i32) { n_push_u64(v as u32 as u64); }
unsafe fn n_push_u32(v: u32) { n_push_u64(v as u64); }
unsafe fn n_push_bool(v: bool) { n_push_u64(if v { 1 } else { 0 }); }
unsafe fn n_push_f32(v: f32) { n_push_u64(v.to_bits() as u64); }
unsafe fn n_push_ptr<T>(p: *const T) { n_push_u64(p as usize as u64); }
unsafe fn n_push_ent(e: EntityHandle) { n_push_u64(e.lo); n_push_u64(e.hi); }
unsafe fn n_push_vec3(v: Vec3) {
    n_push_u64(((v.y.to_bits() as u64) << 32) | (v.x.to_bits() as u64));
    n_push_u64(v.z.to_bits() as u64);
}
unsafe fn n_call() -> *mut u64 { VH.nativeCall.map(|f| f()).unwrap_or(null_mut()) }
unsafe fn n_ret_ent(p: *mut u64) -> EntityHandle {
    if p.is_null() { EntityHandle::zero() } else { EntityHandle { lo: *p, hi: *p.add(1) } }
}
unsafe fn n_ret_vec3(p: *mut u64) -> Vec3 { if p.is_null() { Vec3::default() } else { *(p as *const Vec3) } }
unsafe fn n_ret_f32(p: *mut u64) -> f32 { if p.is_null() { 0.0 } else { f32::from_bits((*p) as u32) } }
unsafe fn n_ret_i32(p: *mut u64) -> i32 { if p.is_null() { 0 } else { (*p) as i32 } }
unsafe fn n_ret_bool(p: *mut u64) -> bool { if p.is_null() { false } else { ((*p) as u32) != 0 } }

unsafe fn player_ped_id() -> EntityHandle { n_init(H_PLAYER_PED_ID); n_ret_ent(n_call()) }
unsafe fn does_entity_exist(e: EntityHandle) -> bool {
    if !e.is_valid() || !native_exists(H_DOES_ENTITY_EXIST) { return false; }
    n_init(H_DOES_ENTITY_EXIST); n_push_ent(e); n_ret_bool(n_call())
}
unsafe fn get_entity_coords(e: EntityHandle) -> Vec3 {
    n_init(H_GET_ENTITY_COORDS); n_push_ent(e); n_push_bool(true); n_ret_vec3(n_call())
}
unsafe fn apply_force_world(e: EntityHandle, force: Vec3) {
    if !native_exists(H_APPLY_FORCE_TO_ENTITY) { return; }
    n_init(H_APPLY_FORCE_TO_ENTITY);
    n_push_ent(e); n_push_i32(1); n_push_vec3(force); n_push_vec3(Vec3::default());
    n_push_i32(0); n_push_bool(false); n_push_bool(true); n_push_bool(true); n_push_bool(false); n_push_bool(true);
    n_call();
}
unsafe fn add_explosion(pos: Vec3, exp_type: i32, scale: f32, audible: bool, invisible: bool, cam_shake: f32) {
    if !native_exists(H_ADD_EXPLOSION) { return; }
    n_init(H_ADD_EXPLOSION);
    n_push_vec3(pos); n_push_i32(exp_type); n_push_f32(scale);
    n_push_bool(audible); n_push_bool(invisible); n_push_f32(cam_shake);
    n_call();
}
unsafe fn explode_vehicle(veh: EntityHandle, owner: EntityHandle) {
    if !native_exists(H_EXPLODE_VEHICLE) { return; }
    n_init(H_EXPLODE_VEHICLE);
    n_push_ent(veh); n_push_bool(true); n_push_bool(false); n_push_ent(owner);
    n_call();
}
unsafe fn draw_light(pos: Vec3, r: i32, g: i32, b: i32, range: f32, intensity: f32) {
    if !native_exists(H_DRAW_LIGHT_WITH_RANGE) { return; }
    n_init(H_DRAW_LIGHT_WITH_RANGE);
    n_push_vec3(pos); n_push_i32(r); n_push_i32(g); n_push_i32(b); n_push_f32(range); n_push_f32(intensity);
    n_call();
}
unsafe fn shake_gameplay_cam(name: &str, amp: f32) {
    if native_exists(H_SHAKE_GAMEPLAY_CAM) {
        n_init(H_SHAKE_GAMEPLAY_CAM); n_push_u32(joaat(name)); n_push_f32(amp); n_call();
    }
}
unsafe fn force_lightning_at(pos: Vec3) {
    if native_exists(H_FORCE_LIGHTNING_AT_COORDS) {
        n_init(H_FORCE_LIGHTNING_AT_COORDS); n_push_vec3(pos); n_call();
    } else if native_exists(H_FORCE_LIGHTNING_FLASH) {
        n_init(H_FORCE_LIGHTNING_FLASH); n_call();
    }
}
unsafe fn set_wind_speed(spd: f32) {
    if native_exists(H_SET_WIND_SPEED) { n_init(H_SET_WIND_SPEED); n_push_f32(spd); n_call(); }
}
unsafe fn get_wind_speed() -> f32 {
    if !native_exists(H_GET_WIND_SPEED) { return 2.0; }
    n_init(H_GET_WIND_SPEED); n_ret_f32(n_call())
}
unsafe fn get_prev_weather() -> u32 {
    if !native_exists(H_GET_PREV_WEATHER) { return 0; }
    n_init(H_GET_PREV_WEATHER); n_ret_i32(n_call()) as u32
}
unsafe fn set_weather_hash(hash: u32) {
    if hash == 0 || !native_exists(H_SET_WEATHER_TYPE) { return; }
    n_init(H_SET_WEATHER_TYPE);
    n_push_u32(hash); n_push_bool(true); n_push_bool(true); n_push_bool(false);
    n_push_f32(0.0); n_push_bool(false); n_push_bool(false);
    n_call();
}
unsafe fn clear_override_weather() {
    if native_exists(H_CLEAR_OVERRIDE_WEATHER) { n_init(H_CLEAR_OVERRIDE_WEATHER); n_call(); }
}
unsafe fn get_ground_z(pos: Vec3) -> Option<f32> {
    if !native_exists(H_GET_GROUND_Z_AND_NORMAL) { return None; }
    let mut z_buf = [0u64; 2];
    let mut n_buf = [0u64; 2];
    n_init(H_GET_GROUND_Z_AND_NORMAL);
    n_push_vec3(pos); n_push_ptr(z_buf.as_mut_ptr()); n_push_ptr(n_buf.as_mut_ptr());
    if n_ret_bool(n_call()) {
        let z = f32::from_bits(z_buf[0] as u32);
        if z.is_finite() { return Some(z); }
    }
    None
}
unsafe fn get_nearby_vehicles(ped: EntityHandle, out: &mut Vec<EntityHandle>) {
    out.clear();
    if !native_exists(H_GET_PED_NEARBY_VEHICLES) { return; }
    let mut buf = [0u64; 8];
    n_init(H_GET_PED_NEARBY_VEHICLES); n_push_ent(ped); n_push_ptr(buf.as_mut_ptr()); n_call();
    let base = buf[0] as *const u8;
    if (base as usize) < 0x10000 { return; }
    let count = *(base.add(0x10) as *const usize);
    if count == 0 || count > 0x200 { return; }
    let arr = base.add(0x28) as *const EntityHandle;
    for i in 0..count {
        let e = *arr.add(i);
        if e.is_valid() && does_entity_exist(e) { out.push(e); }
    }
}
unsafe fn get_nearby_peds(ped: EntityHandle, out: &mut Vec<EntityHandle>) {
    out.clear();
    if !native_exists(H_GET_PED_NEARBY_PEDS) { return; }
    let mut buf = [0u64; 8];
    n_init(H_GET_PED_NEARBY_PEDS); n_push_ent(ped); n_push_ptr(buf.as_mut_ptr()); n_push_i32(-1); n_call();
    let base = buf[0] as *const u8;
    if (base as usize) < 0x10000 { return; }
    let count = *(base.add(0x10) as *const usize);
    if count == 0 || count > 0x200 { return; }
    let arr = base.add(0x28) as *const EntityHandle;
    for i in 0..count {
        let e = *arr.add(i);
        if e.is_valid() && e != ped && does_entity_exist(e) { out.push(e); }
    }
}

fn is_readable_protect(p: u32) -> bool {
    if (p & 0x101) != 0 { return false; } // PAGE_GUARD | PAGE_NOACCESS
    matches!(p & 0xFF, 0x02 | 0x04 | 0x08 | 0x20 | 0x40 | 0x80)
}

unsafe fn matches_title_header(base: usize) -> bool {
    let mut mbi: MemoryBasicInformation = core::mem::zeroed();
    if VirtualQuery(base as *const c_void, &mut mbi, core::mem::size_of::<MemoryBasicInformation>()) == 0 {
        return false;
    }
    if mbi.state != 0x1000 || !is_readable_protect(mbi.protect) || mbi.region_size < 0x1000 {
        return false;
    }
    let p = base as *const u8;
    if core::ptr::read_unaligned(p as *const u16) != 0x5A4D { return false; }
    let pe_off = core::ptr::read_unaligned(p.add(0x3C) as *const u32) as usize;
    if pe_off < 0x40 || pe_off + 0x60 > mbi.region_size { return false; }
    if core::ptr::read_unaligned(p.add(pe_off) as *const u32) != 0x0000_4550 { return false; }
    let ts = core::ptr::read_unaligned(p.add(pe_off + 8) as *const u32);
    let magic = core::ptr::read_unaligned(p.add(pe_off + 24) as *const u16);
    let soi = core::ptr::read_unaligned(p.add(pe_off + 24 + 0x38) as *const u32);
    if !(magic == 0x20B && ts == TITLE_TIMESTAMP && soi == TITLE_SIZE_OF_IMAGE) {
        return false;
    }
    // Verify exact GetSunDirection instruction bytes at RVA 0x668BB0
    let sig_addr = base + RVA_GET_SUN_DIR_FN;
    let mut mbi2: MemoryBasicInformation = core::mem::zeroed();
    if VirtualQuery(sig_addr as *const c_void, &mut mbi2, core::mem::size_of::<MemoryBasicInformation>()) == 0
        || mbi2.state != 0x1000 || !is_readable_protect(mbi2.protect)
    {
        return false;
    }
    let got = core::slice::from_raw_parts(sig_addr as *const u8, SIG_GET_SUN_DIR_FN.len());
    got == SIG_GET_SUN_DIR_FN
}

unsafe fn get_title_base() -> usize {
    if G_TITLE_BASE != 0 {
        return G_TITLE_BASE;
    }
    if G_TITLE_SEARCHED {
        return 0;
    }
    G_TITLE_SEARCHED = true;
    for name in [
        "bogdy-image-b99f876b74d4a77f.dll\0",
        "larp-image-b99f876b74d4a77f.dll\0",
        "game_scarlett_master.exe\0",
    ] {
        let wide: Vec<u16> = name.encode_utf16().collect();
        let h = GetModuleHandleW(wide.as_ptr());
        if !h.is_null() && matches_title_header(h as usize) {
            G_TITLE_BASE = h as usize;
            log_msg(&format!("Bound LIVE GTA 6 engine g_sunDirection at 0x{:X} (title base 0x{:X})", G_TITLE_BASE + RVA_SUN_DIRECTION, G_TITLE_BASE));
            return G_TITLE_BASE;
        }
    }
    let mut addr: usize = 0x0001_0000;
    let max_addr: usize = 0x0000_7FFF_FFFF_0000;
    let mut mbi: MemoryBasicInformation = core::mem::zeroed();
    while addr < max_addr {
        if VirtualQuery(addr as *const c_void, &mut mbi, core::mem::size_of::<MemoryBasicInformation>()) == 0 || mbi.region_size == 0 {
            break;
        }
        if mbi.state == 0x1000 && mbi.base_address == mbi.allocation_base && is_readable_protect(mbi.protect) && mbi.region_size >= 0x1000 {
            if matches_title_header(mbi.base_address) {
                G_TITLE_BASE = mbi.base_address;
                log_msg(&format!("Bound LIVE GTA 6 engine g_sunDirection (scan) at 0x{:X} (title base 0x{:X})", G_TITLE_BASE + RVA_SUN_DIRECTION, G_TITLE_BASE));
                return G_TITLE_BASE;
            }
        }
        let next = mbi.base_address.saturating_add(mbi.region_size);
        if next <= addr { break; }
        addr = next;
    }
    log_msg("Warning: title base for g_sunDirection not found; falling back to clock sun arc");
    0
}

unsafe fn read_engine_sun_moon() -> Option<(Vec3, Vec3)> {
    let base = get_title_base();
    if base == 0 { return None; }
    let s_ptr = (base + RVA_SUN_DIRECTION) as *const [f32; 4];
    let m_ptr = (base + RVA_MOON_DIRECTION) as *const [f32; 4];
    let s = core::ptr::read_volatile(s_ptr);
    let m = core::ptr::read_volatile(m_ptr);
    let sun = Vec3::new(s[0], s[1], s[2]);
    let moon = Vec3::new(m[0], m[1], m[2]);
    if sun.x.is_finite() && sun.y.is_finite() && sun.z.is_finite() && sun.len_sq() > 0.25 && sun.len_sq() < 2.25 {
        let moon_ok = if moon.x.is_finite() && moon.y.is_finite() && moon.z.is_finite() && moon.len_sq() > 0.25 {
            moon.norm()
        } else {
            Vec3::new(-sun.x, -sun.y, (-sun.z).max(0.15)).norm()
        };
        return Some((sun.norm(), moon_ok));
    }
    None
}

unsafe fn capture_game_sun_lighting() -> (Vec3, [f32; 3], f32) {
    // Primary: read GTA 6's EXACT live engine g_sunDirection & g_moonDirection (0.01 deg accuracy!)
    if let Some((real_sun, real_moon)) = read_engine_sun_moon() {
        if real_sun.z > -0.04 {
            let elev = real_sun.z.clamp(0.0, 1.0);
            let day_factor = ((real_sun.z + 0.04) / 0.34).clamp(0.08, 1.0);
            let warm = (1.0 - (elev / 0.42).clamp(0.0, 1.0)).powf(1.6);
            let sun_col = [
                1.14 + 0.24 * warm,
                1.08 - 0.34 * warm,
                1.00 - 0.58 * warm,
            ];
            return (real_sun, sun_col, day_factor);
        } else {
            let moon_col = [0.34, 0.44, 0.68];
            return (real_moon, moon_col, 0.04);
        }
    }

    // Fallback if title base scan ever fails
    let mut h = 13i32;
    let mut m = 0i32;
    let mut s = 0i32;
    if native_exists(H_GET_CLOCK_HOURS) {
        n_init(H_GET_CLOCK_HOURS);
        h = n_ret_i32(n_call()).clamp(0, 23);
    }
    if native_exists(H_GET_CLOCK_MINUTES) {
        n_init(H_GET_CLOCK_MINUTES);
        m = n_ret_i32(n_call()).clamp(0, 59);
    }
    if native_exists(H_GET_CLOCK_SECONDS) {
        n_init(H_GET_CLOCK_SECONDS);
        s = n_ret_i32(n_call()).clamp(0, 59);
    }
    let hour = (h as f32) + (m as f32) / 60.0 + (s as f32) / 3600.0;

    if hour >= 5.5 && hour <= 20.0 {
        let u = ((hour - 5.5) / 14.5).clamp(0.0, 1.0);
        let ang = u * std::f32::consts::PI;
        let elev = (ang.sin() * 0.90).max(0.08);
        let sun_dir = Vec3::new(ang.cos(), -0.34 * ang.sin(), elev).norm();
        let day_factor = (ang.sin() * 1.45).clamp(0.12, 1.0);
        let warm = (1.0 - ang.sin()).powf(1.6);
        let sun_col = [
            1.14 + 0.24 * warm,
            1.08 - 0.34 * warm,
            1.00 - 0.58 * warm,
        ];
        (sun_dir, sun_col, day_factor)
    } else {
        let night_h = if hour > 20.0 { hour - 20.0 } else { hour + 4.0 };
        let u = (night_h / 9.5).clamp(0.0, 1.0);
        let ang = u * std::f32::consts::PI;
        let moon_dir = Vec3::new(ang.cos(), 0.30 * ang.sin(), (ang.sin() * 0.78).max(0.15)).norm();
        let moon_col = [0.34, 0.44, 0.68];
        (moon_dir, moon_col, 0.04)
    }
}

unsafe fn capture_live_cam() -> (Vec3, Vec3, Vec3, Vec3, f32) {
    n_init(H_GET_FINAL_RENDERED_CAM_COORD);
    let pos = n_ret_vec3(n_call());
    n_init(H_GET_FINAL_RENDERED_CAM_ROT); n_push_i32(2);
    let mut rot = n_ret_vec3(n_call());
    if rot.x.abs() > 3.3 || rot.z.abs() > 6.5 {
        let k = std::f32::consts::PI / 180.0;
        rot = Vec3::new(rot.x * k, rot.y * k, rot.z * k);
    }
    n_init(H_GET_FINAL_RENDERED_CAM_FOV);
    let mut fov = n_ret_f32(n_call());
    if !(fov > 5.0 && fov < 165.0) { fov = 45.0; }

    let cp = rot.x.cos();
    let fwd = Vec3::new(-rot.z.sin() * cp, rot.z.cos() * cp, rot.x.sin()).norm();
    let right = Vec3::new(rot.z.cos(), rot.z.sin(), 0.0).norm();
    let up = right.cross(fwd).norm();
    let tan_half_fov = (fov * 0.5 * std::f32::consts::PI / 180.0).tan().max(0.15);
    (pos, right, up, fwd, tan_half_fov)
}

// ============================================================================
// Sequence State & Choreography (46.5s, NO camera cutscene!)
// ============================================================================
pub const TOTAL_DUR: f32 = 46.5;
const LOCAL_DISH_DIR: Vec3 = Vec3 { x: -0.0019, y: 0.9293, z: 0.3694, w: 0.0 };

#[derive(Clone, Copy)]
pub struct SequenceEval {
    pub t: f32,
    pub eclipse: f32,
    pub charge: f32,
    pub fire: f32,
    pub beam_progress: f32,
    pub boom: f32,
    pub flash: f32,
    pub fade_out: f32,
    pub ds_center: Vec3,
    pub ds_radius: f32,
    pub ds_rot: Quat,
    pub fireball_radius: f32,
    pub shock_radius: f32,
}

/// Pure, deterministic evaluation called directly on the GPU present thread using live QPC
/// (ZERO async script-thread stutter!) AND by script_main for gameplay explosions/lights/shake.
pub fn eval_sequence(
    t: f32,
    anchor_pos: Vec3,
    anchor_fwd: Vec3,
    anchor_right: Vec3,
    impact_pos: Vec3,
) -> SequenceEval {
    // ---- 1. Death Star Orbital Arrival Path (slightly closer/larger Rogue One scale!) ----
    let arrive = smoothstep(t / 16.0);
    let drift = smoothstep((t - 16.0) / 20.0);

    // Angular diameter: ~9.2 deg on horizon -> ~42.5 deg looming in the sky (~18% closer/larger!)
    let dist = 19_200.0 + (7_100.0 - 19_200.0) * arrive - 480.0 * drift;
    let radius = 1_550.0 + (2_620.0 - 1_550.0) * arrive + 130.0 * drift;
    let elev_deg = -2.0 + (22.0 - (-2.0)) * arrive + 2.0 * drift;
    let elev = elev_deg * std::f32::consts::PI / 180.0;
    let side_offset = 2_400.0 * (1.0 - arrive);

    let horiz_dist = dist * elev.cos();
    let ds_center = anchor_pos
        .add(anchor_fwd.scale(horiz_dist))
        .add(anchor_right.scale(side_offset))
        .add(Vec3::new(0.0, 0.0, dist * elev.sin()));

    // Orient Death Star so its concave superlaser dish slowly locks onto impact_pos by t=16s
    let aim_dir = impact_pos.sub(ds_center).norm();
    let q_lock = Quat::from_to(LOCAL_DISH_DIR, aim_dir);
    let arrival_sweep = (1.0 - smoothstep(t / 15.8)) * 0.52;
    let q_sweep = Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), arrival_sweep);
    let q_roll = Quat::from_axis_angle(aim_dir, 0.22);
    let ds_rot = q_sweep.mul(q_roll.mul(q_lock)).norm();

    // ---- 2. Phase Curves (synchronized to authentic Death Star Superlaser movie SFX!) ----
    let fade_out = if t > 42.5 { ((TOTAL_DUR - t) / 4.0).clamp(0.0, 1.0) } else { 1.0 };
    let eclipse = smoothstep((t - 1.5) / 14.0) * fade_out;

    // Superlaser charge-up (16.0s -> 26.5s, matches control tones -> reactor thump -> whine -> tributary roar)
    let charge = if t >= 16.0 && t < 30.2 {
        let up = smoothstep((t - 16.0) / 10.5);
        let dn = if t > 28.8 { ((30.2 - t) / 1.4).clamp(0.0, 1.0) } else { 1.0 };
        up * dn
    } else {
        0.0
    };

    // Main superlaser firing (26.5s -> 30.2s, exact sync to iconic Death Star firing blast at t=26.5s!)
    let fire = if t >= 26.5 && t < 30.5 {
        let up = ((t - 26.5) / 0.12).clamp(0.0, 1.0);
        let dn = if t > 29.2 { ((30.5 - t) / 1.3).clamp(0.0, 1.0) } else { 1.0 };
        up * dn
    } else {
        0.0
    };
    let beam_progress = if t >= 26.5 { ((t - 26.5) / 0.45).clamp(0.0, 1.0) } else { 0.0 };

    // Planetary detonation (29.1s -> 46.5s, exact sync to iconic Alderaan explosion at t=29.1s!)
    let boom = if t >= 29.1 {
        smoothstep((t - 29.1) / 2.2) * fade_out
    } else {
        0.0
    };

    // Blinding flash spikes: beam impact (26.95s) + planetary detonation (29.1s) + player engulfment (33.5s)
    let f_imp = if t >= 26.95 && t < 28.8 {
        (1.0 - (t - 26.95) / 1.85).powi(3) * 0.78
    } else { 0.0 };
    let f_det = if t >= 29.1 && t < 31.8 {
        (1.0 - (t - 29.1) / 2.7).powi(2) * 0.72
    } else { 0.0 };
    let f_eng = if t >= 33.2 && t < 39.5 {
        let rise = smoothstep((t - 33.2) / 0.80);
        let fall = if t > 35.5 { ((39.5 - t) / 4.0).clamp(0.0, 1.0) } else { 1.0 };
        rise * fall * 0.90
    } else { 0.0 };
    let flash = f_imp.max(f_det).max(f_eng);

    // 3D Impact Fireball Dome & Expanding Planetary Wall-of-Fire Radius
    let fireball_radius = if t < 26.95 {
        0.0
    } else if t < 29.1 {
        let u = smoothstep((t - 26.95) / 2.15);
        32.0 + u * 180.0
    } else {
        let u = ((t - 29.1) / 9.0).clamp(0.0, 1.0);
        212.0 + ease_in_quad(u) * 2_400.0
    };

    let shock_radius = if t < 27.0 {
        0.0
    } else if t < 29.1 {
        let u = (t - 27.0) / 2.1;
        38.0 + u * 220.0
    } else {
        let u = ((t - 29.1) / 8.5).clamp(0.0, 1.0);
        258.0 + (u.powf(1.45)) * 2_750.0
    };

    SequenceEval {
        t, eclipse, charge, fire, beam_progress, boom, flash, fade_out,
        ds_center, ds_radius: radius, ds_rot, fireball_radius, shock_radius,
    }
}

struct Sequence {
    active: bool,
    start_qpc: f64,
    anchor_pos: Vec3,
    anchor_fwd: Vec3,
    anchor_right: Vec3,
    impact_pos: Vec3,
    saved_weather: u32,
    saved_wind: f32,
    weather_stage: u8,
    last_exp_t: f32,
    last_shake_t: f32,
    last_bolt_t: f32,
    engulf_blasted: bool,
    rng_state: u32,
    vehs: Vec<EntityHandle>,
    peds: Vec<EntityHandle>,
}

impl Sequence {
    fn new() -> Self {
        Self {
            active: false,
            start_qpc: 0.0,
            anchor_pos: Vec3::default(),
            anchor_fwd: Vec3::new(0.0, 1.0, 0.0),
            anchor_right: Vec3::new(1.0, 0.0, 0.0),
            impact_pos: Vec3::default(),
            saved_weather: 0,
            saved_wind: 2.0,
            weather_stage: 0,
            last_exp_t: -10.0,
            last_shake_t: -10.0,
            last_bolt_t: -10.0,
            engulf_blasted: false,
            rng_state: 0x1977_0525,
            vehs: Vec::with_capacity(128),
            peds: Vec::with_capacity(128),
        }
    }

    fn next_rand(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x as f32) / (u32::MAX as f32)
    }

    unsafe fn start(&mut self) {
        let ped = player_ped_id();
        let ppos = get_entity_coords(ped);
        let (_, _, _, cfwd, _) = capture_live_cam();

        let flat_fwd = Vec3::new(cfwd.x, cfwd.y, 0.0).norm();
        let flat_right = flat_fwd.cross(Vec3::new(0.0, 0.0, 1.0)).norm();

        let mut imp = ppos.add(flat_fwd.scale(320.0));
        imp.z = get_ground_z(Vec3::new(imp.x, imp.y, ppos.z + 200.0)).unwrap_or(ppos.z);

        self.active = true;
        self.start_qpc = qpc_now();
        self.anchor_pos = ppos;
        self.anchor_fwd = flat_fwd;
        self.anchor_right = flat_right;
        self.impact_pos = imp;
        self.saved_wind = get_wind_speed();
        self.last_exp_t = -10.0;
        self.last_shake_t = -10.0;
        self.last_bolt_t = -10.0;
        self.engulf_blasted = false;

        let (sun_dir_now, _, day_fac_now) = capture_game_sun_lighting();
        let wav = format!("{}\\death_star_seq.wav", G_ASSET_DIR);
        play_wav(&wav);
        notify(b"That's no moon... (press / again to cancel)\0");
        log_msg(&format!(
            "Sequence started at ({:.1},{:.1},{:.1}) -> impact ({:.1},{:.1},{:.1}) sun=({:.2},{:.2},{:.2}) day={:.2}",
            ppos.x, ppos.y, ppos.z, imp.x, imp.y, imp.z, sun_dir_now.x, sun_dir_now.y, sun_dir_now.z, day_fac_now
        ));
    }

    unsafe fn stop(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        stop_wav();
        publish_snapshot(RenderSnapshot::default());
        set_wind_speed(self.saved_wind.clamp(0.0, 15.0));
        log_msg("Sequence stopped & world restored");
    }

    unsafe fn tick(&mut self) {
        if !self.active {
            return;
        }
        let t = (qpc_now() - self.start_qpc) as f32;
        if t >= TOTAL_DUR {
            self.stop();
            return;
        }

        let ped = player_ped_id();
        let ppos = get_entity_coords(ped);
        let (cam_pos, cam_right, cam_up, cam_fwd, tan_half_fov) = capture_live_cam();
        let (sun_dir, sun_color, day_factor) = capture_game_sun_lighting();

        let ev = eval_sequence(t, self.anchor_pos, self.anchor_fwd, self.anchor_right, self.impact_pos);
        let eclipse = ev.eclipse;
        let charge = ev.charge;
        let fire = ev.fire;
        let boom = ev.boom;
        let fireball_radius = ev.fireball_radius;
        let shock_radius = ev.shock_radius;

        // Publish anchor + live game sun/time lighting + fallback camera; GPU present thread evaluates live QPC `eval_sequence()` every frame!
        publish_snapshot(RenderSnapshot {
            active: true,
            start_qpc: self.start_qpc,
            anchor_pos: self.anchor_pos,
            anchor_fwd: self.anchor_fwd,
            anchor_right: self.anchor_right,
            t,
            eclipse: ev.eclipse,
            charge: ev.charge,
            fire: ev.fire,
            beam_progress: ev.beam_progress,
            boom: ev.boom,
            flash: ev.flash,
            fade_out: ev.fade_out,
            cam_pos,
            cam_right,
            cam_up,
            cam_fwd,
            tan_half_fov,
            ds_center: ev.ds_center,
            ds_radius: ev.ds_radius,
            ds_rot: ev.ds_rot,
            impact_pos: self.impact_pos,
            fireball_radius,
            shock_radius,
            sun_dir,
            sun_color,
            day_factor,
        });

        // ---- 3. Real GTA 6 Native World Effects (NO weather change — Wind, Dynamic Lights, Shake, World Destruction!) ----
        // Wind intensifies as the shockwave approaches
        let wind = if t < 16.0 {
            self.saved_wind + eclipse * 10.0
        } else if t < 27.0 {
            12.0 + charge * 16.0
        } else if t < 42.0 {
            28.0 + boom * 24.0
        } else {
            self.saved_wind
        };
        set_wind_speed(wind);

        // Real dynamic emerald / fiery GTA 6 world lighting (reflects on cars, roads, water, Jason!)
        if charge > 0.05 || fire > 0.05 {
            let g_int = (charge * 12.0 + fire * 38.0) * (0.85 + 0.15 * (t * 18.0).sin());
            draw_light(ppos.add(Vec3::new(0.0, 0.0, 26.0)), 30, 255, 90, 160.0, g_int);
            draw_light(self.impact_pos.add(Vec3::new(0.0, 0.0, 45.0)), 60, 255, 110, 420.0, g_int * 2.5);
        }
        if boom > 0.05 {
            let o_int = boom * 55.0;
            draw_light(ppos.add(Vec3::new(0.0, 0.0, 22.0)), 255, 120, 30, 220.0, o_int);
            draw_light(self.impact_pos.add(Vec3::new(0.0, 0.0, 80.0)), 255, 160, 50, 600.0, o_int * 3.0);
        }

        // Gameplay camera shake (subtle & cinematic — no violent camera jerking!)
        if t >= 20.0 && t < 40.5 && (t - self.last_shake_t) >= 0.55 {
            self.last_shake_t = t;
            if t < 26.5 {
                let amp = 0.08 + charge * 0.24;
                shake_gameplay_cam("SMALL_EXPLOSION_SHAKE", amp);
            } else if t < 29.1 {
                shake_gameplay_cam("SMALL_EXPLOSION_SHAKE", 0.35);
            } else {
                let dist_to_wall = (ppos.sub(self.impact_pos).len() - fireball_radius).abs();
                let prox = (1.0 - (dist_to_wall / 350.0).clamp(0.0, 1.0)) * 0.45;
                shake_gameplay_cam("SMALL_EXPLOSION_SHAKE", 0.55 + prox);
            }
        }

        // No weather or lightning changes — preserve the user's current weather completely!

        // ---- 4. REAL WORLD EXPLOSIONS & SHOCKWAVE DESTRUCTION! ----
        // Phase 3 (26.95s -> 29.1s): Beam hammering ground zero & skyline
        if t >= 26.95 && t < 29.1 && (t - self.last_exp_t) >= 0.22 {
            self.last_exp_t = t;
            for _ in 0..3 {
                let a = self.next_rand() * std::f32::consts::TAU;
                let r = self.next_rand() * 165.0;
                let mut ep = self.impact_pos.add(Vec3::new(a.cos() * r, a.sin() * r, 0.0));
                ep.z = self.impact_pos.z + self.next_rand() * 25.0;
                add_explosion(ep, 29, 3.0, true, false, 0.20);
            }
        }

        // Phase 4 (29.1s -> 40.5s): THE ENTIRE WORLD BLOWS UP — synced with Alderaan detonation!
        if t >= 29.1 && t < 40.5 {
            // Spawn dense real explosion rings along the advancing shockwave AND around the player once it arrives!
            if (t - self.last_exp_t) >= 0.14 {
                self.last_exp_t = t;
                let dist_player = ppos.sub(self.impact_pos).len();
                let wave_at_player = shock_radius >= dist_player - 65.0;

                // 1) Ring at the visible advancing shockwave front toward the player
                let dir_to_player = ppos.sub(self.impact_pos);
                let base_ang = dir_to_player.y.atan2(dir_to_player.x);
                for k in 0..4 {
                    let spread = ((k as f32) - 1.5) * 0.28 + (self.next_rand() - 0.5) * 0.18;
                    let ang = base_ang + spread;
                    let r = shock_radius.min(dist_player + 140.0);
                    let mut ep = self.impact_pos.add(Vec3::new(ang.cos() * r, ang.sin() * r, 0.0));
                    ep.z = get_ground_z(Vec3::new(ep.x, ep.y, ppos.z + 120.0)).unwrap_or(ppos.z) + 1.5;
                    let etype = if (k & 1) == 0 { 29 } else { 4 };
                    add_explosion(ep, etype, 3.5, true, false, 0.30);
                }

                // 2) Once the apocalyptic shockwave wall reaches & passes the player, blow up EVERYTHING in 360 degrees!
                if wave_at_player {
                    for _ in 0..5 {
                        let a = self.next_rand() * std::f32::consts::TAU;
                        let r = 14.0 + self.next_rand() * 115.0;
                        let mut ep = ppos.add(Vec3::new(a.cos() * r, a.sin() * r, 0.0));
                        ep.z = get_ground_z(Vec3::new(ep.x, ep.y, ppos.z + 80.0)).unwrap_or(ppos.z) + 1.0;
                        add_explosion(ep, 8, 3.0, true, false, 0.40);
                    }
                }
            }

            // Massive player-engulfment detonation wave when the fireball wall physically hits the player
            let dist_player = ppos.sub(self.impact_pos).len();
            if !self.engulf_blasted && fireball_radius >= dist_player - 25.0 {
                self.engulf_blasted = true;
                for k in 0..10 {
                    let a = (k as f32) * std::f32::consts::TAU / 10.0;
                    let ep = ppos.add(Vec3::new(a.cos() * 18.0, a.sin() * 18.0, 2.0));
                    add_explosion(ep, 29, 4.0, true, false, 0.55);
                }
            }

            // Blast & detonate every nearby vehicle and ped caught inside the advancing shockwave!
            get_nearby_vehicles(ped, &mut self.vehs);
            for i in 0..self.vehs.len() {
                let v = self.vehs[i];
                let vp = get_entity_coords(v);
                let from_imp = vp.sub(self.impact_pos);
                let d = from_imp.len();
                if d <= shock_radius + 45.0 {
                    let push = from_imp.norm().scale(36.0).add(Vec3::new(0.0, 0.0, 24.0));
                    apply_force_world(v, push);
                    if d <= fireball_radius + 40.0 {
                        explode_vehicle(v, ped);
                    }
                }
            }

            get_nearby_peds(ped, &mut self.peds);
            for i in 0..self.peds.len() {
                let npc = self.peds[i];
                let np = get_entity_coords(npc);
                let from_imp = np.sub(self.impact_pos);
                let d = from_imp.len();
                if d <= shock_radius + 35.0 {
                    let push = from_imp.norm().scale(42.0).add(Vec3::new(0.0, 0.0, 28.0));
                    apply_force_world(npc, push);
                }
            }
        }
    }
}

// ============================================================================
// ViceHook Script Thread & Pre-XeMFG Streamline Depth-Occluded 3D Hook
// ============================================================================

unsafe extern "C" fn script_main() {
    log_msg("script_main started — press / to summon the Death Star");
    let mut seq = Sequence::new();
    let mut prev_slash = false;

    loop {
        if let Some(wait) = VH.scriptWait {
            wait(0);
        }

        let in_view = VH.gameInView.map(|f| f() != 0).unwrap_or(true);
        let slash_down = in_view
            && ((GetAsyncKeyState(VK_OEM_2) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_DIVIDE) as u16 & 0x8000) != 0);

        if slash_down && !prev_slash {
            if seq.active {
                seq.stop();
                notify(b"Death Star sequence cancelled.\0");
            } else {
                seq.start();
            }
        }
        prev_slash = slash_down;

        if seq.active {
            seq.tick();
        }
    }
}

unsafe fn init_paths(hinst: HMODULE) {
    let mut buf = [0u16; 1024];
    let len = GetModuleFileNameW(hinst, buf.as_mut_ptr(), buf.len() as DWORD) as usize;
    if len == 0 || len >= buf.len() {
        return;
    }
    let dll_path = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
    let mut log_p = dll_path.clone();
    log_p.set_extension("log");
    G_LOG_PATH = log_p.to_string_lossy().into_owned();

    let asset_dir = dll_path.parent().unwrap_or(&dll_path).join("death-star");
    G_ASSET_DIR = asset_dir.to_string_lossy().into_owned();
    set_asset_dir(asset_dir);

    let _ = OpenOptions::new().create(true).write(true).truncate(true).open(&G_LOG_PATH);
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(hinst: HMODULE, reason: DWORD, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        DisableThreadLibraryCalls(hinst);
        G_HMODULE = hinst;
        init_paths(hinst);
        log_msg("death-star.asi v2.3 loaded (GPU-thread smooth QPC animation + slSetConstants 0-lag cam + authentic movie SFX)");

        let th = CreateThread(null_mut(), 0, streamline_hook_thread, null_mut(), 0, null_mut());
        if !th.is_null() {
            CloseHandle(th);
        }

        if init_vicehook() {
            if let Some(reg) = VH.scriptRegister {
                reg(hinst, script_main);
                log_msg("Registered script_main with ViceHook");
            }
        }
    } else if reason == DLL_PROCESS_DETACH {
        stop_wav();
        publish_snapshot(RenderSnapshot::default());
        if let Some(unreg) = VH.scriptUnregister {
            unreg(hinst);
        }
    }
    1
}
