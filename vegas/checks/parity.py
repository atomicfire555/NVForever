# The shader block as it stands in nif_material.wesl, run on random inputs, against Vegas Shaders' Object.hlsl formulas in numpy.
# Twice: as it is without the menu's values (NVF_VEGAS_FRAME off), and with the menu's values where they
# start (vegas_values.rs), which must change nothing but what is said below.
import re, numpy as np, wgpu
from pathlib import Path
at=Path(__file__).resolve().parents[2] / 'engine/nvf-assets/src'
src=(at / 'nif_material.wesl').read_text()
starts={re.sub(r'(?<!^)([A-Z])',r'_\1',i).upper():float(v) for i,v in re.findall(r'^        ([A-Z]\w+) "[^"]*" "[^"]*" \[([-\d.]+)',(at / 'vegas_values.rs').read_text(),re.M)}
def wgsl(text,defs):
    """Lines under a condition that holds keep their statement, the others go (one line, or a block to its closing brace)."""
    out=[]; until=None
    for line in text.split('\n'):
        if until is not None:
            until=None if line==until else until
            continue
        while (m:=re.match(r'(\s*)@if\(([^()]*)\) ?(.*)$',line)):
            holds=all((t.strip().lstrip('!') in defs)!=t.strip().startswith('!') for t in m[2].split('&&'))
            if not holds and m[3].endswith('{'): until=m[1]+'}'
            else: assert holds or m[3].endswith((';','}')), line
            line=m[1]+(m[3] if holds else '')
        out.append(line)
    return re.sub(r'vegas_val\(vv::(\w+)\)',lambda m:repr(starts[m[1]]),'\n'.join(out))
a=src.index('if surface.emissive_rule.w < 0.5 && surface.terrain.y > 0.5 {\n        let rule = u32')
b=src.index('    // NVF_PBR_PARALLAX_MASK (nvf-assets authored.rs',a)
block=src[a:b]
N=60000; rng=np.random.default_rng(1)
def smooth(a,b,x): t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)
def lerp(a,b,t): return a+(b-a)*t
def sat(x): return np.clip(x,0,1)
for fp,menu in ((False,False),(True,False),(False,True),(True,True)):
    g=wgsl(block,{'VERTEX_UVS_A'}|({'FIRST_PERSON_DEPTH'} if fp else set())|({'NVF_VEGAS_FRAME'} if menu else set()))
    assert '@if' not in g and 'vv::' not in g
    code='''struct M{base_color:vec4<f32>,perceptual_roughness:f32,reflectance:vec3<f32>,metallic:f32,flags:u32}
struct P{material:M,specular_occlusion:f32,diffuse_occlusion:vec3<f32>,N:vec3<f32>,V:vec3<f32>,world_normal:vec3<f32>,flags:u32}
struct S{emissive_rule:vec4<f32>,terrain:vec4<f32>,env:vec4<f32>}
var<private> nvf_crevice:vec2<f32>; var<private> nvf_lacquer:f32; var<private> nvf_mirror_round:vec2<f32>; var<private> nvf_vegas_sum:f32;
// A front face in dry weather.
const STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT:u32=16u; const is_front=true; fn winding_corrected_front_facing(flags:u32,front:bool)->bool{return front;}
struct W{wet:vec4<f32>} struct G{vegas:W} var<private> globals:G;
// What only a switched-on setting asks: a wild answer, so that its use would show.
struct U{uv_transform:mat3x3<f32>} fn standard_material(i:u32)->U{var u:U; return u;} fn env_mask_texel(i:u32,uv:vec2<f32>)->f32{return 1.0e9;}
fn vegas_pearl(c:vec3<f32>,v:f32,much:f32,metal:f32)->vec3<f32>{return vec3(much*1.0e9);}
struct V{world_position:vec3<f32>} struct I{world_position:vec4<f32>,uv:vec2<f32>,instance_index:u32}
@group(0)@binding(0) var<storage,read> inp:array<vec4<f32>>;
@group(0)@binding(1) var<storage,read_write> outp:array<vec4<f32>>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id:vec3<u32>){
 let i=id.x; if i>=%du {return;}
 let A=inp[i*3u]; let B=inp[i*3u+1u]; let vegas_map=inp[i*3u+2u];
 var pbr_input:P; pbr_input.material.base_color=vec4(A.rgb,1.0); pbr_input.material.perceptual_roughness=B.x; pbr_input.specular_occlusion=1.0; pbr_input.diffuse_occlusion=vec3(1.0);
 var surface:S; surface.terrain.y=B.y; let vegas_alpha=A.w; var view:V; var in:I; in.world_position=vec4(B.w,0.,0.,1.);
 let vegas_dndx=vec3(sqrt(B.z),0.,0.); let vegas_dndy=vec3(0.);
 %s
 outp[i*2u+1u]=vec4(pbr_input.diffuse_occlusion,nvf_vegas_sum);
 outp[i*2u]=vec4(pbr_input.material.perceptual_roughness,pbr_input.material.reflectance.x,pbr_input.material.metallic,pbr_input.specular_occlusion);
}'''%(N,g)
    shine=np.exp(rng.uniform(np.log(1),np.log(10000),N)); mask=np.where(rng.random(N)<.2,0,rng.random(N)); rgb8=rng.random((N,3)); grey=rng.random(N)[:,None]; stored=lerp(grey,rgb8,(rng.random(N)**2)[:,None])
    has=rng.random(N)<.7; lo=rng.integers(1,60,N); hi=np.minimum(lo+rng.integers(0,40,N),63)
    metal=rng.integers(0,32,N); rep=rng.integers(0,2,N); refl=rng.integers(0,16,N); ms=rng.choice([0,0,0,1,2,3,3],N); tex=rng.random((N,4)); metal[rng.random(N)<.2]=0
    var=rng.random(N)**4; dist=rng.uniform(0,2500,N)
    L=np.where(has,lo,63); H=np.where(has,hi,0)
    rule=ms|L<<2|H<<8|metal<<14|rep<<19|refl<<20
    gloss_r=(2/(shine+2))**.25
    buf=np.zeros((N,3,4),np.float32); buf[:,0,:3]=stored**2.2; buf[:,0,3]=mask; buf[:,1]=np.stack([gloss_r,rule,var,dist],1); buf[:,2]=tex
    # --- Object.hlsl
    m=np.where(ms==0,mask,np.where(ms==1,.25,0)); n=np.clip(shine,2,2048); a2=2/(n+2)
    BR=np.maximum(np.sqrt(np.sqrt(a2)),.043); BF=np.minimum(4*a2*m,1); T=np.where(rep==1,0,sat(m*25)); W=T*sat(.04/np.maximum(2*a2,1e-4))
    lo_,hi_=L/63,H/63
    r=np.where(has,lerp(lo_,hi_,sat(1-m)),np.maximum(.043,1-m)); rs=np.where(has,r,np.maximum(r,np.minimum(BR,.4))); r=lerp(rs,BR,W)
    pk=stored.max(1); chroma=(pk-stored.min(1))/np.maximum(pk,.001); gy=1-smooth(.25,.55,chroma); mm=smooth(.05,.45,m)
    # What no class names is as metal as PBR.Metal FirstPerson (1) and World (0.5) say; before the menu half of it everywhere.
    held=starts['METAL_HELD'] if fp and menu else .5
    st=np.where(metal==31,1,np.where((metal==15)&~has,held,metal/30)); mt=np.where(metal==31,1,sat(gy*lerp(.45 if fp else 0,1,mm)*st)); fade=1-smooth(1200,2000,dist); mt=mt*fade
    mr=np.where(has,lerp(hi_,lo_,mm),lerp(.36,.16,mm)); mr=lerp(mr,np.minimum(mr,BR),T*mm)
    rr=lerp(r,mr,mt)
    # With the menu's defs: no highlight where the flags ask for none but on a polished class (ObjectRuleSpecBit), and no
    # sky in what is rough without a map (getSurfaceIBL takes metal and `_rmaos` alone).
    matte=(ms==2)&~(has&(refl>=5)&(lo_<=.5)); how=np.where(matte,2.,1.) if menu else np.zeros(N)
    sky=np.where(ms==3,1,lerp(np.where(matte,0,1-smooth(.5,.8,rr)),1,mt)) if menu else 1
    # RmaosRead, getRoughness, getMetalStrength, getMaterialReflections with a map: a class whose metal is off drops a guessed green
    R,G,B,A=tex.T; off=metal==0; R=np.where(off&has&(G>.10)&(G<.62),np.maximum(R,lo_*.85),R); G=np.where(off,G*smooth(.58,.75,G),G)
    mapped=ms==3; rr=np.where(mapped,np.maximum(R,.02),rr); mt=np.where(mapped,G*fade,mt); refl=np.where(mapped&(G>.65),10,refl); ao=np.where(mapped,B,1)
    rr=np.sqrt(sat(rr*rr+np.minimum(.045,.08*var)))
    f0=np.where(mapped,.04*A,lerp(.04,np.minimum(BF,.04),T))
    want=np.stack([rr,f0,mt,sky*ao*lerp(1,np.minimum(.75*refl*.1,4),mt),ao,how],1)
    dev=wgpu.gpu.request_adapter_sync().request_device_sync()
    from wgpu.utils.compute import compute_with_buffers
    out=compute_with_buffers({0:buf.tobytes()},{1:N*32},code,n=(N+63)//64)
    got=np.frombuffer(out[1],np.float32).reshape(N,8)[:,[0,1,2,3,4,7]].copy(); got[:,1]=.16*got[:,1]**2
    d=np.abs(got-want); print('first person' if fp else 'world','with the menu as it starts,' if menu else 'without the menu,', 'max difference (roughness, F0, metal, reflection, occlusion, sum):', d.max(0), 'over 0.004:', (d>.004).any(1).sum(),'of',N)
    assert np.all(np.isfinite(d)) and np.max(d) < 0.0001, "shader reference mismatch"
