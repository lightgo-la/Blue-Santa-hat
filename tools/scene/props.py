from common import *
from mathutils import Quaternion
def ribbon_mat(name,color,rough=.28): return mat(name,color,rough,sheen=.4,coat=.25)
def santa_hat(loc,scale=1.0,rot=(0,0,0),lean=1,velvet=None,white=None,fcount=2600):
    """Blue velvet Santa hat: bent cone, fur brim, fur pompom."""
    e=bpy.data.objects.new('Hat',None); link(e); e.location=loc; e.rotation_euler=rot; e.scale=(scale,)*3
    vm=velvet or texmat('hat','velour_velvet',2.2,tint=(.006,.055,.34),nstr=1.4,sheen=.25,hsv=(.5,0,2.4)); wm=white or hairmat('whitefur',(.93,.95,.98))
    sp=[(0,0,-.05),(0,0,.12),(.02*lean,0,.38),(.10*lean,0,.68),(.28*lean,0,.92),(.52*lean,0,.98),(.72*lean,0,.80),(.80*lean,0,.55)]; ra=[.50,.50,.46,.36,.27,.20,.13,.07]
    c=tube(sp,1,vm,radii=ra,res=20); c.parent=e
    bpy.context.view_layer.update()
    base=mat('furbase',(.85,.88,.93),.9)
    bpy.ops.mesh.primitive_torus_add(major_radius=.49,minor_radius=.105,major_segments=48,minor_segments=14,location=(0,0,0)); t=bpy.context.object; t.data.materials.append(base); t.data.materials.append(wm); smooth(t); t.parent=e; fur(t,fcount,.075,2,30,.03,.0035*1,.15,brown=.02)
    p=sphere((.81*lean,0,.44),.15,base,24); p.data.materials.append(wm); p.parent=e; fur(p,int(fcount*.45),.085,2,30,.03,.0035,.15,seed=3,brown=.02)
    return e
def bow(loc,size,m,rot=(0,0,0),loops=6,tails=2,seed=0):
    rnd=random.Random(seed); e=bpy.data.objects.new('Bow',None); link(e); e.location=loc; e.rotation_euler=rot; e.scale=(size,)*3
    def strip(path,w,ang,tilt=0):
        vs=[];fs=[]
        for i,(x,z) in enumerate(path):
            k=w*(.55+.45*math.sin(min(1,i/(len(path)-1)*1.0)*math.pi)) if tilt else w
            vs+= [(x,-k,z),(x,k,z)]
        for i in range(len(path)-1): fs.append((2*i,2*i+1,2*i+3,2*i+2))
        me=bpy.data.meshes.new('r'); me.from_pydata(vs,[],fs); o=bpy.data.objects.new('r',me); link(o); me.materials.append(m); smooth(o); so=o.modifiers.new('s','SOLIDIFY'); so.thickness=.012; o.parent=e; o.rotation_euler=(0,0,ang); return o
    for k in range(loops):
        a=2*math.pi*k/loops+rnd.uniform(-.1,.1); up=.42 if k%2 else .26; L=.92 if k%2==0 else .72
        path=[]
        for i in range(25):
            t=i/24*2*math.pi; r=math.sin(t/2); path.append((L*r*r*1.0, .04+up*math.sin(t)*(-.9 if t>math.pi else 1)*(.55 if t>math.pi else 1)+.20*r*r))
        strip(path,.19,a,1)
    sphere((0,0,.13),.15,m,16,(1,1,.75)).parent=e
    for k in range(tails):
        a=k*math.pi+rnd.uniform(-.5,.5)+.7; strip([(i/10*1.25,.05-.02*i/10+.05*math.sin(i/10*7)) for i in range(11)],.13,a)
    return e
def gift(loc,dim,paper,rib,rotz=0,rib_w=.16,seed=0,bow_scale=1.0,tilt=(0,0)):
    w,d,h=dim; e=bpy.data.objects.new('Gift',None); link(e); e.location=loc; e.rotation_euler=(tilt[0],tilt[1],rotz)
    b=box((0,0,h/2),(w,d,h),paper,bev=.012*max(1,w)); b.parent=e
    lid=box((0,0,h*.90),(w*1.05,d*1.05,h*.22),paper,bev=.012*max(1,w)); lid.parent=e
    rw=min(w,d)*rib_w; g=.008
    for dims,z in (((rw,d+2*g,h+2*g),h/2),((w+2*g,rw,h+2*g),h/2),((rw,d*1.05+2*g,h*.22+2*g),h*.90),((w*1.05+2*g,rw,h*.22+2*g),h*.90)):
        r=box((0,0,z),dims,rib,bev=.004); r.parent=e
    bw=bow((0,0,h*1.01),min(w,d)*.46*bow_scale,rib,(0,0,seed*.7),seed=seed); bw.parent=e; return e
def paper(name,color,kind='plain',c2=(.8,.85,.95),rough=.33,metal=0,scale=6):
    m=mat(name,color,rough,metal=metal,coat=.35); 
    if kind=='plain': return m
    nt=m.node_tree; n=nt.nodes; l=nt.links; b=n['Principled BSDF']; tc=n.new('ShaderNodeTexCoord'); mp=n.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=(scale,)*3; l.new(tc.outputs['Object'],mp.inputs[0])
    if kind=='dots':
        v=n.new('ShaderNodeTexVoronoi'); v.inputs['Randomness'].default_value=0.0; v.inputs['Scale'].default_value=2; l.new(mp.outputs[0],v.inputs['Vector']); f=v.outputs['Distance']; th=(.20,.23)
    else:
        v=n.new('ShaderNodeTexWave'); v.wave_type='BANDS'; v.bands_direction='DIAGONAL'; v.inputs['Scale'].default_value=1.0; l.new(mp.outputs[0],v.inputs['Vector']); f=v.outputs['Fac']; th=(.45,.52)
    r=n.new('ShaderNodeValToRGB'); r.color_ramp.elements[0].position=th[0]; r.color_ramp.elements[1].position=th[1]; r.color_ramp.elements[0].color=(*c2,1); r.color_ramp.elements[1].color=(*color,1); l.new(f,r.inputs[0]); l.new(r.outputs[0],b.inputs['Base Color']); return m
def snow_mat(strength=.35,scale=26):
    m=mat('snow',(.86,.90,.96),.55,sss=.0); nt=m.node_tree; n=nt.nodes; l=nt.links; t=n.new('ShaderNodeTexNoise'); t.inputs['Scale'].default_value=scale; t.inputs['Detail'].default_value=8; bu=n.new('ShaderNodeBump'); bu.inputs['Strength'].default_value=strength; bu.inputs['Distance'].default_value=.03; tc=n.new('ShaderNodeTexCoord'); l.new(tc.outputs['Object'],t.inputs['Vector']); l.new(t.outputs['Fac'],bu.inputs['Height']); l.new(bu.outputs[0],n['Principled BSDF'].inputs['Normal']); return m
def mound(rx,ry,h,m,loc=(0,0,0),seed=1,n=60,fade=True):
    """Low snow drift; the rim tapers down and fades out."""
    from mathutils import noise
    k=128; vs=[(0,0,h*1.1)]; fs=[]
    for i in range(1,n+1):
        r=i/n
        for j in range(k):
            a=2*math.pi*j/k; x,y=math.cos(a)*r,math.sin(a)*r; q=1-r*r
            vs.append((x*rx,y*ry,h*q**.8*(1+.35*noise.noise(Vector((x*3+seed,y*3,0))))+.05*h*q*noise.noise(Vector((x*9,y*9,seed)))))
    fs=[(0,1+j,1+(j+1)%k) for j in range(k)]
    for i in range(n-1):
        for j in range(k): a=1+i*k; fs.append((a+j,a+k+j,a+k+(j+1)%k,a+(j+1)%k))
    me=bpy.data.meshes.new('mound'); me.from_pydata(vs,[],fs); o=bpy.data.objects.new('mound',me); link(o); o.location=loc; smooth(o)
    if fade:
        m=m.copy(); nt=m.node_tree; N=nt.nodes; L=nt.links; tc=N.new('ShaderNodeTexCoord'); mp=N.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value=(1/rx,1/ry,0); L.new(tc.outputs['Object'],mp.inputs[0]); ln=N.new('ShaderNodeVectorMath'); ln.operation='LENGTH'; L.new(mp.outputs[0],ln.inputs[0])
        t=N.new('ShaderNodeTexNoise'); t.inputs['Scale'].default_value=7; L.new(tc.outputs['Object'],t.inputs['Vector']); ad=N.new('ShaderNodeMath'); ad.operation='MULTIPLY_ADD'; ad.inputs[1].default_value=.30; L.new(t.outputs[0],ad.inputs[0]); L.new(ln.outputs['Value'],ad.inputs[2])
        r=N.new('ShaderNodeValToRGB'); r.color_ramp.interpolation='EASE'; r.color_ramp.elements[0].position=.70; r.color_ramp.elements[0].color=(1,1,1,1); r.color_ramp.elements[1].position=1.10 if False else 1.0; r.color_ramp.elements[1].color=(0,0,0,1); L.new(ad.outputs[0],r.inputs[0]); L.new(r.outputs[0],N['Principled BSDF'].inputs['Alpha'])
    me.materials.append(m); return o
def frost_fir(amount=.5,bright=1.5):
    """Rebuild the CC0 fir needle material: alpha cutout, richer green, snow dusting on patches."""
    m=bpy.data.materials['fir_sapling_medium_twigs']; nt=m.node_tree; n=nt.nodes; l=nt.links; n.clear(); T=S+'/fir/textures/fir_sapling_medium_twigs_'
    def im(s,nc):
        t=n.new('ShaderNodeTexImage'); t.image=bpy.data.images.load(T+s+'_2k.png',check_existing=True)
        if nc: t.image.colorspace_settings.name='Non-Color'
        else: t.image.alpha_mode='CHANNEL_PACKED'
        return t
    d=im('diff',0); al=im('alpha',1); ro=im('rough',1); nr=im('nor_gl',1); b=n.new('ShaderNodeBsdfPrincipled'); o=n.new('ShaderNodeOutputMaterial'); nm=n.new('ShaderNodeNormalMap')
    h=n.new('ShaderNodeHueSaturation'); h.inputs[0].default_value=.64; h.inputs[1].default_value=1.35; h.inputs[2].default_value=bright; l.new(d.outputs[0],h.inputs[4])
    g=n.new('ShaderNodeNewGeometry'); t=n.new('ShaderNodeTexNoise'); t.inputs['Scale'].default_value=3.4; t.inputs['Detail'].default_value=7; l.new(g.outputs['Position'],t.inputs['Vector'])
    r=n.new('ShaderNodeValToRGB'); r.color_ramp.elements[0].position=.66-.25*amount; r.color_ramp.elements[1].position=.80-.20*amount; r.color_ramp.elements[1].color=(.75,.75,.75,1); l.new(t.outputs[0],r.inputs[0])
    mx=n.new('ShaderNodeMix'); mx.data_type='RGBA'; l.new(r.outputs[0],mx.inputs[0]); l.new(h.outputs[0],mx.inputs[6]); mx.inputs[7].default_value=(.74,.82,.93,1); l.new(mx.outputs[2],b.inputs['Base Color'])
    l.new(al.outputs[0],b.inputs['Alpha']); l.new(ro.outputs[0],b.inputs['Roughness']); l.new(nr.outputs[0],nm.inputs[1]); l.new(nm.outputs[0],b.inputs['Normal']); l.new(b.outputs[0],o.inputs[0])
def inst(src,M):
    o=bpy.data.objects.new('i',src.data); link(o); o.matrix_world=M; return o
