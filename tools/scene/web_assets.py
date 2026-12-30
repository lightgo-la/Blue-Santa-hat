"""Turns the Blender renders into the web assets under static/scene."""
import glob, re, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
SRC, DST = sys.argv[1], sys.argv[2]

def save(im, name, **kw):
    im.save(f"{DST}/{name}", "WEBP", method=6, **kw)

# background
bg = Image.open(f"{SRC}/bg.png").convert("RGB")
save(bg, "night.webp", quality=76)
w, h = bg.size
x0 = int(w * .30); cw = int(h * .60)
save(bg.crop((x0, 0, x0 + cw, h)).resize((864, 1440), Image.LANCZOS), "night-small.webp", quality=72)

def crop_box(im, pad=6):
    b = im.getchannel("A").point(lambda v: 255 if v > 10 else 0).getbbox()
    return max(b[0]-pad, 0), max(b[1]-pad, 0), min(b[2]+pad, im.width), min(b[3]+pad, im.height)

def glow(im, mask, blur, gain):
    a = np.asarray(im).astype(np.float32)
    out = np.zeros_like(a); out[..., :3] = a[..., :3]
    # premultiply before blurring so the halo keeps the colour of its light
    m = mask[..., None]
    pre = np.dstack([a[..., 0]*mask, a[..., 1]*mask, a[..., 2]*mask, 255*mask]).clip(0, 255).astype(np.uint8)
    p = [np.asarray(Image.fromarray(pre[..., i]).filter(ImageFilter.GaussianBlur(blur))).astype(np.float32) for i in range(4)]
    al = np.maximum(p[3], 1e-3)
    rgb = np.dstack([p[i] / al * 255 for i in range(3)]).clip(0, 255)
    return Image.fromarray(np.dstack([rgb, (p[3]*gain).clip(0, 255)]).astype(np.uint8), "RGBA")

# tree, plus two light layers that twinkle in turn
tree = Image.open(f"{SRC}/tree.png").convert("RGBA"); tb = crop_box(tree); tree = tree.crop(tb)
tw = 620; tree = tree.resize((tw, round(tree.height*tw/tree.width)), Image.LANCZOS)
# the star rendered flat: give it a warm gold body
a = np.asarray(tree).astype(np.float32)
hh, ww = a.shape[:2]
yy, xx = np.mgrid[0:hh, 0:ww]
star = (yy < hh*.125) & (a[..., 0] > 200) & (a[..., 1] > 165) & (a[..., 2] > 130)
sy, sx = np.nonzero(star); cy, cx = sy.mean(), sx.mean(); r = np.hypot(yy-cy, xx-cx); r = r / r[star].max()
facet = .86 + .14*np.sign(np.sin(np.arctan2(yy-cy, xx-cx)*8))
g = np.stack([255 - 18*r, 236 - 62*r, 190 - 120*r], -1) * facet[..., None]
g = np.where((r < .16)[..., None], [255, 250, 232], g)
a[..., :3] = np.where(star[..., None], g, a[..., :3])
tree = Image.fromarray(a.clip(0, 255).astype(np.uint8), "RGBA")
save(tree, "tree.webp", quality=76, alpha_quality=76)
lum = a[..., :3].min(-1)
lights = ((lum > 218) & (a[..., 0] >= a[..., 2]) & (a[..., 3] > 200) & (yy > hh*.13)).astype(np.float32)
# leave the fur of the hat out
lights[int(hh*.12):int(hh*.235), int(ww*.5):int(ww*.75)] = 0
rng = np.random.default_rng(7); cell = 14
sel = rng.random((hh//cell+1, ww//cell+1)) < .5; sel = np.kron(sel, np.ones((cell, cell)))[:hh, :ww]
for i, m in enumerate((sel, 1-sel), 1):
    save(glow(tree, lights*m, 5, 3.4).resize((tw//2, hh//2), Image.LANCZOS), f"tree-lights-{i}.webp", quality=62, alpha_quality=60)

# hearth and its fire light
hearth = Image.open(f"{SRC}/hearth.png").convert("RGBA"); hearth = hearth.crop(crop_box(hearth))
hw = 860; hearth = hearth.resize((hw, round(hearth.height*hw/hearth.width)), Image.LANCZOS)
save(hearth, "hearth.webp", quality=84, alpha_quality=88)
b = np.asarray(hearth).astype(np.float32); H, W = b.shape[:2]
yy, xx = np.mgrid[0:H, 0:W]
box = (yy > H*.50) & (yy < H*.89) & (xx > W*.27) & (xx < W*.73)
heat = np.clip((b[..., 0]-b[..., 2]-95)/80, 0, 1) * np.clip((b[..., 0]-190)/45, 0, 1) * box
heat = np.asarray(Image.fromarray((heat*255).astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.6))).astype(np.float32)
fire = np.dstack([b[..., :3], heat*.9]).clip(0, 255).astype(np.uint8)
ys, xs = np.nonzero(heat > 24); fb = (max(xs.min()-8, 0), max(ys.min()-8, 0), xs.max()+8, ys.max()+8)
save(Image.fromarray(fire, "RGBA").crop(fb), "hearth-fire.webp", quality=78, alpha_quality=80)
print("fire box %", [round(v*100/n, 2) for v, n in zip(fb, (W, H, W, H))])

# sleigh: 12 frames, 3 x 4
nose = {}
for f in glob.glob(f"{SRC}/sl_*.log"):
    for m in re.finditer(r"NOSE (\d+) ([\d.]+) ([\d.]+)", open(f, errors="ignore").read()):
        nose[int(m[1])] = (float(m[2]), float(m[3]))
FW, FH = 900, 276; PADX = 24
sheet = Image.new("RGBA", (FW*3, FH*4)); pts = []
for n in range(12):
    im = Image.open(f"{SRC}/sl_{n:02d}.png").convert("RGBA")
    nx, ny = nose[n]
    c = Image.new("RGBA", (1500+PADX*2, 460)); c.paste(im, (PADX*2-8, 0))
    x, y = nx*1500 + PADX*2-8, ny*460
    # the render washed the nose out: find the pale disc and repaint it as a red glass ball
    arr = np.asarray(c).astype(np.float32); Y, X = np.mgrid[0:460, 0:1500+PADX*2]
    near = np.hypot(X-x, Y-y) < 26
    pale = near & (arr[..., 3] > 120) & (arr[..., 0] > 225) & (arr[..., 0]-arr[..., 1] > 18)
    if pale.sum() > 40:
        py, px = np.nonzero(pale); x, y = px.mean(), py.mean(); rad = max(np.sqrt(pale.sum()/np.pi)+1.2, 9)
    else: rad = 11
    S = 4; q = int(rad*2+6)
    ball = Image.new("RGBA", (q*S, q*S)); d = ImageDraw.Draw(ball); mid = q*S/2
    for k in range(60, 0, -1):
        t = k/60; R = rad*S*t; ox = -rad*S*.22*(1-t); oy = -rad*S*.26*(1-t)
        col = tuple(int(u*(1-t)+v*t) for u, v in zip((255, 96, 78), (176, 8, 16)))
        d.ellipse((mid+ox-R, mid+oy-R, mid+ox+R, mid+oy+R), fill=col+(255,))
    hl = rad*S*.2; d.ellipse((mid-rad*S*.36-hl, mid-rad*S*.42-hl*.8, mid-rad*S*.36+hl, mid-rad*S*.42+hl*.8), fill=(255, 226, 214, 235))
    ball = ball.resize((q, q), Image.LANCZOS)
    c.alpha_composite(ball, (int(round(x-q/2)), int(round(y-q/2))))
    k = FW/(1500+PADX*2); fr = c.resize((FW, round(460*k)), Image.LANCZOS)
    oy = (FH-fr.height)//2; sheet.paste(fr, ((n%3)*FW, (n//3)*FH+max(oy, 0)))
    pts.append((round(x*k), round(y*k+max(oy, 0))))
save(sheet, "sleigh.webp", quality=74, alpha_quality=72)
print("frame", FW, FH, "scaled height", fr.height); print("NOSE =", [list(p) for p in pts])
print("tree", tree.size, "hearth", hearth.size)
