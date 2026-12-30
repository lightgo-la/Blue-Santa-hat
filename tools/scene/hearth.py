import sys; sys.path.insert(0,sys.argv[1]+'/work')
from props import *
Q=len(sys.argv)>2 and sys.argv[2]=='final'
reset(); W,H=(1080,1520) if Q else (540,760); sc=setup(W,H,260 if Q else 64,'hearth' if Q else 'hearth_p',exposure=.1); random.seed(3)
brick=texmat('brick','church_bricks_03',.62,nstr=1.6,hsv=(.5,.82,.72)); soot=texmat('soot','church_bricks_03',.62,nstr=1.3,hsv=(.5,.35,.16)); stone=texmat('stone','japanese_stone_wall',.55,nstr=1.0,hsv=(.52,.5,.8)); wood=texmat('wood','dark_wooden_planks',.75,nstr=1.0,hsv=(.5,1.15,.95),coat=.15); iron=mat('iron',(.02,.02,.022),.5,metal=.8); gold=mat('gold',(.95,.66,.24),.2,metal=1); snow=snow_mat()
# body with an arched opening
def cut(o,cx,w,h,y0,y1,z0=0):
    c=box((cx,(y0+y1)/2,z0+(h-w/2)/2),(w,y1-y0,h-w/2),brick,bev=0); d=cyl((cx,(y0+y1)/2,z0+h-w/2),w/2,y1-y0,brick,rot=(math.pi/2,0,0),v=64)
    for k in (c,d):
        for md in list(k.modifiers): k.modifiers.remove(md)
        b=o.modifiers.new('c','BOOLEAN'); b.object=k; b.operation='DIFFERENCE'; b.solver='EXACT'; k.hide_render=True; k.hide_viewport=False; k.display_type='WIRE'
body=box((0,0,.80),(2.06,.62,1.60),brick,bev=0); cut(body,0,1.10,1.16,-.5,.22,.12); bevel(body,.012,2)
box((0,.27,.75),(1.5,.1,1.3),soot,bev=0)
chim=box((0,.10,2.18),(1.56,.44,.98),brick,bev=.012); box((0,.08,2.70),(1.72,.54,.10),stone,bev=.02)
# stone arch
n=15
for i in range(n+1):
    a=math.pi*i/n; r=.635; o=box((math.cos(a)*r,-.325,.73+math.sin(a)*r),(.150,.10,.128),stone,rot=(0,-a,0),bev=.014)
for s in (-1,1):
    for k in range(4): box((s*.635,-.325,.17+.15*k),(.150,.10,.143),stone,bev=.014)
box((0,-.16,.06),(2.30,1.05,.12),stone,bev=.02)
# mantel
box((0,-.10,1.665),(2.42,.86,.135),wood,bev=.02); box((0,-.08,1.575),(2.24,.76,.06),wood,bev=.012)
for s in (-1,1): box((s*.88,-.36,1.45),(.14,.20,.24),wood,bev=.03)
# fire: logs, grate, flame sheets
bark=texmat('bark','pine_bark',2.4,nstr=1.5,hsv=(.5,.8,.55)); ember=mat('ember',(.02,.01,.008),.9); nt=ember.node_tree; t=nt.nodes.new('ShaderNodeTexNoise'); t.inputs['Scale'].default_value=16; t.inputs['Detail'].default_value=6; rp=nt.nodes.new('ShaderNodeValToRGB'); rp.color_ramp.elements[0].position=.47; rp.color_ramp.elements[1].position=.72; rp.color_ramp.elements[1].color=(1,.20,.02,1); nt.links.new(t.outputs[0],rp.inputs[0]); b=nt.nodes['Principled BSDF']; nt.links.new(rp.outputs[0],b.inputs['Emission Color']); b.inputs['Emission Strength'].default_value=9
for (x,y,z,L,r,rz,ry) in ((0,-.02,.235,.84,.066,.06,0),(-.05,-.17,.235,.78,.060,-.10,0),(.06,-.09,.345,.72,.062,.34,.05),(-.02,-.10,.43,.56,.050,-.5,-.12)): cyl((x,y,z),r,L,bark if z>.3 else ember,rot=(0,math.pi/2+ry,rz),v=28)
box((0,-.08,.142),(.86,.30,.035),ember,bev=.01)
for i in range(9): tube([(-.40+i*.1,-.285,.125),(-.40+i*.1,-.285,.36 if i%2 else .33)],.008,iron,poly=True)
tube([(-.44,-.285,.21),(.44,-.285,.21)],.010,iron,poly=True); tube([(-.44,-.285,.30),(.44,-.285,.30)],.008,iron,poly=True)
def flame(i,x,y,w,h,z,st):
    m=bpy.data.materials.new('fl'); m.use_nodes=True; n=m.node_tree.nodes; l=m.node_tree.links; n.clear(); im=n.new('ShaderNodeTexImage'); im.image=bpy.data.images.load(f'{S}/tex/fire{i}.png',check_existing=True); im.extension='CLIP'; em=n.new('ShaderNodeEmission'); em.inputs[1].default_value=st; tr=n.new('ShaderNodeBsdfTransparent'); mx=n.new('ShaderNodeMixShader'); o=n.new('ShaderNodeOutputMaterial'); l.new(im.outputs[0],em.inputs[0]); l.new(im.outputs[1],mx.inputs[0]); l.new(tr.outputs[0],mx.inputs[1]); l.new(em.outputs[0],mx.inputs[2]); l.new(mx.outputs[0],o.inputs[0])
    me=bpy.data.meshes.new('f'); me.from_pydata([(-w/2,0,0),(w/2,0,0),(w/2,0,h),(-w/2,0,h)],[],[(0,1,2,3)]); uv=me.uv_layers.new(); 
    for k,c in enumerate(((0,0),(1,0),(1,1),(0,1))): uv.data[k].uv=c
    ob=bpy.data.objects.new('f',me); link(ob); ob.location=(x,y,z); me.materials.append(m); ob.visible_shadow=False
for i,x,y,w,h,z,st in ((0,-.10,.02,1.15,.92,.20,1.5),(1,.12,-.05,1.05,1.05,.22,1.7),(2,-.02,-.12,.95,.88,.24,1.9),(3,.20,-.15,.75,.66,.26,1.6),(1,-.24,-.15,.72,.60,.26,1.6),(3,0,-.19,.85,.52,.24,1.9)): flame(i,x,y,w,h,z,st)
point((0,-.12,.50),34,(1,.40,.11),.14); point((0,-.42,.46),9,(1,.45,.16),.2)
# garland, wreath and lights from CC0 fir twigs
tw=append_fir(['fir_sapling_medium_twigs_tips_b_LOD0','fir_sapling_medium_twigs_tips_a_LOD0','fir_sapling_medium_twigs_b_LOD0']); frost_fir(.30,1.5)
for o in tw: o.location=(0,0,-500)
bulb=mat('bulb',(1,.8,.5),.3,emit=(1,.60,.22),estr=55); ball=[mat('b1',(.012,.10,.55),.06,metal=.55,coat=1),mat('gd',(.95,.62,.16),.14,metal=1),mat('sv',(.86,.89,.95),.1,metal=1),mat('b2',(.05,.38,.85),.1,metal=.6,coat=1)]
def sprig(p,d,s): q=Vector(d).normalized().to_track_quat('Y','Z'); inst(random.choice(tw[:2]),Matrix.LocRotScale(Vector(p),q@Quaternion((0,1,0),random.uniform(-3,3)),(s,)*3))
for i in range(260):
    f=i/259; x=-1.20+2.40*f; sag=.13*abs(math.sin(f*3*math.pi))**.8; p=(x,-.50,1.60-sag); a=random.uniform(0,6.28); sprig(p,(random.choice((-1,1))*1.0,math.cos(a)*.7-.25,math.sin(a)*.8),random.uniform(.22,.33))
    if i%5==0: inst(bpy.data.objects.get('blb') or None,Matrix.Identity(4)) if False else sphere((x+random.uniform(-.02,.02),-.60,1.60-sag+random.uniform(-.06,.06)),.011,bulb,10)
for f in (.08,.25,.42,.58,.75,.92): x=-1.2+2.4*f; sphere((x,-.60,1.56-.13*abs(math.sin(f*3*math.pi))**.8),.045,random.choice(ball),32)
for i in range(300):
    a=i/300*6.283*2; r=.235+random.uniform(-.03,.03); t=a+1.57+random.uniform(-.8,.8); sprig((math.cos(a)*r,-.16,2.22+math.sin(a)*r),(math.cos(t),-.35,math.sin(t)),random.uniform(.17,.25))
for i in range(14): a=i/14*6.283; sphere((math.cos(a)*.245,-.225,2.22+math.sin(a)*.245),.024 if i%2 else .011,ball[i%4] if i%2 else bulb,24)
sat_b=ribbon_mat('satb',(.02,.16,.62)); sat_g=ribbon_mat('satg',(.90,.58,.16),.24); sat_w=ribbon_mat('satw',(.88,.92,.98),.3)
bow((0,-.25,2.00),.17,sat_b,(math.pi/2,0,0),seed=2)
# candles
wax=mat('wax',(.93,.89,.80),.45,sss=.3); fl=mat('cfl',(1,.8,.4),.5,emit=(1,.62,.22),estr=45)
for x,h in ((-.98,.26),(-.80,.18),(-.62,.12),(.64,.13),(.82,.22),(1.00,.30)):
    cyl((x,-.14,1.745),.062,.022,gold,v=40,bev=.006); cyl((x,-.14,1.755+h/2),.036,h,wax,v=40,bev=.006); sphere((x,-.14,1.755+h+.042),.0125,fl,20,(1,1,2.5)); point((x,-.16,1.755+h+.06),1.3,(1,.62,.28),.02)
# stockings
knit=texmat('knit','knitted_fleece',5,tint=(.008,.07,.36),nstr=1.8,hsv=(.5,0,2.6),sheen=.3); fz=mat('cuff',(.86,.9,.95),.9); wf=hairmat('wf',(.93,.95,.98))
for s in (-1,1):
    x=s*.83; e=bpy.data.objects.new('st',None); link(e); e.location=(x,-.52,1.36); e.rotation_euler=(0,s*.05,0)
    k=tube([(0,0,.05),(0,0,-.10),(0,0,-.24),(.005,-.0,-.36),(.05,0,-.45),(.12,0,-.475),(.17,0,-.47)],1,knit,radii=[.088,.086,.080,.083,.080,.070,.050],res=20); k.parent=e; k.scale=(1,.62,1)
    c=cyl((0,0,.045),.094,.10,fz,v=40,bev=.03); c.scale=(1,.68,1); c.data.materials.append(wf); c.parent=e; fur(c,1500,.028,2,24,.02,.0022,.1,brown=.01); tube([(0,0,.09),(.0,-.0,.16),(0,.02,.19)],.006,gold).parent=e
# fifteen gifts
navy=paper('navy',(.008,.030,.16)); roy=paper('royal',(.012,.12,.52)); sky=paper('sky',(.10,.42,.85)); ice=paper('ice',(.70,.82,.95),rough=.3); silver=paper('silver',(.75,.80,.88),rough=.22,metal=.9); dots=paper('dots',(.010,.055,.30),'dots',(.80,.87,.97),scale=8); strp=paper('strp',(.05,.28,.72),'stripe',(.82,.89,.97),scale=5); goldp=paper('goldp',(.85,.55,.17),rough=.26,metal=.9); vio=paper('vio',(.10,.07,.42))
G=[(-.98,-.98,0,.44,.40,.36,roy,sat_g,.12),(-.52,-1.10,0,.42,.36,.27,ice,sat_b,-.15),(-.04,-1.18,0,.50,.40,.33,navy,sat_g,.06),(.44,-1.10,0,.40,.36,.26,sky,sat_w,.22),(.94,-.98,0,.46,.42,.38,dots,sat_g,-.14),
 (-1.13,-.60,0,.40,.38,.50,silver,sat_b,.2),(-.72,-.72,0,.38,.34,.52,strp,sat_w,-.08),(.70,-.70,0,.38,.36,.54,vio,sat_g,.10),(1.12,-.58,0,.40,.38,.46,roy,sat_w,-.2),
 (-.98,-.94,.40,.32,.30,.24,goldp,sat_b,-.25),(.95,-.95,.42,.34,.31,.24,ice,sat_g,.3),(-.05,-1.15,.37,.30,.28,.19,strp,sat_g,.35),
 (-1.10,-.58,.54,.30,.28,.26,sky,sat_g,.1),(1.10,-.56,.50,.32,.30,.28,navy,sat_g,.18),(.28,-1.42,0,.30,.28,.18,goldp,sat_b,-.35)]
assert len(G)==15
for i,(x,y,z,w,d,h,p,r,rz) in enumerate(G): gift((x,y,z+.02),(w,d,h),p,r,rz,seed=i)
# snow: ground drift and a cap on the chimney
mound(1.75,1.45,.10,snow,(0,-.62,0),seed=4); c=mound(.88,.29,.12,snow,(0,.08,2.745),seed=9,fade=False); 
world(.40,rot=2.2,tint=(.55,.75,1.25,1)); area((-3.4,-5.5,4.6),(0,0,1),2.4,260,(1,.86,.68)); area((4,-3.2,3.6),(0,0,1.4),2.2,190,(.45,.68,1)); area((0,-5,.9),(0,-.6,.3),2,46,(1,.78,.5))
cam((0,-9.6,2.05),(0,0,1.28),78); render()
