import json,sys,os,urllib.request,concurrent.futures as cf
S=sys.argv[1]; H={'User-Agent':'asset-fetch'}
def j(a): return json.load(urllib.request.urlopen(urllib.request.Request('https://api.polyhaven.com/files/'+a,headers=H),timeout=40))
def get(u,p):
    os.makedirs(os.path.dirname(p),exist_ok=True)
    open(p,'wb').write(urllib.request.urlopen(urllib.request.Request(u,headers=H),timeout=110).read()); return p,os.path.getsize(p)//1000
jobs=[]
for a in ('church_bricks_03','japanese_stone_wall','dark_wooden_planks','pine_bark','velour_velvet','knitted_fleece'):
    d=j(a)
    for k,s in (('Diffuse','diff'),('nor_gl','nor'),('Rough','rough')):
        if k in d: jobs.append((d[k]['1k' if a not in('church_bricks_03',) else '2k']['jpg']['url'],f'{S}/tex/{a}_{s}.jpg'))
for a in ('stierberg_sunrise','snowy_hillside','rogland_clear_night'):
    d=j(a); jobs.append((d['tonemapped']['url'],f'{S}/hdr/{a}.jpg'))
d=j('snowy_hillside'); jobs.append((d['hdri']['1k']['hdr']['url'],f'{S}/hdr/snowy_hillside_1k.hdr'))
with cf.ThreadPoolExecutor(8) as ex:
    for r in ex.map(lambda t:get(*t),jobs): print(*r)
