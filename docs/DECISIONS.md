# Décisions

Une décision par entrée, datée. Une décision remplacée reste, avec le numéro de celle qui la remplace.

## Techniques, prises le 30 décembre 2026

**D-001 · Projet neuf dans `../kerr`.** Sam a demandé de commencer. Le jeu actuel et le dossier d'analyse restent séparés.

**D-002 · Gel de référence `f38338a4e`.** C'est l'instantané du plan. Les deux révisions suivantes (`0640efa65`, `0e3b57d74`) entrent au registre comme cas de non-régression DN-1 et DN-2.

**D-003 · Fonctions mathématiques en Rust pur.** `f64::sin` et ses voisines appellent la bibliothèque du système, dont les derniers bits varient d'une plateforme à l'autre. L'état accepté utilise `libm`, version fixée. Clippy refuse les méthodes concernées. Coût en vitesse : non mesuré.

**D-004 · Temps en entiers de 1/705 600 000 s.** Les cadences d'image et audio usuelles tombent juste. Aucun cumul d'arrondi, quel que soit le découpage.

**D-005 · UTC sans certitude après juin 2027.** Le Bulletin C 72 fixe TAI − UTC à 37 s jusque-là. Au-delà, le dernier décalage est prolongé et la conversion se déclare `Extrapolee`. Cela concerne la date de départ du jeu actuel, 2067.

**D-006 · Refus sans effet par construction.** `preparer(&self)` rend un état candidat. La session publie tout l'ordre ou rien. Coût : une copie de la contribution visée par ordre discret. Une famille volumineuse partagera ses données immuables.

**D-007 · Un automate déclare sa génération d'autorité.** Retour arrière l'incrémente : toute suite préparée avant est refusée, même si elle arrive plus tard. Un ordre de TARS ou d'automatisation sans génération est refusé.

**D-008 · Changer de date avec des manœuvres en attente demande un choix.** Elles ont été calculées pour l'ancienne date. L'ordre est refusé tant que l'auteur ne dit pas de les annuler.

**D-009 · Une seule dépendance externe dans le noyau.** `libm`. `proptest` ne sert qu'aux essais.

**D-010 · Sauvegarde lisible sans son schéma.** Valeurs nommées, version par entité, empreinte du contenu. Une entité inconnue est conservée au lieu de rendre la partie illisible. Un fichier de chaque version reste dans les essais et ne se régénère jamais.

**D-011 · Un axe non renouvelé revient au neutre.** Chaque axe déclare sa durée de validité, en temps simulé pour rester rejouable. Joueur, puis équipage, puis automates.

**D-012 · Dépôt public `TheSamLePirate/kerr`.** Décision de Sam, 30 décembre 2026, qui remplace le choix privé du même jour : les essais longs profitent de GitHub Actions sans quota de minutes.

**D-013 · Licence GPL 2.0 ou ultérieure.** Sam m'a laissé le choix. L'A320 et le H145 de FlightGear sont sous GPL v2, et le jeu actuel en a porté des systèmes entiers (`src/a320/systems/nasal`). Reprendre ces systèmes sous une licence plus permissive n'est pas possible. « Ou ultérieure » garde la porte ouverte aux éléments GPL v3. Le code écrit pour Kerr reste celui de Sam, qui peut le proposer aussi sous une autre licence. Ceci est une lecture des licences, pas un avis juridique.

**D-014 · Règle d'entrée d'une ressource.** Rien n'entre au dépôt sans auteur, source, licence et recette écrits dans `contenu/ORIGINES.tsv`, contrôlé à chaque vérification. Conséquences :

| Ressource | Décision |
|---|---|
| FlightGear : A320, H145, EC130, navette, navigation, approches, Boeing | Reprise possible sous GPL, avec leurs crédits |
| Police A320, GPL v3 seule | Non reprise. Police libre de remplacement ou dessin neuf |
| Porte-avions, avions et navires sans licence consignée, salissure d'objectif | Non repris tant que l'origine manque. Remplacement prévu |
| CC BY, CC BY-SA, ODbL, domaine public | Reprise avec crédit, partage à l'identique où il est exigé |

**D-015 · wgpu 31, Metal et Direct3D 12 seulement.** Vulkan et OpenGL ne sont pas compilés : un repli non éprouvé ne doit pas pouvoir être choisi en silence. Linux sert aux essais sans écran, pas au rendu. Les limites exigées sont celles de WebGPU par défaut, sans lancer de rayons matériel.

**D-016 · Une épreuve graphique prouve aussi qu'elle voit.** Chaque épreuve est jouée saine, puis avec un défaut injecté qu'elle doit refuser. Faute d'adaptateur, la sonde rend un code à part, ni succès ni échec.

**D-017 · Pas de PC Windows.** Décision de Sam, 30 décembre 2026 : « Je n'ai pas de PC windows, on s'en passera. » Windows x64 reste une cible, compilée et essayée par la CI avec le rendu logiciel de Microsoft. Le premier relevé D3D12 matériel prévu par J03 est retiré de ses critères. Aucune performance ni compatibilité avec un pilote réel n'est annoncée sous Windows tant que personne ne l'a essayé.

**D-018 · Éphéméride DE440 extraite, de 1972 à 2149.** 4,2 Mo de coefficients entiers : Soleil, planètes, Terre et Lune. Hors de ces dates, le monde refuse. Écart au noyau complet : moins de 30 cm pour le Soleil, la Terre et la Lune.

**D-019 · La Terre tourne selon les mesures de l'IERS.** Précession IAU 2006, nutation 2000B, UT1 et pôle mesurés tous les dix jours jusqu'au 25 novembre 2026. Ensuite la dernière valeur est prolongée et la rotation se déclare `Prolongee`. Prendre UT1 égal à UTC aurait décalé le sol de 420 m au plus, avec un saut de 465 m à chaque seconde intercalaire.

**D-020 · Réponses de Sam, 30 décembre 2026.**

- **Cadence** : « 60fps, 30fps min, 120 max ». L'affichage est limité à 120 images par seconde. Le taux d'images manquées toléré reste à proposer après la première mesure.
- **Dates avant 1972** : « ok », lu comme l'accord de garder le refus motivé. Apollo demandera un modèle de temps propre s'il revient.
- **Jeu et Crew** : « en application séparés », deux applications distinctes. Page web ou application native pour Crew : à demander en J04.
- **Registre** : « ok pour ces règles », pour les seize règles par famille, y compris Crew sans le manche. Toute suppression nouvelle repasse par lui.

**D-021 · Les meilleures données pour la Terre et la Lune.** Sam, 30 décembre 2026 : « on prends des super données pour la terre et la lune ». Les cartes viennent de leurs sources publiques, avec leur recette, et non du paquet de textures de l'ancien jeu, sauf les nuages. Base toujours présente : 2 km par point pour la Terre, 1,3 km pour la Lune. Les tuiles fines s'ajoutent par-dessus.

**D-022 · Une image se calcule en unités physiques.** Luminances en cd/m², éclairements en lux, exposition comme un appareil photo. Une sortie de contrôle avant exposition permet de vérifier des flux, pas une ressemblance. Le blanc est celui d'une feuille au soleil par ciel clair. Courbe de sortie : référence SDR d'ACES 1.0, ajustée par Stephen Hill. HDR : pas encore.

**D-023 · Éclat de la Terre réglé sur l'observation.** Albédo géométrique visuel de 0,242 ([Robinson, 2025](https://arxiv.org/abs/2507.22258)), rouge et bleu d'EPIC ([Yang et al., 2018](https://www.mdpi.com/2072-4292/10/2/254)). La valeur courante de 0,434 vient, selon Robinson, d'une erreur d'angle. L'opacité des nuages est l'ajustement : la carte source ne donne qu'un blanc relatif.

**D-024 · Ce qui est interprété, pas mesuré.** La courbe qui ramène Blue Marble à des réflectances, l'exposant de la carte lunaire, la luminance des villes, l'albédo des nuages. Les ancres sont des ordres de grandeur usuels. Chaque recette le dit.

**D-025 · Un programme graphique par genre de corps.** Une scène sans planète à air n'en charge ni les tables ni les cartes. Rien de Kerr, d'un appareil ou d'un pays n'est accessible depuis cette scène : `kerr-controle frontieres` le vérifie.

**D-026 · Un vrai cache des données téléchargées.** Demande de Sam, 30 décembre 2026. Contrat dans le plan, [02 · M07](../../analyse-refonte-kerr/plan-rust/02-monde.md), exigences C-01 à C-17, livré en J05 avant tout flux de tuiles en ligne. Les tuiles fines de J03 lisent des archives locales et préparent les mêmes piles.

**D-027 · Les tuiles fines vivent hors du dépôt.** Près d'un gigaoctet. Leur origine, leur taille et leur SHA-256 sont dans `contenu/FINES.tsv`, contrôlé comme `ORIGINES.tsv`. Elles se téléchargent depuis une publication GitHub, ou se refabriquent avec `contenu/fabrique/tuiles.py`. Une archive absente n'empêche jamais d'ouvrir la scène.

**D-028 · Le Soleil se regarde derrière un filtre.** L'exposition ignore une source plus claire qu'un nuage au soleil, sauf si elle occupe plus de 0,2 % de l'image, et entièrement à partir de 1 %. Sans cela, voyager vers le Soleil finissait dans un écran blanc.

**D-029 · Une loi enregistrée ne change pas de bits.** Corriger une solution numérique ne doit pas invalider les parties déjà écrites. La nouvelle voie ne sert que là où l'ancienne ne rendait rien.

**D-030 · Vidéo : un outil pour jouer et pour développer.** Demande de Sam, 31 décembre 2026. Contrat dans le plan, [08 · C06](../../analyse-refonte-kerr/plan-rust/08-creation.md), exigences V-01 à V-18. Avancé de J14 au début de J04, pour juger chaque passe du moteur en mouvement.

**D-031 · Une séance Windows avec GPU chez Google.** Décision de Sam, 31 décembre 2026 : « ok pour le windows gpu google ». Une séance d'une heure, moins de 2 €, machine et disque détruits à la fin, `kerr-cloud` intacte. Elle donne un premier relevé Direct3D 12 matériel sans le remettre dans les critères de J03 (D-017). Une L4 n'est pas une carte de joueur : aucune configuration minimale n'en découle.

**D-032 · Étoiles toujours visibles, image avant tout.** Demande de Sam, 31 décembre 2026 : « on a pas la les etoiles, et la terre et la lune sont en basse résolution... faut améliorer grandement tout ça, et avec ça, le moteur ». Le ciel étoilé garde l'exposition d'un œil habitué au noir, la touche E rend le rendu d'un appareil photo. La lumière des corps ne change pas et reste vérifiée en lux. La qualité de la Terre et de la Lune passe avant la clôture de J03 : lot visuel décrit dans le [plan](../../analyse-refonte-kerr/plan-rust/03-rendu.md).

**D-033 · Scène de référence du moteur.** Demande de Sam, 31 décembre 2026 : nuages plus beaux avec ombres et lumière justes, tous les effets avec la meilleure technique connue, réglages et interrupteurs, « la terre AAA+ vue de l'orbite avec tous les effets », la Lune jusqu'au sol « avec les meilleures données », et « on doit valider cette scene ». Lu comme : la Terre de l'orbite, la Lune de l'espace jusqu'au sol. Deux scènes de validation, un parcours qui montre chaque effet, et l'accord de Sam avant de clore. Sources retenues : [étude des données](../../analyse-refonte-kerr/plan-rust/15-donnees-terre-lune.md).

**D-034 · Des nuages mesurés, pas dessinés.** Demande de Sam, 31 décembre 2026 : « Les nuages sont pas assez bien/beau », et pour le direct, « j'ai ça : sat-clouds-lab ». Quatre grandeurs remplacent la carte de blanc de 2002 : couverture, sommet, base et épaisseur optique.

- **Terre de référence** : une journée des satellites NOAA-20 et 21 (VIIRS, 750 m), le 2 octobre 2026. Près de l'équinoxe, les deux pôles sont éclairés, donc mesurés. Chaque lieu est vu vers 13 h 30, heure locale : ce n'est pas un instant, c'est un tour de la Terre.
- **Temps réel, plus tard** : le champ de sat-clouds-lab, un pas toutes les dix minutes, à 5,5 km et entre 61° sud et nord. Mêmes quatre grandeurs, donc même rendu. Il passera par le cache de téléchargement (D-026), jamais par une scène de J03, qui reste sans réseau.
- **Interprété** : les cumulus plus petits qu'un point de 750 m, la base là où elle n'est pas mesurée, et toute forme sous la maille de la carte, 2,4 km.

**D-035 · Le blanc de l'image est celui du Soleil hors de l'air.** Remplace le blanc au sol de D-022. Vus de l'espace, la Lune et les sommets des nuages sont neutres ; avec l'ancien réglage, ils tiraient au lilas. Un réglage propre au sol viendra avec les scènes au sol.

**D-036 · Un monde continu, de l'orbite au sol.** Demande de Sam, 31 décembre 2026 : le maximum de détail à chaque altitude, sans rupture, avec un niveau de détail virtuel pour le sol et les nuages ; puis le LiDAR de l'IGN, des États-Unis, de la Suisse et du Luxembourg, les bâtiments, les routes, l'eau et la météo ; aucun calcul fait deux fois sans raison ; 30 images par seconde au pire à la fin sur Mac mini M1, M1 Max et la L4 de Google, 60 visées, 120 au plus (Sam avait d'abord écrit 24 ; tranché le même jour : « garde 30 », rapporté par le coordinateur des sessions) ; et des preuves du niveau atteint. Principe, ordre et preuves : [plan 16](../../analyse-refonte-kerr/plan-rust/16-monde-continu.md). Les cibles des lots en cours ne baissent pas.

**D-037 · Le LiDAR national d'abord, le reste du monde en fond.** Demande de Sam, 31 décembre 2026 : « le but c'est d'arriver au lidar IGN france et autres zones couvertes (luxembourg, suisse, usa, ...) ». La Terre entière à 305 m n'est que le fond. Chaque lieu fin est une archive creuse posée par-dessus, faite depuis les réponses déjà reçues par le jeu web, puis complétée à la source. Massif du Mont-Blanc en premier, puis Toulon et Paris, le Luxembourg, la Suisse, les États-Unis.

**D-038 · Le jeu démarre au niveau « équilibré ».** Choix technique du 31 décembre 2026, confirmé par Sam le même jour. Les nuages y calculent un point sur seize par image au lieu d'un sur neuf, et les images suivantes comblent. Un quart du temps en moins en avion. Écart à l'image entière, en vol : 2,06 niveaux au lieu de 2,01 ; tête qui tourne vite : 1,82 au lieu de 1,58 ; à l'arrêt, plus rien après seize images. Le Mac mini a besoin de ce temps pour tenir 30 images par seconde. « Beau » et « maximum » restent à un cran dans les réglages, et un réglage déjà enregistré ne change pas.

- **Droits.** Relief LiDAR HD, RGE ALTI et BD ORTHO : Licence Ouverte 2.0, © IGN. Pour la BD ORTHO : [fiche du RGE](https://www.data.gouv.fr/datasets/referentiel-a-grande-echelle-rge) et [page de l'IGN sur la version à 50 cm](http://professionnels.ign.fr/bdortho-50cm), lues le 31 décembre 2026.
- **Hauteurs.** Chaque pays garde sa référence verticale : quelques décimètres d'écart d'un pays à l'autre, non corrigés, et dits dans la recette.

**D-039 · L'image se calcule à 66 % de définition.** Décision de Sam, 31 décembre 2026 : « ok 66% ». Au premier lancement seulement : un réglage enregistré ne change pas, et 100 % reste à portée de flèche. Textes et instruments gardent la définition de l'écran. Sur M1 Max en 3 024 × 1 890, la descente passe de 30-38 à 48-71 images par seconde à Chamonix, de 40-64 à 94-120 à Tycho ; sur Mac mini M1, de 30-48 à 59-60 à Chamonix. Prix : les plus petits cratères lointains, la texture des forêts et les arêtes lointaines s'adoucissent. Toute mesure dit désormais sa définition : une cadence à 66 % ne se compare pas à une cadence à 100 %.

**D-040 · Publier le massif du Mont-Blanc.** Accord de Sam, 31 décembre 2026. Relief et couleur, 0,7 Go, dérivés de l'IGN sous Licence Ouverte 2.0, dans la publication `tuiles-mont-blanc`. Les autres lieux attendent un accord propre.

**D-041 · Scène Terre et Lune validée, J03 clos avant J01 et J02.** Accord de Sam, 31 décembre 2026, en réponse à deux questions posées ensemble : valider la scène de D-033, et accepter de clore J03 alors que J01 et J02 sont encore ouverts, contre l'ordre du plan. J01 et J02 restent ouverts et dus : cet accord ne les valide pas.

**D-042 · Suites d'images en OpenEXR, pour les outils.** 31 décembre 2026, choix technique. Sans perte, lu par les logiciels d'image courants, une note et une empreinte par fichier. Paquet `exr` 1.74.3, sans code non sûr. Le jeu n'en dépend pas.

**D-043 · La vitesse de la caméra suit la hauteur, et les touches se lisent par leur place.** Demande de Sam, 31 décembre 2026 : « qsdz + fleches + souris + shif (plus vite) ». Déplacement sur ZQSD, E et A pour monter et descendre, regard aux flèches et à la souris, Maj quatre fois plus vite. Conséquence : la date passe sur T et la sauvegarde sur Cmd S. Le reste, réglage de l'allure compris, est mon choix et se change après essai.

**D-044 · Un air clair mais réel, et une image qui s'accommode comme l'œil.** Demande de Sam, 31 décembre 2026 : « Hyper realist lighting, god ray, atmosphere, shadow, AAA+ ». Choix techniques en conséquence : aérosols quinze fois plus épais que dans le modèle de référence, à 0,08 d'épaisseur optique ; exposition locale à 80 % au premier lancement. Les deux changent l'aspect de toute vue près du sol. Confirmé par Sam après essai de `kerr-essai-3`, le 31 décembre au soir : les rayons lui plaisent, sans correction demandée.

**D-045 · Couleurs du Mont-Blanc et de Toulon : l'IGN en France, l'ESA ailleurs.** Accord de Sam, 31 décembre 2026, donné à la coordination et relu dans ses mots : « 1 : oui, 2 : oui », puis « oui » pour le poids. Il accepte le téléchargement des images Sentinel-2 du 26 septembre 2023, 3,93 Go pour les deux lieux, et la publication des nouvelles couleurs de ces deux lieux une fois refaites et vérifiées. Sans swisstopo ni photo large de l'IGN hors de France, dont l'origine n'est pas connue. L'archive du Mont-Blanc en ligne reste en place jusqu'à son remplacement, crédits corrigés. Complète D-040 ; tout autre lieu attend encore un accord propre.

**D-046 · Publier le relief de Toulon avec sa couleur.** Accord de Sam, 1er janvier 2027, donné à la coordination et relu dans ses mots : « oui, publie », en réponse à la question sur ce relief. 282 337 568 octets, `7e89f2b3…4d966`, la version sans fausses collines en mer ; `toulon-relief-1` ne doit pas servir. IGN, LiDAR HD et RGE ALTI, Licence Ouverte 2.0, et fond Copernicus WorldDEM-90. Les deux fichiers partent ensemble, une fois la couleur refaite et vérifiée. Complète D-040 et D-045.

**D-047 · Échap ouvre l'accueil.** Choix technique du 1er janvier 2027, confirmé par Sam le même jour après essai de `kerr-essai-7` : « Ecran d'acceuil ok / clic souris ok ». Échap ferme d'abord ce qui est ouvert : souris prise, réglages, aide. Ensuite il ouvre l'accueil, et le referme. Il ne quitte donc plus le plein écran : F11 et une ligne de l'accueil le font. Lancé sans rien demander, le jeu s'ouvre sur cet accueil. Un départ choisi garde les réglages d'image du joueur. Le monde continue derrière.

**D-048 · L'image s'allège seulement sous 30 images par seconde.** Décision de Sam, 1er janvier 2027 : « baisser que si on descends en dessous de 30FPS ». Au-dessus de 30, la définition du joueur ne bouge jamais, même sous les 60 visées. Au-dessous, elle baisse jusqu'à tenir 30, 50 % au moins, puis revient d'elle-même. Un message le dit chaque fois. Le réglage se coupe : « L'alléger sous 30 images par seconde ». Éteint pendant les tests, pour que leurs mesures se comparent.

**D-049 · Du code non vérifié par Rust dans un seul module, pour la vidéo.** Accord de Sam, 1er janvier 2027 : « 2 : oui ». Filmer pendant le jeu demande l'encodeur du système. `unsafe` reste interdit partout ailleurs. Le module ne sert qu'à la vidéo et se relit à part.

**D-050 · Relief à 30 m autour de Toulon et du Mont-Blanc.** Accord de Sam, 1er janvier 2027 : « 3 : oui ». Copernicus à 30 m, du même éditeur que le fond à 305 m. La session Terre annonce d'abord à Sam le poids à télécharger.

**D-051 · Publier les deux reliefs à 30 m, en version fine.** Accord de Sam, 1er janvier 2027, donné à la session Terre et relu dans ses mots : « Ok », à la question sur la version complète. 728 Mo pour le Mont-Blanc, 389 Mo pour Toulon. Ils remplacent ceux de D-040 et D-046.

**D-052 · La Terre entière à 305 m, puis des couleurs sans saut.** Accord de Sam, 1er janvier 2027, donné à la coordination et relu dans ses mots : « 1 :oui / 2 :oui ». La Terre à 305 m (431 Mo au lieu de 120) se publie après une mesure de vitesse, de mémoire et de chargement sur M1 Max. Les couleurs du Mont-Blanc et de Toulon se refont ensuite contre elle, pour ôter le saut de teinte vers 270 km, et se republient. Suspendu le même jour : l'archive à 305 m abîme les lacs étroits et doit être refaite. La correction du saut s'essaie d'abord dans le moteur, ce qui éviterait de republier les couleurs.

**D-053 · Français et anglais, dans un seul catalogue vérifié à la compilation.** Choix technique du 1er janvier 2027. Les deux langues de l'ancien jeu, comme le demande le plan (X02). Chaque texte s'écrit dans les deux langues au même endroit, `crates/langue/src/textes.rs`. Une traduction absente, ou qui n'attend pas les mêmes valeurs, empêche la construction. L'ancien jeu prenait l'anglais comme clé d'un dictionnaire : un oubli s'y voyait à l'écran. Project Fluent et ICU4X répondent à beaucoup de langues et à des fichiers chargés au lancement ; ni l'un ni l'autre n'est nécessaire pour deux.

- **Au premier lancement**, la première langue du système que le jeu parle ; aucune, l'anglais. Ensuite, le choix du joueur, à l'accueil, gardé avec ses autres préférences.
- **Un message, une langue.** Ce qui rate se dit par un fait simple, avec sa cause quand la personne y peut quelque chose. Le détail technique va à la console : il était souvent en anglais au milieu du français.
- **Les fichiers ne changent pas de langue** : réglages, vues notées, relevés et légendes se relisent partout.

**D-054 · Des sons calculés, pas enregistrés, sur `cpal`.** Choix technique du 1er janvier 2027. Le vent suit la pression de l'air, ½ρv², comme dans l'ancien jeu : aucun fichier, aucun droit à vérifier, aucune boucle qui revient. `cpal` 0.18.2 (Apache-2.0) ouvre CoreAudio et WASAPI et suit la sortie par défaut. Kira, plus complet, sert surtout à mélanger des enregistrements : à revoir quand il y en aura, pour les voix et les moteurs.

- **Dans le vide, rien ne s'entend**, sauf l'interface. Le profil de jeu de l'ancien jeu, qui laissait entendre le vaisseau de loin, viendra avec les appareils.
- **Un test se tait**, sauf demande `son=…` : il tourne aussi la nuit.
- **Fenêtre derrière une autre : silence.** Volume à 60 % au premier lancement.

**D-055 · TARS comprend par règles, sur la machine.** Choix technique du 1er janvier 2027, pour l'unité « TARS local » de J04. Une grammaire française et anglaise, 62 lieux, trois corps, les départs du jeu. Aucun réseau, aucune clé, aucun modèle à charger : réponse immédiate, et la même phrase donne toujours les mêmes ordres. Un modèle de langue local prendrait plusieurs centaines de Mo et peut inventer un ordre ; à revoir avec le TARS complet de J13, derrière la même porte `comprendre → ordres`.

- **Tout ou rien.** Chaque mot doit avoir servi. Sinon TARS cite le mot qui l'arrête et ne fait rien.
- **Mêmes commandes et mêmes refus que le joueur.** Un ordre attend l'arrivée du précédent. Un refus en chemin défait toute la phrase.
- **La main d'abord.** Une touche, un clic ou la molette arrête la suite. « Annule » ramène la partie d'avant la dernière phrase ; une photo ou un film restent.
- **Les heures sont en temps universel**, comme le reste de l'écran, et annoncées ainsi.

## Ouvertes, à trancher par Sam

| Sujet | Ce que j'ai supposé en attendant | Bloque |
|---|---|---|
| Crew : page web ou application native ? | Les deux possibles | Hôtes de J04 |
| Taux d'images manquées toléré | À proposer après la première mesure | J03 |
| Lignes particulières du registre et jalons | Lecture du plan | Clôture de J00 |
