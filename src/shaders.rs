//! Embedded HLSL 5.0 shaders with REAL GTA 6 Reverse-Z Scene Depth Occlusion (`t3 = tex_depth`).
//! Death Star draws strictly in the real sky behind buildings, trees, cars, and Jason;
//! 3D superlaser beams and expanding planetary fireball wall depth-test against real world geometry!

pub const SHADER_SRC: &str = r#"
cbuffer DrawCB : register(b0)
{
    float4 cam_pos;       // xyz = camera world pos, w = time
    float4 cam_right;     // xyz = camera right, w = eclipse (0..1)
    float4 cam_up;        // xyz = camera up, w = charge (0..1)
    float4 cam_fwd;       // xyz = camera forward, w = fire (0..1)
    float4 proj_params;   // x = 1/(tan_half_fov*aspect), y = 1/tan_half_fov, z = near_z (0.15), w = aspect
    float4 obj_pos_rad;   // xyz = object world pos, w = radius/scale
    float4 obj_x;         // xyz = local X axis * sx, w = boom (0..1)
    float4 obj_y;         // xyz = local Y axis * sy, w = flash (0..1)
    float4 obj_z;         // xyz = local Z axis * sz, w = mode
    float4 sun_dir_int;   // xyz = normalized sun dir, w = intensity
    float4 color_a;       // rgba primary color (or impact_pos in Eclipse)
    float4 color_b;       // rgba secondary color
    float4 dish_world;    // xyz = focal/dish world pos, w = dish radius
    float4 screen_info;   // x = inv_w, y = inv_h, z = has_depth (0 or 1), w = depth_inv_w_scale
    float4 env_light;     // xyz = live GTA 6 time-of-day sun/moon color, w = day_factor (0..1)
    float4 shadow_dir;    // xyz = normalized 3D shadow light dir through Death Star, w = fade_out
};

Texture2D tex_bb    : register(t0);
Texture2D tex_hull  : register(t1);
Texture2D tex_dish  : register(t2);
Texture2D tex_depth : register(t3);

SamplerState samp_linear : register(s0);
SamplerState samp_clamp  : register(s1);
SamplerState samp_point  : register(s2);

float hash31(float3 p)
{
    p = frac(p * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return frac((p.x + p.y) * p.z);
}

float noise3(float3 p)
{
    float3 i = floor(p);
    float3 f = frac(p);
    f = f * f * (3.0 - 2.0 * f);

    float n000 = hash31(i + float3(0,0,0));
    float n100 = hash31(i + float3(1,0,0));
    float n010 = hash31(i + float3(0,1,0));
    float n110 = hash31(i + float3(1,1,0));
    float n001 = hash31(i + float3(0,0,1));
    float n101 = hash31(i + float3(1,0,1));
    float n011 = hash31(i + float3(0,1,1));
    float n111 = hash31(i + float3(1,1,1));

    float nx00 = lerp(n000, n100, f.x);
    float nx10 = lerp(n010, n110, f.x);
    float nx01 = lerp(n001, n101, f.x);
    float nx11 = lerp(n011, n111, f.x);
    float nxy0 = lerp(nx00, nx10, f.y);
    float nxy1 = lerp(nx01, nx11, f.y);
    return lerp(nxy0, nxy1, f.z);
}

float fbm3(float3 p)
{
    float v = 0.0;
    float a = 0.52;
    for (int i = 0; i < 4; i++)
    {
        v += a * noise3(p);
        p = p * 2.07 + float3(13.7, -7.3, 5.1);
        a *= 0.5;
    }
    return v;
}

float4 project_world(float3 wp)
{
    float3 rel = wp - cam_pos.xyz;
    float vx = dot(rel, cam_right.xyz);
    float vy = dot(rel, cam_up.xyz);
    float vz = dot(rel, cam_fwd.xyz);
    // Reverse-Z infinite far plane: ndc.z = near_z / vz (matches GTA 6 RAGE reverse-Z!)
    return float4(vx * proj_params.x, vy * proj_params.y, proj_params.z, vz);
}

// Samples GTA 6's real Reverse-Z scene depth buffer (0.0 = sky, >0 = solid world geometry)
float sample_scene_depth(float2 uv)
{
    if (screen_info.z < 0.5) return 0.0;
    return tex_depth.SampleLevel(samp_point, uv, 0).r;
}

// Joint Bilateral Depth Upsampling (1120x624 jittered DLSS depth -> razor-sharp 1920x1080 color edges!)
// Eliminates 1-2px bright building outlines and dark halos around Jason/skyscrapers!
float sample_bilateral_depth(float2 uv, float3 center_col)
{
    if (screen_info.z < 0.5) return 0.0;
    float d0 = tex_depth.SampleLevel(samp_point, uv, 0).r;
    float scale = max(screen_info.w, 1.0);
    float2 step_uv = screen_info.xy * scale;

    const float SKY_EPS = 0.0000005;
    float d_l = tex_depth.SampleLevel(samp_point, uv + float2(-step_uv.x, 0.0), 0).r;
    float d_r = tex_depth.SampleLevel(samp_point, uv + float2( step_uv.x, 0.0), 0).r;
    float d_u = tex_depth.SampleLevel(samp_point, uv + float2(0.0, -step_uv.y), 0).r;
    float d_d = tex_depth.SampleLevel(samp_point, uv + float2(0.0,  step_uv.y), 0).r;

    float s_sum = step(d0, SKY_EPS) + step(d_l, SKY_EPS) + step(d_r, SKY_EPS) + step(d_u, SKY_EPS) + step(d_d, SKY_EPS);
    // Pure sky (5/5 sky) or pure solid interior (0/5 sky): fast-path return!
    if (s_sum < 0.5 || s_sum > 4.5) return d0;

    // On a building/character-to-sky silhouette! Compare 1080p center_col against the 8 surrounding
    // depth-texel interiors (1.35x stride guarantees clean interior color, bypassing 624p/jitter edge blur).
    float2 offs[8] = {
        float2(-1.0,  0.0), float2( 1.0,  0.0),
        float2( 0.0, -1.0), float2( 0.0,  1.0),
        float2(-1.0, -1.0), float2( 1.0, -1.0),
        float2(-1.0,  1.0), float2( 1.0,  1.0)
    };
    float best_d = d0;
    float best_err = 1e9;
    [unroll]
    for (int k = 0; k < 8; k++)
    {
        float2 d_uv = uv + offs[k] * step_uv;
        float2 c_uv = uv + offs[k] * (step_uv * 1.35);
        float3 tap_col = tex_bb.SampleLevel(samp_clamp, c_uv, 0).rgb;
        float tap_d = tex_depth.SampleLevel(samp_point, d_uv, 0).r;
        float3 diff = tap_col - center_col;
        float err = dot(diff, diff) + dot(offs[k], offs[k]) * 0.0008;
        if (err < best_err)
        {
            best_err = err;
            best_d = tap_d;
        }
    }
    return best_d;
}

// ============================================================================
// PASS 1: Photographic World Eclipse Shadow + Atmospheric Scatter & Blast
// ============================================================================
struct VSFullOut
{
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

VSFullOut VS_Fullscreen(uint vid : SV_VertexID)
{
    VSFullOut o;
    float2 uv = float2((vid << 1) & 2, vid & 2);
    o.uv = uv;
    o.pos = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    return o;
}

float4 PS_Eclipse(VSFullOut i) : SV_TARGET
{
    float3 bg = tex_bb.Sample(samp_clamp, i.uv).rgb;
    float eclipse  = cam_right.w;
    float charge   = cam_up.w;
    float fire     = cam_fwd.w;
    float boom     = obj_x.w;
    float flash    = obj_y.w;
    float t        = cam_pos.w;
    float fade_out = shadow_dir.w;

    float ndc_x = i.uv.x * 2.0 - 1.0;
    float ndc_y = 1.0 - i.uv.y * 2.0;
    float3 ray = normalize(
        cam_fwd.xyz
        + cam_right.xyz * (ndc_x / proj_params.x)
        + cam_up.xyz    * (ndc_y / proj_params.y)
    );

    float scene_d = sample_bilateral_depth(i.uv, bg);
    bool has_depth = screen_info.z > 0.5;
    // Strict Reverse-Z sky threshold (5e-7 ~= 100-300 km): EVERY far building/mountain LOD is treated as real world geometry!
    float is_world = has_depth ? step(0.0000005, scene_d) : smoothstep(0.18, -0.10, ray.z);

    float3 ds_dir = normalize(obj_pos_rad.xyz - cam_pos.xyz);
    float3 L_s = normalize(shadow_dir.xyz); // Exact live GTA 6 sun direction!
    float day_strength = smoothstep(0.06, 0.25, env_light.w);

    // ---- REAL 3D WORLD-SPACE RAY-SPHERE SHADOW ALONG THE LIVE GTA 6 SUN ----
    // A surface pixel wp is shadowed ONLY if the ray from wp toward the REAL sun (+L_s)
    // physically intersects the 3D Death Star sphere! If the Death Star is NOT between the sun
    // and the ground/buildings, ZERO shadow is cast there.
    float world_umbra = 0.0;
    float world_penumbra = 0.0;
    if (has_depth && is_world > 0.5 && day_strength > 0.001)
    {
        float vz = clamp(proj_params.z / max(scene_d, 1e-7), 0.15, 25000.0);
        float3 wp = cam_pos.xyz
            + cam_fwd.xyz   * vz
            + cam_right.xyz * (vz * (ndc_x / proj_params.x))
            + cam_up.xyz    * (vz * (ndc_y / proj_params.y));

        float3 delta = obj_pos_rad.xyz - wp;
        float proj_s = dot(delta, L_s);
        if (proj_s > 0.0)
        {
            float3 perp_v = delta - L_s * proj_s;
            float u = length(perp_v) / max(obj_pos_rad.w, 1.0);
            float penumbra_half = 0.06 + saturate(proj_s / 30000.0) * 0.08;
            world_penumbra = smoothstep(1.0 + penumbra_half, 1.0 - penumbra_half, u);
            world_umbra    = smoothstep(1.0 - penumbra_half, 0.55, u);
        }
    }

    float world_shadow = world_penumbra * fade_out;

    // Physically grounded outdoor shadow shading:
    // - Sunlit surfaces lose direct warm sunlight -> drop cleanly to cool blue-grey skylight ambient (~32-42%)
    // - Already-shaded areas (alleys, underpasses, dark shadows) barely change (~82% — NEVER crushed to black!)
    // - Emissives (headlights, brake lights, neon signs, streetlamps, explosions) stay blazing bright!
    float luma = dot(bg, float3(0.2126, 0.7152, 0.0722));
    float sunlit_fac = smoothstep(0.04, 0.34, luma);
    float max_c = max(bg.r, max(bg.g, bg.b));
    float min_c = min(bg.r, min(bg.g, bg.b));
    float sat = (max_c > 1e-4) ? ((max_c - min_c) / max_c) : 0.0;
    float emissive_keep = saturate(
        smoothstep(0.82, 1.15, max_c)
        + smoothstep(0.55, 0.90, max_c) * smoothstep(0.55, 0.85, sat) * 0.75
    );

    float eff_world_s = world_shadow * day_strength * (1.0 - emissive_keep * 0.85);
    float umbra_depth = lerp(0.42, 0.30, world_umbra * fade_out);
    float direct_cut  = lerp(0.82, umbra_depth, sunlit_fac);
    float world_mul   = lerp(1.0, direct_cut, eff_world_s);
    float3 world_tint = lerp(float3(1.0, 1.0, 1.0), float3(0.74, 0.85, 1.06), eff_world_s * (0.40 + 0.60 * sunlit_fac));

    // Sky: ONLY darken overhead sky if the Death Star is ACTUALLY eclipsing the real sun from the camera!
    float3 cam_delta = obj_pos_rad.xyz - cam_pos.xyz;
    float cam_proj = dot(cam_delta, L_s);
    float real_cam_eclipse = 0.0;
    if (cam_proj > 0.0)
    {
        float3 cam_perp = cam_delta - L_s * cam_proj;
        float cam_u = length(cam_perp) / max(obj_pos_rad.w, 1.0);
        real_cam_eclipse = smoothstep(1.22, 0.72, cam_u);
    }
    float ds_ang = saturate(dot(ray, ds_dir));
    float sky_umbra = smoothstep(0.08, 0.82, ds_ang) * smoothstep(-0.02, 0.34, ray.z);
    float sky_s = sky_umbra * real_cam_eclipse * day_strength * fade_out;
    float sky_mul = lerp(1.0, 0.58, sky_s);
    float3 sky_tint = lerp(float3(1.0, 1.0, 1.0), float3(0.76, 0.85, 1.04), sky_s * 0.75);

    float3 col = (is_world > 0.5) ? (bg * world_mul * world_tint) : (bg * sky_mul * sky_tint);

    // Emerald-green superlaser atmospheric scatter washing over sky & clouds during charge & fire
    float3 dish_dir = normalize(dish_world.xyz - cam_pos.xyz);
    float dish_glow = pow(saturate(dot(ray, dish_dir)), 3.2);
    float dish_wide = pow(saturate(dot(ray, dish_dir) * 0.5 + 0.5), 1.8);
    float pulse = 0.85 + 0.15 * sin(t * 14.0);
    float green_env = (charge * 0.45 + fire * 1.05) * pulse;
    col += float3(0.08, 0.95, 0.36) * (dish_glow * 0.48 + dish_wide * 0.12) * green_env;

    // Molten orange-red apocalyptic sky glow when the world explodes
    if (boom > 0.001)
    {
        float3 imp_dir = normalize(color_a.xyz - cam_pos.xyz);
        float imp_glow = pow(saturate(dot(ray, imp_dir) * 0.5 + 0.5), 1.6);
        float horizon_glow = exp(-abs(ray.z) * 4.5);
        float heat = boom * (0.30 + 0.62 * imp_glow + 0.32 * horizon_glow);
        col = lerp(col, col * float3(1.42, 0.72, 0.42), saturate(boom * 0.70));
        col += float3(1.0, 0.36, 0.06) * heat * 0.50;
    }

    // Blinding impact & planetary detonation HDR flash
    if (flash > 0.001)
    {
        float3 flash_col = lerp(float3(0.55, 1.0, 0.72), float3(1.0, 0.88, 0.62), saturate(boom * 1.5));
        col = lerp(col, flash_col * 1.30, saturate(flash));
    }

    return float4(saturate(col), 1.0);
}

// ============================================================================
// PASS 2: Real 3D Death Star Mesh — 100% SKY-OCCLUDED BEHIND BUILDINGS/TREES/JASON!
// ============================================================================
struct VSDsIn
{
    float3 pos    : POSITION;
    float3 normal : NORMAL;
    float2 uv     : TEXCOORD0;
    float  mat_id : TEXCOORD1;
};

struct VSDsOut
{
    float4 pos       : SV_POSITION;
    float3 world_pos : TEXCOORD0;
    float3 world_nrm : TEXCOORD1;
    float3 local_pos : TEXCOORD2;
    float2 uv        : TEXCOORD3;
    float  mat_id    : TEXCOORD4;
};

VSDsOut VS_DeathStar(VSDsIn i)
{
    VSDsOut o;
    float3 wp = obj_pos_rad.xyz
        + i.pos.x * obj_x.xyz
        + i.pos.y * obj_y.xyz
        + i.pos.z * obj_z.xyz;
    float3 wn = normalize(
        i.normal.x * normalize(obj_x.xyz)
        + i.normal.y * normalize(obj_y.xyz)
        + i.normal.z * normalize(obj_z.xyz)
    );
    o.pos = project_world(wp);
    o.world_pos = wp;
    o.world_nrm = wn;
    o.local_pos = i.pos;
    o.uv = i.uv;
    o.mat_id = i.mat_id;
    return o;
}

float4 PS_DeathStar(VSDsOut i) : SV_TARGET
{
    float2 screen_uv = i.pos.xy * screen_info.xy;

    // Sample REAL LIVE GTA 6 sky behind this pixel FIRST (needed for Joint Bilateral 1080p edge upsampling!)
    float3 sky_behind = tex_bb.Sample(samp_clamp, screen_uv).rgb;

    // REAL GTA 6 SCENE DEPTH OCCLUSION WITH JOINT BILATERAL 1080P UPSAMPLING (ZERO OUTLINES!)
    const float SKY_EPS = 0.0000005;
    if (screen_info.z > 0.5)
    {
        float bi_d = sample_bilateral_depth(screen_uv, sky_behind);
        if (bi_d > SKY_EPS) discard;
    }

    float3 N = normalize(i.world_nrm);
    float3 V = normalize(cam_pos.xyz - i.world_pos);
    float3 L = normalize(sun_dir_int.xyz);

    float t       = cam_pos.w;
    float eclipse = cam_right.w;
    float charge  = cam_up.w;
    float fire    = cam_fwd.w;
    float boom    = obj_x.w;

    float4 hull_s = tex_hull.Sample(samp_linear, i.uv);
    float4 dish_s = tex_dish.Sample(samp_linear, i.uv);
    bool is_dish  = i.mat_id > 0.5;
    float3 albedo = is_dish ? dish_s.rgb : hull_s.rgb;
    float emissive_map = is_dish ? 0.0 : hull_s.a;

    // Fine micro-greeble metallic surface contrast
    float greeble = fbm3(i.local_pos * 28.0);
    albedo *= lerp(0.86, 1.14, greeble);

    // Deep equatorial trench & concave dish AO
    float r_local = length(i.local_pos);
    float cavity_ao = smoothstep(0.84, 1.00, r_local);
    float trench_ao = 1.0 - smoothstep(0.036, 0.007, abs(i.local_pos.z)) * 0.65;
    float ao = lerp(0.32, 1.0, cavity_ao) * trench_ao;

    // Sample REAL LIVE GTA 6 sky zenith & ground bounce lighting directly from the game's rendered backbuffer!
    float3 sky_zenith = (
        tex_bb.Sample(samp_clamp, float2(0.25, 0.06)).rgb
        + tex_bb.Sample(samp_clamp, float2(0.50, 0.05)).rgb
        + tex_bb.Sample(samp_clamp, float2(0.75, 0.06)).rgb
    ) / 3.0;
    float3 ground_col = (
        tex_bb.Sample(samp_clamp, float2(0.25, 0.85)).rgb
        + tex_bb.Sample(samp_clamp, float2(0.50, 0.88)).rgb
        + tex_bb.Sample(samp_clamp, float2(0.75, 0.85)).rgb
    ) / 3.0;

    // Measure live sky brightness & real solar-eclipse alignment (only dim when actually eclipsing the sun!)
    float sky_luma = dot(sky_zenith, float3(0.299, 0.587, 0.114));
    float day_fac  = env_light.w;
    float3 sun_col = env_light.xyz;
    float3 cam_delta_ds = obj_pos_rad.xyz - cam_pos.xyz;
    float cam_proj_ds = dot(cam_delta_ds, L);
    float real_cam_eclipse = 0.0;
    if (cam_proj_ds > 0.0)
    {
        float3 cam_perp_ds = cam_delta_ds - L * cam_proj_ds;
        float cam_u_ds = length(cam_perp_ds) / max(obj_pos_rad.w, 1.0);
        real_cam_eclipse = smoothstep(1.22, 0.72, cam_u_ds);
    }
    float eclipse_dim = lerp(1.0, 0.48, real_cam_eclipse);
    // Live weather modulation: bright clear sky -> crisp high-contrast sun; cloudy/night -> softer direct key
    float sun_vis = saturate(sky_luma * 2.2 + day_fac * 0.45) * lerp(1.0, 0.78, real_cam_eclipse);

    // Physically grounded orbital crescent lighting (sharp planetary terminator + metallic specular + subtle rim)
    float ndotl = dot(N, L);
    float diff  = smoothstep(-0.04, 0.58, ndotl);
    float term_wrap = smoothstep(-0.22, 0.25, ndotl) * 0.10;
    float3 H = normalize(L + V);
    float ndotv = saturate(dot(N, V));
    float spec = pow(saturate(dot(N, H)), 42.0) * 0.34 * diff * sun_vis;
    float fresnel = pow(1.0 - ndotv, 3.5);

    // Real hemisphere IBL from GTA 6's live sky zenith (top) and Vice City earthshine (bottom)
    // Minimum earthshine ambient ensures the colossal steel hull still shows metallic panels & trench detail even when backlit!
    float up_w = saturate(N.z * 0.5 + 0.5);
    float3 hemi_ibl = lerp(max(ground_col * 0.45, float3(0.08, 0.09, 0.11)), max(sky_zenith * 0.55, float3(0.10, 0.12, 0.16)), up_w) * eclipse_dim;

    // Combine direct GTA 6 sun/moon light + live hemisphere sky/ground IBL + crisp backlit atmospheric rim
    float3 direct_light = sun_col * (diff + term_wrap) * (0.30 + 0.88 * day_fac) * sun_vis;
    float rim_sun = pow(saturate(dot(-V, L)), 3.0) * fresnel * 0.42 * day_fac;
    float3 lit = albedo * ao * (direct_light + hemi_ibl * 0.72)
        + sun_col * (spec + rim_sun)
        + sky_zenith * fresnel * 0.16 * eclipse_dim;

    // Thousands of tiny glowing interior city & trench lights — shine brightest on the shadowed hemisphere & at night!
    float dark_side = saturate(1.0 - diff * (0.45 + 0.70 * day_fac));
    float night_boost = lerp(1.55, 0.85, day_fac);
    float light_spots = smoothstep(0.28, 0.74, emissive_map);
    lit += float3(1.0, 0.88, 0.66) * light_spots * (0.18 + 0.95 * dark_side) * night_boost * 0.75;

    // Superlaser concave dish internal emerald illumination during charge & fire
    if (charge > 0.001 || fire > 0.001)
    {
        float power = saturate(charge * 0.95 + fire * 1.45);
        float3 dish_vec = normalize(float3(-0.0019, 0.9293, 0.3694));
        float dish_dot = dot(normalize(i.local_pos), dish_vec);
        float dish_mask = is_dish ? 1.0 : smoothstep(0.92, 0.985, dish_dot);
        float rad_from_axis = length(i.local_pos - dish_vec * dot(i.local_pos, dish_vec));
        float rings = 0.5 + 0.5 * sin(rad_from_axis * 85.0 - t * 14.0);
        float center_hot = exp(-rad_from_axis * 16.0);
        float pulse = 0.85 + 0.15 * sin(t * 18.0);
        float3 emerald = lerp(float3(0.12, 1.0, 0.38), float3(0.88, 1.0, 0.94), center_hot);
        lit += emerald * dish_mask * power * (0.55 + 0.60 * rings + 2.0 * center_hot) * pulse;
        float rim_bounce = smoothstep(0.70, 0.96, dish_dot) * (1.0 - dish_mask);
        lit += float3(0.10, 0.95, 0.35) * rim_bounce * power * 0.42;
    }

    // Fiery underside reflection from Vice City exploding below
    if (boom > 0.001)
    {
        float underside = saturate(-N.z * 0.75 + 0.35);
        lit += float3(1.0, 0.38, 0.08) * underside * boom * 0.88;
    }

    float3 ray = normalize(i.world_pos - cam_pos.xyz);
    float elev = saturate(ray.z);
    float horizon_haze = pow(1.0 - saturate(elev * 2.6), 2.0);

    // Subtle orbital aerial perspective (keeps the Death Star bold, solid metallic steel — never washed-out or translucent!)
    float sky_umbra_ds = smoothstep(-0.02, 0.34, ray.z) * real_cam_eclipse * smoothstep(0.06, 0.25, day_fac);
    float3 sky_eclipsed = sky_zenith * lerp(1.0, 0.58, sky_umbra_ds) * lerp(float3(1.0, 1.0, 1.0), float3(0.76, 0.85, 1.04), sky_umbra_ds * 0.75);
    float inscatter = saturate(0.02 + horizon_haze * 0.08) * saturate(0.10 + sky_luma * 1.05) * smoothstep(0.06, 0.25, day_fac) * lerp(1.0, 0.55, sky_umbra_ds);
    float3 final_col = lit * (1.0 - inscatter * 0.12) + sky_eclipsed * inscatter;

    // Matching foreground green superlaser atmospheric glare (matches PS_Eclipse so Death Star NEVER cuts out the green light!)
    if (charge > 0.001 || fire > 0.001)
    {
        float3 dish_dir_r = normalize(dish_world.xyz - cam_pos.xyz);
        float d_glow = pow(saturate(dot(ray, dish_dir_r)), 3.2);
        float d_wide = pow(saturate(dot(ray, dish_dir_r) * 0.5 + 0.5), 1.8);
        float g_pulse = 0.85 + 0.15 * sin(t * 14.0);
        float g_env = (charge * 0.45 + fire * 1.05) * g_pulse;
        final_col += float3(0.08, 0.95, 0.36) * (d_glow * 0.52 + d_wide * 0.14) * g_env;
    }

    // 100% solid opaque orbital Death Star behind all world geometry (buildings, far skyline LODs, trees, Jason)
    // via Joint Bilateral 1080p Reverse-Z depth upsampling — ZERO translucency, ZERO sun spot artifacts!
    float above_horizon = smoothstep(-0.02, 0.04, ray.z);
    float alpha = above_horizon * sun_dir_int.w;

    return float4(saturate(final_col), alpha);
}

// ============================================================================
// PASS 3A: Real 3D Volumetric Superlaser Beams (Depth-Tested vs Real World!)
// ============================================================================
struct VSVolIn
{
    float3 pos    : POSITION;
    float3 normal : NORMAL;
    float2 uv     : TEXCOORD0;
};

struct VSVolOut
{
    float4 pos       : SV_POSITION;
    float3 world_pos : TEXCOORD0;
    float3 world_nrm : TEXCOORD1;
    float3 local_pos : TEXCOORD2;
    float2 uv        : TEXCOORD3;
};

VSVolOut VS_Volumetric(VSVolIn i)
{
    VSVolOut o;
    float3 wp = obj_pos_rad.xyz
        + i.pos.x * obj_x.xyz
        + i.pos.y * obj_y.xyz
        + i.pos.z * obj_z.xyz;
    float3 ax = obj_x.xyz;
    float3 ay = obj_y.xyz;
    float3 az = obj_z.xyz;
    float3 wn = normalize(
        i.normal.x * (ax / max(dot(ax, ax), 1e-6))
        + i.normal.y * (ay / max(dot(ay, ay), 1e-6))
        + i.normal.z * (az / max(dot(az, az), 1e-6))
    );
    o.pos = project_world(wp);
    o.world_pos = wp;
    o.world_nrm = wn;
    o.local_pos = i.pos;
    o.uv = i.uv;
    return o;
}

float4 PS_LaserBeam(VSVolOut i) : SV_TARGET
{
    float2 screen_uv = i.pos.xy * screen_info.xy;

    // REAL 3D DEPTH TEST AGAINST GTA 6 BUILDINGS, TREES, CARS, AND JASON!
    // Reverse-Z: larger Z = closer to camera. If scene_d > i.pos.z, foreground geometry is in front of the beam!
    float depth_vis = 1.0;
    if (screen_info.z > 0.5)
    {
        float scene_d = sample_scene_depth(screen_uv);
        if (scene_d > i.pos.z * 1.15) discard;
        // Soft optical light-wrap near building edges
        depth_vis = smoothstep(i.pos.z * 1.15, i.pos.z * 0.92, scene_d);
    }

    float3 N = normalize(i.world_nrm);
    float3 V = normalize(cam_pos.xyz - i.world_pos);
    float t  = cam_pos.w;
    float mode = obj_z.w;
    float intensity = sun_dir_int.w * depth_vis;

    float ndotv = saturate(abs(dot(N, V)));
    float end_fade = smoothstep(0.0, 0.04, i.uv.y) * smoothstep(1.0, 0.96, i.uv.y);

    float angle = i.uv.x * 6.2831853;
    float scroll = i.uv.y * 10.0 - t * 22.0;
    float3 np = float3(cos(angle + i.uv.y * 8.0 - t * 6.0) * 1.8, sin(angle + i.uv.y * 8.0 - t * 6.0) * 1.8, scroll);
    float plasma = fbm3(np);
    float filaments = pow(saturate(plasma * 1.35), 2.2);
    float surge = 0.78 + 0.22 * sin(i.uv.y * 28.0 - t * 38.0);

    float3 col;
    float a;
    if (mode < 0.5)
    {
        float core = pow(ndotv, 1.35);
        col = lerp(color_a.rgb, float3(1.0, 1.0, 1.0), pow(ndotv, 2.2) * 0.92);
        a = core * (0.85 + 0.25 * filaments) * surge * end_fade * intensity;
    }
    else if (mode < 1.5)
    {
        float shell = pow(ndotv, 1.8);
        float helix = pow(0.5 + 0.5 * sin(angle * 3.0 + i.uv.y * 18.0 - t * 24.0), 3.0);
        col = lerp(color_b.rgb, color_a.rgb, saturate(filaments + helix * 0.5));
        a = shell * (0.28 + 0.72 * filaments + 0.45 * helix) * surge * end_fade * intensity;
    }
    else
    {
        float haze = pow(ndotv, 2.8);
        col = color_b.rgb;
        a = haze * (0.45 + 0.55 * plasma) * end_fade * intensity;
    }

    return float4(col * a, saturate(a));
}

// ============================================================================
// PASS 3B: Real 3D Focal Core, Rotating Rings & Planetary Fireball Wall (Depth-Tested!)
// ============================================================================
float4 PS_Fireball(VSVolOut i) : SV_TARGET
{
    float2 screen_uv = i.pos.xy * screen_info.xy;

    float depth_vis = 1.0;
    if (screen_info.z > 0.5)
    {
        float scene_d = sample_scene_depth(screen_uv);
        if (scene_d > i.pos.z * 1.18) discard;
        depth_vis = smoothstep(i.pos.z * 1.18, i.pos.z * 0.90, scene_d);
    }

    float3 N = normalize(i.world_nrm);
    float3 V = normalize(cam_pos.xyz - i.world_pos);
    float t  = cam_pos.w;
    float mode = obj_z.w;
    float intensity = sun_dir_int.w * depth_vis;

    float ndotv = saturate(abs(dot(N, V)));

    if (mode < 0.5)
    {
        float3 np = i.local_pos * 4.5 + float3(t * 2.2, -t * 1.8, t * 2.6);
        float turb = fbm3(np);
        float core = pow(ndotv, 1.4);
        float rim  = pow(1.0 - ndotv, 2.2);
        float3 col = lerp(color_b.rgb, color_a.rgb, saturate(turb * 1.2 + core * 0.5));
        col = lerp(col, float3(1.0, 1.0, 1.0), pow(ndotv, 3.2) * 0.95);
        float a = (core * 0.95 + rim * turb * 0.55) * intensity;
        return float4(col * a, saturate(a));
    }
    else if (mode < 1.5)
    {
        float3 np = i.local_pos * 3.5 + float3(t * 3.0, t * 2.1, -t * 2.5);
        float turb = fbm3(np);
        float shell = pow(ndotv, 1.15);
        float streaks = 0.55 + 0.45 * sin(i.uv.x * 37.699 + t * 14.0 + turb * 6.0);
        float3 col = lerp(color_b.rgb, color_a.rgb, saturate(turb * 1.1 + pow(ndotv, 2.5)));
        float a = shell * streaks * (0.45 + 0.55 * turb) * intensity;
        return float4(col * a, saturate(a));
    }
    else
    {
        float3 flow = i.local_pos * 3.2 + float3(0.0, 0.0, -t * 0.85);
        float n1 = fbm3(flow);
        float n2 = fbm3(flow * 2.3 + float3(n1 * 2.0, -t * 1.4, n1 * 1.5));
        float heat = saturate(n1 * 0.55 + n2 * 0.65);

        float boom = obj_x.w;
        float3 magma_dark = float3(0.28, 0.04, 0.01);
        float3 magma_mid  = float3(1.00, 0.34, 0.04);
        float3 magma_hot  = float3(1.00, 0.90, 0.55);
        float3 fire_col = lerp(magma_dark, magma_mid, smoothstep(0.22, 0.58, heat));
        fire_col = lerp(fire_col, magma_hot, smoothstep(0.55, 0.88, heat));

        float3 plasma_col = lerp(float3(0.06, 0.65, 0.22), float3(0.85, 1.0, 0.90), smoothstep(0.28, 0.82, heat));
        float3 base_col = lerp(plasma_col, fire_col, saturate(boom * 1.35));

        float rim = pow(1.0 - ndotv, 1.8);
        float body = smoothstep(0.02, 0.48, ndotv);
        float3 col = base_col * (1.05 + 0.85 * heat) + lerp(float3(0.4, 1.0, 0.6), float3(1.0, 0.72, 0.25), boom) * rim * 1.35;
        float a = saturate((body * 0.90 + rim * 0.65) * (0.55 + 0.45 * heat)) * intensity;
        return float4(col * a, saturate(a));
    }
}
"#;
