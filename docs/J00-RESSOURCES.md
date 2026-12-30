# J00 · Ressources et droits de l'ancien jeu

30 décembre 2026, révision gelée `f38338a4e`. Table produite par `python3 outils/ressources.py ../black-hole-gpu`. Complète l'annexe J du plan.

## Ce qui est établi

- **Aucun fichier livré ne manque.** Les 366 objets Git LFS sont dans le magasin local, empreinte SHA-256 vérifiée.
- **Les sources brutes sont sur ce Mac**, hors de Git : modèles Ranger, Endurance, Lander, avions, porte-avions, relief ETOPO et LOLA/MOLA, noyaux NAIF, textures. La copie de FlightGear et `fgdata` aussi. **Présence constatée, reconstruction non essayée.** Je n'ai pas cherché d'autre copie : la perte de ce disque pourrait rendre des recettes impossibles à refaire.
- La source de l'ISS (`ISS2.glb`, 96 Mo) n'est pas dans Git. Elle vient de NASA 3D Resources.

## Droits consignés dans le jeu

Relevé des mentions écrites dans le dépôt. Ce n'est pas un avis juridique. Le sort de chaque famille est décidé en D-013 et D-014 de [DECISIONS.md](DECISIONS.md).

| Familles | Mention relevée | Conséquence à trancher |
|---|---|---|
| a320, h145 | GPL v2 (FlightGear), police A320 en GPL v3 | Compatibilité avec la licence du nouveau jeu |
| ec130, approaches, nav | GPL v2 ou ultérieure | Idem |
| shuttle | GPL sans version nommée, poste CC BY 3.0, NASA libre | Idem, version à faire préciser |
| traffic | GPL v2 (Boeing, trains, services), CC BY 4.0 (CRJ), procédural | À séparer fichier par fichier |
| character | Licence CGTrader achetée. Le README exclut la réutilisation « dans un autre projet sans droit approprié » | **Ne pas importer** avant vérification du contrat |
| carriers, avions et navires fournis | Licences « telles que fournies », non consignées | Retrouver chaque licence ou remplacer |
| lens | Auteur et licence inconnus | Remplacer |
| ranger, endurance, lander, jwst, f35 | CC BY 4.0 (Sketchfab) | Crédit obligatoire. Le modèle source du F-35 s'intitule « F-35A » |
| sky (étoiles HYG) | CC BY-SA 4.0 | Partage à l'identique des fichiers dérivés |
| lighthouses | OpenStreetMap, ODbL 1.0 | Crédit et partage de la base dérivée |
| earth-surface | CC BY 4.0 | Crédit |
| planets-hd | Domaine public, plus un lot CC BY 3.0 | Crédit du lot |
| lux, detail | CC0 | Aucune |
| earth | Domaine public, plus un lot CC BY 4.0 | Crédit du lot |
| iss, launch | NASA, ou propre au jeu | Crédit NASA |
| runways | Domaine public (OurAirports) | Aucune |
| noise, scenes, title | Fabriquées par le jeu | `title` montre des appareils ci-dessus |
| etoiles, ephemeris, far, gis-samples, soho, stage0 | Mention partielle ou non relevée ici | À compléter |

## Disponibilité

| Famille | Chemins | Git (Mio) | LFS | LFS intacts | LFS (Mio) |
|---|---:|---:|---:|---:|---:|
| a320 | 180 | 1.5 | 154 | 154 | 47.1 |
| approaches | 1230 | 9.8 | 0 | 0 | 0.0 |
| carriers | 16 | 6.4 | 8 | 8 | 5.7 |
| character | 10 | 0.0 | 9 | 9 | 22.6 |
| detail | 5 | 0.0 | 5 | 5 | 1.6 |
| earth | 49 | 124.3 | 0 | 0 | 0.0 |
| earth-surface | 67 | 0.0 | 64 | 64 | 30.4 |
| ec130 | 10 | 9.7 | 0 | 0 | 0.0 |
| endurance | 5 | 9.9 | 0 | 0 | 0.0 |
| ephemeris | 2 | 10.4 | 0 | 0 | 0.0 |
| etoiles | 2 | 4.7 | 0 | 0 | 0.0 |
| f35 | 8 | 0.0 | 7 | 7 | 28.3 |
| far | 66 | 0.0 | 66 | 66 | 5.1 |
| gis-samples | 7 | 0.1 | 5 | 5 | 53.6 |
| h145 | 24 | 0.0 | 21 | 21 | 21.2 |
| iss | 3 | 11.5 | 0 | 0 | 0.0 |
| jwst | 2 | 1.2 | 0 | 0 | 0.0 |
| lander | 5 | 2.3 | 0 | 0 | 0.0 |
| launch | 18 | 2.1 | 0 | 0 | 0.0 |
| lens | 1 | 0.1 | 0 | 0 | 0.0 |
| lighthouses | 617 | 4.3 | 0 | 0 | 0.0 |
| lux | 79 | 18.1 | 0 | 0 | 0.0 |
| nav | 1446 | 11.8 | 0 | 0 | 0.0 |
| noise | 1 | 0.1 | 0 | 0 | 0.0 |
| planets | 49 | 25.7 | 0 | 0 | 0.0 |
| planets-hd | 39 | 122.1 | 0 | 0 | 0.0 |
| ranger | 3 | 3.6 | 0 | 0 | 0.0 |
| runways | 1011 | 10.7 | 0 | 0 | 0.0 |
| scenes | 103 | 1.0 | 0 | 0 | 0.0 |
| shuttle | 15 | 0.0 | 13 | 13 | 51.5 |
| sky | 5 | 7.0 | 0 | 0 | 0.0 |
| soho | 138 | 8.6 | 0 | 0 | 0.0 |
| stage0 | 1 | 0.5 | 0 | 0 | 0.0 |
| title | 44 | 1.4 | 7 | 7 | 2.1 |
| traffic | 80 | 14.1 | 0 | 0 | 0.0 |
| vegetation | 10 | 0.1 | 7 | 7 | 32.2 |
| **Total, 36** | 5351 | 423.0 | 366 | 366 | 301.5 |

## Reste à faire

1. Rejouer chaque recette sur une machine propre et comparer le résultat.
2. Compléter les droits par usage : affichage, cache, export, redistribution d'un pack modifié.
3. Copier les sources brutes hors de ce Mac.
