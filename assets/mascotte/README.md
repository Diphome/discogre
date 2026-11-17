# Mascotte : l'ogre

Sprites reconstruits à partir de la planche de référence (`reference/planche.png`),
une image de référence visuelle et non une spritesheet technique.

## Contenu

| Dossier | Grille | Ancrage | Contenu |
|---|---|---|---|
| `sprites/reference/` | 128×96 | centre | `ogre.png` : visuel héros (dévore un disque) |
| `sprites/expressions/` | 48×48 | bas, centré sur le corps | heureux, affame, surpris, colere, triste |
| `sprites/actions/` | 48×48 | idem | manger, attraper, lancer, porter, chercher, ramasser, courir, marcher |
| `sprites/etats/` | 48×48 | idem | dormir, blesse, victoire |
| `sprites/interactions/` | 48×48 | idem | examiner, ramasser, tenir, utiliser |
| `sprites/frames/` | 48×48 | idem | idle_0‥5, marche_0‥5, course_0‥5 |
| `sprites/assets/` | 32×32 | centre | disques, boîtiers, piles |
| `sprites/effets/` | 16×16 (poussière 32×16) | centre | ! ? ♥ colère zZ étincelle disque poussière |
| `animations/*.png` | bandes horizontales de N×48×48 | — | une animation par fichier |
| `animations.json` | — | — | images, fps, boucle, événements associés |
| `apercus/*.gif` | ×4, fond sombre | — | aperçus animés (pour relecture uniquement) |
| `palette.hex` | — | — | les 51 couleurs utilisées |

Tous les PNG sont en RGBA sur fond transparent, à 1 px de sprite par pixel de fichier.
Les personnages de 48×48 partagent la même échelle et le même point d'ancrage
(pieds sur la dernière ligne, corps centré horizontalement), ce qui permet de
passer d'une animation à l'autre sans saut.

## Animations

| Animation | Images | fps | Boucle | Moment |
|---|---|---|---|---|
| idle | 6 | 5 | oui | accueil, attente |
| affame | 6 | 6 | oui | accueil, lecteur vide |
| dormir | 8 | 4 | oui | inactivité prolongée, aucun lecteur |
| ramasser | 4 | 4 | oui | disque inséré |
| examiner | 6 | 6 | oui | analyse du disque |
| marche | 6 | 8 | oui | analyse longue |
| chercher | 6 | 5 | oui | métadonnées (MusicBrainz, TMDB) |
| heureux | 6 | 6 | oui | album trouvé, pochette récupérée |
| manger | 6 | 8 | oui | extraction |
| course | 6 | 12 | oui | extraction rapide |
| encoder | 6 | 6 | oui | encodage |
| verifier | 4 | 3 | oui | tags, AccurateRip |
| porter | 4 | 6 | oui | livraison du fichier |
| victoire | 8 | 10 | oui | rip terminé |
| ejecter | 8 | 10 | non | lecteur libéré |
| surpris | 5 | 8 | non | avertissement |
| erreur | 8 | 8 | oui | erreur |
| colere | 6 | 10 | oui | disque illisible, annulation forcée |
| triste | 4 | 2 | oui | annulé, échec définitif |

## Régénérer

Les scripts de `outils/` (Python 3, Pillow, numpy) reproduisent la chaîne complète.
À lancer depuis un dossier de travail contenant `src/sheet.png` (copie de
`reference/planche.png`) et un dossier `work/` vide :

```sh
python3 spec.py       # boîtes de découpe et grilles → spec.json
python3 extract.py    # détection de la grille native, échantillonnage → work/raw_*.png (~10 min)
python3 finalize.py   # palette commune, nettoyage, placement sur la grille → out/sprites
python3 anim.py       # animations, aperçus, manifeste → out/
```
