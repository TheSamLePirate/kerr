# État du projet

Historique et preuves de chaque lot : [JOURNAL.md](JOURNAL.md).

Mis à jour le 31 décembre 2026. Aucun jalon clos.

## J00 · Spécification — ouvert

| Travail | État |
|---|---|
| Source gelée, inventaire importé, références vérifiées ligne à ligne | Fait, [détail](J00-GEL.md) |
| Ressources : présence et intégrité | Vérifié, [détail](J00-RESSOURCES.md) |
| Ressources : droits par usage, reconstruction sur machine propre | Relevé partiel des mentions, le reste non fait |
| Parcours du jeu lancé : menus vivants, chemins cachés, droits effectifs | Non fait |
| Découpage des 363 titres de défauts en cas reproductibles | Un cas : SEC-EC130-01 |
| Atlas artistique, films témoins, références matérielles Mac et Windows | Non fait |
| Décisions de Sam | [Ouvertes](DECISIONS.md#ouvertes-à-trancher-par-sam) |

## J01 · Noyau — en cours, avancé sans attendre la clôture de J00

Seulement ce qui ne dépend d'aucune décision ouverte.

| Contrat du plan | État |
|---|---|
| Unités, hauteurs et leurs références, repères typés | Fait |
| Temps exact, UTC, TAI, TT, TDB | Fait, conforme à SPICE sous 2 µs sur 164 dates |
| Géodésie WGS 84 | Fait, conforme à PROJ sous 0,1 mm sur 317 points |
| Identités et références périmées | Fait |
| Sessions isolées, pause, gel, pas explicite, régime borné, retard déclaré | Fait |
| Ordres : schéma, droits, expiration, idempotence, refus sans effet, annulation, coupure | Fait |
| Relecture au bit près depuis le journal | Fait, dans les limites ci-dessous |
| Première famille : corps libre képlérien | Fait, conforme à une solution à 50 chiffres |
| Axes continus : bornes, source, expiration, retour au neutre | Fait |
| Arrêt exact sur événement dans un pas | Fait |
| Lecture d'une entité par une autre, sans effet d'ordre | Fait |
| Opération externe : résultat inconnu, réconciliation, coût réservé | Fait |
| Files de travail par classe, quotas, vieillissement | Fait, sans fils d'exécution |
| Sauvegarde versionnée et réouverture | Fait, sans écriture sur disque |
| Campagne de mutations | 93 % des mutants vus, [CI](https://github.com/TheSamLePirate/kerr/actions/runs/52844575572) |

**Critère de sortie, partie sans écran.** Deux sessions entrelacées à 60 et 144 Hz jouent la même partie, avec refus, annulation, pause, coupure et changement de date. Leur état final et celui de la relecture sont identiques au bit près sur macOS ARM, macOS x86-64, Linux x64 et **Windows x64 MSVC**. La partie fermée puis rouverte reprend au même point. Un ordre altéré de 1 µm/s est détecté.

## J02 · Preuves et plateformes — écrit, à relire

| Travail du plan | État |
|---|---|
| Archives de relecture | Fait |
| **Critère de sortie : une divergence volontaire détectée sur les deux cibles** | **Atteint** : la même archive altérée est refusée, avec intervalle et champ, sur macOS et Windows |
| Compilation et essais Windows x64 MSVC | Fait, à chaque envoi |
| Hôte avec fils d'exécution, pannes injectées | Fait |
| Traçage d'un ordre jusqu'à l'image qui le montre | Fait en temps virtuel, à brancher sur une vraie présentation |
| Écriture atomique sur disque, coupures simulées | Fait |
| Adaptateur Metal, M1 Max | Sept épreuves sur sept |
| Adaptateur Direct3D 12 logiciel, Microsoft Basic Render Driver | Sept épreuves sur sept, [CI](https://github.com/TheSamLePirate/kerr/actions/runs/52844575789) |
| Direct3D 12 sur un vrai GPU | Retiré des critères, aucun PC disponible (D-017) |

## J03 · Première scène autonome — en cours

| Lot | État |
|---|---|
| Éphémérides, orientation de la Terre et de la Lune, trajet de la lumière, aberration | Fait, conforme à SPICE et ERFA |
| Paquet de scène, scènes dérivées par les données seules | Fait : `terre-lune`, `eclipse-2026`, `clair-de-terre` |
| Vue : cible, orbite, transitions, cap et horizon droit près du sol | Fait |
| Partie sans fenêtre : date, vitesse, visée, sauvegarde, réouverture | Fait, le parcours demandé passe |
| Rendu : Terre, air, nuages, Lune en relief, Soleil, étoiles, éclipses, exposition | Fait sans fenêtre, vérifié en lux et en cd/m² |
| Nuages mesurés par satellite, en volume, lumière et ombres | Fait : sommet, base et épaisseur VIIRS, quatre familles de formes, nappes superposées, de l'orbite au sol, au Soleil et sous la Lune. Mac mini sous 33,3 ms sur les vues mesurées. Reste : vent |
| Tuiles fines : Terre à 611 m, Lune à 83 m en couleur et 167 m en relief | Fait. Toutes les archives, massif du Mont-Blanc compris : 5,6 Go, dont une part pas encore publiée. À télécharger par `contenu/telecharger.sh`. Sans elles, la scène garde ses cartes |
| Lune jusqu'au sol : même sol en triangles, cratères et blocs inventés sous 167 m, le même sol au processeur | Fait. Descente jouée dans l'application sur les deux Mac. Mac mini M1 : 50 images par seconde au sol, vues fixes entre 10 et 24 ms. Sol lissé dans le temps. Reste : sites d'atterrissage au mètre (J05) |
| Sol de la Terre en triangles, tuiles creuses jusqu'à 30 cm, ombres et part de ciel cuites, air en volume | Écrit et mesuré sur Mac mini M1. Monde à 305 m, massif du Mont-Blanc à 1,2 m (LiDAR IGN) et jusqu'à 30 cm (photos). Reste : descente jouée sur Mac mini, publication des archives, autres lieux |
| Mêmes images sur Metal et Direct3D 12 | Douze vues communes, dont deux sous 15 km. Sous Direct3D 12, en rendu logiciel, le blocage et le sol noir sont corrigés sur la branche du relief. La réunion avec les derniers nuages reste à confirmer par la CI |
| Fenêtre, chargement en arrière-plan, reprise après perte du GPU | Fait sur Mac. Sous Windows, une séance sur un vrai GPU ([relevé](essais/2026-12-31-windows-l4.md)), avant les nuages en volume et le relief |
| Commandes, textes, aide, saisie de date, clic sur un corps | Fait |
| Mesure des images et du délai geste-image, parcours rejouables | Fait |
| Autonomie : fichiers, requêtes, cent changements entre deux scènes, coupures, mémoire | Fait sur Mac par `outils/autonomie.sh`, aucune fuite détectée. Sous Windows par la CI, sur rendu logiciel |
| Relevé de référence sur M1 Max | À refaire. Au niveau « beau », 13 à 20 ms par image près de la Terre en 1 920 × 1 080, 28 sous deux nappes serrées. Au niveau « équilibré », celui du départ, 4 à 5 ms de moins : la cible de 60 images par seconde devient possible, pas encore mesurée dans le jeu |
| Revue indépendante | Faite, puis contre-revue : ne pas clore. Quatorze constats, tous corrigés et réunis. Une relecture reste à faire |

## Limites connues

- Windows : exécuté sur une machine hébergée, sans écran, avec un rendu logiciel. Un seul GPU réel essayé, une NVIDIA L4 hébergée, 36 minutes, avant les nuages en volume et le relief. Aucun poste Windows de joueur.
- La relecture part d'une copie de session. L'ajout ou le retrait d'une entité en cours de route n'est pas rejoué : elle le refuse avec un motif.
- L'exploration exhaustive couvre les suites de cinq gestes parmi neuf, avec une machine d'essai. Elle ne dit rien des suites plus longues.
- Vitesse, en 1 920 × 1 080 au niveau « équilibré ». Mac mini M1, images fixes sans fenêtre, au plus court et en médiane : vallée 29,2 et 30,6 ms, avion à 11 km 24,1 et 26,5, orbite 22 et 23,3. Les vues mesurées tiennent sous les 33,3 ms permis ; la descente entière n'y a pas été jouée. M1 Max, descente de l'orbite à hauteur d'homme et retour dans l'application, sans coupure : 41 à 64 images par seconde selon l'étape. La cible de 60 n'est pas tenue dans les nuages.
- Mémoire pendant les changements de scène : trop dispersée pour exclure une fuite lente.
- Mémoire au chargement en finesse haute : jusqu'à 2,2 Gio, le temps de comprimer les cartes. La scène posée garde 28 Mio côté processeur et environ 1 Gio de cartes côté GPU, plus 308 Mio de volumes et d'images de travail en 1 920 × 1 080. macOS conserve en réserve ce qui a été rendu. Le cache de J05 supprimera la compression à l'ouverture.
- Le corps libre ignore atmosphère, relief et perturbations.

## Ce qui manque pour clore J01

1. La clôture de J00, dont J01 dépend selon le plan : parcours du jeu lancé et décisions de Sam.

## Exigences ajoutées par Sam

- Recherche systématique avant chaque choix technique. [Consigne commune](../CLAUDE.md) écrite le 31 décembre 2026. Études sur [les nuages et les arbres](../../analyse-refonte-kerr/plan-rust/18-recherche-rendu.md) et [la ville à 300 km/h](../../analyse-refonte-kerr/plan-rust/19-ville.md) à éprouver sur les machines cibles.
- Villes qui éclairent les nuages par-dessous. Sam, 31 décembre 2026 : attendre d'avoir construit les vraies lumières des villes (lampadaires, routes…).
- Cache des données téléchargées, exigences C-01 à C-17 du plan 02 § M07. Prévu en J05, rien d'écrit encore hors les archives locales de tuiles.
- Enregistrer et analyser l'image en mouvement, exigences V-01 à V-18 du plan 08 § C06. Outil de développement juste après J03, direct en J04, Studio en J14. Rien d'écrit encore.

## Suite proposée

1. Finir J03.
2. J00 en parallèle : confronter les menus vivants du jeu au registre.
