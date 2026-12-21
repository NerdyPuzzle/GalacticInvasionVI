//! Minimal, ABI-verified D3D12 + DXGI + D3DCompiler + Streamline 2.4 FFI bindings for Windows x64.
//! All vtable indices and struct layouts verified against Windows SDK 10.0.22621.0 and Streamline 2.4 headers.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use core::ffi::c_void;
use core::ptr;

pub type HRESULT = i32;
pub type BOOL = i32;
pub type UINT = u32;
pub type DWORD = u32;
pub type HWND = *mut c_void;
pub type HANDLE = *mut c_void;
pub type HMODULE = *mut c_void;

pub fn succeeded(hr: HRESULT) -> bool {
    hr >= 0
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const IID_ID3D12_DEVICE: GUID = GUID {
    data1: 0x189819f1, data2: 0x1db6, data3: 0x4b57,
    data4: [0xbe, 0x54, 0x18, 0x21, 0x33, 0x9b, 0x85, 0xf7],
};
pub const IID_ID3D12_COMMAND_QUEUE: GUID = GUID {
    data1: 0x0ec870a6, data2: 0x5d7e, data3: 0x4c22,
    data4: [0x8c, 0xfc, 0x5b, 0xaa, 0xe0, 0x76, 0x16, 0xed],
};
pub const IID_ID3D12_COMMAND_ALLOCATOR: GUID = GUID {
    data1: 0x6102dee4, data2: 0xaf59, data3: 0x4b09,
    data4: [0xb9, 0x99, 0xb4, 0x4d, 0x73, 0xf0, 0x9b, 0x24],
};
pub const IID_ID3D12_GRAPHICS_COMMAND_LIST: GUID = GUID {
    data1: 0x5b160d0f, data2: 0xac1b, data3: 0x4185,
    data4: [0x8b, 0xa8, 0xb3, 0xae, 0x42, 0xa5, 0xa4, 0x55],
};
pub const IID_ID3D12_DESCRIPTOR_HEAP: GUID = GUID {
    data1: 0x8efb471d, data2: 0x616c, data3: 0x4f49,
    data4: [0x90, 0xf7, 0x12, 0x7b, 0xb7, 0x63, 0xfa, 0x51],
};
pub const IID_ID3D12_RESOURCE: GUID = GUID {
    data1: 0x696442be, data2: 0xa72e, data3: 0x4059,
    data4: [0xbc, 0x79, 0x5b, 0x5c, 0x98, 0x04, 0x0f, 0xad],
};
pub const IID_ID3D12_ROOT_SIGNATURE: GUID = GUID {
    data1: 0xc54a6b66, data2: 0x72df, data3: 0x4ee8,
    data4: [0x8b, 0xe5, 0xa9, 0x46, 0xa1, 0x42, 0x92, 0x14],
};
pub const IID_ID3D12_PIPELINE_STATE: GUID = GUID {
    data1: 0x765a30f3, data2: 0xf624, data3: 0x4c6f,
    data4: [0xa8, 0x28, 0xac, 0xe9, 0x48, 0x62, 0x24, 0x45],
};
pub const IID_ID3D12_FENCE: GUID = GUID {
    data1: 0x0a753dcf, data2: 0xc4d8, data3: 0x4b91,
    data4: [0xad, 0xf6, 0xbe, 0x5a, 0x60, 0xd9, 0x5a, 0x76],
};
pub const IID_IDXGI_SWAP_CHAIN3: GUID = GUID {
    data1: 0x94d99bdb, data2: 0xf1f8, data3: 0x4ab0,
    data4: [0xb2, 0x36, 0x7d, 0xa0, 0x17, 0x0e, 0xda, 0xb1],
};

// ---- Formats & enums ----
pub const DXGI_FORMAT_UNKNOWN: u32 = 0;
pub const DXGI_FORMAT_R32G32B32_FLOAT: u32 = 6;
pub const DXGI_FORMAT_R16G16B16A16_FLOAT: u32 = 10;
pub const DXGI_FORMAT_R32G32_FLOAT: u32 = 16;
pub const DXGI_FORMAT_R32G8X24_TYPELESS: u32 = 19;
pub const DXGI_FORMAT_D32_FLOAT_S8X24_UINT: u32 = 20;
pub const DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS: u32 = 21;
pub const DXGI_FORMAT_R10G10B10A2_UNORM: u32 = 24;
pub const DXGI_FORMAT_R11G11B10_FLOAT: u32 = 26;
pub const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
pub const DXGI_FORMAT_R8G8B8A8_UNORM_SRGB: u32 = 29;
pub const DXGI_FORMAT_R32_TYPELESS: u32 = 39;
pub const DXGI_FORMAT_D32_FLOAT: u32 = 40;
pub const DXGI_FORMAT_R32_FLOAT: u32 = 41;
pub const DXGI_FORMAT_R32_UINT: u32 = 42;
pub const DXGI_FORMAT_R24G8_TYPELESS: u32 = 44;
pub const DXGI_FORMAT_D24_UNORM_S8_UINT: u32 = 45;
pub const DXGI_FORMAT_R24_UNORM_X8_TYPELESS: u32 = 46;
pub const DXGI_FORMAT_R16_TYPELESS: u32 = 53;
pub const DXGI_FORMAT_D16_UNORM: u32 = 55;
pub const DXGI_FORMAT_R16_UNORM: u32 = 56;
pub const DXGI_FORMAT_B8G8R8A8_UNORM: u32 = 87;
pub const DXGI_FORMAT_B8G8R8A8_UNORM_SRGB: u32 = 91;

pub const D3D12_COMMAND_LIST_TYPE_DIRECT: u32 = 0;

pub const D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV: u32 = 0;
pub const D3D12_DESCRIPTOR_HEAP_TYPE_RTV: u32 = 2;
pub const D3D12_DESCRIPTOR_HEAP_TYPE_DSV: u32 = 3;
pub const D3D12_DESCRIPTOR_HEAP_FLAG_NONE: u32 = 0;
pub const D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE: u32 = 1;

pub const D3D12_HEAP_TYPE_DEFAULT: u32 = 1;
pub const D3D12_HEAP_TYPE_UPLOAD: u32 = 2;

pub const D3D12_RESOURCE_DIMENSION_BUFFER: u32 = 1;
pub const D3D12_RESOURCE_DIMENSION_TEXTURE2D: u32 = 3;

pub const D3D12_TEXTURE_LAYOUT_UNKNOWN: u32 = 0;
pub const D3D12_TEXTURE_LAYOUT_ROW_MAJOR: u32 = 1;

pub const D3D12_RESOURCE_FLAG_NONE: u32 = 0;
pub const D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET: u32 = 0x1;
pub const D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL: u32 = 0x2;

pub const D3D12_RESOURCE_STATE_PRESENT: u32 = 0;
pub const D3D12_RESOURCE_STATE_RENDER_TARGET: u32 = 0x4;
pub const D3D12_RESOURCE_STATE_DEPTH_WRITE: u32 = 0x10;
pub const D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE: u32 = 0x80;
pub const D3D12_RESOURCE_STATE_COPY_DEST: u32 = 0x400;
pub const D3D12_RESOURCE_STATE_COPY_SOURCE: u32 = 0x800;
pub const D3D12_RESOURCE_STATE_GENERIC_READ: u32 = 0x1 | 0x2 | 0x40 | 0x80 | 0x200 | 0x800;

pub const D3D12_SHADER_COMPONENT_MAPPING_DEFAULT: u32 = 5768;
pub const D3D12_SRV_DIMENSION_TEXTURE2D: u32 = 4;
pub const D3D12_DSV_DIMENSION_TEXTURE2D: u32 = 3;

pub const D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST: u32 = 4;
pub const D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE: u32 = 3;

pub const D3D12_FILL_MODE_SOLID: u32 = 3;
pub const D3D12_CULL_MODE_NONE: u32 = 1;

pub const D3D12_COMPARISON_FUNC_GREATER_EQUAL: u32 = 7;

pub const D3D12_BLEND_ZERO: u32 = 1;
pub const D3D12_BLEND_ONE: u32 = 2;
pub const D3D12_BLEND_SRC_ALPHA: u32 = 5;
pub const D3D12_BLEND_INV_SRC_ALPHA: u32 = 6;
pub const D3D12_BLEND_OP_ADD: u32 = 1;

pub const D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE: u32 = 0;
pub const D3D12_ROOT_PARAMETER_TYPE_CBV: u32 = 2;
pub const D3D12_DESCRIPTOR_RANGE_TYPE_SRV: u32 = 0;
pub const D3D12_SHADER_VISIBILITY_ALL: u32 = 0;
pub const D3D12_SHADER_VISIBILITY_PIXEL: u32 = 5;
pub const D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT: u32 = 0x1;

pub const D3D12_FILTER_MIN_MAG_MIP_POINT: u32 = 0x0;
pub const D3D12_FILTER_MIN_MAG_MIP_LINEAR: u32 = 0x15;
pub const D3D12_TEXTURE_ADDRESS_MODE_WRAP: u32 = 1;
pub const D3D12_TEXTURE_ADDRESS_MODE_CLAMP: u32 = 3;

pub const D3D12_CLEAR_FLAG_DEPTH: u32 = 0x1;

// ---- Streamline 2.4.1 ABI structs (verified against sl_struct.h & sl_core_types.h) ----
#[repr(C)]
pub struct SlBaseStructure {
    pub next: *mut c_void,
    pub struct_type: [u8; 16],
    pub struct_version: usize,
}
const _: () = assert!(core::mem::size_of::<SlBaseStructure>() == 32);

#[repr(C)]
pub struct SlResource {
    pub base: SlBaseStructure, // +0x00..0x20
    pub res_type: u8,          // +0x20
    pub _pad0: [u8; 7],        // +0x21..0x28
    pub native: *mut c_void,   // +0x28 ID3D12Resource*
    pub memory: *mut c_void,   // +0x30
    pub view: *mut c_void,     // +0x38
    pub state: u32,            // +0x40 D3D12_RESOURCE_STATES
    pub width: u32,            // +0x44
    pub height: u32,           // +0x48
    pub native_format: u32,    // +0x4C
}

#[repr(C)]
pub struct SlResourceTag {
    pub base: SlBaseStructure,     // +0x00..0x20
    pub resource: *const SlResource, // +0x20
    pub buf_type: u32,             // +0x28 (0=Depth, 1=MVec, 2=HUDLess, 3=ScaleIn, 4=ScaleOut)
    pub lifecycle: u32,            // +0x2C
    pub extent: [u32; 4],          // +0x30 (top, left, width, height)
}
const _: () = assert!(core::mem::size_of::<SlResourceTag>() == 64);

// ---- D3D12 / DXGI Structs ----
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DXGI_SAMPLE_DESC {
    pub count: u32,
    pub quality: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_COMMAND_QUEUE_DESC {
    pub r#type: u32,
    pub priority: i32,
    pub flags: u32,
    pub node_mask: u32,
}
const _: () = assert!(core::mem::size_of::<D3D12_COMMAND_QUEUE_DESC>() == 16);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_DESCRIPTOR_HEAP_DESC {
    pub r#type: u32,
    pub num_descriptors: u32,
    pub flags: u32,
    pub node_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_CPU_DESCRIPTOR_HANDLE {
    pub ptr: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_GPU_DESCRIPTOR_HANDLE {
    pub ptr: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_HEAP_PROPERTIES {
    pub r#type: u32,
    pub cpu_page_property: u32,
    pub memory_pool_preference: u32,
    pub creation_node_mask: u32,
    pub visible_node_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_RESOURCE_DESC {
    pub dimension: u32,
    pub _pad0: u32,
    pub alignment: u64,
    pub width: u64,
    pub height: u32,
    pub depth_or_array_size: u16,
    pub mip_levels: u16,
    pub format: u32,
    pub sample_desc: DXGI_SAMPLE_DESC,
    pub layout: u32,
    pub flags: u32,
}
const _: () = assert!(core::mem::size_of::<D3D12_RESOURCE_DESC>() == 56);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_CLEAR_VALUE {
    pub format: u32,
    pub depth: f32,
    pub stencil: u8,
    pub _pad: [u8; 11],
}
const _: () = assert!(core::mem::size_of::<D3D12_CLEAR_VALUE>() == 20);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_RANGE {
    pub begin: usize,
    pub end: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_RESOURCE_TRANSITION_BARRIER {
    pub p_resource: *mut c_void,
    pub subresource: u32,
    pub state_before: u32,
    pub state_after: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_RESOURCE_BARRIER {
    pub r#type: u32,
    pub flags: u32,
    pub transition: D3D12_RESOURCE_TRANSITION_BARRIER,
}
const _: () = assert!(core::mem::size_of::<D3D12_RESOURCE_BARRIER>() == 32);

pub fn transition_barrier(res: *mut c_void, before: u32, after: u32) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        r#type: 0,
        flags: 0,
        transition: D3D12_RESOURCE_TRANSITION_BARRIER {
            p_resource: res,
            subresource: 0xFFFF_FFFF,
            state_before: before,
            state_after: after,
        },
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_SHADER_RESOURCE_VIEW_DESC {
    pub format: u32,
    pub view_dimension: u32,
    pub shader_4_component_mapping: u32,
    pub _pad: u32,
    pub most_detailed_mip: u32,
    pub mip_levels: u32,
    pub plane_slice: u32,
    pub resource_min_lod_clamp: f32,
    pub _pad2: [u32; 2],
}
const _: () = assert!(core::mem::size_of::<D3D12_SHADER_RESOURCE_VIEW_DESC>() == 40);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_DEPTH_STENCIL_VIEW_DESC {
    pub format: u32,
    pub view_dimension: u32,
    pub flags: u32,
    pub mip_slice: u32,
    pub _pad: [u32; 2],
}
const _: () = assert!(core::mem::size_of::<D3D12_DEPTH_STENCIL_VIEW_DESC>() == 24);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_RENDER_TARGET_VIEW_DESC {
    pub format: u32,
    pub view_dimension: u32,
    pub mip_slice: u32,
    pub plane_slice: u32,
    pub _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_VIEWPORT {
    pub top_left_x: f32,
    pub top_left_y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_VERTEX_BUFFER_VIEW {
    pub buffer_location: u64,
    pub size_in_bytes: u32,
    pub stride_in_bytes: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_INDEX_BUFFER_VIEW {
    pub buffer_location: u64,
    pub size_in_bytes: u32,
    pub format: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_SUBRESOURCE_FOOTPRINT {
    pub format: u32,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub row_pitch: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
    pub offset: u64,
    pub footprint: D3D12_SUBRESOURCE_FOOTPRINT,
    pub _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union D3D12_TEXTURE_COPY_LOCATION_UNION {
    pub placed_footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    pub subresource_index: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_TEXTURE_COPY_LOCATION {
    pub p_resource: *mut c_void,
    pub r#type: u32,
    pub _pad: u32,
    pub u: D3D12_TEXTURE_COPY_LOCATION_UNION,
}
const _: () = assert!(core::mem::size_of::<D3D12_TEXTURE_COPY_LOCATION>() == 48);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_DESCRIPTOR_RANGE {
    pub range_type: u32,
    pub num_descriptors: u32,
    pub base_shader_register: u32,
    pub register_space: u32,
    pub offset_in_descriptors_from_table_start: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_ROOT_DESCRIPTOR_TABLE {
    pub num_descriptor_ranges: u32,
    pub _pad: u32,
    pub p_descriptor_ranges: *const D3D12_DESCRIPTOR_RANGE,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_ROOT_DESCRIPTOR {
    pub shader_register: u32,
    pub register_space: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union D3D12_ROOT_PARAMETER_UNION {
    pub descriptor_table: D3D12_ROOT_DESCRIPTOR_TABLE,
    pub descriptor: D3D12_ROOT_DESCRIPTOR,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_ROOT_PARAMETER {
    pub parameter_type: u32,
    pub _pad: u32,
    pub u: D3D12_ROOT_PARAMETER_UNION,
    pub shader_visibility: u32,
    pub _pad2: u32,
}
const _: () = assert!(core::mem::size_of::<D3D12_ROOT_PARAMETER>() == 32);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_STATIC_SAMPLER_DESC {
    pub filter: u32,
    pub address_u: u32,
    pub address_v: u32,
    pub address_w: u32,
    pub mip_lod_bias: f32,
    pub max_anisotropy: u32,
    pub comparison_func: u32,
    pub border_color: u32,
    pub min_lod: f32,
    pub max_lod: f32,
    pub shader_register: u32,
    pub register_space: u32,
    pub shader_visibility: u32,
}
const _: () = assert!(core::mem::size_of::<D3D12_STATIC_SAMPLER_DESC>() == 52);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_ROOT_SIGNATURE_DESC {
    pub num_parameters: u32,
    pub _pad0: u32,
    pub p_parameters: *const D3D12_ROOT_PARAMETER,
    pub num_static_samplers: u32,
    pub _pad1: u32,
    pub p_static_samplers: *const D3D12_STATIC_SAMPLER_DESC,
    pub flags: u32,
    pub _pad2: u32,
}
const _: () = assert!(core::mem::size_of::<D3D12_ROOT_SIGNATURE_DESC>() == 40);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_SHADER_BYTECODE {
    pub p_shader_bytecode: *const c_void,
    pub bytecode_length: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_STREAM_OUTPUT_DESC {
    pub p_so_declaration: usize,
    pub num_entries: u32,
    pub _pad0: u32,
    pub p_buffer_strides: usize,
    pub num_strides: u32,
    pub rasterized_stream: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_RENDER_TARGET_BLEND_DESC {
    pub blend_enable: BOOL,
    pub logic_op_enable: BOOL,
    pub src_blend: u32,
    pub dest_blend: u32,
    pub blend_op: u32,
    pub src_blend_alpha: u32,
    pub dest_blend_alpha: u32,
    pub blend_op_alpha: u32,
    pub logic_op: u32,
    pub render_target_write_mask: u8,
    pub _pad: [u8; 3],
}
const _: () = assert!(core::mem::size_of::<D3D12_RENDER_TARGET_BLEND_DESC>() == 40);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_BLEND_DESC {
    pub alpha_to_coverage_enable: BOOL,
    pub independent_blend_enable: BOOL,
    pub render_target: [D3D12_RENDER_TARGET_BLEND_DESC; 8],
}
const _: () = assert!(core::mem::size_of::<D3D12_BLEND_DESC>() == 328);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_RASTERIZER_DESC {
    pub fill_mode: u32,
    pub cull_mode: u32,
    pub front_counter_clockwise: BOOL,
    pub depth_bias: i32,
    pub depth_bias_clamp: f32,
    pub slope_scaled_depth_bias: f32,
    pub depth_clip_enable: BOOL,
    pub multisample_enable: BOOL,
    pub antialiased_line_enable: BOOL,
    pub forced_sample_count: u32,
    pub conservative_raster: u32,
}
const _: () = assert!(core::mem::size_of::<D3D12_RASTERIZER_DESC>() == 44);

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_DEPTH_STENCILOP_DESC {
    pub stencil_fail_op: u32,
    pub stencil_depth_fail_op: u32,
    pub stencil_pass_op: u32,
    pub stencil_func: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_DEPTH_STENCIL_DESC {
    pub depth_enable: BOOL,
    pub depth_write_mask: u32,
    pub depth_func: u32,
    pub stencil_enable: BOOL,
    pub stencil_read_mask: u8,
    pub stencil_write_mask: u8,
    pub _pad: [u8; 2],
    pub front_face: D3D12_DEPTH_STENCILOP_DESC,
    pub back_face: D3D12_DEPTH_STENCILOP_DESC,
}
const _: () = assert!(core::mem::size_of::<D3D12_DEPTH_STENCIL_DESC>() == 52);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_INPUT_ELEMENT_DESC {
    pub semantic_name: *const u8,
    pub semantic_index: u32,
    pub format: u32,
    pub input_slot: u32,
    pub aligned_byte_offset: u32,
    pub input_slot_class: u32,
    pub instance_data_step_rate: u32,
}
const _: () = assert!(core::mem::size_of::<D3D12_INPUT_ELEMENT_DESC>() == 32);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_INPUT_LAYOUT_DESC {
    pub p_input_element_descs: *const D3D12_INPUT_ELEMENT_DESC,
    pub num_elements: u32,
    pub _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct D3D12_CACHED_PIPELINE_STATE {
    pub p_cached_blob: usize,
    pub cached_blob_size_in_bytes: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D3D12_GRAPHICS_PIPELINE_STATE_DESC {
    pub p_root_signature: *mut c_void,
    pub vs: D3D12_SHADER_BYTECODE,
    pub ps: D3D12_SHADER_BYTECODE,
    pub ds: D3D12_SHADER_BYTECODE,
    pub hs: D3D12_SHADER_BYTECODE,
    pub gs: D3D12_SHADER_BYTECODE,
    pub stream_output: D3D12_STREAM_OUTPUT_DESC,
    pub blend_state: D3D12_BLEND_DESC,
    pub sample_mask: u32,
    pub rasterizer_state: D3D12_RASTERIZER_DESC,
    pub depth_stencil_state: D3D12_DEPTH_STENCIL_DESC,
    pub input_layout: D3D12_INPUT_LAYOUT_DESC,
    pub ib_strip_cut_value: u32,
    pub primitive_topology_type: u32,
    pub num_render_targets: u32,
    pub rtv_formats: [u32; 8],
    pub dsv_format: u32,
    pub sample_desc: DXGI_SAMPLE_DESC,
    pub node_mask: u32,
    pub _pad_cache: u32,
    pub cached_pso: D3D12_CACHED_PIPELINE_STATE,
    pub flags: u32,
    pub _pad_end: u32,
}
const _: () = assert!(core::mem::size_of::<D3D12_GRAPHICS_PIPELINE_STATE_DESC>() == 656);

pub type FnD3D12SerializeRootSignature = unsafe extern "system" fn(
    p_root_signature: *const D3D12_ROOT_SIGNATURE_DESC,
    version: u32,
    pp_blob: *mut *mut c_void,
    pp_error_blob: *mut *mut c_void,
) -> HRESULT;

pub type FnD3DCompile = unsafe extern "system" fn(
    p_src_data: *const c_void,
    src_data_size: usize,
    p_source_name: *const u8,
    p_defines: *const c_void,
    p_include: *const c_void,
    p_entrypoint: *const u8,
    p_target: *const u8,
    flags1: u32,
    flags2: u32,
    pp_code: *mut *mut c_void,
    pp_error_msgs: *mut *mut c_void,
) -> HRESULT;

// ---- COM vtable dispatch helpers ----
#[inline(always)]
pub unsafe fn vtbl(obj: *mut c_void) -> *const usize {
    *(obj as *const *const usize)
}

#[inline(always)]
pub unsafe fn com_release(obj: *mut c_void) {
    if !obj.is_null() {
        let f: unsafe extern "system" fn(*mut c_void) -> u32 = core::mem::transmute(*vtbl(obj).add(2));
        f(obj);
    }
}

#[inline(always)]
pub unsafe fn com_query_interface(obj: *mut c_void, riid: &GUID, out: *mut *mut c_void) -> HRESULT {
    let f: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(obj).add(0));
    f(obj, riid as *const GUID, out)
}

#[inline(always)]
pub unsafe fn blob_ptr(blob: *mut c_void) -> *const c_void {
    let f: unsafe extern "system" fn(*mut c_void) -> *const c_void = core::mem::transmute(*vtbl(blob).add(3));
    f(blob)
}

#[inline(always)]
pub unsafe fn blob_size(blob: *mut c_void) -> usize {
    let f: unsafe extern "system" fn(*mut c_void) -> usize = core::mem::transmute(*vtbl(blob).add(4));
    f(blob)
}

// ID3D12Device
pub unsafe fn dev_create_command_queue(dev: *mut c_void, desc: &D3D12_COMMAND_QUEUE_DESC) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, *const D3D12_COMMAND_QUEUE_DESC, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(dev).add(8));
    if succeeded(f(dev, desc, &IID_ID3D12_COMMAND_QUEUE, &mut out)) { out } else { ptr::null_mut() }
}
pub unsafe fn dev_create_command_allocator(dev: *mut c_void, ty: u32) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, u32, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(dev).add(9));
    if succeeded(f(dev, ty, &IID_ID3D12_COMMAND_ALLOCATOR, &mut out)) { out } else { ptr::null_mut() }
}
pub unsafe fn dev_create_graphics_pso(dev: *mut c_void, desc: &D3D12_GRAPHICS_PIPELINE_STATE_DESC) -> (*mut c_void, HRESULT) {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, *const D3D12_GRAPHICS_PIPELINE_STATE_DESC, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(dev).add(10));
    let hr = f(dev, desc, &IID_ID3D12_PIPELINE_STATE, &mut out);
    (if succeeded(hr) { out } else { ptr::null_mut() }, hr)
}
pub unsafe fn dev_create_command_list(dev: *mut c_void, ty: u32, alloc: *mut c_void) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, u32, u32, *mut c_void, *mut c_void, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(dev).add(12));
    if succeeded(f(dev, 0, ty, alloc, ptr::null_mut(), &IID_ID3D12_GRAPHICS_COMMAND_LIST, &mut out)) { out } else { ptr::null_mut() }
}
pub unsafe fn dev_create_descriptor_heap(dev: *mut c_void, desc: &D3D12_DESCRIPTOR_HEAP_DESC) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, *const D3D12_DESCRIPTOR_HEAP_DESC, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(dev).add(14));
    if succeeded(f(dev, desc, &IID_ID3D12_DESCRIPTOR_HEAP, &mut out)) { out } else { ptr::null_mut() }
}
pub unsafe fn dev_get_descriptor_inc(dev: *mut c_void, ty: u32) -> usize {
    let f: unsafe extern "system" fn(*mut c_void, u32) -> u32 = core::mem::transmute(*vtbl(dev).add(15));
    f(dev, ty) as usize
}
pub unsafe fn dev_create_root_signature(dev: *mut c_void, blob: *mut c_void) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, u32, *const c_void, usize, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(dev).add(16));
    if succeeded(f(dev, 0, blob_ptr(blob), blob_size(blob), &IID_ID3D12_ROOT_SIGNATURE, &mut out)) { out } else { ptr::null_mut() }
}
pub unsafe fn dev_create_srv(dev: *mut c_void, res: *mut c_void, desc: *const D3D12_SHADER_RESOURCE_VIEW_DESC, cpu: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *const D3D12_SHADER_RESOURCE_VIEW_DESC, D3D12_CPU_DESCRIPTOR_HANDLE) =
        core::mem::transmute(*vtbl(dev).add(18));
    f(dev, res, desc, cpu);
}
pub unsafe fn dev_create_rtv(dev: *mut c_void, res: *mut c_void, desc: *const D3D12_RENDER_TARGET_VIEW_DESC, cpu: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *const D3D12_RENDER_TARGET_VIEW_DESC, D3D12_CPU_DESCRIPTOR_HANDLE) =
        core::mem::transmute(*vtbl(dev).add(20));
    f(dev, res, desc, cpu);
}
pub unsafe fn dev_create_dsv(dev: *mut c_void, res: *mut c_void, desc: *const D3D12_DEPTH_STENCIL_VIEW_DESC, cpu: D3D12_CPU_DESCRIPTOR_HANDLE) {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *const D3D12_DEPTH_STENCIL_VIEW_DESC, D3D12_CPU_DESCRIPTOR_HANDLE) =
        core::mem::transmute(*vtbl(dev).add(21));
    f(dev, res, desc, cpu);
}
pub unsafe fn dev_create_committed_resource(
    dev: *mut c_void, heap: &D3D12_HEAP_PROPERTIES, desc: &D3D12_RESOURCE_DESC,
    init_state: u32, clear_val: *const D3D12_CLEAR_VALUE,
) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(
        *mut c_void, *const D3D12_HEAP_PROPERTIES, u32, *const D3D12_RESOURCE_DESC, u32,
        *const D3D12_CLEAR_VALUE, *const GUID, *mut *mut c_void,
    ) -> HRESULT = core::mem::transmute(*vtbl(dev).add(27));
    if succeeded(f(dev, heap, 0, desc, init_state, clear_val, &IID_ID3D12_RESOURCE, &mut out)) { out } else { ptr::null_mut() }
}
pub unsafe fn dev_create_fence(dev: *mut c_void, init_val: u64) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, u64, u32, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(dev).add(36));
    if succeeded(f(dev, init_val, 0, &IID_ID3D12_FENCE, &mut out)) { out } else { ptr::null_mut() }
}

// ID3D12DescriptorHeap
pub unsafe fn heap_cpu_start(heap: *mut c_void) -> D3D12_CPU_DESCRIPTOR_HANDLE {
    let mut out = D3D12_CPU_DESCRIPTOR_HANDLE::default();
    let f: unsafe extern "system" fn(*mut c_void, *mut D3D12_CPU_DESCRIPTOR_HANDLE) -> *mut D3D12_CPU_DESCRIPTOR_HANDLE =
        core::mem::transmute(*vtbl(heap).add(9));
    f(heap, &mut out);
    out
}
pub unsafe fn heap_gpu_start(heap: *mut c_void) -> D3D12_GPU_DESCRIPTOR_HANDLE {
    let mut out = D3D12_GPU_DESCRIPTOR_HANDLE::default();
    let f: unsafe extern "system" fn(*mut c_void, *mut D3D12_GPU_DESCRIPTOR_HANDLE) -> *mut D3D12_GPU_DESCRIPTOR_HANDLE =
        core::mem::transmute(*vtbl(heap).add(10));
    f(heap, &mut out);
    out
}

// ID3D12Resource
pub unsafe fn res_map(res: *mut c_void) -> *mut u8 {
    let mut out = ptr::null_mut();
    let range = D3D12_RANGE { begin: 0, end: 0 };
    let f: unsafe extern "system" fn(*mut c_void, u32, *const D3D12_RANGE, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(res).add(8));
    if succeeded(f(res, 0, &range, &mut out)) { out as *mut u8 } else { ptr::null_mut() }
}
pub unsafe fn res_unmap(res: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void, u32, *const D3D12_RANGE) = core::mem::transmute(*vtbl(res).add(9));
    f(res, 0, ptr::null());
}
pub unsafe fn res_get_desc(res: *mut c_void) -> D3D12_RESOURCE_DESC {
    let mut out = D3D12_RESOURCE_DESC::default();
    let f: unsafe extern "system" fn(*mut c_void, *mut D3D12_RESOURCE_DESC) -> *mut D3D12_RESOURCE_DESC =
        core::mem::transmute(*vtbl(res).add(10));
    f(res, &mut out);
    out
}
pub unsafe fn res_gpu_va(res: *mut c_void) -> u64 {
    let f: unsafe extern "system" fn(*mut c_void) -> u64 = core::mem::transmute(*vtbl(res).add(11));
    f(res)
}

// ID3D12CommandQueue
pub unsafe fn queue_get_device(queue: *mut c_void) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(queue).add(7));
    if succeeded(f(queue, &IID_ID3D12_DEVICE, &mut out)) { out } else { ptr::null_mut() }
}
pub unsafe fn queue_get_desc(queue: *mut c_void) -> D3D12_COMMAND_QUEUE_DESC {
    let mut out = D3D12_COMMAND_QUEUE_DESC::default();
    let f: unsafe extern "system" fn(*mut c_void, *mut D3D12_COMMAND_QUEUE_DESC) -> *mut D3D12_COMMAND_QUEUE_DESC =
        core::mem::transmute(*vtbl(queue).add(18));
    f(queue, &mut out);
    out
}
pub unsafe fn queue_signal(queue: *mut c_void, fence: *mut c_void, val: u64) -> HRESULT {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void, u64) -> HRESULT = core::mem::transmute(*vtbl(queue).add(14));
    f(queue, fence, val)
}

// ID3D12Fence
pub unsafe fn fence_completed_value(fence: *mut c_void) -> u64 {
    let f: unsafe extern "system" fn(*mut c_void) -> u64 = core::mem::transmute(*vtbl(fence).add(8));
    f(fence)
}
pub unsafe fn fence_set_event(fence: *mut c_void, val: u64, ev: HANDLE) -> HRESULT {
    let f: unsafe extern "system" fn(*mut c_void, u64, HANDLE) -> HRESULT = core::mem::transmute(*vtbl(fence).add(9));
    f(fence, val, ev)
}

// ID3D12CommandAllocator
pub unsafe fn alloc_reset(alloc: *mut c_void) -> HRESULT {
    let f: unsafe extern "system" fn(*mut c_void) -> HRESULT = core::mem::transmute(*vtbl(alloc).add(8));
    f(alloc)
}

// ID3D12GraphicsCommandList
pub unsafe fn cmd_close(cl: *mut c_void) -> HRESULT {
    let f: unsafe extern "system" fn(*mut c_void) -> HRESULT = core::mem::transmute(*vtbl(cl).add(9));
    f(cl)
}
pub unsafe fn cmd_reset(cl: *mut c_void, alloc: *mut c_void) -> HRESULT {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT = core::mem::transmute(*vtbl(cl).add(10));
    f(cl, alloc, ptr::null_mut())
}
pub unsafe fn cmd_draw(cl: *mut c_void, vcnt: u32, icnt: u32, start_v: u32, start_i: u32) {
    let f: unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32) = core::mem::transmute(*vtbl(cl).add(12));
    f(cl, vcnt, icnt, start_v, start_i);
}
pub unsafe fn cmd_draw_indexed(cl: *mut c_void, idx_cnt: u32, inst_cnt: u32, start_idx: u32, base_v: i32, start_inst: u32) {
    let f: unsafe extern "system" fn(*mut c_void, u32, u32, u32, i32, u32) = core::mem::transmute(*vtbl(cl).add(13));
    f(cl, idx_cnt, inst_cnt, start_idx, base_v, start_inst);
}
pub unsafe fn cmd_copy_texture_region(cl: *mut c_void, dst: &D3D12_TEXTURE_COPY_LOCATION, src: &D3D12_TEXTURE_COPY_LOCATION) {
    let f: unsafe extern "system" fn(*mut c_void, *const D3D12_TEXTURE_COPY_LOCATION, u32, u32, u32, *const D3D12_TEXTURE_COPY_LOCATION, *const c_void) =
        core::mem::transmute(*vtbl(cl).add(16));
    f(cl, dst, 0, 0, 0, src, ptr::null());
}
pub unsafe fn cmd_copy_resource(cl: *mut c_void, dst: *mut c_void, src: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) = core::mem::transmute(*vtbl(cl).add(17));
    f(cl, dst, src);
}
pub unsafe fn cmd_ia_topology(cl: *mut c_void, topo: u32) {
    let f: unsafe extern "system" fn(*mut c_void, u32) = core::mem::transmute(*vtbl(cl).add(20));
    f(cl, topo);
}
pub unsafe fn cmd_rs_viewports(cl: *mut c_void, vp: &D3D12_VIEWPORT) {
    let f: unsafe extern "system" fn(*mut c_void, u32, *const D3D12_VIEWPORT) = core::mem::transmute(*vtbl(cl).add(21));
    f(cl, 1, vp);
}
pub unsafe fn cmd_rs_scissors(cl: *mut c_void, rc: &D3D12_RECT) {
    let f: unsafe extern "system" fn(*mut c_void, u32, *const D3D12_RECT) = core::mem::transmute(*vtbl(cl).add(22));
    f(cl, 1, rc);
}
pub unsafe fn cmd_set_pso(cl: *mut c_void, pso: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void) = core::mem::transmute(*vtbl(cl).add(25));
    f(cl, pso);
}
pub unsafe fn cmd_barriers(cl: *mut c_void, bars: &[D3D12_RESOURCE_BARRIER]) {
    let f: unsafe extern "system" fn(*mut c_void, u32, *const D3D12_RESOURCE_BARRIER) = core::mem::transmute(*vtbl(cl).add(26));
    f(cl, bars.len() as u32, bars.as_ptr());
}
pub unsafe fn cmd_set_descriptor_heaps(cl: *mut c_void, heap: *mut c_void) {
    let arr = [heap];
    let f: unsafe extern "system" fn(*mut c_void, u32, *const *mut c_void) = core::mem::transmute(*vtbl(cl).add(28));
    f(cl, 1, arr.as_ptr());
}
pub unsafe fn cmd_set_graphics_root_sig(cl: *mut c_void, rs: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void) = core::mem::transmute(*vtbl(cl).add(30));
    f(cl, rs);
}
pub unsafe fn cmd_set_graphics_root_table(cl: *mut c_void, param: u32, gpu: D3D12_GPU_DESCRIPTOR_HANDLE) {
    let f: unsafe extern "system" fn(*mut c_void, u32, D3D12_GPU_DESCRIPTOR_HANDLE) = core::mem::transmute(*vtbl(cl).add(32));
    f(cl, param, gpu);
}
pub unsafe fn cmd_set_graphics_root_cbv(cl: *mut c_void, param: u32, gpu_va: u64) {
    let f: unsafe extern "system" fn(*mut c_void, u32, u64) = core::mem::transmute(*vtbl(cl).add(38));
    f(cl, param, gpu_va);
}
pub unsafe fn cmd_ia_ib(cl: *mut c_void, ibv: &D3D12_INDEX_BUFFER_VIEW) {
    let f: unsafe extern "system" fn(*mut c_void, *const D3D12_INDEX_BUFFER_VIEW) = core::mem::transmute(*vtbl(cl).add(43));
    f(cl, ibv);
}
pub unsafe fn cmd_ia_vb(cl: *mut c_void, vbv: &D3D12_VERTEX_BUFFER_VIEW) {
    let f: unsafe extern "system" fn(*mut c_void, u32, u32, *const D3D12_VERTEX_BUFFER_VIEW) = core::mem::transmute(*vtbl(cl).add(44));
    f(cl, 0, 1, vbv);
}
pub unsafe fn cmd_om_set_rts(cl: *mut c_void, rtv: &D3D12_CPU_DESCRIPTOR_HANDLE, dsv: *const D3D12_CPU_DESCRIPTOR_HANDLE) {
    let f: unsafe extern "system" fn(*mut c_void, u32, *const D3D12_CPU_DESCRIPTOR_HANDLE, BOOL, *const D3D12_CPU_DESCRIPTOR_HANDLE) =
        core::mem::transmute(*vtbl(cl).add(46));
    f(cl, 1, rtv, 0, dsv);
}
pub unsafe fn cmd_clear_dsv(cl: *mut c_void, dsv: D3D12_CPU_DESCRIPTOR_HANDLE, depth: f32) {
    let f: unsafe extern "system" fn(*mut c_void, D3D12_CPU_DESCRIPTOR_HANDLE, u32, f32, u8, u32, *const D3D12_RECT) =
        core::mem::transmute(*vtbl(cl).add(47));
    f(cl, dsv, D3D12_CLEAR_FLAG_DEPTH, depth, 0, 0, ptr::null());
}

// IDXGISwapChain3
pub unsafe fn sc_get_device(sc: *mut c_void) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(sc).add(7));
    if succeeded(f(sc, &IID_ID3D12_DEVICE, &mut out)) { out } else { ptr::null_mut() }
}
pub unsafe fn sc_get_buffer(sc: *mut c_void, idx: u32) -> *mut c_void {
    let mut out = ptr::null_mut();
    let f: unsafe extern "system" fn(*mut c_void, u32, *const GUID, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*vtbl(sc).add(9));
    if succeeded(f(sc, idx, &IID_ID3D12_RESOURCE, &mut out)) { out } else { ptr::null_mut() }
}
pub unsafe fn sc3_get_current_bb_index(sc3: *mut c_void) -> u32 {
    let f: unsafe extern "system" fn(*mut c_void) -> u32 = core::mem::transmute(*vtbl(sc3).add(36));
    f(sc3)
}
