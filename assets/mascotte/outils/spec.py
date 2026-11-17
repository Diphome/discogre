import json
S={}
def add(n,box,p,cell,anchor='bottom'): S[n]=dict(box=box,p=p,cell=(32,16) if n=='fx_poussiere' else cell,anchor=anchor)
add('hero',(60,40,505,372),4,(128,96))
for n,x0,x1 in [('heureux',532,682),('affame',688,850),('surpris',858,1003),('colere',1011,1160),('triste',1173,1318)]:
    add('expr_'+n,(x0,75,x1,213),4,(48,48))
for n,x0,x1 in [('manger',30,140),('attraper',162,290),('lancer',303,436),('porter',447,556),('chercher',572,672),('ramasser',676,826),('courir',836,964),('marcher',984,1090)]:
    add('action_'+n,(x0,416 if n=='manger' else 408,x1,553),4,(48,48))
for n,x0,x1 in [('dormir',1136,1278),('blesse',1279,1392),('victoire',1394,1508)]:
    add('etat_'+n,(x0,400,x1,556),4,(48,48))
for row,(y0,y1),xs in [('idle',(655,753),[(102,186),(198,280),(285,366),(374,457),(472,554),(571,651)]),
                       ('marche',(760,863),[(108,190),(204,284),(289,372),(382,462),(472,556),(564,648)]),
                       ('course',(870,984),[(94,190),(193,286),(290,380),(383,476),(479,572),(574,666)])]:
    for i,(a,b) in enumerate(xs): add(f'anim_{row}_{i}',(a,y0,b,y1),2.7,(48,48))
for n,x0,x1 in [('examiner',712,838),('ramasser',838,957),('tenir',964,1058),('utiliser',1078,1186)]:
    add('inter_'+n,(x0,682,x1,834),4,(48,48))
for n,b in [('disque',(1240,672,1330,728)),('disque_brillant',(1345,662,1425,728)),('boitier',(1430,662,1500,745)),
            ('disque_incline',(1232,730,1336,792)),('boitier_ouvert',(1345,722,1420,800)),('pile_haute',(1428,750,1510,856)),
            ('disque_dans_boitier',(1236,792,1345,852)),('pile_boitiers',(1348,795,1425,858))]:
    add('asset_'+n,b,4,(32,32),'center')
for n,b in [('exclamation',(1182,928,1203,992)),('exclamation2',(1208,928,1231,992)),('question',(1243,928,1270,992)),
            ('coeur',(1278,928,1310,992)),('colere',(1318,928,1350,992)),('zzz',(1360,925,1415,962)),
            ('poussiere',(1356,962,1452,994)),('etincelle',(1455,925,1485,958)),('disque',(1452,958,1508,996))]:
    add('fx_'+n,b,4,(16,16),'center')
json.dump(S,open('spec.json','w'),indent=0)
