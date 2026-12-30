# Night backdrop: CC0 snow field panorama, graded to night, with CC0 star field in the sky.
import sys, numpy as np
from PIL import Image, ImageFilter
from scipy.ndimage import map_coordinates, gaussian_filter
Image.MAX_IMAGE_PIXELS=None
S=sys.argv[1]; W,H=2560,1440
def view(path,yaw,pitch,fov,w=W,h=H):
    im=np.asarray(Image.open(path).convert('RGB'),dtype=np.float32)/255.; ih,iw,_=im.shape
    f=(w/2)/np.tan(np.radians(fov)/2); x,y=np.meshgrid(np.arange(w)-w/2+.5,h/2-np.arange(h)-.5); z=np.full_like(x,f,dtype=float)
    p=np.radians(pitch); y2=y*np.cos(p)+z*np.sin(p); z2=-y*np.sin(p)+z*np.cos(p)
    lon=np.arctan2(x,z2)+np.radians(yaw); lat=np.arctan2(y2,np.hypot(x,z2))
    u=((lon/(2*np.pi)+.5)%1)*iw; v=(.5-lat/np.pi)*ih
    return np.stack([map_coordinates(im[...,c],[v,u],order=1,mode='wrap') for c in range(3)],-1)
yaw=float(sys.argv[2]) if len(sys.argv)>2 else 60
a=view(S+'/hdr/stierberg_sunrise.jpg',yaw,14,96)
s=view(S+'/hdr/rogland_clear_night.jpg',-20,44,86)
lin=a**2.2; lum=lin@[.2126,.7152,.0722]
yy=np.linspace(0,1,H)[:,None]
# sky mask: blue and bright compared with trees, above horizon
sky=((a[...,2]>.44)&(lum>.075)).astype(np.float32)
hor=np.zeros((H,W),np.float32)
# flood from the top per column: sky ends at first non-sky pixel run
ok=gaussian_filter(sky,1.0)>.55
first=np.where(ok.all(0),H,np.argmin(ok,0)); rows=np.arange(H)[:,None]
top=(rows<first[None,:]).astype(np.float32)
# gaps between branches count as sky, too, down to a smoothed horizon line
hl=gaussian_filter(np.maximum.accumulate(first.astype(float)),60)
np.save(S+'/out/first.npy',first)
mask=gaussian_filter(np.where(rows<=first[None,:]+0,top,0),.8)
# night grade for the land
g=lin@[.25,.6,.15]; land=np.stack([g*.20+lin[...,0]*.05, g*.33+lin[...,1]*.06, g*.62+lin[...,2]*.10],-1)*.62
warm=np.clip(lin[...,0]-lin[...,2]*.92,0,1)[...,None]*np.array([.62,.34,.12]); land+=warm*.55
# night sky: deep gradient + warm glow near the horizon + stars
t=np.clip(yy/ .62,0,1)
top_c=np.array([.0030,.0085,.026]); mid=np.array([.0085,.030,.078]); low=np.array([.052,.098,.165])
sk=np.where((t<.6)[...,None],top_c+(mid-top_c)*(t/.6)[...,None],mid+(low-mid)*((t-.6)/.4)[...,None])
glow=np.clip(lin[...,0]*1.0-.28,0,1)[...,None]*np.array([.62,.36,.17]); gz=np.clip((yy-.40)/.24,0,1)[...,None]**1.6; sk=sk+glow*1.05*gz*np.array([1.15,.92,.62])
st=s**2.2; sb=st-np.stack([gaussian_filter(st[...,c],22) for c in range(3)],-1); milky=np.stack([gaussian_filter(st[...,c],5) for c in range(3)],-1)
fade=np.clip(1-(yy/.58),0,1)[...,None]**.7
sk=sk+np.clip(sb,0,None)*1.2*fade*np.array([.9,1,1.15])+np.clip(milky-.06,0,None)*.42*fade*np.array([.55,.8,1.25])
m=mask[...,None]; out=land*(1-m)+sk*m
out=np.clip(out,0,None); out=out/(1+out*.35); img=np.clip(out,0,1)**(1/2.2)
Image.fromarray((img*255+np.random.default_rng(1).uniform(-.5,.5,img.shape)).clip(0,255).astype(np.uint8)).save(S+'/out/bg.png')
Image.fromarray((np.concatenate([a[::2,::2],np.repeat(mask[::2,::2,None],3,2),img[::2,::2]],0)*255).astype(np.uint8)).resize((1000,1688)).save(S+'/out/_bg.jpg')
