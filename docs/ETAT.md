# État du projet

Historique et preuves de chaque lot : [JOURNAL.md](JOURNAL.md).

Mis à jour le 31 décembre 2026. J03 clos, avant J00, J01 et J02 qui restent ouverts et dus (D-041).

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

## J03 · Première scène autonome — clos le 31 décembre 2026 ([D-041](DECISIONS.md))

| Lot | État |
|---|---|
| Éphémérides, orientation de la Terre et de la Lune, trajet de la lumière, aberration | Fait, conforme à SPICE et ERFA |
| Paquet de scène, scènes dérivées par les données seules | Fait : `terre-lune`, `eclipse-2026`, `clair-de-terre` |
| Vue : cible, orbite, transitions, cap et horizon droit près du sol | Fait |
| Partie sans fenêtre : date, vitesse, visée, sauvegarde, réouverture | Fait, le parcours demandé passe |
| Rendu : Terre, air, nuages, Lune en relief, Soleil, étoiles, éclipses, exposition | Fait sans fenêtre, vérifié en lux et en cd/m² |
| Nuages mesurés par satellite, en volume, lumière et ombres | Fait : sommet, base et épaisseur VIIRS, quatre familles de formes, nappes superposées, de l'orbite au sol, au Soleil et sous la Lune. Mac mini sous 33,3 ms sur les vues mesurées. Suite : vent, en J05 |
| Tuiles fines : Terre à 611 m, Lune à 83 m en couleur et 167 m en relief | Fait. Toutes les archives, massif du Mont-Blanc compris : 5,8 Go, toutes publiées. Toulon et Hyères : relief et couleur publiés le 1er janvier 2027 (D-045, D-046). À télécharger par `contenu/telecharger.sh`. Sans elles, la scène garde ses cartes |
| Lune jusqu'au sol : même sol en triangles, cratères et blocs inventés sous 167 m, le même sol au processeur | Fait. Descente jouée dans l'application sur les deux Mac. Mac mini M1 : 50 images par seconde au sol, vues fixes entre 10 et 24 ms. Sol lissé dans le temps. Reste : sites d'atterrissage au mètre (J05) |
| Sol de la Terre en triangles, tuiles creuses jusqu'à 30 cm, ombres et part de ciel cuites, air en volume | Écrit et mesuré sur Mac mini M1. Monde à 305 m, massif du Mont-Blanc à 1,2 m (LiDAR IGN) et jusqu'à 30 cm (photos). Descente jouée sur les deux Mac, archives publiées (D-040). Suite en J05 : autres lieux, sol proche |
| Mêmes images sur Metal et Direct3D 12 | Fait en rendu logiciel : douze vues communes, dont deux sous 15 km, passent par la CI Windows sur la PR #7, nuages du 31 décembre compris. Sur une carte graphique Direct3D 12 réelle : seulement avant les nuages en volume et le relief |
| Fenêtre, chargement en arrière-plan, reprise après perte du GPU | Fait sur Mac. Sous Windows, une séance sur un vrai GPU ([relevé](essais/2026-12-31-windows-l4.md)), avant les nuages en volume et le relief |
| Commandes, textes, aide, saisie de date, clic sur un corps | Fait |
| Mesure des images et du délai geste-image, parcours rejouables | Fait |
| Autonomie : fichiers, requêtes, cent changements entre deux scènes, coupures, mémoire | Fait sur Mac par `outils/autonomie.sh`, aucune fuite détectée. Sous Windows par la CI, sur rendu logiciel |
| Relevé de référence sur M1 Max | Fait, 1 920 × 1 080 à 66 % : 119 à 120 images par seconde sur les cinq phases, 5 images manquées à 60 par seconde sur 11 105 |
| Revue indépendante | Trois relectures. La dernière, sur `e496d70`, refusait la clôture : ses sept constats sont corrigés, chacun avec son essai |

## J04 · Hôtes et outils — ouvert le 31 décembre 2026

| Lot | État |
|---|---|
| Suites d'images, canaux d'analyse, examen, comparaison (C06, premier lot) | Écrit, prouvé sur un monde calculé et sur le moteur. Trois défauts anciens trouvés et corrigés. Le trajet de J03 n'est pas encore sans reproche : [détail](JOURNAL.md) |
| Vue notée par V et rouverte à l'identique ; caméra conduite au clavier et à la souris, de l'orbite au sol et à la Lune | Fait. Prouvé sans écran, essayé par Sam le 31 décembre : « c'est bien » |
| Lumière : rayons crépusculaires, brume mesurée, ombre des nuages (jusqu'à 200 km) et des montagnes dans l'air, exposition locale | Fait. Essayé par Sam le 31 décembre : les rayons lui plaisent. Non mesuré sur kerr-mini ; fluidité en plein écran à remesurer à froid (KR-25) |
| Trente dernières secondes gardées avec chaque vue notée, et refilmées image par image (C06, V-05 et V-06) | Écrit, prouvé au bit près sans écran, essayé dans la fenêtre. Attend l'essai de Sam |
| Accueil : départs, sauvegarde, réglages, aide, plein écran, quitter ; clavier et souris (X01, X02) | Fait. Essayé par Sam le 1er janvier 2027, clavier et souris : « ok » |
| Définition qui cède sous 30 images par seconde, et revient (D-048) | Fait, joué dans la fenêtre. Attend l'essai de Sam |
| Langues : français et anglais, choix à l'accueil, langue du système au premier lancement (X02) | Fait, joué dans la fenêtre. Attend l'essai de Sam |
| Son : vent selon la vitesse et l'air, silence dans le vide, sons d'interface, volume à l'accueil (X04, base) | Écrit, prouvé sur les échantillons. Attend l'oreille de Sam |
| Cadran de vol sous 200 km : boussole, cap, vitesse, montée, position ; touche U. Préférences du joueur dans un fichier (X04, base) | Fait, joué dans la fenêtre. Attend l'essai de Sam |
| TARS local : une phrase en français ou en anglais, touche Entrée ; annonce, suite d'ordres, retour en arrière (S04, première unité, D-055) | Fait, joué dans la fenêtre. Attend l'essai de Sam |
| Vidéo encodée en direct pendant le jeu (C06, V-01 et V-13) | Écrite sur Mac, touche Y, HEVC par l'encodeur du système. 0,1 ms par image en 1 920 × 1 080 sur M1 Max, aucune image manquée par sa faute. Son compris. Reste : Windows |

## À vérifier sur kerr-mini quand Sam le rendra

Sam a réservé le Mac mini à deux autres sessions le 31 décembre 2026 au soir : rien n'y tourne pour Kerr, ni dessin ni mesure. Son plancher de trente images par seconde y tient toujours. Tout ce qui suit est **non mesuré sur kerr-mini**, niveau « équilibré », 1 920 × 1 080 à 66 % :

1. Volume d'air de 128 × 96 × 96 cases, seul puis avec les rayons, vue arrêtée et en vol.
2. Carte d'ombre des nuages, trois étendues, 48 images par passage : l'image la plus longue pendant qu'elle se refait.
3. Exposition locale, à 0 et à 80 %.
4. Vol sous les gros nuages de Toulon, plein écran (KR-25).
5. Les descentes de Chamonix et de Tycho, à comparer aux relevés d'avant ce lot.
6. Netteté du sol dans les premières secondes après le lancement.
7. L'image qui s'allège sous 30 images par seconde : quand, jusqu'où, et si elle se pose.
8. Filmer en jouant : cadence avec et sans, images manquées.

## Limites connues

- Windows : exécuté sur une machine hébergée, sans écran, avec un rendu logiciel. Un seul GPU réel essayé, une NVIDIA L4 hébergée, 36 minutes, avant les nuages en volume et le relief. Aucun poste Windows de joueur.
- La relecture part d'une copie de session. L'ajout ou le retrait d'une entité en cours de route n'est pas rejoué : elle le refuse avec un motif.
- L'exploration exhaustive couvre les suites de cinq gestes parmi neuf, avec une machine d'essai. Elle ne dit rien des suites plus longues.
- Vitesse, niveau « équilibré », dans l'application, moyennes par étape de la descente. M1 Max en 3 024 × 1 890, sa vraie fenêtre : Chamonix 30 à 38 images par seconde à 100 % de définition, 48 à 71 à 66 % ; Tycho 40 à 64 et 94 à 120. Mac mini M1 en 1 920 × 1 080, nouveaux nuages compris : Chamonix 30 à 48 à 100 %, 59 à 60 à 66 % ; Tycho 46 à 59 à 100 %, mesuré avant eux. En moyenne le plancher de trente est donc tenu partout, mais sans marge à 100 % : sur le mini, au sol et en remontant, l'image médiane prend 33,5 ms. Les pires images de ces descentes, de 75 à 118 ms, sont les captures d'écran que le parcours demande.
- Mémoire pendant les changements de scène : trop dispersée pour exclure une fuite lente.
- Mémoire au chargement en finesse haute : jusqu'à 2,2 Gio, le temps de comprimer les cartes. La scène posée garde 28 Mio côté processeur et environ 1 Gio de cartes côté GPU, plus 308 Mio de volumes et d'images de travail en 1 920 × 1 080. macOS conserve en réserve ce qui a été rendu. Le cache de J05 supprimera la compression à l'ouverture.
- Le corps libre ignore atmosphère, relief et perturbations.

## Ce qui manque pour clore J01

1. La clôture de J00, dont J01 dépend selon le plan : parcours du jeu lancé et décisions de Sam.

## Exigences ajoutées par Sam

- Recherche systématique avant chaque choix technique. [Consigne commune](../CLAUDE.md) écrite le 31 décembre 2026. Études sur [les nuages et les arbres](../../analyse-refonte-kerr/plan-rust/18-recherche-rendu.md) et [la ville à 300 km/h](../../analyse-refonte-kerr/plan-rust/19-ville.md) à éprouver sur les machines cibles.
- Villes qui éclairent les nuages par-dessous. Sam, 31 décembre 2026 : attendre d'avoir construit les vraies lumières des villes (lampadaires, routes…).
- Cache des données téléchargées, exigences C-01 à C-17 du plan 02 § M07. Prévu en J05, rien d'écrit encore hors les archives locales de tuiles.
- Enregistrer et analyser l'image en mouvement, exigences V-01 à V-18 du plan 08 § C06. Outil de développement et direct sur Mac écrits, Studio en J14. Reste du direct : Windows, les options.

## Suite proposée

1. J04 : suite du direct vidéo ([contrat C06](../../analyse-refonte-kerr/plan-rust/08-creation.md)), puis fenêtres, automatisation.
2. J00 en parallèle : confronter les menus vivants du jeu au registre.
