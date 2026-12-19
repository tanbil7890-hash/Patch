// The terrain and buildings participate in one continuous world-space wave.
import bevy_pbr::render::{
    forward_io::{VertexOutput,FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard,apply_pbr_lighting,main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> wave: vec4<f32>;

@fragment
fn fragment(input: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var p = pbr_input_from_standard_material(input, front);
    let original = alpha_discard(p.material.flags, p.material.alpha_cutoff, p.material.base_color);
    let pos = input.world_position.xyz;
    // The two flight-only passes share a single moving cut line. There is
    // no caramel tint on either the blast or the surviving terrain.
    if wave.w < -0.5 {
        let xz = pos.xz - wave.xy;
        let r = length(xz);
        if wave.w < -1.5 {
            if r > wave.z + 0.05 { discard; }
            let field = sin(pos.z*0.074+1.1*sin(pos.x*0.047)) + sin(pos.x*0.093+sin(pos.z*0.185));
            let swirl = sin(r*0.51+0.55*field+sin(pos.x*0.53));
            let dust = 0.5+0.22*field+0.09*swirl;
            let bands = sin(2.6*r+1.4*field+sin(0.8*pos.z));
            let scorch = 0.30+0.70*smoothstep(0.0,55.0,r);
            let ash = mix(vec3<f32>(0.065,0.048,0.066),vec3<f32>(0.34,0.275,0.25),dust)*scorch;
            let char = (1.0-smoothstep(0.0,0.065,abs(bands)))*max(0.0,swirl)*exp(-r*0.009);
            let heat = 1.0 - smoothstep(0.0,4.0,abs(r-wave.z));
            p.material.base_color=vec4<f32>(ash,1.0);
            p.material.emissive=vec4<f32>(vec3<f32>(1.0,0.205,0.042)*(heat*2.8+char*0.65),0.0);
        } else {
            if r <= wave.z { discard; }
            let edge = 1.0 - smoothstep(0.0,5.0,r-wave.z);
            p.material.emissive+=vec4<f32>(vec3<f32>(1.0,0.45,0.10)*edge*3.2,0.0);
        }
        var blast_out: FragmentOutput;
        blast_out.color=main_pass_post_lighting_processing(p,apply_pbr_lighting(p));
        return blast_out;
    }
    let curl = sin(pos.x * 0.77 + 1.87 * sin(pos.z * 0.48) + pos.y * 1.35);
    let swirl = sin(pos.z * 1.15 + 1.23 * curl + sin(pos.x * 0.21));
    let d = distance(pos.xz, wave.xy) - wave.z + 0.32 * curl + 0.48 * max(0.0,pos.y);
    let covered = max(wave.w,1.0-smoothstep(-1.5,0.5,d));
    let edge = (1.0-wave.w) * (1.0 - smoothstep(0.0,1.7,abs(d)));
    let sugar = 0.5 + 0.24 * swirl + 0.15 * curl + 0.11 * sin(2.2*pos.x+pos.z*0.38);
    let brightness = clamp(dot(original.rgb,vec3<f32>(0.27,0.60,0.13)),0.0,1.0);
    let t = clamp(0.50*sqrt(brightness)+0.29*sugar+0.16*max(0.0,p.N.y),0.0,1.0);
    let syrup = mix(vec3<f32>(0.18,0.034,0.008),vec3<f32>(1.18,0.46,0.083),t*t);
    let ribbon = smoothstep(0.85,0.99,swirl)*0.115;
    let toffee = syrup + vec3<f32>(1.0,0.61,0.29)*ribbon + 0.08*original.rgb;
    p.material.base_color=vec4<f32>(mix(original.rgb,toffee,covered),original.a);
    p.material.perceptual_roughness=mix(p.material.perceptual_roughness,0.22+0.12*sugar,covered);
    p.material.metallic=mix(p.material.metallic,0.02,covered);
    let glow=vec3<f32>(1.9,0.74,0.14)*edge + covered*toffee*0.19;
    p.material.emissive=p.material.emissive+vec4<f32>(glow,0.0);
    var out: FragmentOutput;
    out.color=main_pass_post_lighting_processing(p,apply_pbr_lighting(p));
    return out;
}
