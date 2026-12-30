# Small 2D fluid solver that produces the flame texture for the hearth.
import sys, numpy as np
from scipy.ndimage import map_coordinates, gaussian_filter
from PIL import Image
S=sys.argv[1]; rng=np.random.default_rng(5); h,w=300,300
u=np.zeros((h,w));v=np.zeros((h,w));T=np.zeros((h,w)); Y,X=np.mgrid[0:h,0:w].astype(float)
kx=np.fft.fftfreq(w)*2*np.pi; ky=np.fft.fftfreq(h)*2*np.pi; K2=(2-2*np.cos(kx))[None]+(2-2*np.cos(ky))[:,None]; K2[0,0]=1
def adv(f,dt): return map_coordinates(f,[Y-dt*v,X-dt*u],order=1,mode='constant')
sx=np.array([.22,.36,.5,.64,.78])*w; ph=rng.uniform(0,6,5); fr=0
for it in range(420):
    src=np.zeros((h,w))
    for i,c in enumerate(sx):
        cx=c+8*np.sin(it*.09+ph[i]); amp=.85+.25*np.sin(it*.17+ph[i]*2); src+=amp*np.exp(-((X-cx)/(13 if i in(1,2,3) else 12))**2-((Y-14)/7)**2)
    T=np.maximum(T,np.clip(src,0,1.15)); v+=.34*T-.02*v; n=gaussian_filter(rng.normal(size=(h,w)),6); u+=1.3*n*T
    wz=np.gradient(v,axis=1)-np.gradient(u,axis=0); gy,gx=np.gradient(np.abs(wz)); m=np.hypot(gx,gy)+1e-5; u+=.16*(gy/m)*wz; v-=.16*(gx/m)*wz
    u,v=adv(u,1),adv(v,1); d=(np.roll(u,-1,1)-np.roll(u,1,1)+np.roll(v,-1,0)-np.roll(v,1,0))*.5; p=np.real(np.fft.ifft2(np.fft.fft2(d)/-K2)); u-=(np.roll(p,-1,1)-np.roll(p,1,1))*.5; v-=(np.roll(p,-1,0)-np.roll(p,1,0))*.5
    T=np.clip(adv(T,1)-.0050-.003*T,0,None); v[:2]=0
    if it in (240,290,340,390):
        t=np.clip(T[::-1],0,1); a=np.clip((t-.04)/.35,0,1)**1.15
        rgb=np.stack([np.clip(t*3.2,0,1),np.clip(t*1.9-.10,0,1)**1.7*.86,np.clip(t*1.6-.95,0,1)**1.8*.55],-1)
        im=(np.concatenate([rgb,a[...,None]],-1)*255).astype(np.uint8); Image.fromarray(im,'RGBA').resize((600,600),Image.BICUBIC).save(f'{S}/tex/fire{fr}.png'); fr+=1
W=Image.new('RGB',(1200,300))
for i in range(4): im=Image.open(f'{S}/tex/fire{i}.png').resize((300,300)); W.paste(im,(i*300,0),im)
W.save(S+'/out/_fire.jpg')
