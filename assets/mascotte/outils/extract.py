import json, numpy as np
from PIL import Image
SRC=np.asarray(Image.open('src/sheet.png').convert('RGB')).astype(float)
BG=np.array([14,14,27.])
MASK=np.abs(SRC-BG).sum(2)>45
MASK[10:60,10:194]=False  # étiquette REFERENCE

def tight(b):
    x0,y0,x1,y1=b; m=MASK[y0:y1,x0:x1]
    ys=np.where(m.any(1))[0]; xs=np.where(m.any(0))[0]
    return x0+xs[0],y0+ys[0],x0+xs[-1]+1,y0+ys[-1]+1

def sample(b,p):
    x0,y0,x1,y1=tight(b)
    best=None
    for pp in np.arange(p*0.92,p*1.08,0.04):
      for ox in np.arange(0,pp,0.5):
        for oy in np.arange(0,pp,0.5):
            nx=int(np.ceil((x1-x0+ox)/pp)); ny=int(np.ceil((y1-y0+oy)/pp))
            xe=np.clip((x0-ox+np.arange(nx+1)*pp).round().astype(int),x0,x1)
            ye=np.clip((y0-oy+np.arange(ny+1)*pp).round().astype(int),y0,y1)
            # within-block variance (subsampled cost)
            cost=0
            for j in range(ny):
                blk=SRC[ye[j]:ye[j+1], x0:x1]
                for i in range(nx):
                    c=blk[:,xe[i]-x0:xe[i+1]-x0]
                    if c.size: cost+=c.reshape(-1,3).var(0).sum()*c.shape[0]*c.shape[1]
            if best is None or cost<best[0]: best=(cost,xe,ye)
    _,xe,ye=best
    ny,nx=len(ye)-1,len(xe)-1
    out=np.zeros((ny,nx,4),np.uint8)
    for j in range(ny):
        for i in range(nx):
            ya,yb,xa,xb=ye[j],ye[j+1],xe[i],xe[i+1]
            if yb<=ya or xb<=xa: continue
            m=MASK[ya:yb,xa:xb]
            if m.mean()<0.5: continue
            # core of block, avoiding antialiased borders
            cy=slice(ya+(yb-ya)//4, yb-(yb-ya)//4 or yb); cx=slice(xa+(xb-xa)//4, xb-(xb-xa)//4 or xb)
            core=SRC[cy,cx].reshape(-1,3); cm=MASK[cy,cx].reshape(-1)
            if cm.sum()==0: core=SRC[ya:yb,xa:xb].reshape(-1,3)[m.reshape(-1)]
            else: core=core[cm]
            out[j,i,:3]=np.median(core,0); out[j,i,3]=255
    return out

if __name__=='__main__':
    import sys
    spec=json.load(open('spec.json'))
    res={}
    flt=sys.argv[1] if len(sys.argv)>1 else ''
    for name,d in spec.items():
        if flt not in name: continue
        arr=sample(tuple(d['box']),d['p'])
        Image.fromarray(arr,'RGBA').save(f'work/raw_{name}.png')
        res[name]=arr.shape[:2]; print(name,arr.shape[:2],flush=True)
