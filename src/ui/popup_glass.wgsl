// The optical shape follows the rounded-distance/edge-refraction principle
// of the MIT rf-glass shader; this independent pass samples the app's own layer.
struct Params { rect: vec4f, source: vec4f, optics: vec4f }
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> p: Params;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
 let v=array<vec2f,3>(vec2f(-1.,-1.),vec2f(3.,-1.),vec2f(-1.,3.));return vec4f(v[i],0.,1.);
}
fn sd_round(q:vec2f,half_size:vec2f,r:f32)->f32 {let a=abs(q)-half_size+vec2f(r);return length(max(a,vec2f(0.)))+min(max(a.x,a.y),0.)-r;}
// MIT RustyFiles HeightProfile/RimShift, ported to WGSL; optical thickness
// through a squircle bevel, incidence -> Snell (IOR=1.5) -> ray shift.
fn height_profile(t:f32)->f32 {return pow(max(t*(4.-t*(6.-t*(4.-t))),0.),.25);}
fn ray_shift(depth:f32,band:f32)->f32 {
 let t=clamp(depth/band,0.,1.);if t>=1.{return 0.;}
 let t0=max(t,.001);let t1=min(t0+.001,1.);let thick=band*1.45;
 let slope=(height_profile(t1)-height_profile(t0))/.001*thick/band;
 let incidence=atan(slope);let refracted=asin(sin(incidence)/1.5);
 let raw=thick*tan(incidence-refracted);
 // Bounded smoothly: a polished edge bends strongly, never a huge jump.
 return 40.*tanh(raw/40.);
}
fn sample_at(px:vec2f)->vec4f{return textureSampleLevel(scene,linear_sampler,(px-p.source.xy)/p.source.zw,0.);}
@fragment fn fs(@builtin(position) pos:vec4f)->@location(0) vec4f {
 let px=pos.xy;let s=p.optics.x;let half=p.rect.zw*.5;let q=px-p.rect.xy-half;let rad=min(8.*s,min(half.x,half.y));let dist=sd_round(q,half,rad);
 if dist>0. {discard;}
 let depth=max(-dist/s,0.);let band=min(30.,min(half.x,half.y)/s*.86);let smooth_r=min(max(rad,band*s),min(half.x,half.y));
 // True outline determines depth; rounded optical normal avoids a diagonal seam.
 let legacy=p.optics.y>.5;let r=select(smooth_r,rad,legacy);
 let gx=sd_round(q+vec2f(1.,0.),half,r)-sd_round(q-vec2f(1.,0.),half,r);
 let gy=sd_round(q+vec2f(0.,1.),half,r)-sd_round(q-vec2f(0.,1.),half,r);
 let g=vec2f(gx,gy);let normal=g/max(length(g),.001);
 let old_rim=1.-smoothstep(0.,21.*s,-dist);
 let shift=select(ray_shift(depth,max(band,1.))*s,13.*s*old_rim*old_rim,legacy);
 let bent=px-normal*shift+q*.018;
 // Clear polished bevel exposes the displaced structure; center retains V7 frost.
 let edge_frost=mix(1.5,5.4,smoothstep(1.,24.,depth));
 var accum=vec4f(0.);var weight=0.;let step=select(edge_frost,5.4,legacy)*s;
 for(var j:i32=-2;j<=2;j++){for(var i:i32=-2;i<=2;i++){let r2=f32(i*i+j*j);let k=exp(-r2*.43);accum+=sample_at(bent+vec2f(f32(i),f32(j))*step)*k;weight+=k;}}
 let c=accum/weight;
 // Preserve underlying scene alpha; tint only existing premultiplied RGB.
 // A restrained directional specular accent traces the curvature (with no
 // fabricated pixels beyond the menu). Keep document alpha intact.
 let facing=dot(normal,normalize(vec2f(-.7,-1.)));
 let edge_glint=(.034+.026*max(facing,0.))*exp(-pow(depth/1.15,2.));
 let gloss=select(edge_glint,0.,legacy);
 return vec4f(c.rgb*.62+vec3f(gloss*c.a),c.a);
}
