import json, os, numpy as np
from PIL import Image
F=np.load('work/final.npy',allow_pickle=True).item()
OUT='out/animations'; os.makedirs(OUT,exist_ok=True); os.makedirs('out/apercus',exist_ok=True)
W=H=48

def comps(a):
    h,w=a.shape[:2]; lab=np.zeros((h,w),int); k=0
    for y in range(h):
        for x in range(w):
            if a[y,x,3] and not lab[y,x]:
                k+=1; st=[(y,x)]; lab[y,x]=k
                while st:
                    cy,cx=st.pop()
                    for dy in (-1,0,1):
                        for dx in (-1,0,1):
                            ny,nx=cy+dy,cx+dx
                            if 0<=ny<h and 0<=nx<w and a[ny,nx,3] and not lab[ny,nx]:
                                lab[ny,nx]=k; st.append((ny,nx))
    return lab,k
def body_only(a):
    """garde la plus grande composante (le corps) : retire !, ?, zZ, étoiles, disque lancé…"""
    lab,k=comps(a); sizes=[(lab==i).sum() for i in range(1,k+1)]; keep=1+int(np.argmax(sizes))
    o=a.copy(); o[lab!=keep,3]=0; return o
def bbox(a):
    ys,xs=np.where(a[...,3]>0); return xs.min(),ys.min(),xs.max(),ys.max()
def shift(a,dx=0,dy=0):
    o=np.zeros_like(a); h,w=a.shape[:2]
    ys=slice(max(dy,0),h+min(dy,0)); xs=slice(max(dx,0),w+min(dx,0))
    yd=slice(max(-dy,0),h+min(-dy,0)); xd=slice(max(-dx,0),w+min(-dx,0))
    o[ys,xs]=a[yd,xd]; return o
def squash(a,n=1):
    """écrase de n lignes, ancré en bas (pour mâcher / respirer)"""
    x0,y0,x1,y1=bbox(a); h=y1-y0+1
    rows=np.round(np.linspace(y0,y1,h-n)).astype(int)
    o=np.zeros_like(a); o[y1-len(rows)+1:y1+1]=a[rows]; return o
def stretch(a,n=1):
    x0,y0,x1,y1=bbox(a); h=y1-y0+1
    rows=np.round(np.linspace(y0,y1,h+n)).astype(int)
    o=np.zeros_like(a); top=y1-len(rows)+1; o[max(top,0):y1+1]=a[rows][max(-top,0):]; return o
def over(a,fx,x,y):
    """colle un effet (sprite 16x16 recadré) en (x,y), coordonnées du coin haut-gauche du contenu"""
    o=Image.fromarray(a.copy(),'RGBA'); f=fx[bbox(fx)[1]:bbox(fx)[3]+1, bbox(fx)[0]:bbox(fx)[2]+1]
    o.alpha_composite(Image.fromarray(f,'RGBA'),(int(x),int(y))); return np.asarray(o).copy()
def fade(fx,k):
    o=fx.copy(); o[...,3]=(o[...,3]*k).astype(np.uint8); return o
def fxsize(fx): x0,y0,x1,y1=bbox(fx); return x1-x0+1,y1-y0+1
def head(a): x0,y0,x1,y1=bbox(a); return x0,y0,x1
ex,q,zz,sp,ht,ag,dq,dust=[F['fx_'+n] for n in ['exclamation','question','zzz','etincelle','coeur','colere','disque','poussiere']]

A={}
def anim(name,frames,fps,events,desc,loop=True):
    A[name]=dict(frames=frames,fps=fps,loop=loop,events=events,description=desc)

anim('idle',[F[f'anim_idle_{i}'] for i in range(6)],5,['accueil','attente'],"Assis, respire tranquillement.")
anim('marche',[F[f'anim_marche_{i}'] for i in range(6)],8,['analyse'],"Marche vers le lecteur.")
anim('course',[F[f'anim_course_{i}'] for i in range(6)],12,['extraction rapide'],"Court en soulevant la poussière.")

# dormir : respiration + les zZZ d'origine qui montent et s'estompent
src=F['etat_dormir']; b=body_only(src); zfx=src.copy(); zfx[b[...,3]>0,3]=0
zx0,zy0,zx1,zy1=bbox(zfx); zfx=zfx[zy0:zy1+1,zx0:zx1+1]; fr=[]
for i in range(8):
    f=squash(b,1) if i%4 in (2,3) else b.copy()
    t=i/8; f=over(f,fade(zfx,1-0.75*t),zx0+int(3*t),max(0,zy0+6-int(8*t))); fr.append(f)
anim('dormir',fr,4,['inactif prolongé','aucun lecteur'],"Ronfle, les zZZ s'envolent.")

# manger : mastication (écrase/étire) + miettes
b=F['action_manger']; x0,y0,x1=head(b)
anim('manger',[b,squash(b,2),stretch(b,1),over(squash(b,2),sp,x0+2,y0+6),b,squash(b,1)],8,['extraction'],"Croque le disque : l'extraction avance.")

# examiner : le ! surgit
b=body_only(F['inter_examiner']); x0,y0,x1=head(b); w,h=fxsize(ex)
fr=[b,b,over(b,ex,min(x1+1,W-w),y0+3),over(shift(b,0,-1),ex,min(x1+1,W-w),y0-2),over(b,ex,min(x1+1,W-w),y0),over(b,ex,min(x1+1,W-w),y0)]
anim('examiner',fr,6,['analyse du disque'],"Inspecte le disque, un ! jaillit.")

# chercher : le ? clignote et oscille
b=body_only(F['action_chercher']); x0,y0,x1=head(b); w,h=fxsize(q)
fr=[over(shift(b,dx,0),q,min(x1+2,W-w),y0+dy) if show else shift(b,dx,0) for dx,dy,show in [(0,2,1),(1,1,1),(1,0,1),(0,1,0),(-1,2,1),(-1,1,1)]]
anim('chercher',fr,5,['métadonnées (MusicBrainz/TMDB)'],"Se gratte la tête : cherche le nom de l'album.")

# utiliser : étincelles qui scintillent (encodage)
b=body_only(F['inter_utiliser']); x0,y0,x1=head(b)
pos=[(x1-2,y0+2),(x1+2,y0+8),(x1-6,y0-1),(x1+3,y0+14)]
fr=[]
for i in range(6):
    f=b.copy()
    for j,(px,py) in enumerate(pos):
        if (i+j)%3==0: f=over(f,sp,min(px,W-5),max(py,0))
    fr.append(f)
anim('encoder',fr,6,['encodage'],"Fait briller le disque : l'encodage tourne.")

# tenir : petit balancement (tags / vérification)
b=F['inter_tenir']
anim('verifier',[b,b,shift(b,0,-1),shift(b,0,-1)],3,['tags','vérification AccurateRip'],"Contemple fièrement son disque.")

# porter : pas sur place
b=F['action_porter']
anim('porter',[b,shift(b,0,-1),b,shift(b,1,-1)],6,['livraison du fichier'],"Rapporte le disque.")

# victoire : saut + étincelles
b=F['etat_victoire']; fr=[]
for i,dy in enumerate([0,-2,-4,-5,-4,-2,0,0]):
    f=shift(b if dy else squash(b,1),0,dy)
    if i in (2,3,4): f=over(f,sp,2,6+i); f=over(f,sp,W-8,10-i)
    fr.append(f)
anim('victoire',fr,10,['rip terminé'],"Saute de joie, disque brandi.")

# blessé : étoiles qui tournent + secousse
b=body_only(F['etat_blesse']); x0,y0,x1=head(b); cx=(x0+x1)//2; fr=[]
for i in range(8):
    f=shift(b,[1,-1,1,0,0,0,0,0][i],0); ang=i/8*2*np.pi
    for k in range(3):
        a2=ang+k*2*np.pi/3; f=over(f,F['fx_etincelle'] if k else ag,int(cx+12*np.cos(a2))-2,max(0,int(y0-3+3*np.sin(a2))))
    fr.append(f)
anim('erreur',fr,8,['erreur','vérification échouée'],"Sonné : la lecture a échoué.")

# colère : tremblement + symbole qui pulse
b=body_only(F['expr_colere']); x0,y0,x1=head(b)
fr=[over(shift(b,dx,0),ag,min(x1-4,W-8),y0) if s else shift(b,dx,0) for dx,s in [(1,1),(-1,1),(1,0),(-1,1),(0,1),(0,0)]]
anim('colere',fr,10,['disque illisible','annulation forcée'],"Fulmine.")

# surpris : sursaut + !
b=F['expr_surpris']; x0,y0,x1=head(b); w,h=fxsize(ex)
anim('surpris',[b,over(shift(stretch(b,1),0,-2),ex,min(x1,W-w),max(0,y0-h+6)),over(shift(b,0,-1),ex,min(x1,W-w),max(0,y0-h+7)),over(b,ex,min(x1,W-w),max(0,y0-h+8)),b],8,['avertissement'],"Sursaute : quelque chose cloche.",loop=False)

# triste : lent affaissement
b=F['expr_triste']
anim('triste',[b,b,squash(b,1),squash(b,1)],2,['annulé','échec définitif'],"Boude, une larme coule.")

# heureux + cœur qui monte
b=F['expr_heureux']; x0,y0,x1=head(b); fr=[]
for i in range(6):
    t=i/6; fr.append(over(b if i%2 else shift(b,0,-1),fade(ht,1-0.7*t),min(x1-2,W-8),max(0,y0+4-int(10*t))))
anim('heureux',fr,6,['album trouvé','pochette récupérée'],"Ravi : les métadonnées sont trouvées.")

# affamé : réclame un disque
b=F['expr_affame']
anim('affame',[b,shift(b,0,-1),b,shift(b,-1,0),b,shift(b,1,0)],6,['accueil : disque attendu'],"Réclame à manger.")

# lancer : élan, puis le disque part en tournoyant
src=F['action_lancer']
r,g,bb=[src[...,i].astype(int) for i in range(3)]
x0,y0,x1,y1=bbox(src)
disc=(src[...,3]>0)&~((g>r+10)&(g>bb+10))&(np.arange(H)[:,None]<y0+8)&(np.arange(W)[None,:]<x0+14)
nod=src.copy(); nod[disc,3]=0; nod=body_only(nod)
fr=[shift(squash(src,1),1,0),src]
for i,(dx,dy) in enumerate([(1,-3),(3,-7),(6,-10),(10,-12)]):
    fr.append(over(nod,dq,min(x0+1+dx,W-12),max(0,y0-1+dy)) if y0-1+dy>=-3 else nod)
fr+= [nod,nod]
anim('ejecter',fr,10,['lecteur libéré / éjection'],"Envoie valser le disque fini.",loop=False)

# ramasser : se penche
anim('ramasser',[F['action_ramasser'],F['inter_ramasser'],F['inter_ramasser'],F['action_ramasser']],4,['disque inséré'],"Ramasse le nouveau disque.")

manifest={}
BG=(14,14,27,255)
for n,d in A.items():
    fr=d['frames']
    for f in fr: assert f.shape==(H,W,4)
    strip=np.concatenate(fr,1); Image.fromarray(strip,'RGBA').save(f'{OUT}/{n}.png',optimize=True)
    gif=[]
    for f in fr:
        im=Image.new('RGBA',(W,H),BG); im.alpha_composite(Image.fromarray(f,'RGBA')); gif.append(im.convert('RGB').resize((W*4,H*4),Image.NEAREST))
    gif[0].save(f'out/apercus/{n}.gif',save_all=True,append_images=gif[1:],duration=int(1000/d['fps']),loop=0 if d['loop'] else 1,disposal=2)
    manifest[n]=dict(fichier=f'animations/{n}.png',largeur=W,hauteur=H,images=len(fr),fps=d['fps'],boucle=d['loop'],evenements=d['events'],description=d['description'])
json.dump(manifest,open('out/animations.json','w'),ensure_ascii=False,indent=2)
print(len(A),'animations')
