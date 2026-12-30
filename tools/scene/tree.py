import sys; sys.path.insert(0,sys.argv[1]+'/work')
from props import *
Q=len(sys.argv)>2 and sys.argv[2]=='final'
reset(); W,H=(900,1800) if Q else (450,900); sc=setup(W,H,220 if Q else 60,'tree' if Q else 'tree_p',exposure=.15); random.seed(7)
tw=append_fir(['fir_sapling_medium_twigs_a_LOD0','fir_sapling_medium_twigs_c_LOD0','fir_sapling_medium_twigs_tips_d_LOD0','fir_sapling_medium_twigs_tips_b_LOD0'])
frost_fir(.38,1.05)
for o in tw: o.location=(0,0,-500)
R=1.62; Z0=.95; ZT=6.05
def rad(z): return R*max(0,(1-(z-Z0)/(ZT-Z0)))**.88+.05
tips=[]; k=0; z=Z0
while z<ZT-.05:
    f=(z-Z0)/(ZT-Z0); n=3 if f<.72 else 2
    for _ in range(n):
        a=k*2.39996+random.uniform(-.25,.25); k+=1; L=rad(z)*random.uniform(.84,1.10); pitch=math.radians(-13+52*f**1.6+random.uniform(-5,5))
        d=Vector((math.cos(a)*math.cos(pitch),math.sin(a)*math.cos(pitch),math.sin(pitch))); base=Vector((0,0,z)); side=Vector((-math.sin(a),math.cos(a),0))
        m=max(3,int(4+4*(1-f)))
        for i in range(m):
            t=.12+.80*i/(m-1); p=base+d*(L*t)+Vector((0,0,-.10*L*t*t)); s=(.25+.17*(1-f))*random.uniform(.85,1.15)
            for sgn in ((-1,1) if i<m-1 else (0,)):
                yaw=a+sgn*random.uniform(.45,.85); dd=Vector((math.cos(yaw)*math.cos(pitch),math.sin(yaw)*math.cos(pitch),math.sin(pitch)-.10)).normalized()
                src=random.choice(tw[:3] if s>.24 else tw[2:]); q=dd.to_track_quat('Y','Z'); inst(src,Matrix.LocRotScale(p,q@Quaternion((0,1,0),random.uniform(-.5,.5)),(s,)*3))
        tips.append((base+d*(L*.98)+Vector((0,0,-.10*L)),a,f))
    z+=.030+.012*(1-f)
q=Vector((0,0,1)).to_track_quat('Y','X')
for i in range(5): inst(tw[2],Matrix.LocRotScale(Vector((0,0,ZT-.45+i*.06)),q@Quaternion((0,1,0),i*1.3),(.24,)*3))
cyl((0,0,3),.085,6,texmat('bark','pine_bark',1.6),r2=.02)
# ornaments
gl=[mat('b1',(.012,.10,.55),.06,metal=.55,coat=1),mat('b2',(.05,.38,.85),.10,metal=.6,coat=1),mat('sv',(.86,.89,.95),.10,metal=1),mat('gd',(.95,.62,.16),.14,metal=1),mat('rd',(.55,.012,.03),.07,metal=.45,coat=1),mat('b3',(.04,.20,.62),.42,metal=.3)]
cap=mat('cap',(.9,.7,.3),.25,metal=1); front=[t for t in tips if math.sin(t[1])<.35 and .035<t[2]<.93]; random.shuffle(front); used=[]
for p,a,f in front:
    if len(used)>84: break
    if any((p-u).length<.27 for u in used): continue
    used.append(p); r=random.uniform(.062,.098)*(1.08-.35*f); c=p+Vector((math.cos(a),math.sin(a),0))*.05+Vector((0,0,-r-.05)); m=random.choices(gl,[5,4,4,4,3,3])[0]
    if random.random()<.13: sphere(c,r*.8,m,32,(1,1,1.7))
    else: sphere(c,r,m,40)
    cyl(c+Vector((0,0,r*1.02)),r*.24,r*.24,cap,v=16)
# candy canes
cm=mat('cane',(.9,.9,.9),.2,coat=1); nt=cm.node_tree; wv=nt.nodes.new('ShaderNodeTexWave'); wv.bands_direction='DIAGONAL'; wv.inputs['Scale'].default_value=9; tc=nt.nodes.new('ShaderNodeTexCoord'); nt.links.new(tc.outputs['Object'],wv.inputs['Vector']); rp=nt.nodes.new('ShaderNodeValToRGB'); rp.color_ramp.interpolation='CONSTANT'; rp.color_ramp.elements[0].color=(.62,.01,.03,1); rp.color_ramp.elements[1].color=(.92,.93,.95,1); rp.color_ramp.elements[1].position=.5; nt.links.new(wv.outputs['Fac'],rp.inputs[0]); nt.links.new(rp.outputs[0],nt.nodes['Principled BSDF'].inputs['Base Color'])
cc=0
for p,a,f in front:
    if cc>=7: break
    if f>.75 or any((p-u).length<.18 for u in used): continue
    c=tube([(0,0,-.17),(0,0,-.05),(0,0,.07),(.03,0,.13),(.08,0,.13),(.10,0,.07)],.0165,cm,res=12); c.location=p+Vector((math.cos(a),math.sin(a),0))*.09+Vector((0,0,-.05)); c.rotation_euler=(0,random.uniform(-.2,.2),random.uniform(-.5,.5)); cc+=1
# warm micro lights on a spiral strand
bulb=mat('bulb',(1,.8,.5),.3,emit=(1,.60,.22),estr=60); bulb2=mat('bulbc',(.7,.85,1),.3,emit=(.45,.72,1),estr=38); bpy.ops.mesh.primitive_uv_sphere_add(segments=10,ring_count=6,radius=1,location=(0,0,-500)); bm=bpy.context.object; bm.data.materials.append(bulb); bc=bm.copy(); bc.data=bm.data.copy(); link(bc); bc.data.materials[0]=bulb2
lights=[]; N=420
for i in range(N):
    f=(i+.5)/N; z=Z0+.05+(ZT-Z0-.25)*(1-(1-f)**.62) if 0 else Z0+.02+(ZT-Z0-.2)*f**1.25; a=i*.262*(1+.9*f)+math.sin(i*.7)*.05; r=rad(z)*(.93+.05*math.sin(i*1.7)); p=Vector((math.cos(a)*r,math.sin(a)*r,z-.12*r+.03*math.sin(i*2.1)))
    s=random.uniform(.0135,.0185); inst(bc if i%6==0 else bm,Matrix.LocRotScale(p,None,(s,)*3)); lights.append(p)
# gold bead garland swags
bead=mat('bead',(.98,.72,.28),.18,metal=1); bpy.ops.mesh.primitive_uv_sphere_add(segments=12,ring_count=8,radius=.0165,location=(0,0,-500)); bd=bpy.context.object; bd.data.materials.append(bead); smooth(bd)
i=0; f=0
while f<.93:
    z=Z0+(ZT-Z0)*f; a=f*31; r=rad(z)*1.0; sag=.085*abs(math.sin(a*2.5)); inst(bd,Matrix.Translation(Vector((math.cos(a)*r,math.sin(a)*r,z+.10-.16*r-sag)))); f+=.034/(31*max(r,.12)+ (ZT-Z0)); i+=1
# star: eight-point crystal gold
def star(loc,R1,R2,th,m,pts=8):
    vs=[(0,-th,0),(0,th,0)]; fs=[]
    for i in range(pts*2):
        a=math.pi/2+i*math.pi/pts; r=(R1 if i%4==0 else R1*.62) if i%2==0 else R2; vs.append((math.cos(a)*r,0,math.sin(a)*r))
    for i in range(pts*2): j=(i+1)%(pts*2); fs+=[(0,2+i,2+j),(1,2+j,2+i)]
    me=bpy.data.meshes.new('star'); me.from_pydata(vs,[],fs); o=bpy.data.objects.new('star',me); link(o); o.location=loc; me.materials.append(m); return o
star((0,-.02,6.42),.50,.115,.085,mat('star',(1,.70,.26),.16,metal=.85,emit=(1,.66,.25),estr=1.6)); point((0,-.45,6.42),22,(1,.76,.4),.15)
santa_hat((.27,-.30,5.52),.36,(.25,.42,-.25),1)
# pot and drift
pot=mat('pot',(.006,.020,.060),.22,coat=.8); gold=mat('gold',(.95,.66,.24),.22,metal=1)
cyl((0,0,.42),.36,.62,pot,v=64,r2=.47); 
for zz,rr in ((.72,.475),(.14,.375)): bpy.ops.mesh.primitive_torus_add(major_radius=rr,minor_radius=.022,major_segments=80,location=(0,0,zz)); bpy.context.object.data.materials.append(gold); smooth(bpy.context.object)
for i in range(12):
    a=i*math.pi/6-math.pi/2; o=star((math.cos(a)*.425,math.sin(a)*.425,.44),.085,.03,.012,gold,4); o.rotation_euler=(0,0,a+math.pi/2)
snow=snow_mat(); mound(1.75,1.35,.20,snow); 
# lighting
world(.42,rot=2.2,tint=(.55,.75,1.25,1)); area((-4.5,-6.5,7.5),(0,0,3),3.2,620,(1,.86,.66)); area((5.5,-3,5.5),(0,0,3.2),3,420,(.45,.68,1)); area((-1,6,6),(0,0,3.5),3.5,560,(.55,.76,1)); area((0,-7,1.2),(0,0,1.2),2.5,90,(1,.72,.42))
for i in range(16): p=lights[int((i+.5)*N/16)]; point(p*1.04,2.2,(1,.62,.28),.05)
cam((0,-17.2,3.35),(0,0,3.42),78); sc.camera.data.shift_y=0
render()
