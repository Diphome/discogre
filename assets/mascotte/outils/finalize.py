import json, os, shutil, numpy as np
from PIL import Image
spec=json.load(open('spec.json'))
OUT='out'; shutil.rmtree(OUT,ignore_errors=True)
raw={n:np.asarray(Image.open(f'work/raw_{n}.png')).copy() for n in spec}

# --- palette : 2 familles (personnage / objets+effets), median cut chacune
def mc(names,k):
    px=np.concatenate([raw[n][raw[n][...,3]>0][:,:3] for n in names])
    side=int(np.ceil(np.sqrt(len(px)))); buf=np.zeros((side*side,3),np.uint8); buf[:len(px)]=px; buf[len(px):]=px[0]
    q=Image.fromarray(buf.reshape(side,side,3)).quantize(k,method=Image.Quantize.MEDIANCUT,dither=Image.Dither.NONE)
    return np.array(q.getpalette()[:3*k]).reshape(k,3)
objs=[n for n in raw if n.startswith(('asset_','fx_'))]
chars=[n for n in raw if n not in objs]
def med(n):
    a=raw[n]; p=a[a[...,3]>0][:,:3].astype(int); l=p.sum(1); return np.median(p[l>=np.percentile(l,40)],0)
PAL=np.unique(np.concatenate([mc(chars,24),mc(objs,24),[med('fx_coeur'),med('fx_colere'),med('fx_exclamation')]]).round().astype(int),axis=0)
def quant(a):
    o=a.copy(); m=a[...,3]>0
    d=((a[m][:,None,:3].astype(int)-PAL[None])**2).sum(2); o[m,:3]=PAL[d.argmin(1)]; return o

def clean(a,minsize):
    """supprime les composantes connexes (8-voisinage) plus petites que minsize"""
    h,w=a.shape[:2]; seen=np.zeros((h,w),bool); o=a.copy()
    for y in range(h):
        for x in range(w):
            if a[y,x,3]==0 or seen[y,x]: continue
            st=[(y,x)]; comp=[]; seen[y,x]=True
            while st:
                cy,cx=st.pop(); comp.append((cy,cx))
                for dy in (-1,0,1):
                    for dx in (-1,0,1):
                        ny,nx=cy+dy,cx+dx
                        if 0<=ny<h and 0<=nx<w and not seen[ny,nx] and a[ny,nx,3]:
                            seen[ny,nx]=True; st.append((ny,nx))
            if len(comp)<minsize:
                for cy,cx in comp: o[cy,cx,3]=0
    return o

def crop(a):
    ys,xs=np.where(a[...,3]>0); return a[ys.min():ys.max()+1, xs.min():xs.max()+1]

def green_cx(a):
    r,g,b=[a[...,i].astype(int) for i in range(3)]
    m=(a[...,3]>0)&(g>r+15)&(g>b+15)
    if m.sum()==0: m=a[...,3]>0
    return np.where(m)[1].mean()

def place(a,cell,anchor):
    W,H=cell; h,w=a.shape[:2]; assert w<=W and h<=H,(w,h,cell)
    c=np.zeros((H,W,4),np.uint8)
    if anchor=='bottom':
        x=int(round(W/2-green_cx(a)-0.5)); x=min(max(x,0),W-w); y=H-1-h
    else:
        x=(W-w)//2; y=(H-h)//2
    c[y:y+h,x:x+w]=a; return c

final={}
for n,d in spec.items():
    a=quant(raw[n]); a=clean(a,3 if n.startswith(('fx_','asset_')) else 4)
    if n=='hero': a=clean(a,40)
    a=crop(a); final[n]=place(a,tuple(d['cell']),d['anchor'])

CAT={'hero':'reference','expr':'expressions','action':'actions','etat':'etats','anim':'frames','inter':'interactions','asset':'assets','fx':'effets'}
for n,a in final.items():
    pre=n.split('_')[0]; dst=f'{OUT}/sprites/{CAT[pre]}'; os.makedirs(dst,exist_ok=True)
    nm=n[len(pre)+1:] if pre!='hero' else 'ogre'
    Image.fromarray(a,'RGBA').save(f'{dst}/{nm}.png',optimize=True)

with open(f'{OUT}/palette.hex','w') as f:
    for c in sorted(PAL.tolist(),key=lambda c:sum(c)): f.write('%02x%02x%02x\n'%tuple(c))
np.save('work/final.npy',final,allow_pickle=True)
print('ok',len(final))
