"""Run the Luau control logic against a mock API with the system Lua 5.4 library.
This only checks script decisions and uniform shapes, not Luau, Naga or rendering.
"""
import ctypes as C
import ctypes.util
from pathlib import Path
import re
import tomllib

directory = Path(__file__).resolve().parents[1] / 'NVForever/CodeMods/vegas-shaders-nvf'
config = tomllib.loads((directory/'config.toml').read_text())
manifest = tomllib.loads((directory/'codemod.toml').read_text())
assert len(config) == 117 and manifest['scripts'] == ['shaders.luau', 'main.luau']
assert all(v['type']=='bool' or v['min'] <= v['default'] <= v['max'] for v in config.values())
src = (directory/'main.luau').read_text()
# Strip just this script's function/local annotations and translate its numeric if-expressions.
src = re.sub(r'^(local \w+)\s*:\s*[^=\n]+=', r'\1 =', src, flags=re.M)
src = re.sub(r'^(local function \w+\([^)]*\)):[^\n]+',r'\1',src,flags=re.M)
src = re.sub(r'(\w+): (?:\{ number \}|string|number|boolean|any)(?=[,)])',r'\1',src)
src = re.sub(r"(= )if (.*?) then (.*?) else (.+)", r"\1((\2) and (\3) or (\4))",src)
src = re.sub(r"(, )if (.*?) then (.*?) else ([^,]+),", r"\1((\2) and (\3) or (\4)),",src)
shader = (directory/'shaders.luau').read_text()
defaults = '{'+','.join(k+'='+str(v['default']).lower() for k,v in config.items())+'}'
assert len(re.findall(r'fn mod_post\(',shader)) == 4
pre = '''
local vals = GET_DEFAULTS
local seen={}
local state={effective_fog_end=28000}
local hp,hr,aim=100,12,125
local active,passes={},{}
local sizes={air=24,sun=32,lens=24,grade=32}
local function read(k) assert(vals[k]~=nil,k) seen[k]=true return vals[k] end
math.clamp=function(v,a,b) assert(a<=b) return math.min(math.max(v,a),b) end
config={get_bool=read,get_float=read}
forms={by_editor_id=function() return 1 end}
globals={get=function() return hr end}
weather={get_state=function() return state end}
actors={get_av=function(_,k) if k=="Health" then return hp end return 100 end,get_base_av=function() return 100 end}
camera={player_view=function() return {crosshair_dist=aim} end}
events={subscribe=function() end}
log={warn=function() end, info=function() end}
render_fx={
register_post_shader=function(t)
    local name=string.sub(t.shader_key,4)
    if name==blocked then return nil,{message="quota"} end
    assert(not active[name] and t.wgsl_source:find("fn mod_post"))
    active[name]=true
    return name
end,
remove_post_shader=function(name) active[name]=nil passes[name]=nil return true end,
update_post_shader_uniforms=function(name,p,on)
    assert(active[name] and type(on)=="boolean")
    assert(#p==sizes[name] or (#p==0 and not on),name)
    for _,v in ipairs(p) do assert(v==v and math.abs(v)<math.huge) end
    passes[name]={p=p,on=on}
    return true
end}
local function tick(dt) on_event("tick",{dt=dt or 1/60}) end
local function change(k,v) vals[k]=v on_config_changed(k) end
'''.replace('GET_DEFAULTS',defaults)
post = '''
on_init()
for k in pairs(vals) do assert(seen[k],k) end
tick()
if blocked then
    if blocked=="air" then assert(not active.sun) end
    if blocked=="sun" then assert(passes.air.p[4]==0) end
    return
end
assert(passes.air.on and passes.sun.on and not passes.lens.on and passes.grade.on)
hr=0 tick() assert(not passes.sun.on)
hr=12 state.is_interior=true tick() assert(not passes.air.on and not passes.sun.on)
state.is_interior=false state.is_underwater=true tick() assert(not passes.sun.on)
state.is_underwater=false tick() assert(passes.lens.p[4]>0)
for i=1,100 do tick() end assert(not passes.lens.on)
state.is_underwater=true tick() state.is_underwater=false tick(1) assert(not passes.lens.on)
change("low_enabled",true) change("low_grey",0) hp=15 tick()
assert(passes.lens.on and passes.lens.p[5]==0 and passes.lens.p[6]>0 and passes.lens.p[7]>0)
hp=100 change("dof_enabled",true) tick() assert(passes.lens.p[13]==125)
aim=640 on_event("game-loaded",{}) tick() assert(passes.lens.p[13]==640)
camera={} tick() assert(passes.lens.p[13]==0)
change("fog_enabled",false) change("rays_enabled",false) tick()
assert(not active.air and not active.sun)
change("glare_enabled",true) tick() assert(passes.air.p[4]==1 and passes.sun.on)
state=nil tick()
state={effective_precipitation="rain"} tick()
for k,v in pairs(vals) do if type(v)=="boolean" then change(k,true) end end
for i=0,95 do hr=i/4 tick() end
for k,v in pairs(vals) do if type(v)=="boolean" then change(k,false) end end
tick() assert(next(active)==nil)
'''
lua=C.CDLL(ctypes.util.find_library('lua5.4'))
lua.luaL_newstate.restype=C.c_void_p
lua.lua_tolstring.restype=C.c_char_p
for blocked in ('nil','"air"','"sun"','"lens"','"grade"'):
    state=C.c_void_p(lua.luaL_newstate())
    lua.luaL_openlibs(state)
    code=('local blocked='+blocked+'\n'+pre+shader+'\n'+src+'\n'+post).encode()
    try:
        if lua.luaL_loadstring(state,code) or lua.lua_pcallk(state,0,0,0,0,None):
            raise ValueError(lua.lua_tolstring(state,-1,None).decode())
    finally:
        lua.lua_close(state)
print("PASS 117 settings, uniform layouts, 96 clock samples, transitions, and four denied shader registrations")
