# Journal

Une entrée par lot, la plus récente en haut. Heures de Paris. Une entrée passée ne se réécrit pas : une correction s'ajoute.

## 2027-01-01 · J04 · L'ombre des montagnes dans l'air vient peu à peu

- **KR-37, corrigé.** En descendant vers le mont Blanc, toutes les ombres s'assombrissaient d'un coup, jusqu'à 15 %.
- **Première idée fausse.** Je l'avais mis sur le compte d'ombres au sol qui s'affinent. Mesuré par carrés d'une image à la suivante, le sol éclairé ne changeait pas et le voile bleu baissait partout : c'était l'air.
- **Cause.** L'ombre des montagnes dans l'air ne se calculait que sous 60 km, tenue pour invisible plus haut. Elle y pèse encore un septième de la lumière des ombres.
- **Corrigé** (`ombrage.rs`) : elle vient en fondu de 200 à 60 km, et la carte commence à la calculer à 300 km, pour être prête avant de se voir.
- **Preuve.** Descente rejouée de 130 à 50 km : 6,6 % au pire au lieu de 15,1. Essai `l_ombre_des_montagnes_dans_l_air_vient_peu_a_peu`, de 250 à 40 km : plus fort pas 0,0005 de la lumière, 0,0104 avec le défaut remis.
- **Coût**, caméra en vol, M1 Max au calme, 1 920 × 1 080 à 66 %, nuages compris, quatre films sans et quatre avec, alternés : 6,19 ms au lieu de 6,08 à 250 km, 7,21 au lieu de 6,88 à 120 km, 8,33 au lieu de 8,21 à 50 km. Non mesuré sur kerr-mini.

## 2027-01-01 · J04 · Un lieu prend sa teinte peu à peu

- **KR-33.** Vers 270 km d'altitude, la photo d'un lieu remplaçait d'un coup celle de la Terre entière. Ni la même neige, ni la même teinte : 79 % de lumière au pire au Mont-Blanc, 41 % à Toulon.
- **Corrigé dans le moteur** (`teinte_de_la_terre`, `tuiles.wgsl`), sans refaire aucune image. Là où la photo du lieu commence, le programme lit aussi la même place dans la Terre entière, à la même largeur, et garde sa teinte. Il la relâche sur trois doublements de finesse. Le détail du lieu reste entier, et la règle vaut pour tout lieu à venir.
- **Preuve.** Descente rejouée de 350 à 50 km, sans nuages, avec la Terre à 305 m : au passage, 5,3 % au pire au Mont-Blanc au lieu de 79,8 ; à Toulon aucun saut de lumière au lieu de 39,5 %. Un seul saut reste plus bas au-dessus de 7 % : 15 %, les ombres au nord du mont Blanc, déjà là (KR-37, traité plus haut).
- **Avec la Terre à 611 m, celle du jeu aujourd'hui**, le même passage de 350 à 180 km : 4,9 % au pire au Mont-Blanc, 4,4 % à Toulon. La correction n'attend donc pas la nouvelle Terre. La coupure de Camargue s'adoucit, sans disparaître.
- **Essai** `un_lieu_prend_sa_teinte_peu_a_peu` : un lieu vert sur une Terre rouge, 220 altitudes. Plus fort pas 0,018 ; 0,855 avec le défaut remis.
- **Trouvé par cet essai.** Ma première version limitait l'écart entre les deux photos à dix, et laissait une petite marche à l'entrée. Limite portée à trente.
- **Deux témoins demandés par Kerr Rust.** Quand le lieu et la Terre ont la même teinte, rien ne bouge : 0,0001 au plus. Les glaciers d'Aletsch restent blancs, regardés sans puis avec à 180, 90, 45 et 20 km.
- **Coût**, M1 Max au calme, 1 920 × 1 080 à 66 %, nuages compris, quatre films de 90 images sans et quatre avec, alternés. Milieu des médianes : 7,05 ms au lieu de 6,96 à 270 km, 6,90 au lieu de 6,87 à 120 km, 6,08 au lieu de 6,00 à 60 km. Deux films isolés, un de chaque côté, ont pris 3 à 4 ms de plus sans cause trouvée.
- **Limites.** La teinte de la Terre descend plus bas qu'avant : ses défauts aussi, d'où la reprise de l'eau des lacs. Coût non mesuré sur kerr-mini.
- **Un seul premier niveau pour toute la carte** (`lieux`, `tuiles.rs`). Le Mont-Blanc et Toulon commencent tous deux à 7, c'est donc juste aujourd'hui. Un lieu qui commencerait à 8 garderait son saut de teinte.

## 2027-01-01 · J04 · L'éclat du Soleil sans disque gris (KR-39)

- **Trouvé** en essayant TARS, « Nice à 20 km, puis regarde le Soleil » : un disque gris à bord net de douze degrés autour du Soleil.
- **Cause.** L'exposition locale range les points de l'image par clarté avant le ciel et avant l'éclat de l'optique, pour que les étoiles ne la fassent pas trembler. Elle corrigeait ensuite l'image avec cet éclat : là où il passait par des clartés que personne n'occupe, rien ne s'ouvrait, puis tout s'ouvrait d'un coup.
- **Correction.** La clarté du point seul décide, et l'ouverture porte sur le paysage, pas sur l'éblouissement. Première version essayée et écartée : tout ouvrir ensemble faisait du Soleil une boule blanche deux fois trop large.
- **Preuve.** Clarté moyenne par anneaux autour du Soleil, à 12, 20 et 30 km, deux grossissements : remontée de 51 niveaux avant, 0,2 après. Les 56 essais d'images restent verts. Dans la fenêtre, avant et après : le Soleil à 20 km, puis le soir à Toulon, dont les rayons ne changent pas.
- **Coût.** Quelques opérations par point, aucune lecture de plus. Durée non mesurée.
- **Reste.** Un Soleil de moins de deux points de rayon se dessine avec les étoiles et ne compte pas dans l'exposition : invisible à la taille du jeu près de la Terre, à revoir pour les planètes lointaines.

## 2027-01-01 · J04 · TARS comprend une phrase et agit, sans réseau

- **Contribution.** J04, TARS local (S04, première unité). Touche Entrée, une phrase, Entrée : « va au-dessus de Nice à 15 h, puis descends à 3 000 m », « Toulon, evening rays, then hide the clouds ». Il voyage, règle la date et l'heure, le temps, la hauteur, les effets, le son, la langue ; il filme, photographie, sauvegarde, note une vue ; il dit où l'on est, à quelle hauteur et à quelle vitesse. « Aide » donne des exemples, « annule » ramène avant la phrase, la flèche du haut rend la précédente.
- **Construction** (D-055). `crates/tars` lit la phrase et rend des ordres, sans rien toucher. `hotes/kerr/src/ordres.rs` les donne un par un, chacun après l'arrivée du précédent, par les commandes du joueur. Une nouvelle commande, `hauteur`, vaut aussi pour les parcours.
- **Preuve.** Soixante-dix phrases des deux langues et leurs ordres exacts. Quinze phrases à moitié comprises, refusées avec le bon mot cité. Chaque lieu et chaque départ, dans les deux langues. Des phrases au hasard, sans arrêt du programme.
- **Trouvé dans la fenêtre, corrigé.** KR-38 : la descente s'arrêtait à 110 km. En changeant de hauteur, la caméra oubliait le sol qu'elle survolait et prenait le plancher de cent kilomètres d'un sol inconnu. Elle le garde maintenant, et reprend sa visée une fois arrivée si le relief n'était pas encore connu. Le mot cité était aussi le premier de la phrase au lieu de celui qui gêne.
- **Dans la fenêtre**, muet, en français puis en anglais : 3 012 m au-dessus de Nice à 15 h ; retour à 14 623 km ; « sous-marin » cité ; 29 février 2026 refusé, pause défaite ; départ de Toulon ouvert, nuages cachés ensuite.
- **Limites.** Pas de voix, pas de conversation, pas de pilotage d'appareil : J13. Les lieux hors de la liste se donnent par leurs coordonnées. L'anglais attend une relecture.

## 2027-01-01 · J04 · Un cadran de vol, et les choix du joueur dans un seul fichier

- **Contribution.** J04, instruments de base (X04) pour la caméra libre, sous 200 km : une boussole qui défile en haut, le cap exact, la vitesse par rapport au sol, la montée ou la descente, la latitude et la longitude des cartes. Touche U pour le montrer ou le cacher ; le choix est gardé.
- **Construction.** `crates/jeu/src/vol.rs` mesure une fois par image où l'on est et comment on va. Le cadran et le son lisent cette même mesure : le vent ne peut plus dire autre chose que la vitesse affichée. Droit vers le sol, le cap devient celui du haut de l'image, sans saut. Un changement de scène n'est pas un mouvement.
- **Préférences.** Langue, volume et cadran vont dans `preferences.txt`, à part des réglages d'image qui, eux, dépendent de la machine. Une valeur abîmée garde celle d'avant ; une ligne d'une version plus récente est conservée.
- **Preuve.** Cinq regards connus d'avance, de −89 à 89° : cap et assiette à 0,3° près. Cent mètres au nord, dix vers le haut : lus à 1 % près. La rotation de la Terre ne compte pas. Textes vérifiés dans les deux langues, O et W compris.
- **Dans la fenêtre**, à Toulon le 21 juin au soir : le Soleil se couche vers 300°, là où la boussole le place.
- **Limites.** Unités métriques seulement. Pas d'horizon artificiel ni d'instruments d'appareil : ils viennent avec les appareils. À la touche Z, près des nuages, la caméra dépasse 13 000 km/h : c'est l'allure choisie par D-043, maintenant visible.

## 2027-01-01 · J04 · Les films ont du son

- **Contribution.** C06, le direct : une piste sonore, AAC à deux voix, 48 kHz et 192 kbit/s, à côté de l'image.
- **Construction.** Le fil du film refait le son lui-même, à partir de ce que l'oreille avait autour d'elle à chaque image. Il ne dépend donc ni de la carte son, ni du volume du jeu : un film tourné en muet a son vent. Les sons d'interface n'y sont pas, comme les textes. Une image peut manquer, un échantillon non : ce que l'encodeur refuse attend et se redonne.
- **Code non vérifié.** Quatre blocs de plus dans `crates/film`, chacun expliqué (D-049).
- **Preuve.** Deux pistes de même durée, aucun échantillon perdu. Bande de 240 images de durées inégales : le bon nombre d'échantillons, du vent dans l'air, moins d'un millionième dans le vide.
- **Dans la fenêtre**, haut-parleurs muets, plongée de l'orbite au sol de Toulon : 1 451 images, aucune manquée, 24,385 s d'image et 24,384 s de son. Silence au-dessus de l'air, montée dans les nuages, brise une fois posé. Un film coupé net garde son image et son son jusqu'au dernier morceau.
- **Limites.** Windows : ni image ni son. Pas encore de son dans les films refaits image par image par `kerr-capture`.

## 2027-01-01 · J04 · Les premiers sons : l'air, le vide, l'interface

- **Contribution.** J04, audio de base (X04). Le vent monte avec la vitesse et la densité de l'air, devient plus aigu, respire par rafales. Près du sol, sans bouger, il reste une brise. Au-dessus de l'atmosphère et sur la Lune, rien. Petits sons à l'accueil, dans les réglages et quand quelque chose échoue. Volume à l'accueil : 60, 100, coupé, 30 %.
- **Construction** (D-054). `crates/son` calcule des échantillons, sans horloge ni carte son. `hotes/kerr/src/son.rs` tient la carte sur un fil à part, et la rouvre si elle disparaît. Le fil du jeu pose cinq nombres, sans verrou ; le rappel de la carte ne demande ni mémoire ni attente.
- **Trouvé dans le spectre, corrigé.** Huit essais étaient verts, mais l'image du spectre montrait un creux de 15 dB vers 700 Hz : deux couches tirées du même bruit s'annulaient là où elles se croisaient. Chaque couche a maintenant le sien, et un neuvième essai cherche ce creux à trois vitesses. Sous 45 Hz, l'énergie inaudible est retirée.
- **Preuve**, sur les échantillons, sans rien faire entendre. Silence exact dans le vide et à volume nul. Plus fort et plus aigu de 0 à 340 m/s, trente décibels d'écart. Aucun claquement quand tout change d'un coup. Jamais plus de 0,89, états aberrants et quatre fréquences de carte compris. Les deux oreilles diffèrent. Une, deux, six ou huit voix. Dans la partie : rien en orbite ni sur la Lune, presque tout l'air à Toulon, et la rotation de la Terre ne souffle pas.
- **Dans la fenêtre**, volume zéro : carte ouverte à 48 000 Hz, deux scènes, fermeture propre. Coût : moins de 0,4 % d'un cœur de M1 Max.
- **Limites.** Écouté par personne encore : le caractère du vent est à juger à l'oreille. Pas de mer, de ville, de tonnerre ni de moteur. Pas dans le film. Un casque branché en cours de jeu : suivi promis par `cpal`, non essayé. Non mesuré sur kerr-mini ni sur un vrai Windows.

## 2027-01-01 · J04 · Le jeu parle français et anglais

- **Contribution.** J04, langues (X02). Accueil, aide, réglages, tableau, messages, film, mesures, titres des scènes, des corps et des départs. La langue se change à l'accueil, d'un appui, sans rien relancer.
- **Construction** (D-053). `crates/langue`, sans dépendance : 180 textes environ, pluriels, nombres, dates et articles des deux langues. Un titre de scène s'écrit « Toulon » ou `{ fr = "Terre", en = "Earth" }`.
- **Clavier.** L'aide dit les lettres du clavier de la personne. Le système ne les donne pas d'avance : elle suppose ZQSD en français et WASD en anglais, et la première touche appuyée la corrige. Trois dispositions connues : française, américaine, allemande.
- **Preuve.** Aucun texte identique dans les deux langues hors d'une liste de neuf ; aucun accent ni espace français dans l'anglais ; un même français a un même anglais. Chaque signe existe dans les deux polices. Chaque ligne tient dans son panneau, mesurée avec la vraie police, toutes valeurs essayées. Aucun texte affiché n'est écrit hors du catalogue. Chaque titre de contenu porte ses deux langues, et une langue oubliée ne reprend pas celle de la scène de base.
- **Dans la fenêtre**, lancé en anglais, puis basculé en français à l'accueil : six écrans regardés.
- **Trouvé et corrigé.** KR-35 : le message de fin des dates citait la touche D, devenue T. KR-36 : le rappel des touches s'écrivait sur la dernière ligne des réglages. Un message passait aussi par-dessus ce panneau : il se place maintenant à côté.
- **Limites.** Les étapes des tests restent dans la langue où elles sont écrites, et la console en français. Unités métriques seulement. Traduction écrite par moi, pas encore relue par une personne dont c'est la langue. Sous Windows, langue du système non vérifiée sur une vraie machine.

## 2027-01-01 · J04 · Les deux reliefs à 30 m, en ligne

- **Accord de Sam** (D-051), pour la version fine. Publication `reliefs-30`, qui remplace les reliefs de `tuiles-mont-blanc` et `tuiles-toulon`. La construction est racontée dans l'entrée suivante.
- **Contrôlé avant.** Empreintes recalculées, sources par niveau relues : IGN, Copernicus à 30 m et la Terre à 305 m, rien d'autre. Mention du GLO-30 recopiée en entier dans `FINES.tsv` et dans la publication.
- **Descentes jouées dans l'application**, de l'orbite au sol et retour, aux deux lieux, 1 920 × 1 080 sur M1 Max : aucun trou, aucun bord droit dans les images regardées. Mont-Blanc : 112 à 120 images par seconde selon l'étape.
- **Coût à Toulon**, qui manquait : en tournant au sol, 9,5 et 10,0 ms de GPU avec le nouveau relief, 9,4 et 9,1 avec l'ancien. Mac chaud et compilation en parallèle sur une partie des passages : l'ordre de grandeur vaut, environ 0,5 ms, pas la décimale.
- **Ouverts, inscrits.** KR-32, la coupure droite en Camargue, et KR-33, le saut de teinte vers 270 km. Déjà en ligne avant ces reliefs. Sam a accordé les deux corrections (D-052).
- **Pourquoi la Terre à 305 m n'était pas en jeu.** Fabriquée le 31 décembre et déposée « à contrôler », elle n'a jamais été contrôlée ni inscrite. Aucune raison écrite : un oubli, pas un refus. Le contrôle fait depuis par la session Terre trouve un défaut : l'eau des lacs de moins de 12 km de large. L'ouest du Léman y est une tache brune, l'étang de Berre a des bords carrés. Elle n'entre donc pas en jeu : recette à corriger, archive à refaire, puis mesure à froid.
- **Limites.** Non mesuré sur kerr-mini.

## 2027-01-01 · J04 · Le relief à 30 m autour du Mont-Blanc et de Toulon

- **Demande.** Accord de Sam, D-050 : le relief à 30 m au lieu de 305 m, jusqu'à 100 km autour des deux lieux. Archives construites, pas publiées : leur mise en ligne attend son accord.
- **Pourquoi.** Hors des relevés fins, les montagnes étaient des dunes. Écart de l'ancien fond avec le relevé fin, là où les deux existent : 66 m en moyenne quadratique et 556 m au pire au Mont-Blanc, 11 m et 128 m à Toulon.
- **Source** (`copernicus.py`) : Copernicus GLO-30, version libre, 18 dalles, 635 Mo. Licence lue : usage, modification et diffusion libres, avec sa mention, recopiée en tête du programme. GLO-30-R et la version à 10 m ne se diffusent pas et ne servent pas.
- **Règle** (`lieu.py`) : niveaux 7 à 10 dans l'anneau, soit 19 m par point au plus fin. Les relevés de l'IGN ne servent que dans le lieu, et le raccord se fait contre le nouveau sol. Au bord de l'anneau, le relief rejoint la Terre à 305 m sur 15 km.

| Archive | Avant | À 19 m par point | À 38 m par point |
|---|---|---|---|
| Mont-Blanc | 435 926 626 octets | 728 221 218 | 522 873 487 |
| Toulon | 282 337 568 octets | 389 324 334 | pas construite |

- **Marches entre tuiles de niveaux différents**, sur leurs bords libres : au Mont-Blanc 0,02 m en médiane, et 0,5 m pour le pire bord ; à Toulon 0,2 m pour le pire bord. Pire point isolé : 33 m et 26 m.
- **Vues regardées**, avant et après : Aravis, Valais, Aoste, Sainte-Baume, Maures, Calanques, mer au large, rade. Les crêtes et les falaises apparaissent, rien ne marque le bord des relevés fins, la mer reste plate. À 2 500 m de haut, 38 m et 19 m par point se distinguent à peine.
- **Coût**, Mont-Blanc, M1 Max frais, 1 920 × 1 080 à 66 %, nuages compris, 90 images par essai, deux essais par archive dans l'ordre ancien, 19 m, 38 m, 38 m, 19 m, ancien. Moyenne des deux médianes :

| Parcours | Ancien | 19 m | 38 m |
|---|---|---|---|
| Au sol, immobile | 7,9 ms | 8,0 | 8,0 |
| Au sol, tour rapide | 11,4 ms | 11,9 | 12,0 |
| À 3 500 m, immobile | 8,3 ms | 8,4 | 8,4 |
| À 3 500 m, tour rapide | 9,6 ms | 10,7 | 10,5 |

- **Lu ainsi.** Le coût est net en tournant vite en vol, environ 1,1 ms. Deux essais de la même archive y diffèrent de 0,3 à 0,6 ms : 19 et 38 m ne se départagent pas. Dans ce tour, 364 parcelles par image au lieu de 335, soit 67 000 triangles de plus, et 368 horizons calculés sur tout le tour au lieu de 231. Au sol : 361 au lieu de 350, et 492 au lieu de 382.
- **Descentes rejouées**, de plus de 270 km à environ 50 km, sans nuages, ancien et nouveau relief. Mont-Blanc : 31 puis 35 sauts de lumière signalés, les deux plus forts inchangés, 79 et 15 %, les suivants de 5,9 puis 6,6 % au plus. Toulon : un seul, 41 % les deux fois. Le nouveau relief n'en crée pas de fort.
- **Trouvé là, déjà en ligne, sans lien avec le relief.** Mes contrôles de la couleur commençaient à 19 s du parcours et ne voyaient pas l'instant d'avant, à 270 km d'altitude.
  - **Coupure droite en Camargue**, visible de l'orbite. La couleur du lieu se fond vers la Terre à 305 m, et le jeu publié montre celle à 611 m. Essayé avec la Terre à 305 m de `terre.py`, 431 Mo, jamais publiée : la coupure disparaît.
  - **Saut de teinte quand le lieu remplace la Terre entière**, 79 % au Mont-Blanc et 41 % à Toulon. La Terre à 305 m ne le réduit pas : 80 et 39,5 %. Les deux photos n'ont ni la même neige ni la même teinte. Pas corrigé.
  - **15 % sur le versant nord du mont Blanc**, à 65 km : d'après les images, les ombres qui s'affinent d'un coup. Pas corrigé.
- **Limites.** Non mesuré sur kerr-mini, plus lent : à faire dès que la machine est rendue. Coût non mesuré à Toulon. La source rabote les sommets très raides : 4 231 m au Cervin au lieu de 4 478. Elle compte les arbres et les toits dans le sol. La photo autour reste à 10 m par point : de près, elle est floue sur un relief plus net.

## 2027-01-01 · J04 · Filmer pendant qu'on joue, sur Mac

- **Contribution.** C06, le direct (V-01, V-02, V-09, V-10, V-12, V-13, V-17, V-18). La touche Y commence et finit un film du monde seul, sans les textes : HEVC, 1 080 points de haut au plus, 60 images par seconde au plus, dans `films/`. Un témoin et la durée restent à l'écran, pas dans le film.
- **Construction.** `crates/rendu/src/film.rs` réduit l'image montrée et la dépose dans un de quatre tampons qui tournent. Un fil la donne à l'encodeur du Mac, par `crates/film`. Le fil du jeu ne copie rien et n'attend personne. Tampons tous pris, ou encodeur en retard : l'image manque au film, et la fin le dit.
- **Code non vérifié (D-049).** Dans `crates/film` seulement, chaque bloc expliqué. Le contrôle des frontières refuse maintenant tout autre paquet qui quitterait la règle du projet.
- **Choix.** Une copie en mémoire plutôt qu'un lien direct entre la texture et l'encodeur : bien moins de code non vérifié. MP4 écrit par morceaux de deux secondes.
- **Preuve.** Cent vingt images de durées inégales relues dans le fichier, aucune perdue, à un dixième de milliseconde près. L'image déposée est celle de l'écran au point près, et la cinquième est refusée quand quatre attendent. Mire de huit couleurs et dégradé relus par ffmpeg : un niveau d'écart au plus sur 255. Programme tué net après sept secondes : six restent lisibles. Coût de l'encodeur sur son fil : 0,55 ms par image en 1 920 × 1 080.
- **Dans la fenêtre.** Vol filmé au-dessus de Toulon : 193 images, 2 manquées, film et légende écrits.
- **Coût, Mac froid.** En 1 920 × 1 080, quatre passages par vue dans l'ordre sans, avec, avec, sans. À Chamonix, 97,7 images par seconde sans film et 97,1 avec. Au-dessus des nuages de Toulon, 97,8 et 96,3. Soit 0,1 ms par image. La prise seule, mesurée à part sur une image de 3 600 × 2 038 : 0,34 ms de GPU, dont 0,11 pour la copie que Metal impose. V-01 en accorde 0,5.
- **En plein écran, 3 600 × 2 038.** Une première mesure donnait 49 puis 42 images par seconde. La cause est une marche, pas un poids : l'écran se renouvelle à 120 Hz, l'image tenait tout juste en deux pas (16,5 ms de GPU pour 16,7), et le film la pousse à trois. Sur deux autres vues, deux passages sans film diffèrent entre eux autant que du passage filmé. Une image qui n'a plus de marge peut donc perdre une marche en filmant.
- **Trouvé là, corrigé.** Le premier film d'une séance perdait cinq images : l'encodeur met 129 ms à s'ouvrir la première fois, 13 ensuite. Le film commence maintenant quand il est ouvert. Revérifié dans la fenêtre : premier film, 281 images, aucune manquée. Arrêté avant la première image, il ne laisse pas de fichier vide.
- **Place (V-14).** Annoncée en commençant, en minutes ou en heures. Moins de 2 Go libres : le film ne commence pas. Moins de 1 Go : il se termine proprement et le dit. Le disque plein n'a pas été provoqué pour de vrai ; seule la règle est essayée.
- **Limites.** Pas encore sous Windows, où la touche dit que ce n'est pas possible. Pas de son. Non mesuré sur kerr-mini.

## 2027-01-01 · J04 · L'image s'allège sous trente images par seconde

- **Demande de Sam (D-048).** Baisser la définition seulement quand le jeu passe sous 30 images par seconde.
- **Comment.** Toutes les 0,7 s, la cadence vraie et le travail du GPU se lisent ensemble. Sous 29 par seconde, et si le GPU en est la cause, la définition tombe d'un coup à celle qui tient 27 ms. Elle remonte quand le calcul permet 24,5 ms pendant deux secondes ; l'écart entre les deux évite les allers-retours, et un retour raté double l'attente. Un processeur débordé ne coûte pas de finesse.
- **Preuve.** Quatre essais sur une machine simulée : rien ne bouge au-dessus de 30 ; l'image cède juste ce qu'il faut et revient exactement ; quarante charges constantes, aucun battement en deux minutes ; ni le processeur ni un changement du joueur ne la trompent.
- **Dans la fenêtre**, M1 Max, 3 600 × 2 038, niveau « beau » à 100 %, sous les nuages de Toulon : 22 images par seconde sans le réglage, 39 avec. L'image descend à 69 puis 66 %, le message paraît, et 100 % revient après le passage.
- **Limites.** Au niveau « maximum », une image prend 0,55 s : même à 50 %, la cadence reste sous 10. Chaque changement refait les images de travail, et les nuages repartent d'un grain neuf pendant quelques images. Une photo prise pendant ce temps garde la définition allégée. Non mesuré sur kerr-mini, où ce réglage compte le plus.

## 2027-01-01 · J04 · Un accueil

- **Contribution.** J04, titre et départs, première version (X01 et X02 du plan). Lancé seul, le jeu s'ouvre sur un accueil posé devant le monde vivant. Commencer ici ou reprendre, choisir un départ parmi onze, sauvegarder, rouvrir, régler l'image, lire les touches, plein écran, quitter. Clavier ou souris. Échap y ramène de partout (D-047).
- **Départs.** Les fichiers à double-cliquer des dossiers d'essai deviennent des lignes de l'accueil. Quatre vues notées dans `contenu/departs`, puis les scènes. Elles n'imposent plus leurs réglages d'image.
- **Construction.** Le modèle est dans `crates/jeu/src/accueil.rs`, sans fenêtre ni fichier : il rend un choix, l'application l'exécute. Les parcours de test le conduisent par `accueil`, `accueil descendre`, `accueil valider`.
- **Preuve.** Toutes les places possibles explorées, pour les huit états de départ : chaque choix s'atteint, rien ne se propose qui ne puisse se faire, Échap ramène au monde en deux fois au plus, et la première ligne ne change jamais rien. Chaque ligne se touche là où elle se dessine, en trois tailles de fenêtre. Chaque départ s'ouvre. Joué dans la fenêtre, avec le bandeau.
- **KR-31, trouvé en route, corrigé.** Dans une petite fenêtre, l'aide et les réglages sortaient de l'écran.
- **Limites.** Conduit au clavier dans la fenêtre par un parcours ; clic et survol prouvés par le calcul, pas encore essayés à la main. En français seulement. Une partie non sauvegardée se quitte sans question, comme avant.

## 2027-01-01 · J04 · Moins de rayons dans les nuages unis : éprouvé, écarté

- **L'idée.** Là où un nuage est uni, ne calculer qu'un carré de rayons sur deux, en alternance, et garder l'image d'avant pour l'autre. Même vue et même machine que l'entrée « Où part le temps ».
- **Gain au mieux**, un carré sur deux partout, trous compris : carrés de 4 × 4 rayons, 16,3 ms au lieu de 18,5 ; de 8 × 8, 13,8 au lieu de 18,2. Les rayons voisins travaillent par paquets : un petit carré sauté n'en libère pas un entier.
- **Ce qui s'y prête.** Au niveau « équilibré », un rayon couvre un point sur seize. Dans le ciel de cette vue, 65 % des petits carrés varient de huit niveaux au plus sur 255, et 37 % des grands.
- **Conclusion.** Gain attendu, par calcul : 1,3 ms avec les petits, 1,6 à 2,5 ms avec les grands selon ce qu'on appelle uni. Pas assez pour tenir 16,7 ms, et un nuage mettrait deux fois plus d'images à se préciser. Rien n'est changé dans le jeu.
- **Reste.** La définition qui s'ajuste seule, si Sam la veut : 13,1 ms à 50 % au lieu de 18,3 à 66 %.

## 2027-01-01 · J04 · Toulon en ligne, relief et couleur

- **Publié**, accords D-045 et D-046 : `tuiles-toulon`. Couleur, 1 005 368 350 octets, `f7f4ad97…6aaaf`. Relief, 282 337 568 octets, `7e89f2b3…4d966`.
- **Contrôlé avant.** Empreintes recalculées. Sources par niveau relues : IGN, Sentinel-2 et le fond à 305 m, rien d'autre. Vues comparées avec la version d'avant : plus de liseré turquoise le long de la côte, ni de carré gris en mer.
- **Joué dans l'application**, de l'orbite au sol et retour, 1 920 × 1 080 à 66 %, M1 Max : 109 à 120 images par seconde selon l'étape, 4 images manquées à 60 par seconde au pire, sur 1 200.
- **Contrôlé après.** Téléchargement neuf par `contenu/telecharger.sh`, dans un dossier vide : les deux fichiers sont identiques.
- **La base navale est en gros carrés.** La source l'est déjà, et l'ancienne version aussi ; le port civil voisin est net. Sans doute une zone interdite de prise de vue aérienne : la règle existe, mais je n'ai pas trouvé de texte qui nomme Toulon. Laissée telle quelle.
- **Limites.** Non mesuré sur kerr-mini.

## 2027-01-01 · J04 · Toulon refait, et sa mer

- **Toulon suit la règle du Mont-Blanc** : photos fines de l'IGN au cœur, le passage de Sentinel-2 du 26 septembre 2023 autour, et chaque niveau large réduit des plus fins. Les plaines trop rouges et les halos turquoise le long des côtes ont disparu.
- **Trouvé en regardant les vues.** Un carré gris de 400 m en mer, au large de Giens : un seul point clair de la Terre à 305 m, recopié tel quel là où affleurent les rochers des Fourmigues. Il était déjà dans la première version.
- **Corrigé** (`rejoindre`, `au_bord`) : le large prend la couleur moyenne de la mer alentour, et ce qui dépasse de l'eau garde sa photo, rochers et bateaux. Sans effet sur le Mont-Blanc, où cette règle ne s'applique nulle part.
- **Archive**, 1 005 368 350 octets, `f7f4ad97…6aaaf`. Points : IGN 86,5 %, Sentinel-2 11,6 %, Terre à 305 m 1,9 %. Les 7 012 tuiles de mer et les niveaux 7 à 13 ont été refaits après la correction, les autres gardés.
- **Preuve.** Sauts d'un niveau au suivant : 0,3 % en médiane, 7,2 % au 99e centile, 19,8 % au pire, contre 41 % en médiane au passage au niveau 11 avant. 125 tuiles sur environ 20 000 passent 10 % ; les 122 comptées avant la dernière correction sont toutes au niveau 15, les pires dans la rade, où le Soleil scintille sur une eau sombre.
- **Descente rejouée sur Toulon**, de 19 à 23,8 s, sans nuages : aucun saut de lumière signalé. Six vues regardées, avant et après, de 250 km à 250 m.
- **Limites.** L'arsenal et les forts restent en gros carrés, masqués par l'IGN. Coût par image et descente dans l'application, pas mesurés avec cette archive.

## 2027-01-01 · J04 · Où part le temps sous les gros nuages

Mesures seules, aucun changement du jeu. M1 Max frais, 3 600 × 2 038 à 66 %, vue immobile sous les nuages de Toulon, 80 images par essai. Une variante à la fois, `tout` rejoué au début et à la fin : 18,2 à 18,4 ms.

| Retiré ou changé | Total, médiane |
|---|---|
| Rien | 18,3 ms |
| Tous les nuages | 6,5 ms |
| Calcul lointain | 15,2 ms |
| Éclairage des points | 16,4 ms |
| Air | 17,2 ms |
| Ombres des nuages, au sol et dans l'air | 17,4 ms |
| Pas deux fois plus longs dans le nuage | 17,6 ms |
| Pas deux fois plus longs au bord, puis dans l'air clair | 18,0 et 18,3 ms |
| Nuages à 14 pas, puis à 10 | 17,1 et 15,8 ms |
| Définition à 50 % | 13,1 ms |

- **Lu ainsi.** Les nuages font 11,8 ms sur 18,3, dont 6 à 7 pour la traversée des volumes proches, par différence. Aucune sorte de pas n'y domine : raccourcir la marche ne donnera pas 60 images par seconde à elle seule.
- **Reste à éprouver.** Une définition qui s'ajuste seule à la cadence visée, annoncée à l'écran et réglable : elle change l'image, donc c'est à Sam de choisir. Ou moins de rayons là où le nuage est uni, sans toucher aux bords.

## 2027-01-01 · J04 · Le sol et l'air lisent la même ombre de nuage

- **KR-30, corrigé.** Au-delà de 46 km, le sol recalculait l'ombre des nuages en sept tranches d'altitude, et chacune y posait un bord droit. Il relit maintenant la carte de l'air jusqu'à 200 km : un calcul en double disparaît, et un rayon éclaire l'endroit qu'il touche aussi au loin.
- **Lecture sans angles.** Le sol lit entre seize cases au lieu de quatre (spline cubique uniforme, quatre prises de texture). L'air garde la lecture simple : le contour d'une case n'y paraît pas.
- **Essayé et écarté.** Affiner la forme du nuage dans l'ancien calcul : plus de détail, mêmes bords droits. Une carte deux fois plus fine : gain faible, quatre fois plus de cases à remplir.
- **Changement de réglage.** La carte se calcule aussi quand les ombres dans l'air sont coupées, pour que le sol garde la même ombre.
- **Preuve.** Ombre à 60 km, grossie : plus fort changement d'une ligne à la suivante, 0,10 au lieu de 0,29, avec autant de surface à l'ombre.
- **Coût**, vue immobile, M1 Max, 1 920 × 1 080, un seul passage : 8,7 au lieu de 8,9 ms à 20 km, 8,5 au lieu de 9,0 à 9 km.
- **Trouvé par la campagne, corrigé avant l'envoi.** Quand l'air se calcule point par point, le sol revenait à l'ancien calcul : deux programmes qui doivent donner la même image différaient de 15 niveaux. La carte sert maintenant au sol dans les deux cas, écart 0,06 niveau au plus.
- **Vol sous les nuages, non concluant.** `kerr-essai-4` et cette version, en plein écran, en A B B A, mais le Mac était bridé par la chaleur, sa fréquence allant de 950 à 1 280 MHz : 34,7 et 33,8 images par seconde contre 28,0 et 32,5. À refaire à froid avant d'en dire quoi que ce soit.
- **Refait à froid, 1 h 40.** Mac frais, fréquence constante à 1 293 MHz, même ordre : 50, 43 et 40 images par seconde immobile, sous les nuages et à la sortie, les mêmes dans les deux versions au dixième près. Les ombres lointaines ne coûtent rien de mesurable, vue en mouvement comprise. L'écart du premier essai venait de la chaleur.
- **Limites.** En gros plan, une ombre lointaine est plus douce qu'avant : ses cases font 780 m. Au-delà de 200 km, le grand cache reste seul.

## 2027-01-01 · J04 · Lumière lointaine : l'air s'arrête au nuage, et son ombre va jusqu'à deux cents kilomètres

- **Demande.** Lumière, rayons, atmosphère et ombres hyperréalistes. Restait le lointain, au-delà de 46 km.
- **KR-28, corrigé.** L'air lointain relisait le grand cache des nuages. Il garde une épaisseur moyenne par case : relue comme l'épaisseur d'un seul voile, elle éteignait tout. La mer finissait par un trait sombre à la distance où l'on changeait de carte. Une troisième étendue de la carte d'ombre va jusqu'à 200 km, en cases de 780 m. Chaque case lance un seul rayon, à une place tirée au sort : il passe ou il ne passe pas, et la moyenne des cases dit la part de lumière. Au-delà, une tranche d'air couvre des dizaines de nuages, l'ombre n'y a plus de forme.
- **KR-29, trouvé en regardant ces images, corrigé.** Depuis un avion, une ligne droite et bleue coupait les grands nuages à hauteur de l'horizon. Sous l'horizon, l'air placé devant un nuage allait jusqu'à l'altitude moyenne des nuages, cent kilomètres plus loin que lui. Tant que la caméra est dans l'air, il s'arrête maintenant au nuage vu. Un trait plus faible restait : la lumière du sol qui traverse un nuage ne comptait que sous l'horizon. Elle suit maintenant l'angle sous lequel on voit le nuage, en fondu.
- **Essayé et retiré.** Montrer à travers le nuage l'air qu'il cache dans cette direction : l'horizon brillant y dessinait une bande claire, et les nuages vus de haut bleuissaient. Ce qui remonte à travers une nappe épaisse vient du sol juste dessous.
- **Preuve.** Deux essais, joués aussi sur l'ancien calcul, qu'ils refusent. À 9 km au-dessus de Toulon, le soir, l'air garde 90 % de sa lumière sur la mer au lieu de 78, et 73 % à l'horizon au lieu de 60. Saut de bleu à l'horizon dans le nuage : 0,024 au lieu de 0,114. Vues regardées à 9, 14, 20, 40 et 101 km, à 17 h, 18 h ou 20 h 15 à Toulon, et à 17,7 km à 0 h 30.
- **Correction à l'entrée du 31 décembre sur KR-20.** Elle dit « de jour et de nuit ». Les vues étaient en réalité vers 19 h 30, Soleil bas, et la « nuit » était un matin. La vraie nuit, 0 h 30 à Toulon à 17,7 km, a été regardée depuis : la trame a disparu, et la lueur des villes sort des nuages en douceur.
- **KR-30, ouvert.** De 20 km, l'ombre d'un petit nuage sur la mer a des bords en escalier : les cases de la carte d'ombre s'y voient.
- **En ligne.** La première couleur du Mont-Blanc est retirée de `tuiles-mont-blanc`, comme prévu par D-045 : `main` n'y renvoie plus, un téléchargement neuf donne la nouvelle avec la bonne empreinte, une copie locale est gardée. Le relief n'a pas bougé. Une version du code antérieure au 1er janvier ne peut donc plus télécharger cette couleur.
- **Limites.** Coût, vue immobile, M1 Max frais, 1 920 × 1 080, ancien et nouveau en A B B A : 8,7 puis 9,1 ms à 9 km, 10,0 puis 9,9 ms à 14 km (médianes), à peu près l'écart entre deux passages identiques. Vue en mouvement, où la carte se recalcule par bandes : pas encore mesuré. Non mesuré sur kerr-mini. Direct3D 12 : essais de GitHub, rendu logiciel seulement.

## 2026-12-31 · J04 · La nouvelle couleur du Mont-Blanc, publiée

- **En ligne**, publication `tuiles-mont-blanc-2`, 530 997 543 octets, `625afa6a…4894e`. Elle remplace la couleur de `tuiles-mont-blanc`, où le relief reste. Accord de Sam (D-045).
- **Contrôlé avant de publier.** Empreinte recalculée. Sources par niveau relues : IGN, Sentinel-2 et le fond à 305 m, rien d'autre. L'avis juridique de la Commission européenne, lu en entier, autorise distribution et modification, avec la mention « Contains modified Copernicus Sentinel data 2023 ». Descente jouée dans l'application sur M1 Max, de la Terre entière au sol, puis refilmée depuis la vue notée : ni onde, ni bord droit.
- **KR-19 est donc corrigé** dans ce que le jeu télécharge.
- **Limites.** Deux tuiles sautent encore, près du sommet. Coût par image de cette archive non mesuré. Direct3D 12 non rejoué avec elle. Non mesuré sur kerr-mini.

## 2026-12-31 · J04 · Autour des lieux, un seul passage de satellite

- **Pourquoi.** L'origine des photos larges de l'IGN hors de France n'est dite nulle part, et les grands lacs de swisstopo sont en partie sous droits réservés. Accord de Sam pour les remplacer (D-045).
- **La source.** Copernicus Sentinel-2, 10 m par point, 26 septembre 2023 : un même passage couvre sans nuage le Mont-Blanc et Toulon, à 100 km autour. Une date, une heure, donc aucune couture entre pays. `fabrique/sentinel.py` ne prend que les pavés utiles, 3,93 Go pour les deux lieux, et s'arrête avant de commencer si un plafond est dépassé.
- **Droits, lus à la source.** L'avis juridique de la Commission européenne autorise reproduction, diffusion et modification. Mention imposée : « Contains modified Copernicus Sentinel data 2023 ». https://sentinels.copernicus.eu/documents/247904/690755/Sentinel_Data_Legal_Notice
- **Essayé et écarté.** La médiane annuelle d'ESA WorldCover : trous sur 12 % de l'extrait autour du Mont-Blanc, presque les mêmes en 2020 et 2021, neige tachée.
- **Règle, la même pour tous les lieux.** L'IGN à partir du niveau 13, en France, où il a vraiment des photos ; Sentinel-2 partout ailleurs et dessous. Plus aucune photo large de l'IGN ni swisstopo n'est lue.
- **Teinte.** L'IGN étire ses photos : du quart sombre au quart clair, la clarté y est multipliée par 4,2, contre 2,5 pour le satellite. Sentinel-2 prend donc toute la courbe de l'IGN, en sept points par couleur, du noir au blanc de la neige.
- **Bord des photos.** Il se fond sur 300 m de sol, à tous les niveaux. Compté en points, le fondu devenait une ligne droite dès qu'on s'éloignait.
- **Mont-Blanc refait**, 530 997 543 octets, `625afa6a…4894e`. Points : IGN 68,3 %, Sentinel-2 28,2 %, Terre à 305 m 3,6 %. Aucune autre source.
- **Preuve.** Deux tuiles sur environ 8 500 sautent de plus de 10 % d'un niveau au suivant, au lieu de 22 : deux photos de l'IGN d'années différentes, près du sommet. 99e centile 2,4 %. Suite de 24,5 à 25,8 s : pire saut de lumière 8,4 %, contre 131,6 % avec la couleur publiée, mesuré avant l'arrivée des rayons. Six vues regardées, avant et après, de 630 km jusqu'au sol.
- **Fond WorldCover.** La page officielle de l'ESA était en panne à tous mes essais. Texte de citation de leur dépôt : « © ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium ». À relire sur leur page.

## 2026-12-31 · J04 · Les trente dernières secondes, avec chaque vue notée

- **Contribution.** C06, deuxième lot, première partie. Le jeu garde en mémoire les trente dernières secondes, image par image : caméra, instant, durée vraie, réglages. La touche V les écrit à côté de la vue, `vue-007-moment.txt`. Aucune touche de plus. `kerr-capture vue-007-moment.txt <dossier>` les refilme, à toute définition et avec les canaux d'analyse si on les demande ; `outils/suite.sh film` en fait une vidéo.
- **Choix.** Garder la partie avant les pixels, comme le Studio du jeu actuel (`recording.ts`), et l'exigence V-05 du plan. Rien à encoder pendant le jeu, donc rien à ralentir ; et un défaut vu une fois se refilme en plus grand, ou avec la distance et le mouvement de chaque point. La caméra est notée là où elle était, pas le geste qui l'y a menée : un moment reste lisible si les commandes changent.
- **Preuve.** Relu depuis son fichier dans une partie neuve, un moment redonne chaque cliché au bit près, même en plein passage de la Terre à la Lune, avec des durées inégales et un changement de réglages au milieu. La partie finit identique, notée ou non. Fichier abîmé : refusé avec sa raison. Trois essais, `crates/jeu/tests/moment.rs`.
- **Dans la fenêtre.** Vol de 6,5 s au-dessus de Toulon à travers les nuages, 761 images, vue notée, puis moment refilmé : la dernière image refaite diffère de celle du joueur de 0,12 %. Vidéo de 761 images, intervalles de 5 à 130 ms conservés.
- **Trouvé en route.** Une suite filmée sans canaux n'écrivait aucune ligne dans `images.tsv` : ses images n'avaient ni numéro ni instant relisible, contre V-02. Corrigé.
- **KR-27, ouvert, plus ancien que ce lot.** Le même trajet filmé deux fois ne redonne pas toujours les mêmes images au bit près, contre V-03. Vu à l'approche de Tycho : sur quarante passages environ, un sur cinq diffère, de 0,0055 % de la lumière au plus en moyenne, sur quelques centaines de points au bord des ombres. Distance, corps et détail restent identiques. La version d'avant ce lot le fait aussi. Écarté : l'ordre et le moment des cuissons d'horizon et des arrivées de tuiles, 564 événements identiques entre un passage juste et un passage différent ; l'attente du GPU après chaque cuisson, un passage sur seize diffère encore. Reste donc un résultat qui varie sur le GPU, cause inconnue. `outils/preuves-suite.sh` peut échouer sur ce point.
- **Une faute de ce lot, corrigée.** La boucle récrite laissait la partie avancer d'une image après la fin du film. L'empreinte finale, comparée à celle de l'ancienne version, l'a montré.
- **Limites.** L'arrivée des tuiles n'est pas notée : le film les attend par défaut, et `tuiles=jeu` ne fait qu'imiter leur retard. Le montage demande ffmpeg, qui n'est pas livré avec le jeu. Pas encore d'enregistrement direct des pixels, ni de son. Coût pendant le jeu non mesuré : une copie d'environ deux cents octets par image, moins de deux mégaoctets en tout.

## 2026-12-31 · J04 · Un nuage épais cache le sol, et naît sans trame

- **KR-20, corrigé.** Le calcul lointain ajoutait la lumière qui remonte du sol à travers la nappe, nette ; le proche l'oubliait. Un voile où la ville se lisait devenait donc opaque en descendant. Cette lumière sort du nuage floue, sur une largeur égale à sa hauteur : un point d'image plus fin ne reçoit que la couleur moyenne du sol alentour, éclairé par ce que la même colonne laisse passer, et ses villes la nuit. Les deux calculs font maintenant la même chose (`traverser_nuages`).
- **Preuve.** À 25 km au-dessus de Toulon, un sol clair et un sol noir se distinguaient encore à 63 % à travers les nuages, valeur médiane ; à 0,01 % maintenant. Dans les trouées, rien ne change. Vues comparées de 400 à 9 km, de jour et de nuit.
- **KR-26, trouvé en regardant ces images, corrigé.** Autour de 18 km d'altitude, les volumes proches laissent la place au calcul lointain, et chaque point tire au sort celui qu'il montre. Après une coupe, une trame de points restait visible environ deux secondes. Dans ce passage seulement, un point dont l'histoire est courte prend la moyenne des neuf calculés autour de lui, puis il s'affine. À la première image, la trame baisse de 8,3 à 2,6 % de la clarté moyenne. En vol lent aussi, elle s'efface presque.
- **Essayé et retiré.** Le même lissage partout : la trame partait, mais les nuages épars, qui n'en avaient pas, devenaient flous. Les images de référence l'ont montré.
- **Non mesuré.** Le coût sur le GPU : le Mac était en surchauffe. Non mesuré sur kerr-mini.
- **Limites.** La hauteur du nuage est comptée depuis la mer : au-dessus d'un plateau, le flou est un peu trop large. À 17,7 km, le grain des nuages change encore d'aspect par rapport à 25 km.

## 2026-12-31 · J04 · Crédits du Mont-Blanc, et une couleur gardée en réserve

- **Un crédit manquait, ajouté.** L'archive de couleur publiée contient 0,27 % de points de swisstopo, au bord suisse du massif. Ni `FINES.tsv` ni la page de publication ne le disaient. Relevé de la session Terre : 256 points relus par tuile, avec les lectures de la recette. swisstopo permet de distribuer et de transformer ses géodonnées, [source obligatoire](https://www.swisstopo.admin.ch/en/terms-of-use-free-geodata-and-geoservices). La fiche de licence propre à SWISSIMAGE n'a pas été lue. Les fichiers n'ont pas changé.
- **Reste en ligne jusqu'à son remplacement, choix de Sam (D-045).** La même archive a 0,15 % de points de la photo large de l'IGN. Les deux tiers sont sur le versant italien, val Veny et Courmayeur : des images dont ni le propriétaire ni la licence ne sont connus. Le reste, aux niveaux 7 à 9, couvre tout le rectangle.
- **La nouvelle couleur, celle qui corrige KR-19, n'est pas publiée.** Elle va jusqu'à 100 km autour du massif : 6,1 % de swisstopo, 12 % de photo large de l'IGN. Hors de France, rien trouvé qui dise à qui sont ces images larges, ni sous quelle licence. L'accord D-040 ne couvre pas non plus cet élargissement. Retenu avec la session Terre : les composites Sentinel-2 de WorldCover hors du cœur, l'IGN fine en France seulement. Le [registre AWS](https://registry.opendata.aws/esa-worldcover-vito-composites/) les donne en CC BY 4.0 ; la page de l'ESA, en panne ce soir, reste à lire.

## 2026-12-31 · J04 · Mont-Blanc : descendre ne change plus de photo

- **KR-19, corrigé dans la fabrique.** Tant que la nouvelle archive n'est pas publiée, `FINES.tsv` garde l'ancienne et l'onde avec. Les niveaux larges de la couleur se réduisent maintenant des tuiles plus fines (`reduire`, `fabrique/lieu.py`), du niveau 13 au niveau 7, au lieu de prendre la photo large de l'IGN, d'une autre année et d'une autre heure.
- **Preuve en images.** Suite du passage, de 24,5 à 25,8 s, 960 × 540, sans nuages, `kerr-examen` : pire saut de lumière 131,6 % avant, 5,6 % après.
- **Preuve sur l'archive.** `sauts` compare chaque tuile à la part de sa mère qu'elle remplace, et la fabrique le dit à chaque construction. Couleur publiée du Mont-Blanc, passage au niveau 10 : 67 % en médiane. Nouvelle : 0,3 % en médiane sur tous les niveaux, 2,7 % au 99e centile. Vingt-deux tuiles restent au-dessus de 10 %, la pire à 77 % ; les quatre pires sont dans l'anneau, au bord des photos reçues.
- **Un anneau autour du massif**, comme à Toulon : le bord droit au nord disparaît, la vallée d'Aoste et le Valais sont nets.
- **Trouvé en route, corrigé.** Chaque source a sa teinte, au lieu d'une pour toutes. La source qui couvre le mieux le lieu passe devant. Le vide de la photo fine n'efface plus la neige de la photo large : taches grises à la frontière italienne. Un aplat de blanc pur n'est plus une photo. Au bord d'un niveau, le précédent prend la suite. Une photo qui manque se déduit des plus fines. Un lac garde sa photo.
- **Archive.** 456 109 348 octets, `12cfb8bc…67da4`, faite par la recette du commit 6db75df. La recette a changé depuis : le bord des photos, presque blanc à la compression, laissait des liserés en mer devant Toulon.
- **Coût au sol, Mac mini M1**, 1 920 × 1 080 à 66 %, ancienne et nouvelle couleur en A B B A : 16,0 ms immobile dans les deux cas, 20,2 puis 20,4 en tournant vite. L'écart entre deux essais de la même couleur est de 0,1 ms. Mesuré juste avant la retouche du lac.
- **Vérifié** : six vues avant et après, de 630 km jusqu'au sol. Le relief ne bouge pas : 27 tuiles faites par l'ancienne recette et la nouvelle sont identiques à l'octet. Pas rejoué : la descente dans l'application, les épreuves du moteur, que ce lot ne touche pas.
- **Toulon a le même défaut**, trouvé par `sauts` : 41 % en médiane au passage au niveau 11. Sa couleur est à refaire avant toute publication.
- **Ce que chaque archive contient vraiment.** À la demande de la session Kerr Rust, 256 points relus par tuile, avec les lectures mêmes de la recette. Couleur publiée : IGN 96,4 %, swisstopo 0,27 %, Terre à 305 m 3,3 %. swisstopo n'est donc pas cité là où il devrait l'être. Nouvelle couleur : IGN 91,2 %, dont 12,0 % de sa photo large, swisstopo 6,1 %, Terre à 305 m 2,7 %. Mapterhorn n'est nulle part : sa tuile la plus proche dans la réserve est à 405 km du massif. La fabrique écrit désormais cette liste à côté de chaque archive, `<nom>-<carte>.sources.tsv`, sans changer un octet des 28 tuiles comparées, dont 12 pleines.
- **Limites.** Il manque des photos de l'IGN autour du lieu, par exemple 163 sur 462 au niveau 13, dont une part se trouve en Suisse et en Italie : zones floues au bord du Léman, trois ou quatre carrés d'une autre teinte près de la frontière suisse, une coupure droite dans l'eau du lac entre deux photos.

## 2026-12-31 · J04 · Rayons crépusculaires, brume, ombres ouvertes

Demande de Sam : « ajouter les rayons crepusculaires (god rays) », puis « Hyper realist lighting, god ray, atmosphere, shadow, AAA+ ».

- **Une vraie brume.** L'air de la scène avait une épaisseur optique d'aérosols de 0,005 : sans poussière, aucun rayon ne se voit. Elle vaut maintenant 0,08, un air clair. Mesures par satellite : 0,13 en moyenne sur les mers, 0,19 sur les terres ([Remer et coll., 2008](https://doi.org/10.1029/2007JD009661)). Vue de l'orbite, la Terre change à peine.
- **Une carte d'ombre des nuages, vue depuis l'astre** (`ombrage.rs`) : deux étendues de 16 et 46 km, cases de 62 et 180 m, refaites par bandes en trente-deux images quand la caméra ou l'astre bouge. L'air y lit ses rayons, le sol son ombre : un rayon éclaire l'endroit qu'il touche. Même famille que les cartes d'ombre d'Unreal et que celle de Black Hole GPU.
- **Cause des rayons absents, KR-23.** L'air relisait la lumière moyenne des volumes. Une case à demi couverte y passait pour un voile : un petit nuage noircissait tout le ciel alentour. La carte range la lumière qui passe, dont la moyenne reste juste.
- **Des rayons nets.** Le volume d'air passe de 64 × 96 × 40 à 128 × 96 × 96 cases. Des bandes horizontales y restaient : le nombre de prises changeait d'une rangée à l'autre. Il est maintenant constant.
- **L'ombre des montagnes dans l'air.** La même carte garde, pour chaque rayon, l'altitude sous laquelle une crête cache l'astre.
- **Exposition locale** (`locale.rs`) : les grandes plages sombres s'ouvrent, les claires se retiennent, sans halo le long des crêtes. Grille bilatérale de Chen, Paris et Durand (2007). Effacée entre 30 et 200 km, nulle dans l'espace et sur la Lune, éteinte la nuit. Réglage « Ombres ouvertes ».
- **Trame de points dans les nuages arrêtés, KR-24.** Chaque point ne tirait que quatre valeurs au hasard, toujours les mêmes. Il en tire soixante-quatre, et l'histoire s'allonge quand rien ne bouge.
- **Preuve.** Essais nommés dans le registre, avec l'ancienne version comme témoin fautif quand elle peut se rejouer.
- **Coût**, M1 Max, 1 920 × 1 080 à 66 %, deux passages alternés. Avant et après la recherche au sol remplacée : vue arrêtée 7,5 ms puis 6,7 pour les corps ; en vol 9,1 et 9,6 puis 8,8 et 9,0. Le Mac n'était pas au calme. Mac mini non mesuré.
- **KR-25, à remesurer.** Fenêtre de 3 600 × 2 038 points à 66 %, vol sous les gros nuages de Toulon, M1 Max : 22 à 30 images par seconde, pour l'ancienne comme pour la nouvelle version. Mais le Mac était en surchauffe : pression thermique « Heavy », processeur vers 2 GHz, relevée à 21 h 47 après une heure de calculs. D'un passage à l'autre, la même version variait de 18 à 32 ms, vue arrêtée. Ces chiffres ne disent rien d'un Mac froid. À refaire, avec le relevé thermique à côté de chaque mesure. Le coût des 96 tranches d'air n'est pas connu pour la même raison.
- **Limites.** Au tout premier instant après une coupe, la trame se voit encore une demi-seconde. Au-delà de 46 km, l'ombre des nuages dans l'air reste celle du grand cache, trop grossière et trop sombre. KR-20 n'est pas repris.

## 2026-12-31 · J04 · Conduire la caméra, et montrer une vue

Demandes de Sam après son premier essai : de meilleures commandes (ZQSD, flèches, souris, Maj), et un moyen de dire « cette vue a un problème » que l'on puisse rouvrir.

- **Une vue se note avec V.** Trois fichiers dans `sauvegardes/vues` : la vue en texte, l'image seule, l'écran avec ses textes. La citation à coller part dans le presse-papiers. `kerr vue-007.txt` la rouvre en pause, `kerr-capture vue-007.txt image.png` la refait sans fenêtre et donne l'écart à l'image notée. Le fichier porte la révision du moteur, la scène, l'instant, le point de vue au bit près et les réglages. Aucun nom de personne ni de dossier.
- **On se déplace en tenant une touche.** Avancer va où l'on regarde. La vitesse vaut la moitié de la hauteur par seconde : 1,45 m/s debout, un continent en quelques secondes depuis l'orbite, quatre fois plus avec Maj. C'est la loi de la caméra libre de Black Hole GPU, à deux différences près. Le relief qui monte pousse la caméra sans jamais la ralentir à moins de la moitié de l'allure choisie ; à pied, on suit le terrain dans les deux sens.
- **De la Terre à la Lune sans lâcher la touche.** Loin du sol, avancer est une ligne droite parmi les étoiles. Quand un autre corps devient deux fois plus proche, la caméra s'y attache sans que l'image bouge.
- **Les touches se lisent par leur place** : ZQSD en AZERTY, WASD en QWERTY. La date passe de D à T, la sauvegarde de S à Cmd S.
- **Trois lieux tout prêts** : scènes `toulon`, `mont-blanc` et `tycho`.
- **Preuve.** `crates/vue/tests/elan.rs`, onze essais : même chemin à 24 et à 120 images par seconde, sol jamais traversé en fonçant sur des sommets de 4 000 m, pôle, arrêt en moins d'un cinquième de seconde de route, huit départs vers la Lune. `crates/jeu/tests/partie.rs` : aller-retour d'une vue au bit près. Dans la vraie fenêtre, frappes simulées comprises : orbite, Mont-Blanc, puis sol de la Lune.
- **Défauts trouvés.** KR-21 : l'élan qui restait au moment de viser la Lune détournait le regard, la caméra la manquait de 30 000 km puis filait sans fin. KR-22 : à l'aplomb du sol, redresser l'horizon faisait pivoter l'image de 36° d'un coup.
- **Limites.** Vue refaite : écart moyen de 1,6 niveau sur 255 depuis l'orbite avec 3,2 % de points à plus de huit niveaux, dans les nuages ; 0,4 niveau au sol. La cause de ces 3,2 % n'est pas établie. La souris prise par Tab n'a pas été essayée à la main. Au sol de la Lune, de nuit, 42 images par seconde sur M1 Max dans une grande fenêtre.

## 2026-12-31 · J04 · Ce que la préparation de l'essai a montré

- **KR-20, ouvert.** Nuages proches et lointains ne disent pas la même épaisseur. Au-dessus de Toulon, à 17,7, 14,5 et 12,5 km d'altitude, le calcul lointain montre un voile mince où la ville se devine, le proche une nappe opaque à liserés clairs. L'ancien passage, à cinquante kilomètres, le cachait dans un saut ; le nouveau l'étale sur huit kilomètres de descente. Images fixes du même lieu, trois versions comparées : le rendu proche n'a pas changé. Une image de contrôle à deux cents pas donne la même chose dans chaque version : le nombre de pas n'y est pour rien. Le lointain ajoute au sol la lumière qui traverse la nappe en désordre (`trouble`, `nuages.wgsl`), sans la flouter. De l'orbite, où un point est plus large que ce flou, c'est juste. À 15 km, non : les quais du port se lisent à travers une nappe épaisse. À reprendre : cette lumière doit perdre son détail à mesure que le point devient plus petit que le flou.
- **Coût du nouveau passage**, M1 Max, 1 280 × 800 à 66 %, médianes. Dans le fondu, à 17,7 km : 8,1 ms, contre 4,3 pour le proche seul et 6,0 pour le lointain seul. Hors du fondu, inchangé. Dans l'application en Retina, la descente reste entre 47 et 72 images par seconde.
- **Lune, au-dessus de Tycho.** Le changement de lumière signalé par l'examen vient du fondu, 0,3 s, vers une tuile de relief plus fine dont l'ombre cuite est plus haute. Un mélange du trajet et de l'ombre cuite, essayé, donnait les mêmes chiffres : retiré.
- **Correction à l'entrée des suites d'images.** La cause de KR-19 donnée là est fausse, voir l'entrée sur la mer de Toulon.

## 2026-12-31 · J04 · Plus de collines dans la mer de Toulon

- **Trouvé par la session Kerr Rust**, au sol, en regardant vers le large : deux collines à sommet plat, bleues comme l'eau. Le balayage du lieu en a montré une dizaine, jusqu'à 200 m de haut.
- **Cause.** Au-delà de la côte, le modèle LiDAR de l'IGN tend une surface d'une hauteur à l'autre, et le raccord avec le RGE ALTI la prolongeait. Le RGE ALTI, lui, y met zéro.
- **Corrigé** (`lire_lidar`, `fabrique/lieu.py`) : là où le RGE dit la mer, à plus de quinze mètres d'une terre, le LiDAR se tait. À moins, il garde le dernier mot, pour les falaises. L'archive de relief est refaite : 269 Mio.
- **Preuve.** Points au-dessus de quatre mètres à plus de cent mètres environ de toute terre de la carte, au niveau 12 : 811 650 dans les quatorze plus grandes zones avant, 6 911 en tout après, en franges de rivage, 21 m au plus. Six vues regardées, dont celle du constat.
- **Gros carrés sur l'arsenal et sur les forts** : l'IGN livre ses photos déjà masquées là, aux niveaux 13, 15 et 17. Ses deux images LiDAR vides sont au même endroit.
- **KR-19, cause retrouvée, pas encore corrigé.** L'onde au-dessus du Mont-Blanc est dans la photo, pas dans le relief : l'IGN change de source sous le niveau 13, et la falaise y passe du Soleil à l'ombre. Un fondu du relief selon la distance n'y changeait rien et coûtait 1 ms : retiré. À corriger dans la fabrique, avec la nouvelle couleur du Mont-Blanc.

## 2026-12-31 · J04 · Toulon et la Provence, de l'orbite aux rues

- **Un second lieu fin**, de Toulon à Hyères : photos jusqu'à 30 cm, relief LiDAR à 1,2 m. Deux archives, 953 et 276 Mio, pas publiées : l'accord de Sam ne porte que sur le Mont-Blanc.
- **Plus de bord droit.** Un mètre par point à côté de 305 se voyait de l'orbite. Les photos continuent maintenant autour du lieu, de moins en moins fines : 10 km, puis 25, 60 et 100 (`ANNEAU`, `fabrique/lieu.py`). Trois photos près, toutes étaient déjà dans la réserve du jeu web.
- **Des couleurs qui se suivent.** L'IGN change de source au-dessous du niveau 13 : la large prend toute la teinte de la fine, sans quoi l'anneau faisait une mosaïque. Au large, à plus d'un kilomètre et demi des côtes, la carte du monde remplace vingt photos aux bleus différents.
- **Pas de photo n'est pas du blanc.** Là où sa couverture s'arrête en mer, l'IGN complète en blanc : ce blanc s'efface, sans toucher à la neige ni aux bateaux.
- **La fabrique s'arrête et reprend** par lots de 480 tuiles, avec `KERR_MINUTES`, pour partager une machine.
- **Vérifié** : huit vues regardées, de 250 km à 150 m, avec et sans nuages. Relief LiDAR au niveau 16 : 60 images absentes, dont 58 en mer. Les deux autres, au port, redemandées une fois : vides à l'IGN. Le niveau 15 y suffit.
- **Mesures, Mac mini M1, descente jouée dans l'application, 1 920 × 1 080 à 66 %.** Images par seconde : 59,5 en orbite, 51,8 dans les nuages, 59,8 à l'arrivée, 53,8 en tournant au sol, 58,8 à la remontée.
- **Rejouée sur M1 Max**, 3 024 × 1 890 à 66 %, le 21 juin à 9 h UTC : 71,6 en orbite, 64,1 dans les nuages, 103,1 à l'arrivée, 60,4 en tournant au sol, 52,8 à la remontée. Près du port, la photo est en gros carrés, sans doute le masquage de la base navale par l'IGN, à confirmer.
- **Limites.** Pas de bâtiments en volume : la ville est une photo posée sur le relief, plate au ras des rues. Le contour de la mer garde un point tous les 305 m. Le relief n'a pas d'anneau. Le Mont-Blanc garde son bord droit au nord, jusqu'à ce que sa couleur soit refaite de la même façon.

## 2026-12-31 · J04 · Suites d'images et examen du mouvement, et ce qu'ils ont trouvé

- **Contribution.** Premier lot de C06, écrit. `kerr-capture <scène> <dossier> parcours=<fichier>` joue un trajet écrit avec la vraie partie, à pas exact (60 ou 24000/1001), et garde pour chaque image la lumière linéaire, la distance en mètres, le corps, la part des nuages, la finesse montrée et possible. `kerr-examen <suite>` cherche seul scintillements, sauts, images perdues ou répétées ; `kerr-examen <a> <b>` compare deux suites. `outils/suite.sh` écrit le trajet de J03.
- **Choix.** OpenEXR sans perte (paquet `exr`, Rust sans code non sûr, BSD), lié aux outils seulement. Chaque point du monde est retrouvé d'une image à l'autre par sa distance exacte, donc sans deviner son mouvement. Les mesures de vidéo récentes comparent à une référence (ColorVideoVDP, CGVQM) ou estiment le mouvement d'après les couleurs : ici le moteur le connaît.
- **Preuve.** `crates/suite/tests/suite.rs`, sur un monde calculé sans carte graphique : 1 % de battement est trouvé, à son image et à sa place ; un niveau de tuile, une marche de lumière, une image perdue, doublée, échangée ou répétée aussi ; une suite saine ne dit rien, une date choisie non plus. `les_canaux_disent_vrai_et_ne_coutent_rien_fermes` : 117 000 distances relues à huit millionièmes de la distance calculée au processeur, un décalage d'un demi-point se verrait 3 500 fois plus ; canaux fermés, ni mémoire ni image changée.
- **Trouvé et corrigé, KR-16.** De plus de 12 000 km, le voile d'air changeait de moitié toutes les seize images. L'air du sol prenait la distance du milieu d'un point pour un rayon qui passe à côté : un tiers de point sur une planète vue en biais fait plusieurs kilomètres.
- **Trouvé et corrigé, KR-17.** Vers cinquante kilomètres, les volumes proches prenaient la place du calcul lointain d'un coup, et le ciel perdait bosses et ombres en approchant. Le calcul lointain est plus beau à 20, 28 et 40 km : il va maintenant jusqu'à dix kilomètres au-dessus des nuages, puis cède peu à peu. Jusqu'à 0,6 ms de plus sur M1 Max en 1 280 × 720 à cette hauteur. Mac mini non mesuré.
- **Trouvé et corrigé, KR-18.** Après une coupe, l'exposition partait de celle de la vue d'avant : la même vue finissait à un niveau près.
- **Trouvé, reste ouvert.** Mont-Blanc, vers 25 km : le passage d'un niveau de tuile au suivant traverse le massif comme une onde, KR-19, transmis à la session du sol. Battements de 3 à 10 % sur de petits carrés dans les nuages vus de l'orbite, et sur les ombres rasantes de la Lune. Petites reprises près du limbe et dans le ciel étoilé pendant les voyages.
- **Le contrat du lot n'est donc pas tenu** : « ne rien signaler sur le trajet sain » demande de corriger d'abord ces défauts. `outils/preuves-suite.sh`, qui rejoue ces preuves sur le vrai moteur, donne sur M1 Max : images identiques au bit près d'une prise à l'autre, partie intacte, film qui avance la partie vu, battement de 1 % vu à son image, tuiles surgies au Mont-Blanc vues à une image près. La sixième, « rien à dire du trajet sain », échoue : au-dessus de Tycho, à 880 km, une zone de sol bas éclairé change de 15 % en quelques images.
## 2026-12-31 · J04 · Le sol inventé ne se répète plus

- **Trouvé en regardant Toulon** : là où aucune photo fine n'existe, le sol vu de mille mètres montrait un damier. Le grain vient d'un bruit périodique en trois dimensions, et un sol plat en relisait toujours la même tranche, tous les 150 mètres.
- **Corrigé** (`matiere_du_sol`, `sol.wgsl`) : la tranche glisse doucement d'une période à l'autre. Aucune lecture de plus.
- **Preuve.** `le_grain_du_sol_ne_se_repete_pas` : sur un sol tout à fait plat, l'image ressemble à elle-même à 0,09, décalée d'une période ; à 0,99 si l'on remet le défaut.
- **Une image de référence réécrite**, « sous les nuages », après l'avoir regardée : le ciel et les nuages n'y bougent pas, seul le dessin du grain change. Les onze autres sont restées.
- **Mesures, Mac mini M1, 1 920 × 1 080 à 100 %, sans nuages, trois vues, médianes.** De 0,03 à 0,2 ms de plus. Un premier essai avec des sinus en coûtait le double.
- **Limites.** Chaque taille de grain revient au même au bout de huit périodes : 1,2 km pour celle de 150 m. La carte en couleur, elle, a changé entre-temps. Direct3D 12 par la CI seulement.

## 2026-12-31 · J03 · Clôture

- **Validé par Sam**, avec trois choix : 66 % de définition au premier lancement (D-039), publication du Mont-Blanc (D-040), clôture de J03 avant J01 et J02 (D-041). Le niveau « équilibré » est confirmé (D-038).
- **Relevé de référence**, `outils/reference.sh`, M1 Max, 1 920 × 1 080 à 66 %, écran à 120 Hz. Images par seconde : Terre entière 118,7 ; Terre proche 119,8 ; voyage 119,1 ; Lune rasante 119,9 ; Terre depuis la Lune 119,3. Cinq images manquées à 60 par seconde sur 11 105. Du geste à la fin de l'image, médiane 21 à 23 ms. Pris juste avant la retouche des nappes ci-dessous, dont le temps mesuré ne change pas.
- **Autonomie**, `outils/autonomie.sh`, tout est vert : bibliothèques du système seulement, aucune fonction de réseau, aucun fichier du dépôt, cent changements de scène, reprise après perte du GPU, mémoire stable, rien après la fermeture.
- **Archives du Mont-Blanc** : publiées, puis retéléchargées par `contenu/telecharger.sh` dans un dossier neuf, empreintes justes.
- **Taches alignées dans les grandes nappes**, vues sur la scène de validation à 220 km : les creux du pavé descendaient d'un quart de l'épaisseur et se répétaient en rangées. Ils ne descendent presque plus, et le relief vient de deux grains, treize et dix-neuf kilomètres, qui ne se répètent ensemble que tous les 247. Même temps, même écart à la référence. Trois images de référence refaites. Aucun essai ne voit cette répétition : le détecteur de motifs reste à écrire avec l'outil d'analyse de J04.
- **Un cran de cinq centièmes** pour les réglages dosés part de la valeur courante : 66 % ne sautait pas sur la grille.
- **Reste ouvert** : à 100 % de définition, Chamonix est au ras du plancher de trente sur les deux Mac ; le liseré du couchant en pointillés ; le sol proche de la Terre (J05).

## 2026-12-31 · J03 · La Lune à côté de soi ne prend plus l'image

- **Trouvé en cherchant une image isolée de 100 à 115 ms, Mac mini M1,** toujours la même dans le film d'un tour rapide. Ni une tuile, ni un tampon agrandi, ni le premier usage d'un programme. Quand une sphère coupe le plan de la caméra, son rectangle était l'image entière, même à 90° sur le côté : la Lune se calculait alors sur tout l'écran, pour rien.
- **Corrigé** (`geometrie.rs`) : une sphère entièrement au-delà d'un bord du champ s'écarte d'abord. Tour rapide sans nuages : plus d'image longue après la première, qui prépare toute la scène.
- **Preuve.** `un_astre_a_cote_ne_prend_pas_l_image` : un tour complet, la Lune à l'horizon. Défaut remis, 1 920 × 1 080 points à 89,7°. `rectangle_couvrant` vérifie toujours qu'aucun point visible n'est perdu.
- **Les pics des descentes sont ceux des captures d'écran.** Sept images de 75 à 118 ms, pour sept captures demandées par `outils/descente.sh` : une en orbite, une dans les nuages, une à l'arrivée, trois au sol, une à la remontée. Hors de la mesure, personne ne les subit.
- **Nuages refaits (`9c595fb`), Mac mini M1, 1 920 × 1 080, réglage « équilibré ».** Au sol, `outils/tour.sh` : 0,3 ms de plus à 100 %, 0,1 à 0,4 à 66 %. Vues hautes fixes à 100 %, médianes : orbite 31,1 → 32,8 ms, cent kilomètres 30,1 → 31,5, avion 31,2 → 32,3.
- **Descente à Chamonix, images par seconde.** À 100 % : 37,1 en orbite, 35,5 dans les nuages, 47,6 à l'arrivée, 30,9 en tournant au sol, 30,0 à la remontée ; le plancher de trente tient en moyenne, sans marge. À 66 % : 59,1 au moins à chaque étape.

## 2026-12-31 · J03 · Des nuages qui ont du relief vus d'en haut

- **Constat, sur la descente jouée en Retina.** Vers cent kilomètres, le maillon faible du trajet : dessus plats et uniformes, bords en billes toutes pareilles, fine trame de points sombres. Une image de référence à trois cents pas donnait la même chose : le modèle était en cause, pas l'échantillonnage.
- **Lumière.** Au-delà des volumes proches, un nuage se faisait de l'ombre à 70 m, puis plus rien avant plusieurs kilomètres. Deux prises vers le Soleil, à 40 et 550 m, donnent son ombre et la pente de son dessus : une bosse tournée vers le Soleil reçoit jusqu'à une fois et demie plus de lumière, l'autre face jusqu'à trois fois moins. Au fond du nuage, où la pente ne veut plus rien dire, l'effet s'efface.
- **Forme.** L'érosion des bords suivait l'épaisseur du nuage : une nappe mince gardait de gros galets ronds. Le pavé se plie maintenant à l'horizontale, à la largeur de ses bourgeons, et les nuages se groupent par bancs de quelques kilomètres.
- **Trame de points.** Après un saut dans l'air sûr, le rayon avançait d'une distance tirée au sort, jusqu'à 200 m : un sur douze enjambait une nappe mince. Cinquante mètres au plus. Défaut remis, `les_sauts_ne_ratent_aucun_nuage` échoue (pire carré 0,163 pour 0,12 permis). Une seconde cause au même endroit : un saut trop court pour atteindre le nuage était ensuite allongé au hasard, jusqu'à 1,3 fois, et pouvait le dépasser. La distance au bord borne maintenant le saut déjà tiré.
- **Puits alignés.** Dans les grandes nappes d'orage, de petits trous se répétaient tous les vingt-quatre kilomètres : des puits de trois kilomètres entre deux tours du pavé. Leur profondeur est bornée. L'écart à la référence tombe de 0,120 à 0,044 dans la vue de midi.
- **Mesures, M1 Max, 1 512 × 945, passe des corps, au plus court.** À 92 km 7,3 → 7,9 ms ; à 300 km 7,0 → 7,7 ; à 22 km 6,7 → 7,0 ; au-dessus de la couche 8,5 → 9,0.
- **Plaques.** La forme débordait du sommet mesuré et s'arrêtait net à la limite du calcul. Sa distance est maintenant bornée sous le sommet avant d'ajouter les bourgeons : ce sont eux qui dessinent le dessus. Les courbes de niveau visibles vers vingt kilomètres ont disparu avec elles.
- **Plus juste qu'avant.** Écart moyen à une image de 400 pas : 0,0108 → 0,0102 le matin, 0,0066 → 0,0051 à midi ; pire carré 0,090 → 0,056 et 0,043 → 0,037.
- **Essais.** Trois images de référence refaites, après les avoir regardées : `nuages`, `avion`, `sous-les-nuages`. Un seuil changé : un point noir se juge à la moitié de ses voisins au lieu de 0,6, parce qu'un bord de flocon isolé tombe à 0,58.
- **Rejeté.** Un toit abaissé entre les galets : superbe à cent kilomètres, plat et en courbes de niveau à dix. Une dérive de tout le pavé : elle étirait les nuages en filaments.
- **Descente dans l'application, 3 024 × 1 890**, images par seconde de l'orbite au sol et retour. À 100 % : 34, 32, 38, 30, 30. À 66 % : 68, 48, 71, 53, 61. À 100 %, le sol et la remontée sont donc au ras du plancher de trente.
- **Limites.** Au Soleil couchant, le liseré doré d'une crête lointaine se dessine en pointillés : un rayon sur deux passe par-dessus, son pas étant plus long que la crête. Resserrer ce pas n'en répare qu'une partie, pour 0,3 à 0,6 ms : rejeté. Piste : estimer la part du point couverte par la distance au bord, comme pour les ombres au sol. Mac mini et Direct3D 12 à mesurer.

## 2026-12-31 · J03 · Des horizons cuits là où ils comptent

- **Trouvé en mesurant, Mac mini M1.** Tout ce que coûtait en plus un tour rapide venait de la cuisson des horizons : 16,0 ms sans elle, comme une image fixe, 22,4 avec trois tuiles par image.
- **Une crête ne s'affine que si elle peut cacher le Soleil** : ni bien plus basse que lui, ni déjà au-dessus. L'horizon dépend donc aussi de la hauteur du Soleil : il se recuit quand sa direction a tourné de deux centièmes, plus seulement son azimut.
- **Les niveaux de réduction sont la moyenne du niveau fin**, au lieu d'une recherche de plus. Meilleures ombres au loin : là où les deux façons diffèrent, l'écart à la même vue calculée en double définition passe de 65 à 24 niveaux dans la vallée le matin, de 38 à 23 l'été.
- **Mesures, Mac mini M1, 1 920 × 1 080, `outils/tour.sh`, médianes, même tête avant et après.** Vite 34,0 → 31,8 ms ; vite sans nuages 22,3 → 21,0 ; sans changement quand la tête ne tourne pas ou tourne lentement (27,3 et 26,4). Surcoût du tour : 4,5 ms avec nuages, 5,4 sans.
- **À 66 % de définition**, même Mac : immobile 14,9 ms, vite 20,3. Descente à Chamonix dans l'application, images par seconde : 59,8 en orbite, 59,9 dans les nuages, 59,5 à l'arrivée, 59,0 en tournant au sol, 59,9 à la remontée. À 100 %, sur `03908f1` : 37,6, 36,4, 49,2, 30,9 et 30,3.
- **Premier lancement, M1** : créer tous les programmes prend 4,6 s, contre 14,9 à la suite ; 0,25 s ensuite.
- **Preuve.** `l_ombre_d_un_relief_a_sa_longueur`, à l'équateur un jour d'équinoxe : le Soleil y monte sans changer d'azimut. S'il monte sans que rien se recuise, l'ombre de 9 h mesure 308 m au lieu de 353, et l'essai échoue.
- **Prix.** Une limite d'ombre bouge d'un point au plus au premier plan, Soleil bas : les voisins d'un point affiné ne le sont pas toujours. Invisible agrandi quatre fois.
- **Limites.** Direct3D 12 par la CI seulement. Dans le film de mesure sans nuages, une image isolée prend une centaine de millisecondes, toujours la même : cause à chercher.

## 2026-12-31 · J03 · Premier lancement quatre fois plus court

- **Constat de la session Terre.** La toute première fois, macOS traduit chaque programme graphique, l'un après l'autre : 11 à 15 s de fenêtre vide. Ensuite il les garde.
- **Tous à la fois** (`programmes.rs`). Le moteur prépare la liste, l'hôte la mène sur ses cœurs (`equipe::ensemble`). Le moteur ne crée toujours aucun fil ; les essais font les mêmes travaux à la suite. Chaque travail surveille ses propres erreurs, wgpu les rendant au fil qui les fait.
- **Mesures, M1 Max, deux fois chacune**, une constante changée à chaque fois pour que macOS ne reconnaisse rien. À la suite : 17,6 et 15,1 s. Ensemble : 3,8 et 3,8 s. Lancements suivants : 0,30 → 0,24 s.
- **L'agrandissement, cinq fois moins cher.** Mesuré dans l'application, il prenait 4,2 ms à lui seul. Ses douze lectures passaient par des tableaux parcourus en boucle : elles se font maintenant quatre à la fois, et une zone unie s'arrête aux quatre voisins. 0,75 ms, même image à un dix-millième près.
- **Image entière en 3 024 × 1 890, M1 Max, au plus court**, à 100, 75, 66 et 50 % (remplace les chiffres de l'entrée suivante). Chamonix, à hauteur d'homme : 29,3 ms, 18,9, 14,8, 10,6. Tycho debout : 15,1, 9,4, 7,6, 5,3.
- **La descente dans l'application, à cette taille**, images par seconde de l'orbite au sol et retour, tête réunie avec la session Terre. À 100 % : Lune 64, 56, 40, 43, 48 ; Chamonix 36, 45, 45, 31, 35. À 66 % : Lune 119, 120, 94, 102, 112 ; Chamonix 64, 62, 91, 48, 66.
- **Limites.** Direct3D 12 et Mac mini à mesurer. Le calcul du volume d'air reste à part, 0,4 s.

## 2026-12-31 · J03 · Crêtes sans marches, définition au choix

- **Marches d'escalier sur les crêtes.** Le maillage donne quatre prises par point, mais deux endroits n'en gardaient qu'une. Sur la Lune, un point à cheval sur une crête et le sol derrière prenait la seule couleur du plus proche. Sur Terre, il collait à tout le point les nuages d'un seul côté : une montagne sombre se découpait sur le ciel, avec des points bleus. Chaque côté prend maintenant ce qui lui revient, lu chez le voisin qui le montre (principe de SRAA, NVIDIA 2011). Rien n'est redessiné.
- **Preuve.** `les_cretes_n_ont_pas_de_marches` compare aux mêmes vues calculées quatre fois plus grandes. Écart aux bords, en part du contraste : Lune 0,143, Terre 0,102. Défauts remis : 0,220 et 0,234. Temps inchangé sur M1 Max, à la mesure près.
- **Réglage « Définition de l'image »**, de 50 à 100 %. L'image se calcule plus petite, puis s'agrandit en suivant les contours : EASU, de FidelityFX Super Resolution 1 (AMD, MIT). Choisi parce qu'il tient en une passe sur M1 et Direct3D 12, sans vecteurs de mouvement ; MetalFX n'existe que sur Mac. Textes et instruments restent à la définition de l'écran. **100 % par défaut**, sans changer un point : la baisser est une décision de Sam.
- **Mesures, M1 Max, 3 024 × 1 890, image entière, au plus court**, à 100, 75, 66 et 50 %. Chamonix, à hauteur d'homme : 32,6 ms, 24,3, 20,0, 14,9. Tycho debout : 14,5, 12,6, 10,9, 8,6. Écart moyen à l'image pleine sur l'essai : 0,27 niveau à 75 %, 0,46 à 50 %.
- **Essayé sans gain** : couper `nuager` par des branches selon l'altitude.
- **Limites.** À 50 %, les petits cratères lointains disparaissent et les crêtes s'épaississent. Une crête à moins de 3 % de distance de ce qu'elle cache garde ses marches.

## 2026-12-31 · J03 · Un sol qui ne porte que ce qui sert

- **Trouvé en mesurant, Mac mini M1.** Une branche jamais prise coûte par sa seule présence dans le programme : la retirer rapporte, l'alléger ne rapporte rien. D'où des programmes de la Terre choisis à chaque image : quand tout le sol visible a ses tuiles, sans la carte de base ; quand aucune tuile de relief ne se fond, sans le fondu.
- **Le second sol, derrière une crête**, ne se dessine plus que sur les carrés de huit points qui en montrent un (`cretes.rs`). Il se calculait sur tout l'écran.
- **Une lecture au lieu de plusieurs** pour le masque de la mer au sol (`lire_large`) et pour le grain avec sa pente (`bruit::avec_pentes`).
- **Mesures, Mac mini M1, 1 920 × 1 080, `outils/tour.sh`, médianes de 90 images, même tête avant et après.** Immobile 31,3 → 26,6 ms ; lentement 29,4 → 25,3 ; vite 36,7 → 33,2 ; vite sans nuages 26,0 → 22,4 ; immobile sans nuages 20,0 → 15,6. Le tour rapide est au ras des 33,3 ms, pas en dessous : 32,6 et 33,2 selon le passage. Le surcoût du tour monte à 6,6 ms, sur 7 permis.
- **Défaut trouvé avant la livraison.** Le programme sans carte de base servait aussi quand une archive n'a pas de tuile à un endroit : la mer unie n'y est pas écrite, et 148 des 384 tuiles larges du relief manquent. De la forêt devenait de la mer. Dix vues comparées ne l'avaient pas montré. `le_sol_couvert_garde_son_image` compare au programme entier, au milieu d'un lieu et à cheval sur son bord ; défaut remis, il échoue.
- **Même image ?** Sur dix vues et un tour rapide, trois niveaux d'écart au plus, sauf dix-sept points d'une crête (quinze niveaux au pire), et sauf là où le grain inventé habille le sol (Himalaya, Var) : 0,3 à 0,4 niveau en moyenne, 34 au pire sur des points isolés, parce que la pente du grain est lue au lieu d'être calculée par différences.
- **Essai rejeté.** Trier toute l'image en carrés, plein sol d'un côté, ciel de l'autre : 2,4 ms de plus.
- **Coût au premier lancement.** Six programmes de plus. La toute première fois sur un M1, les créer tous prend 14,9 s contre 11,3 ; ensuite 0,29 s contre 0,27, macOS les garde. Les créer en parallèle ramène à 7,3 s, mesuré, pas encore fait.
- **Récolte** (`recolter.py`). Le service de l'IGN dit « couche inconnue » quand il refuse un débit : c'est maintenant un refus avec pause, pas une absence. Un arrêt à l'heure dite se voit.
- **Limites.** Direct3D 12 par la CI seulement, sans mesure de vitesse. Rien n'a été rejoué dans l'application.

## 2026-12-31 · J03 · Seconde relecture indépendante : ne pas clore, sept constats, tous repris

Relecture de `e496d70` par un autre agent, sans mes conclusions. Chaque constat est reproduit avant d'être corrigé, et son défaut remis fait échouer l'essai.

- **Plus d'image debout sur la Lune en Retina.** À 3 024 points de large, le sol demandait plus de 8 192 parcelles et un tampon refusé par WebGPU. Je ne mesurais qu'en 1 920 × 1 080. Trois corrections. Le tri à l'écran juge la boîte de la parcelle au lieu d'une sphère trois fois trop large. Un bloc n'est supposé que là où il y en a un. Et le nombre de parcelles a un plafond, quelle que soit l'image. Tycho debout : 3 630 parcelles → 500 en 1 920 × 1 080, 11 600 → 1 030 en Retina. La même image, au point près.
- **Éclipse de Lune claire en temps accéléré.** Le lissage ne suivait que la direction du Soleil. Il suit aussi l'avancée de l'ombre : 0,94 à 1,00 fois l'image seule, contre 1,9 à 8 426 en bleu.
- **Hauteur gardée fausse, et anneau flou autour du Mont-Blanc.** Une seule cause : la carte graphique cherche la tuile la plus fine par moitiés, donc suppose tous les niveaux présents. L'index porte maintenant une case à chaque niveau manquant, qui dit quelle tuile plus large lire. Défaut remis : 19,7 % des points. Derrière lui, un second : les ombres d'une tuile fine n'étaient pas refaites quand la large arrivait après elle.
- **Essais trop indulgents.** `reveil_a_l_heure` juge la médiane sur Mac. `pas_de_fente_entre_niveaux` passe de 60 à 1 000 tirages et la portée minimale de 7 à 7,5 côtés : la relecture avait trouvé un cas sur 75 000, il n'y en a plus sur 180 000. Onze défauts reliés au registre, `KR-1` à `KR-11`.
- **Affirmations corrigées.** Deux débits contradictoires dans ETAT. Les 23 Mio de hauteurs gardées n'étaient vrais qu'à Chamonix : la Lune en demandait 43 ; ils le sont partout en 1 920 × 1 080 depuis ce lot.
- **Retour d'une fenêtre cachée** : le temps d'absence ne compte plus comme une période.
- **En plus, l'exposition.** Compter les points par petits groupes au lieu d'écrire tous dans les mêmes casiers : 1,1 → 0,15 ms sur M1 Max, même image.
- **Mesures, M1 Max, 1 920 × 1 080, image entière.** Lune debout 5,9 → 4,8 ms au plus court, pieds 9,8 → 8,5. Chamonix, `outils/tour.sh`, médianes : immobile 13,1 → 12,0 ; vite 16,4 → 15,9 ; immobile sans nuages 8,4 → 7,0.
- **Limites.** Sol du processeur et de la carte graphique : sur 500 000 lieux, deux s'écartent de plus d'un centimètre, 25 cm au pire, sans doute au bord d'un bloc. Une couture droite se voit au bord des photos du Mont-Blanc. Jamais joué dans une vraie fenêtre à 90 ou 144 Hz.

## 2026-12-31 · J03 · La Lune sans escaliers, des blocs qui ressemblent à des blocs, un rythme juste

- **Lissage dans le temps du sol lunaire** (`lissage.rs`, `lisser.wgsl`). Un point d'image couvrait des bords d'ombre et des cailloux plus petits que lui : escaliers, scintillement au loin. Chaque image prend maintenant une prise un peu à côté et la réunit aux précédentes, ramenées à leur place. Le sol ne bouge pas : sa distance suffit à refuser une ancienne valeur, sans les réglages de voisinage des nuages. Un dixième de neuf par image en mouvement, jusqu'à trente-deux images réunies à l'arrêt.
- **L'éclat suit le regard.** Un sol poudreux renvoie la lumière selon l'angle entre le Soleil et l'œil : l'ancienne valeur est ramenée à l'angle d'aujourd'hui. Sans cela, l'essai voyait 7,8 % d'écart en mouvement ; 0,2 % maintenant, et 3,9 % si l'on oublie le chemin de la caméra.
- **Blocs.** Cinq épaules de plus entre le dessus et les flancs, une roche plus rugueuse que la poudre, plus ou moins claire selon le bloc. Leur ombre partait à 0,8 rayon du centre et dessinait une pointe de flèche : elle part du pied, à leur vraie largeur. Même forme au processeur, écart au GPU inchangé.
- **Taches turquoise.** Dans la carte de couleur, le rouge y tombe à 0,58 fois le vert. Or tout sol lunaire renvoie davantage le rouge que le bleu : la teinte est bornée à ce qu'un sol peut être.
- **Rythme** (relevé de la session Terre sur Mac mini). 63 images par seconde sur un écran à 60 : les heures sont maintenant exactes à tous les rythmes. Une marche à trois rafraîchissements sur 60 Hz, soit 20 images par seconde : le plancher se compte en temps, trente images par seconde. L'attente de la carte à l'envoi comptait comme du travail du processeur, jusqu'à 30 ms : elle a sa colonne.
- **Une règle cassée, puis réparée.** Le découpage à la vraie taille des mailles laissait une parcelle changer de forme trop tôt au bord d'une voisine, de 1 à 3 %, un cas sur mille. Mes tirages ne l'avaient pas vu, ceux de la CI oui. Portée minimale à 7 côtés au lieu de 6 : aucun cas sur vingt mille.
- **Mesures, Mac mini M1** (session Terre, sur `1d9a406`, avant ce lot). Lune debout 32,3 → 13,3 ms, en regardant ses pieds 44,4 → 23,5. Tour sur soi-même à Tycho, dans l'application : 18,3 → 50,0 images par seconde. Chamonix, `outils/tour.sh`, immobile 34,9 → 31,8, vite 38,4 → 36,6.
- **Descente jouée dans l'application, M1 Max, ce lot.** Images par seconde depuis l'orbite, à l'approche, à l'arrivée, en tournant au sol, à la remontée. Lune : 119, 120, 96, 100, 113 (90, 116, 71, 48, 69 avant). Chamonix : 76, 74, 85, 60, 61 (34 au sol avant). La cible de soixante est tenue sur tout ce trajet, niveau « équilibré ».
- **Une tuile qui arrive** laissait l'ancien sol lunaire visible une demi-seconde : le lissage ne garde alors que trois images. Vu par `le_sol_garde_suit_ses_tuiles`.
- **Textes lisibles sur un sol clair** : plus clairs, cernés de sombre.
- **Coût du lissage, M1 Max.** 0,6 ms debout, 0,9 en regardant ses pieds, 32 Mio en 1 920 × 1 080.
- **Limites.** La Terre n'est pas lissée ainsi : son sol se mêle à l'air et aux nuages. Direct3D 12 par la CI seulement.

## 2026-12-31 · J03 · Un sol calculé une fois

- **Trouvé en mesurant.** Debout sur la Lune, le détail inventé coûtait 15 ms sur 17, et presque tout dans la forme, pas dans la lumière : chaque sommet du maillage cherchait sa tuile, la lisait sur neuf points et y ajoutait douze tailles de cratères, à chaque image, pour un sol qui ne bouge pas.
- **Hauteurs gardées** (`hauteurs.rs`, `hauteurs.wgsl`). Une parcelle se calcule quand elle paraît, et se refait quand ce qu'elle lit change : tuile qui arrive, se fond, ou s'en va, voisine du bord comprise. Mémoire : 23 Mio pour 4 096 parcelles, un tour complet sur soi-même.
- **Mailles à leur vraie taille.** Une face de cube resserre ses mailles vers ses bords, jusqu'à cinq fois en surface dans un coin. Le découpage prenait partout celle du milieu : à Tycho, près d'une arête, cinq millions de triangles par image. La portée suit maintenant la taille d'ici, sans saut d'une face à l'autre.
- **Mesures, M1 Max, 1 920 × 1 080, passe des corps, au plus court.** Tycho debout : 13,4 → 4,1 ms. En regardant ses pieds : 17,0 → 7,3. Chamonix, `outils/tour.sh`, image entière en médiane : immobile 14,4 → 13,1 ; vite 17,8 → 16,4 ; immobile sans nuages 10,1 → 8,4.
- **Preuve.** `pas_de_fente_entre_niveaux` sur des lieux tirés au sort, avec la nouvelle portée. `le_sol_garde_suit_ses_tuiles` : après des tuiles arrivées une à une, le sol est le même que calculé d'un coup ; sans la surveillance des tuiles, l'essai échoue.
- **Limites.** Mac mini et Direct3D 12 à mesurer. Le tri de ce que l'image montre reste prudent pour les parcelles d'un mètre : il en garde environ deux fois trop.

## 2026-12-31 · J03 · Ciel sans marches, nuit lunaire, images à l'heure

- **Contribution.** Trois défauts trouvés par la mesure.
  - *Le ciel changeait par marches près du sommet de l'air.* `1 − exp(−x)` y soustrait deux nombres presque égaux : `x` vaut un dix-millionième, et un nombre de 32 bits n'avance alors que de 6·10⁻⁸. `part_sortie` (`air.wgsl`) développe la formule pour les petites épaisseurs, dans le ciel, le volume d'air et les tables.
  - *Une nuit éclairée par la seule Terre sortait presque blanche.* Le gain prévu pour les villes s'appliquait à un paysage uni. L'exposition distingue maintenant les deux par le rapport entre la luminance moyenne des points éclairés et celle qui commande. Chaque point se partage entre deux casiers de l'histogramme.
  - *L'attente entre deux images se réveillait trop tard*, d'un cinquième sur le Mac mini (relevé par la session Terre) : 36 ms au lieu de 33,3. `Horloge::attendre` dort par parts, puis veille la dernière demi-milliseconde. Au-dessous du rythme de l'écran, les heures se suivent sans cumuler les retards.
- Le cadran donne aussi la hauteur au-dessus du sol sous 20 km, et des mètres quand il le faut. Il affichait « −2 km » debout sur la Lune.
- **Preuve.** À 86,7 km, regard vers le haut, 9 m de plus changeaient la lumière du ciel de 6,0 %. Après correction : 0,4 % au pire de 300 m à 200 km. L'essai existant ne le voyait pas : une étoile écrêtée y pesait plus que tout le ciel. Il écarte maintenant le millième le plus brillant et borne l'exposition à part. Clair de Terre : gris médian 222 sur 255 avant, refusé par le nouvel essai `le_clair_de_terre_reste_une_nuit`. Les douze vues de référence bougent de moins de 0,5 niveau. Attente de 25 ms : moins de 1 ms de retard, essai `reveil_a_l_heure`.
- **CI Linux corrigée.** `le_meme_sol_que_le_gpu` cherchait une carte graphique là où il n'y en a pas. Même garde que les autres essais du moteur.
- **Limites.** Le gain de l'attente précise reste à mesurer sur le Mac mini. Sous le rythme de l'écran, rien ne cale les images sur ses rafraîchissements : wgpu n'en donne pas l'heure.

## 2026-12-31 · J03 · Le paysage reste net quand on tourne la tête

- **Défaut principal, à la session Terre, présent depuis le premier relief.** Une tuile plus fine doit paraître peu à peu par-dessus celle qu'elle remplace. Le programme cherchait la tuile d'avant avec un test toujours faux : l'image repartait de la carte de base, à des kilomètres par point, à chaque niveau. En tournant, quatre éclairs de flou de suite. La Lune avait le même.
- **Un second derrière lui.** Deux niveaux arrivés ensemble : le plus fin se fondait avec l'intermédiaire, que personne n'avait vu. Chacun part maintenant de ce qui était à l'écran (`Fines::remplacee`), et tous se fondent en même temps.
- **Tuiles masquées** (`terrain::visibles`). Au sol à Chamonix, une vue demandait 269 à 345 tuiles de relief pour 256 places : il en manquait sans bouger. Celles qu'une crête cache à coup sûr ne sont plus demandées : 152 à 229. Même calcul que pour les parcelles, éprouvé par le même essai.
- **Débit.** Huit tuiles posées par image au lieu de quatre, trois horizons cuits au lieu de deux, 512 places pour la couleur d'un lieu au mètre. Demander plus de tuiles d'avance ne changeait rien. Un fondu se presse, 0,1 s au lieu de 0,3, quand une tuile plus fine attend derrière.
- **Mesure, Mac mini M1, tuiles servies au rythme du jeu à 30 images par seconde** (`outils/flou.sh`, nouveau). Niveaux de détail manquants en médiane, 1 voulant dire deux fois trop flou. Tour complet en dix secondes : couleur 1,63 avant, 0,43 après ; relief 1,02 et 0,36. Quart de tour en cinq secondes : 0,61 et 0,08 ; 0,34 et 0,10. La note « avant » compte un fondu depuis sa mère, la note « après » depuis ce qui était à l'écran.
- **Regardé.** La même image d'un tour avant, après, et toutes tuiles chargées : le grain de la forêt manquait avant, il y est après.
- **Coût, Mac mini M1**, `outils/tour.sh`, médianes : vite 38,4 ms contre 39,8 sur la même branche avant ces corrections, vite sans nuages 28,8 contre 29,6. Le tri des tuiles rend ce que prend la troisième cuisson. Processeur, choisir et poser les tuiles : 4,1 ms par image contre 3,4 pendant le tour rapide. Mémoire graphique : 89 Mio de plus, 1 658 en tout.
- **Preuve.** `un_fondu_part_de_la_tuile_d_avant` : sur un sol rouge couvert de tuiles vertes, le rouge tombait de 23 461 à 1 335 au début du fondu ; il y reste, 24 011.
- **Limites.** Au pied de la caméra, la photo n'a qu'un point tous les 30 cm : le sol y reste flou, même tout chargé. Au pire moment d'un tour rapide, il manque encore un niveau.

## 2026-12-31 · J03 · Mêmes nuages sur toute carte graphique, et la Lune jouée d'un trait

- **Défaut trouvé par la CI.** Sous Direct3D 12, 33 essais sur 34 : deux vues proches montraient les mêmes nuages, mais pas la même forme. 8,5 % des points à plus de huit niveaux.
- **Fausse piste.** L'interpolation à 256 crans des cartes de nuages : refaite à la main, elle ne change que 0,3 niveau.
- **Cause prouvée.** La norme de WGSL permet à `atan` deux dix-millièmes d'erreur, un kilomètre au rayon de la Terre : le pavé des nuages n'était pas au même endroit. Une arctangente écrite ici, juste à deux centimillionièmes près, ramène ces écarts à 2,5 et 1,3 %. Celle du Mac était déjà bonne.
- **Aussi.** La place dans toutes les cartes de base passe par elle.
- **L'essai juge maintenant la forme**, par carrés de dix points au lieu de quatre : le contour d'un nuage bouge encore d'un point d'une carte à l'autre. L'ancien défaut y donnait 5,4 et 6,7 % pour 1 % permis.
- **Descente jouée sur la Lune**, `outils/descente.sh … lune`, M1 Max : 90 images par seconde depuis l'orbite, 116 à l'approche, 71 à l'arrivée, 48 en tournant sur soi-même, 69 à la remontée. Aucun trou, horizon droit.
- **Cuisson étalée réunie.** Tourner la tête vite au sol, M1 Max, médianes : 26,0 → 17,2 ms, pour 14,0 immobile.
- **Limites.** À reconfirmer sous Direct3D 12 et sur Mac mini.

## 2026-12-31 · J03 · La Lune jusqu'au sol

- **Avant.** La caméra s'arrêtait à 15 km de la Lune. Le relief se cherchait rayon par rayon, en simple précision, soit dix centimètres d'arrondi, sans sol connu sous la caméra.
- **Choix, après confrontation.** Black Hole GPU sème cratères et blocs dans des grilles emboîtées, tracées sur la face du cube, avec les mêmes hauteurs au processeur : principe repris, code neuf. À l'équilibre, les petits cratères suivent une loi en D⁻² ([Minton et al., 2019](https://arxiv.org/pdf/1902.07746)) : autant de surface à chaque taille. Aucun moteur en temps réel publié ne combine cela avec les relevés, à ma connaissance.
- **Changé.** La Lune passe au sol en triangles de la Terre, avec ses horizons cuits par tuile. Le parcours par rayon ne sert plus qu'à un astre lointain vu à la loupe. Sous 167 m, `regolithe.wgsl` invente douze tailles de cratères, trois de blocs et six d'ondulations, accrochées au lieu.
- **Ombres proches sans parcours.** Le bord d'un cratère est un cercle : le chemin vers le Soleil le coupe en un point connu. 24 ms deviennent 6.
- **On se pose sur ce que l'on voit.** `regolithe.rs` refait le même sol au processeur. Écart au GPU sur 4 000 lieux : 3 millièmes de millimètre en médiane, moins de 22 pour 99 % d'entre eux. C'est aussi ce sol qui portera les contacts physiques.
- **Trouvé en chemin.** Une carte graphique n'interpole une image qu'avec 256 crans entre deux points : sur un relevé à 167 m, le sol montait en marches de 65 cm. Le relief agrandi se lit maintenant sur neuf points, par une courbe à pente continue, sur la Terre aussi.
- **Mesures, M1 Max, 1 920 × 1 080, passe des corps, au plus court, Tycho.** 100 km : 12,9 → 3,3 ms. 10 km : 13,6 → 3,2. 1 km : 4,1. 100 m : 5,5. Debout : 13,6, et 16 en regardant ses pieds. Mer de la Tranquillité, debout : 9,6.
- **Preuves.** `le_meme_sol_que_le_gpu`, `un_sol_plausible` (aucune marche, dans les deux sens), `on_se_pose_sur_la_lune` : sol sans trou debout, défaut vu 1,9 m plus bas. Deux références de la Lune refaites, seul le contour change : quatre prises par point au lieu d'une estimation.
- **Mes erreurs.** Un essai de continuité qui ne marchait que dans un sens n'a rien vu. La lumière renvoyée par le sol ignorait l'éclipse : `lune_eclipsee_rouge` l'a refusée.
- **Limites.** Mac mini et Direct3D 12 pas mesurés. Les fins traits d'ombre au loin ne sont pas adoucis. Pas de couleur sous 83 m autre qu'une variation inventée. Les sites d'atterrissage ont des relevés publics à quelques mètres, pour J05.

## 2026-12-31 · J03 · Tourner la tête au sol coûte 12 ms, et un rythme qui oublie ses échecs

- **Trouvé.** Descente rejouée avec un vrai tour complet : 34 images par seconde pendant le tour, contre 60 à l'arrêt. `outils/tour.sh`, M1 Max, 1 920 × 1 080, niveau « équilibré » : immobile 13,4 ms, tour lent 13,5, tour à 36° par seconde 26,0. Sans nuages : 8,5 et 21,0.
- **Cause prouvée.** Chaque tuile de sol découverte calcule son horizon et sa part de ciel, deux tuiles par image, 5,5 ms chacune. Avec une seule, le tour tombe à 20,6 ms. Correction confiée à la session Terre : étaler ce calcul.
- **Rythme.** Remonté en orbite, le jeu restait à 30 images par seconde alors que l'image ne coûtait plus que 8 ms : il se souvenait des échecs du sol. Un échec s'oublie quand la scène devient deux fois plus légère, et la remontée va droit au bon rythme. Fin de la descente : 30 puis 59 images par seconde. Essai : `un_echec_s_oublie_quand_la_scene_s_allege`.
- **Limites.** Le tour au sol reste à 34 images par seconde jusqu'à la correction.

## 2026-12-31 · J03 · Tourner la tête au sol : préparer une tuile coûte dix fois moins

- **Défaut, trouvé par la session mère en jouant la descente.** Au sol, tourner vite faisait tomber le jeu de 60 à 30 ou 40 images par seconde. Chaque tuile de relief qui arrive fait calculer son horizon vers le Soleil et sa part de ciel : 5,6 ms par tuile sur M1 Max, 17 sur Mac mini M1, deux par image. Prouvé sur les deux machines en baissant le nombre de cuissons par image.
- **Étaler n'aurait pas suffi.** Pendant un tour complet, jusqu'à 166 tuiles attendaient déjà leur horizon : moins par image, c'était un sol flou plus longtemps. Il fallait baisser le prix.
- **Correction** (`horizon.wgsl`). L'horizon lointain varie lentement d'un point à l'autre : il se cherche un point sur quatre dans chaque sens, puis se corrige de la hauteur exacte du point. La part de ciel se finit un point sur deux. Seuls les 32 points voisins se lisent à pleine finesse, dans la tuile elle-même, sans chercher dans la table. Une tuile sortie du champ ne se prépare plus.
- **Mesure, Mac mini M1, 1 920 × 1 080, `outils/tour.sh`, médianes.** Tour rapide : 68,6 ms avant, 38,1 après, pour 34,6 immobile. Sans nuages : 57,8 avant, 27,0 après, pour 23,5 immobile. Soit 3,5 ms de surcoût au lieu de 34. M1 Max à mesurer.
- **Images.** Comparées à un horizon cinq fois plus dense, points de l'image à plus de 8 niveaux d'écart : vallée le soir 0,63 % contre 1,13 avec l'ancien calcul, vallée l'été 0,73 contre 1,31, Himalaya 0,80 contre 0,77, au sol le matin moins de 0,01 dans les deux cas. L'ancien calcul lisait parfois une tuile plus grossière que celle affichée. Ce n'est donc pas la même image au point près.
- **Fausses pistes.** Une crête lue à la largeur de la grille raccourcissait les ombres ; une lecture large au bord d'une tuile revenait par le bord opposé et y traçait une ligne. Les deux sont corrigées.
- **Preuves.** `les_tuiles_qui_arrivent_tiennent_dans_leur_budget` : 7,3 à 8,5 ms par image pendant l'arrivée pour 5,1 à 5,3 au repos ; l'ancien calcul, 38,6 pour 4,6, est refusé. 35 essais de scène sur 35 sur Metal. `tour.sh` échoue au-delà de 6 ms de surcoût. `l_ombre_d_un_relief_a_sa_longueur` tient toujours.
- **Limites.** L'essai de budget ne dit rien en rendu logiciel. Pendant un tour rapide, des tuiles attendent encore. Sur Mac mini, cette vue avec nuages dépasse déjà 33,3 ms immobile.

## 2026-12-31 · J03 · Un vrai cap : au sol, l'horizon reste droit

- **Trouvé en jouant la descente.** Arrivé au sol, tourner la tête penchait l'horizon jusqu'à le mettre debout. Les deux angles du regard étaient comptés depuis la verticale : face à l'horizon, l'un des deux ne tournait plus que l'image sur elle-même.
- **Changé.** La vue a un cap. Au-dessus de 1 300 km rien ne change ; au-dessous de 190, un geste horizontal tourne autour de la verticale ; entre les deux, l'image se redresse sans que le regard soit détourné. On lève les yeux jusqu'au zénith, et non plus seulement jusqu'à l'horizon. Tirer le sol vers soi fait avancer droit devant, quel que soit le cap et la latitude.
- **Parties enregistrées.** Une partie sans cap se rouvre le nord en haut, avec la même image. Un cap abîmé est refusé.
- **Preuves.** `l_horizon_reste_droit_au_sol`, sur une descente et un tour complet, échoue sans le redressement. `un_cap_absent_vaut_le_nord`.
- **Limites.** Le regard posé sur un autre corps garde l'ancienne règle. Après un tour au sol, on remonte en orbite sans retrouver le nord en haut : viser le corps le remet.

## 2026-12-31 · J03 · Rythme des images, et crêtes devant les nuages

- **Rythme.** Le GPU baisse son horloge quand il est peu chargé : la même image prend 10 à 13 ms, ou 20 à 24. L'ancien régulateur jugeait sur ce temps et restait bloqué à 30 images par seconde. Il juge maintenant sur les images montrées en retard, et essaie de temps en temps le rythme supérieur. Descente jouée sur M1 Max, images par seconde avant puis après : orbite 45,5 et 47,5, nuages 33,5 et 41,1, arrivée 38,2 et 52,3, au sol 47,5 et 63,7, remontée 33,5 et 63,8.
- **Descente.** De 16 000 km à hauteur d'homme dans la vallée de Chamonix, et retour, sans coupure, avec l'archive de relief.
- **Crêtes.** En mouvement, un escalier longeait les montagnes devant les nuages : le ciel et la montagne se mélangeaient d'une image à l'autre. Un point ne se mélange plus qu'avec ceux de son espèce, à distance semblable. Film de 60 images dans la vallée : escalier disparu, coût inchangé, 8,2 ms.
- **Mac mini M1 au niveau « équilibré », `7149105`, 1 920 × 1 080, image entière, mesuré par la session Terre**, au plus court et médiane des deux passages. Vallée 29,2 à 29,6 et 29,9 à 30,6 ms ; avion 24,1 à 25,6 et 25,7 à 26,5 ; orbite 22,0 à 22,4 et 23,0 à 23,3 ; ciel à deux nappes 16,8 à 17,3 et 18. Les quatre vues tiennent sous 33,3 ms.
- **Limites.** Mesures sans fenêtre sur Mac mini : la descente entière n'y a pas été jouée. Pas d'essai automatique des crêtes. Le bord d'une crête n'est pas encore adouci : il montre ses points.

## 2026-12-31 · J03 · Nuages et relief réunis

- **Réuni.** La branche du relief (`be3f7d9`) et celle des nuages (`7059b01`). Conflits : des imports, le journal, sept images de référence refaites puis regardées. L'ombre des nuages garde un seul appel dans le programme de la Terre, comme Windows l'exige.
- **Preuves.** 34 essais de scène sur 34 sur Metal. Raccord entre nappe et volume : 0,990, 1,096, 0,997 et 0,968. Air sous les nuages : 28 % de lumière en moins, contre 31 avant, la lumière diffuse du relief comprise.
- **Limites.** Direct3D 12 et Mac mini à confirmer sur cette réunion.

## 2026-12-31 · J03 · Le jeu s'endormait, et une descente jouée dans l'application

- **Trouvé en jouant la première descente dans la vraie fenêtre.** Au bout de 26 secondes, le jeu tombait de 115 à 9 images par seconde, sur Terre immobile comme en mouvement, et y restait. macOS endort une application dont la fenêtre n'a pas le clavier : priorité 4 au lieu de l'ordinaire, processeur presque au repos.
- **Corrigé.** Le jeu déclare un travail en temps réel tant qu'il tourne (`veille.rs`). 114,7 images par seconde pendant 45 secondes. La mise en veille de l'écran reste permise.
- **Conséquence.** Tout relevé de plus de 26 secondes fait dans la fenêtre sans le clavier est suspect. Les mesures de `kerr-capture`, sans fenêtre, ne sont pas concernées.
- **Aller au-dessus d'un lieu.** Commande `lieu <longitude> <latitude>`, en coordonnées de carte. Confondre la latitude d'une carte et l'angle au centre manquerait le lieu de 21 km : `un_lieu_se_rejoint`.
- **`outils/descente.sh`.** De l'orbite au sol et retour, avec bandeau, captures et bilan par altitude. Sans l'archive de relief, la caméra s'arrête à 100 km : prévu, à rejouer avec elle.
- **Limites.** Pas d'essai automatique de la mise en veille : il faudrait une fenêtre et une minute. `outils/reference.sh` et `outils/descente.sh` la verraient.

## 2026-12-31 · J03 · Semis de points dans une nappe basse, cause non trouvée

- **Vu.** De l'orbite, au bord des tours, de petits points sombres en grille dans une nappe basse et pleine. Ils existaient avant les deux nappes. À l'arrêt ils s'effacent en une seconde, et ils disparaissent avec cinq fois plus de pas.
- **Établi.** La grille est celle du tirage au sort des rayons. Un rayon fautif touche la nappe mais n'en arrête que la moitié. La zone a des bords droits, comme les cases de bornes.
- **Écarté par essai.** Budget de pas épuisé, saut par-dessus la nappe, pas qui grandissent trop vite, distance libre trop grande. Aucun ne change l'image.
- **Corrigé en chemin, sans effet sur ce défaut.** La borne basse d'une région pouvait dépasser le sommet d'une nappe voisine, contrairement à ce qu'elle promet. Essai : `une_base_ne_depasse_pas_le_sommet`. Les volumes proches descendent parfois plus bas, à qualité égale contre le calcul dense. Trois images de référence refaites.

## 2026-12-31 · J03 · Où passe le temps des nuages, et le niveau de départ

- **Mesuré, M1 Max, 1 920 × 1 080, passe des corps, au plus court.** Avion 17,9 ms : marche des rayons 12 à 13, réunion des images 0,6, ombres des nuages 1 à 3, sol et air le reste. Sans nuages : 4,4.
- **Un point sur seize au lieu d'un sur neuf.** Avion 17,9 → 13,3 ms, sol 17,4 → 11,9, orbite 12,3 → 10,5. Écart à une image entière après 48 images de mouvement, en niveaux sur 255 : vol 2,01 → 2,06, tête qui tourne vite 1,58 → 1,82, sous les nuages 1,83 → 1,94. Côte à côte, je ne vois pas la différence.
- **Changé.** Le jeu démarre au niveau « équilibré », qui faisait déjà cela (D-038). Un réglage enregistré reste le sien.
- **Limites.** Mac mini pas encore mesuré à ce niveau. `kerr-capture` et les essais gardent « beau ».

## 2026-12-31 · J03 · Deux nappes de nuages l'une sur l'autre

- **Avant.** Là où une nappe basse touche une nappe haute, la carte passe de l'une à l'autre en pente. Le moteur y tendait un rideau : arches, filets verticaux, plafonds affaissés. C'est aussi l'origine des filets du cirrus que je cherchais.
- **Changé.** Une petite carte dit, autour de chaque point, le plus bas et le plus haut sommet (`bornes::nappes`, une lecture de plus). Quand ils s'écartent plus que l'épaisseur du nuage, chaque nappe garde sa hauteur, se prolonge au-dessus ou au-dessous de l'autre, puis s'efface. Ailleurs, rien ne change.
- **Résultat.** Orages avec de vraies tours, ciels couverts à plusieurs étages, reliefs lisibles de l'orbite. Au raccord entre orbite et volume, l'écart de lumière passe de 2, 12, 5 et 5 % à 1, 10, 0 et 3 % : la vue qui passait de justesse ne le fait plus.
- **Coût, M1 Max, 1 920 × 1 080, image entière, au plus court, A B B A.** Avion 18,6 et 18,7 ms avant, 18,9 et 18,8 après. Sol 18,5 et 18,7, puis 18,5 et 18,7. Orbite 12,5 et 13,9, puis 13,4 et 13,3. Ciel à deux nappes serrées 20,7 et 21,5, puis 27,4 deux fois.
- **Trouvé en chemin.** Une ligne droite de lumière au milieu du ciel au couchant : le dernier demi-pas vers le Soleil était oublié en sortant d'un petit volume. Le défaut existait avant.
- **Mes erreurs.** Un saut d'une nappe enjambait l'autre : jusqu'à 18 % de lumière perdue, vu par l'essai du raccord. Une nappe d'épaisseur nulle au ras de la mer rendait des points indéfinis, vus à l'œil et non par les essais : leurs cartes réduites n'ont pas de tels bords.
- **Essais.** `deux_nappes_restent_dans_les_bornes` échoue sans l'élargissement des bornes. `les_bords_de_nappes_restent_definis` compte 2 593 points fautifs avec le défaut, zéro sans. Lui et `les_sauts_ne_ratent_aucun_nuage` lisent maintenant les vraies cartes fines. `le_ciel_tient_du_sol_a_l_orbite` refuse une image noire.
- **Essayé et écarté.** Pencher les colonnes avec le vent : presque rien ne change. Effacer la pente : la moitié du ciel couvert disparaît. Couper net au milieu : des bords carrés et des orages en miettes.
- **Limites.** Le ciel à deux nappes serrées coûte 6 ms de plus sur M1 Max. Mac mini pas mesuré : cette vue y dépasse sans doute 33,3 ms, et les dépassait sans doute déjà. En finesse basse, celle des essais, des trous régulièrement espacés se voient dans les nappes ; ils existaient avant.

## 2026-12-31 · J03 · Clair de Lune éclipsé, essais près du sol partout, registre des preuves

- **Défaut trouvé.** Pendant une éclipse totale, la Lune était rouge dans le ciel mais n'éclairait plus rien : sol et nuages de la Terre à zéro. Le calcul ne gardait que la lumière directe du Soleil, prise au centre de la Lune.
- **Corrigé.** La lumière reçue est une moyenne sur 64 lieux du disque : ce qui passe à côté de la Terre, plus la lueur rouge que courbe son air. Une éclipse partielle baisse donc le clair de Lune peu à peu. La même table sert à dessiner la Lune et à calculer ce qu'elle renvoie.
- **Preuve.** `le_clair_de_lune_s_eteint_dans_l_eclipse`, 31 décembre 2028, océan Indien, avec et sans nuages : il reste entre un millième et un cent-millionième du vert de la pleine Lune, et le rouge domine. Avant la correction, l'image était à zéro exactement.
- **Constat H, près du sol sous Direct3D 12.** Trois essais sortaient aussitôt en rendu logiciel, et passaient donc sans rien regarder. Ils y tournent maintenant, celui des ombres rasantes sur une image seize fois plus petite. Deux vues basses, en avion et sous les nuages, rejoignent les images communes : douze en tout. `KERR_LENT=1` rejoue ces parcours courts sur une vraie carte.
- **Un essai regardait un ciel vide.** La vue « du sol, matin » de `les_sauts_ne_ratent_aucun_nuage` n'avait aucun nuage : écart nul avec ou sans défaut. Elle regarde maintenant sous un cumulus.
- **Registre des preuves.** Dix-sept lignes pour J03, chacune avec ce qu'elle ne prouve pas. Sans preuve encore : le semis gris des petits nuages de nuit (DG-1447) et les points blancs du ciel de jour (DG-1716).
- **Preuves.** 30 essais de scène sur 30 sur Metal.
- **Mac mini M1, `0f33d59`, 1 920 × 1 080, image entière, mesuré par la session Terre**, deux passages, au plus court (médiane). Avion 30,8 et 30,6 ms (33,5 et 34,4), vallée 32,6 et 32,6 (33,1 et 33,3), orbite 25,8 et 25,8 (26,6 et 26,4). Sa version sans les pas rasants : avion 32,6 et 33,5 (35,7 et 34,9). La médiane en avion bouge trop d'un passage à l'autre pour conclure : elle reste à 33,3 ou un peu au-dessus.
- **Limites.** Rien de ceci n'a tourné sous Direct3D 12 : la première image y bloque en rendu logiciel depuis la réunion des nuages et du relief. Cause trouvée par la session Terre, correction en essai. La lumière des étoiles et du ciel nocturne n'éclaire pas encore le sol : une nuit d'éclipse totale est plus noire ici qu'en vrai.

## 2026-12-31 · J03 · Contre-revue : six constats corrigés, et une milliseconde rendue en avion

- **Contre-revue indépendante : « ne pas clore ».** Quatorze constats, A à N. Les miens ici : C, D, I, J, K, L. La session Terre traite A, B, E, F, G, M et N. H (essais près du sol sous Direct3D 12), les contradictions d'ETAT et le registre des preuves suivent.
- **C, relevé de référence trop crédule.** `outils/reference.sh` publiait un relevé même si le programme s'arrêtait en erreur, perdait le GPU, passait sous une autre fenêtre ou sautait une phase. Il le refuse maintenant. Essai : `outils/controle/tests/reference.rs`, un relevé sain accepté, un défaut de chaque sorte refusé.
- **D, volumes de nuages mélangés.** Un volume calculé d'un coup pouvait laisser en route celui qui se préparait, à cheval sur deux endroits. La décision est isolée dans une fonction pure, `prevoir`. Essai : `un_volume_ne_lit_que_son_brouillon`, qui échoue sans la correction.
- **I, ordre des calculs.** La lueur du ciel passe avant les volumes qui la lisent, puis l'air. Une coupe avait une image de retard.
- **L, ombres lues dans le mauvais volume.** Les trois volumes n'ont pas la même base, et l'ombre au sol supposait celle du premier. Chacun lit la sienne (`relire_vers`).
- **J et K.** Licence MIT de cloud-lab reproduite dans `AVIS-TIERS.md`. En-tête du moteur remis d'accord avec le code.
- **Mémoire dite en entier.** `kerr-capture` annonce aussi les volumes et images de travail : scène 1 001 Mio en finesse par défaut, plus 308 Mio en 1 920 × 1 080. L'ancien chiffre de 660 Mio ne comptait ni les uns ni les tuiles actuelles.
- **Allégé.** Au loin, le plus grand pas dépend de la pente du rayon : 1 200 m s'il rase la couche, 350 m s'il plonge dedans. L'air prend une à quatre lectures d'ombre selon l'épaisseur de sa tranche, aucune au-dessus des nuages. M1 Max, 1 920 × 1 080, passe des corps, en médiane : avion 18,75 → 17,95 ms, sol 18,6 → 18,1, orbite inchangée. Écart à une référence dense, vue de 17 km : 1,83 → 2,08 niveaux sur 255, sans différence visible côte à côte.
- **Preuves.** 29 essais de scène sur 29 sur Metal. Références `limbe` et `nuages` refaites après les avoir regardées.
- **Limites.** Mac mini à remesurer : l'avion y était à 33,2 et 33,7 ms, au-dessus des 33,3 permis. Le raccord entre nappe et volume « Atlantique, matin » vaut 1,118 pour une limite de 1,12 : il passe de justesse.

## 2026-12-31 · J03 · Les nuages font de l'ombre dans l'air

- **Avant.** L'air placé sous une couche recevait tout le Soleil : un voile bleu devant les nuages sombres, et une lueur du Soleil en plein ciel couvert.
- **Changé.** Le volume d'air (`aerien.wgsl`) lit à chaque tranche la lumière que les nuages laissent passer, déjà rangée dans leurs volumes. Quatre prises par tranche, un flou à sa mesure. L'effet se fond quand les tranches dépassent quelques kilomètres, puis entre 300 et 800 km d'altitude, avant la nappe lointaine. Interrupteur à lui : « Ombres des nuages dans l'air », `sans=ombres-air`.
- **Preuve.** `l_air_est_a_l_ombre_sous_les_nuages` : sous un ciel couvert, la lumière médiane baisse de 31 %. À 19 km, au-dessus de tout, elle ne bouge pas (1,0001). M1 Max, 1 920 × 1 080, image entière : avion 26,3 → 26,7 ms, sol 21,5 → 21,2, dans le bruit.
- **Défaut trouvé en chemin.** Une teinte violette en plaques au loin : à la première image, l'air se calculait avant les nuages, donc sans leur ombre. Il vient maintenant après.
- **Limites.** Les volumes d'air ont 64 crans en azimut : pas de rayon fin. Par temps clair, l'air d'altitude porte peu d'aérosols et l'effet reste discret. Mac mini pas mesuré.
## 2026-12-31 · J03 · Un essai trop lourd sous Windows faisait échouer les vingt suivants

- **Défaut.** La correction précédente passait sous Windows essai par essai, avec 200 s d'attente laissées au GPU pour le diagnostic. La suite entière, avec les 20 s du jeu, échouait : 10 essais de scène sur 31. J'avais annoncé Windows corrigé trop tôt. `l_ombre_d_un_relief_a_sa_longueur` cuit d'un coup l'horizon de dizaines de tuiles, trop pour un processeur en 20 s, puis laissait son décor dans le banc commun. Aucune image n'était fausse.
- **Correction.** L'attente passe à 120 s quand le processeur dessine à la place d'une carte ; elle reste à 20 s sur une vraie carte. Un essai qui échoue rend un banc remis à neuf. Quatre essais du sol perdent des étapes en rendu logiciel, à seuils égaux : 5 vues d'air sur 30, 4 vues de programmes sur 6, une heure d'ombre sur 2, un lieu au mètre sur 3.
- **Preuve.** 31 sur 31 sur WARP, en cinq parts sur cinq machines, avec l'attente définitive. 31 sur 31 sur Mac mini.
- **Limites.** Ces essais ajoutent environ sept minutes à la CI de Windows. `nuages.png` y est à 0,498 % de points au-delà de huit niveaux pour 0,5 permis : la prochaine retouche des nuages peut le franchir sans défaut réel.

## 2026-12-31 · J03 · Sous Windows, le sol proche était noir

- **Défaut.** Près du sol, le rendu logiciel de Windows (WARP) dessinait un ciel juste et un sol entièrement noir. Le Mac n'en montrait rien. Six machines hébergées, un réglage éteint à la fois, puis chaque valeur écrite une à une : les entrées de `relief_ici` étaient justes, sa sortie n'était pas un nombre. La même formule écrite de cinq autres façons donnait cinq nombres faux.
- **Correction.** `relief_ici` n'a plus qu'une sortie, et la carte de base s'y mesure à un seul endroit (`pente_de_base`, sans chercher de tuile là où aucune n'ajoute rien). La recherche du niveau présent a un nombre de pas borné. Sur Mac, les valeurs contrôlées sont les mêmes au dernier chiffre ; sous Windows, elles s'en écartent de 2 % au plus. Quel passage le traducteur de Direct3D comprenait mal reste inconnu : c'est la réécriture entière qui a réglé le défaut.
- **Première image qui ne finissait pas.** Mon entrée précédente disait la recherche d'ombre des nuages réduite à un seul appel : cela ne suffisait pas. La passe pleine n'en contient plus du tout et lit l'ombre de la passe réduite. L'ombre des nuages est un peu plus douce tout au bord de la Terre : `eclipse.png` refaite, 0,502 % des points au-delà de huit niveaux pour 0,5 permis, comparée à l'œil.
- **Débordement.** `Regard::sous` décalait un rang de tuile de seize bits sur seize. Les essais de Windows l'ont arrêté, le calcul se fait en 32 bits.
- **Mesure, Mac mini M1, 1 920 × 1 080, GPU, au plus court (médiane), deux passages.** Vallée 31,2 ms (31,6 à 32,0), orbite 24,3 à 24,9 (25,5), avion 31,3 à 31,7 (33,8 à 34,1). L'avion dépasse encore 33,3 ms en médiane.
- **Limite.** WARP atteste un résultat, pas une vitesse. Aucune carte graphique de Windows n'a dessiné ce sol.

## 2026-12-31 · J03 · Ombres du relief à leur longueur, sol sous la mer, Windows

- **Ombres trop courtes.** Aucun essai ne chargeait de tuile de relief sur le GPU, la contre-revue l'a relevé. Le premier (`l_ombre_d_un_relief_a_sa_longueur`, un mur de 500 m) a trouvé deux défauts. La recherche de l'horizon avançait de 39 % à chaque pas et enjambait une crête étroite : 590 m d'ombre pour 864 attendus, 834 maintenant qu'elle s'affine autour de la crête. Et aucune ombre du relief n'existait au-dessus de 37° de Soleil : l'horizon cuit va maintenant jusqu'à 86°.
- **Sous le niveau de la mer.** Au bord de la mer Morte ou de la Caspienne, le sol en triangles et les tuiles disparaissaient. `sous_le_niveau_de_la_mer`.
- **Une tuile illisible** était abandonnée jusqu'à la fin de la partie. Elle revient après deux secondes, puis de plus en plus rarement. `une_tuile_refusee_revient`.
- **Chronomètre.** La cuisson des horizons n'était pas comptée dans le temps GPU de l'image. Elle l'est.
- **Windows bloqué.** Le rendu logiciel de la CI ne finissait plus la première image. Situé par six machines en parallèle, étape par étape et commit par commit : le programme complet contenait plusieurs copies de la recherche d'ombre des nuages. Elle s'appelle maintenant à un seul endroit.

## 2026-12-31 · J03 · Le sol tient quand on enregistre, quand on vise et aux pôles

Trois défauts reproduits par la contre-revue de J03.

- **Partie rouverte à cent kilomètres.** Enregistrée au ras du sol, elle remontait au plancher de la scène, parce que le relief n'est pas encore chargé. J'avais écrit 15 km dans ce journal : c'était faux, la Terre n'a pas de plancher à elle et prend celui de 100 km. La partie garde maintenant la hauteur du sol qu'elle survolait. Une hauteur absurde est ignorée. `une_partie_se_rouvre_au_sol`.
- **Viser un corps depuis le sol** envoyait la caméra aussi haut. Regarder ailleurs sans bouger garde le sol. `viser_depuis_le_sol_y_reste`.
- **Altitude affichée.** Elle se comptait depuis le rayon de l'équateur, soit 21 km d'erreur aux pôles. Elle se compte depuis l'ellipsoïde. `altitude_au_dessus_de_l_ellipsoide`.

## 2026-12-31 · J03 · Sous les nuages, la lumière arrive de partout

- **Défaut.** Toute la lumière qui traversait un nuage gardait la direction du Soleil. Sous un ciel couvert, la mer avait un reflet éclatant, qui assombrissait tout le reste de l'image, et une forêt sur un versant à l'ombre devenait presque noire. Relevé par la session des nuages pour le reflet, dans la vallée de Chamonix pour la forêt.
- **Correction** (`sol.wgsl`). Seule la part restée droite, exp(−τ), éclaire comme un rayon et se reflète. Le reste s'ajoute à la lumière du ciel, à énergie égale sur un sol plat.
- **Preuve.** `un_ciel_couvert_eteint_le_reflet`, océan Austral : le reflet valait 81,8 fois le reste de la mer sous les nuages, il vaut 1,29. Sans nuages, 186 dans les deux cas. Cinq images de référence refaites après les avoir regardées côte à côte : au limbe, une tache claire au-dessus de nuages épais était ce faux reflet.
- **Limite.** La lumière diffuse d'un nuage voisin n'éclaire pas encore un versant : seul le nuage traversé compte.

## 2026-12-31 · J03 · Le sol de la Terre en relief, de l'orbite au LiDAR de l'IGN

- **Demande de Sam.** « la terre AAA+ avec le maximum de details », « le but c'est d'arriver au lidar IGN france et autres zones couvertes », puis « Encore plus de detail, et une meilleure optimisation ». Tout est fait et mesuré sur Mac mini M1.
- **Sol en triangles** (`terrain.rs`). Le relief a une vraie silhouette, une parallaxe et des crêtes nettes. La couleur et la lumière restent calculées une fois par point d'image, à partir de la distance que donnent les triangles. Une parcelle s'arrête quand ce qu'elle ignore ne se verrait pas (Ulrich, 2002) et glisse vers la suivante (Strugar, 2009). Celles qu'une crête cache à coup sûr sont retirées.
- **Tuiles creuses jusqu'à 30 cm** (`KTUI` 2). Une archive ne contient que ce qui existe, une scène en superpose plusieurs, et une table de hachage de 20 Kio par carte dit au GPU quelles tuiles sont là. Un lieu au mètre ne coûte rien au reste du monde.
- **Lumière cuite par tuile** (`horizon.wgsl`). L'horizon vers le Soleil remplace 48 lectures par point et par image : 6 ms deviennent 0,2. La part de ciel, cuite une seule fois, assombrit les fonds de vallée, et le sol d'en face y renvoie sa lumière.
- **Air en volume** (`aerien.rs`). Un petit volume par image au lieu d'un trajet par point : près du sol, 14,8 ms deviennent 1,6. Contre un trajet seize fois plus dense, 30 vues du sol à 400 km : 0,5 niveau d'écart au pire, là où l'ancien calcul en faisait jusqu'à 2,2. À 300 m du sol, le soir et la nuit, l'ancien restait un peu plus juste (0,06 à 0,14 contre 0,22 à 0,50), sous ce que l'œil distingue.
- **Programmes spécialisés** (`Allure`). Un chemin jamais pris coûte ses registres à chaque point. En retirer ce qui ne sert pas à une vue rend 7 ms sur 23, à image égale.
- **Jusqu'au sol** (`Pilote::survoler`). Le relief chargé sous la caméra l'arrête à 1,7 m, la soulève quand une montagne arrive, et règle la vitesse des gestes. Sous 50 km, elle tourne avec la Terre. Sans relief chargé, l'ancien plancher de la scène reste.
- **Matière sous la mesure** (`matiere_du_sol`). Un grain inventé prend la suite de la photo là où un de ses points couvre plusieurs points d'image. Il se dit ajouté dans les réglages, s'éteint, et reste à sa place.
- **Fabrique d'un lieu** (`contenu/fabrique/lieu.py`, `recolter.py`). Le service de l'IGN copie le point le plus proche de sa grille : lues comme une image, ses hauteurs dessinaient des hachures sur toutes les pentes. La grille native se reconstruit exactement (28 tuiles de quatre lieux : 98,7 % des points au moins retombent dans la bonne case), puis se lit en bicubique. Chaque niveau se déduit du plus fin du même relevé, et là où le LiDAR s'arrête, le relevé suivant se ramène à lui en pente douce. Le service change aussi de source de photos selon le niveau : chaque niveau s'accorde à la Terre à 305 m pour lui-même, brume mesurée sur ses points les plus sombres, blancs intacts.
- **Mesure, Mac mini M1, 1 920 × 1 080, GPU, au plus court.** Vallée de Chamonix sans nuages : 34,6 ms avant, 17,2 après, photos en plus. Avec les nuages : 58,6 pour le programme entier. Avec les nuages de `2649fa6`, vallée 32,4, avion à 11 km 32,5 (49,2 à 51,5 avant), orbite à 220 km 25,3 (50,3 avant). En médiane : 33,2, 33,9 et 26,7. À hauteur d'homme sans nuages, quatre lieux : 21,4 à 23,6.
- **Défauts trouvés.** La caméra n'était pas à sa hauteur : la lumière était suivie depuis le centre de la Terre, et l'aberration corrigeait l'angle sans la distance. Près du sol, 640 m trop haut ou trop bas selon l'heure, et dix mètres de côté. Invisible de l'orbite, trouvé par un motif d'un mètre posé au sol (`le_sol_est_sous_la_camera`, `une_tuile_au_metre_est_a_sa_place`). Des points sombres au limbe venaient d'une distance lue au bord du point d'image et non à son centre. La première version de l'air assombrissait les montagnes au ras de l'horizon : l'essai ne le voyait pas, l'œil oui.
- **Falaises qui n'existent pas.** Des pans verticaux coupaient le glacier et la forêt. J'ai d'abord accusé le retrait des parcelles cachées, à tort : l'éteindre ne changeait rien. Le RGE ALTI se trompe de 100 à 450 m le long de la frontière italienne et dans quelques hautes faces, et un niveau de tuiles sur trois en venait, faute de LiDAR servi à ce niveau. La fabrique compare désormais les bords de chaque tuile sans voisine : 590 bords, un centimètre d'écart médian, 20 cm au pire. Le retrait des parcelles compare maintenant la fin de l'une au début de l'autre. C'est plus sûr par raisonnement, mais aucun essai n'a su distinguer les deux ordres.
- **Ombres des nuages perdues sur les plateaux.** Le calcul supposait un sol au niveau de la mer : à plus de mille mètres, il lisait déjà la lumière au-dessus du nuage. J'avais refait l'image de référence sans voir que les ombres y manquaient. Le rayon solaire se prolonge maintenant jusqu'à la mer. `un_plateau_garde_l_ombre_des_nuages` : 0,42 et 0,00 de l'ombre attendue avec l'ancien calcul, 0,85 et 0,77 avec le nouveau. Au passage, un nuage sur dix avait sa base sous le sol entre 1 000 et 2 000 m : la recette le relève (`nuages.py --sol`).
- **Ligne droite sur les montagnes.** Juste au-dessus de l'horizon, l'ombre des nuages se calculait cent kilomètres derrière la montagne. `les_programmes_allegent_sans_rien_changer` n'avait aucun relief au-dessus de l'œil : il regarde maintenant les Alpes et retient la pire rangée de l'image, 34,5 niveaux avant, 3,5 après.
- **Preuves.** `l_air_du_volume_est_le_meme`, `les_programmes_allegent_sans_rien_changer`, `seul_le_cache_est_retire` (chaque parcelle retirée, rayon par rayon), `pas_de_fente_entre_niveaux`, `seize_points_suffisent`, `detail_d_une_tuile`, `ce_qu_une_parcelle_ignore`, `le_champ_couvre_l_image`, `la_camera_descend_jusqu_au_sol`. Images de référence refaites après les avoir regardées.
- **Limites.** Avec les nuages, la vallée et l'avion tiennent 30 images par seconde sur Mac mini sans aucune marge. Un seul lieu fin, le massif du Mont-Blanc. Le relief est celui du sol nu : ni arbres ni bâtiments en volume. Archives du Mont-Blanc encore sur le Mac mini, consignées « à publier » ; le relief de la Terre à 305 m est en préversion `relief-terre`. La descente au sol est vérifiée par essai et en images fixes, pas encore jouée dans l'application. Rien d'essayé sous Windows avant la CI.

## 2026-12-31 · J03 · Ombres au Soleil bas, et le plancher du Mac mini

- **Mac mini M1, 1 920 × 1 080, image entière, mesuré par la session Terre sur `450c478`.** Vallée de Chamonix 31,4 ms, avion à 11 km 34,6, orbite à 220 km 25,2. Avant les deux derniers lots : 30,8, 45 et 37. Trente images par seconde demandent 33,3 ms : il en manque 1,3 en avion.
- **Défaut, venu de ma réécriture des ombres du matin.** Au Soleil bas, le trajet sous les nuages est long et les 32 pas s'épuisaient : l'ombre se trouait. Il en a maintenant 160, sans temps de plus sur M1 Max. Preuve : `les_ombres_vont_au_bout_au_soleil_bas`, 25,6 % de points faux avec 32 pas, 0,02 % avec 160.
- **Allégé.** L'ombre d'un sol caché par un nuage se réduit à une lecture. Les petits bourgeons ne se calculent plus là où ils ne peuvent rien ajouter. Un rayon s'arrête quand il ne reste que 6 % à voir, au lieu de 3. M1 Max, passe des corps en 1 920 × 1 080 : avion 18,3 → 17,4 ms, sol 14,7 → 14,5, orbite 9,0 → 8,9.
- **Essayé et écarté.** Pas plus longs au loin : deux fois plus de points faux vus de 17 km.
- **Limites.** Mac mini à remesurer avec ce lot.

## 2026-12-31 · J03 · Filets verticaux du cirrus : une cause écartée

- Je croyais qu'ils venaient du bruit qui décale la lecture de la carte. Lissé à 0,5 puis à 1,2 km, le filet reste au même endroit. Rien n'est changé. Il faut chercher dans les colonnes mesurées (sommet, base, part de glace), avec le vent.
- Vu ensuite, en retirant les termes un par un : le filet suit le sommet et la base mesurés, qui changent brusquement de place en place alors que chaque colonne monte tout droit. Remède prévu avec le vent : lire la carte plus loin à mesure qu'on monte, et élargir d'autant les bornes de saut.

## 2026-12-31 · J03 · Nuages : éclairer ensemble

- **Mesuré.** En avion, éclairer coûtait 4,5 ms sur 9, alors qu'un rayon n'éclaire que 1,6 point. Dans un paquet de 32 rayons, chacun éclairait à un tour différent, et tous attendaient.
- **Changé.** La marche note jusqu'à cinq points avec leur poids dans l'image, puis le paquet les éclaire ensemble. Deux points ne se fondent que s'ils sont voisins : entre deux nuages, leur moyenne tomberait dans l'air clair, trop éclairé.
- **Résultat, M1 Max, image entière, 1 280 × 720, un point sur neuf, au plus court.** Altocumulus 15,8 → 12,7 ms, cirrus 9,4 → 8,6 et 12,4 → 10,6, nuage de mer 7,9 → 7,2. Avant le réglage final du carnet : avion 13,5 → 11,3, sol 10,5 → 9,3, sous la couche au couchant 11,9 → 10,0, orage 11,0 → 9,6. Orbite inchangée : 5,3 → 5,2.
- **Deux erreurs en chemin.** Tout moyenner faisait des taches blanches sous les altocumulus. Garder le seul point le plus visible les effaçait, mais changeait l'éclat du voile : 1,8 % d'écart. Avec cinq notes, 0,28 %.
- **Preuve.** `les_sauts_ne_ratent_aucun_nuage` a une vue sous des altocumulus. Sa référence éclaire chaque point sur-le-champ, sans carnet, pour rester indépendante. Limite : l'essai refuse le second défaut, pas le premier, trop petit dans ce ciel en cartes grossières.
- **Essayé et retiré.** Lire la carte des nuages une fois au lieu de deux par point : aucun gain. En orbite rien ne domine plus, il faudrait moins de tours.

## 2026-12-31 · J03 · Tournée des huit ciels, deux essais écartés

- **Regardé.** Stratus, altocumulus, deux cirrus, congestus, deux orages, intérieur d'un nuage de mer : 7,8 à 17,9 ms par image, M1 Max, 1 280 × 720, un point sur neuf. Films : plongeon 13,3 ms en médiane, vol au couchant 14,7.
- **Grand orage éclairé de face, un peu froissé.** Assombrir les grands creux d'après la part de ciel que voient les environs : presque rien ne change. Creuser des sillons d'un à deux kilomètres dans les tours : peu d'effet, et des lambeaux au sommet. Rien n'est adopté.
- **À reprendre.** Un cirrus montre des filets verticaux : sa forme ne penche pas avec la hauteur, comme le ferait le vent. À traiter avec le vent.

## 2026-12-31 · J03 · Nuages : entrer dans un nuage sans boucle interne

- **Mesuré.** En orbite, un rayon fait 11 tours de recherche et n'éclaire que 1,4 point, mais chaque entrée de nuage relançait jusqu'à cinq calculs de forme dans une boucle interne que tout le paquet du GPU attendait : 4 ms sur 8,5.
- **Changé.** La distance au bord est connue des deux côtés de l'entrée : le bord se vise par interpolation, et le tour suivant de la même boucle regarde là. La densité se prend au milieu du pas, sans calcul de plus, au lieu de son début.
- **Résultat, M1 Max, image entière, au plus court, 1 280 × 720, un point sur neuf.** Orbite 7,0 → 5,3 ms, vue de 17 km 12,4 → 9,9, avion 15,3 → 13,6, sol 11,8 → 10,4, sous la couche au couchant 13,0 → 11,9, orage 11,7 → 10,9. En 1 920 × 1 080, passe des corps seule : orbite 12,5 → 9,3, avion 24,7 → 20,7, sol 17,8 → 16,3.
- **Justesse.** Écart moyen à la référence, avant et après : du sol 0,26 → 0,17 %, d'avion 0,82 → 0,25 %, de 370 km inchangé. En mouvement, un point sur neuf : 3,6 et 4,6 → 3,3 et 4,2 %. En orbite, l'image fixe s'en éloigne en revanche un peu : 2,5 → 3,0 niveaux, sur les plus petits nuages.
- **Référence.** Poussées à 3 000 pas, les deux marches se rejoignent à 1 % près. À 400, l'ancienne est 1,5 % trop claire et la nouvelle 2 % trop sombre.
- **Essayé et retiré.** Faire partir le premier pas du bord interpolé : écart doublé en avion. Viser moins profond : aucun effet.
- **Limites.** Mac mini pas remesuré. Raccord avec la nappe le matin sur l'Atlantique : 1,118 pour une limite de 1,12, parce que la nappe y est environ 9 % trop claire.

## 2026-12-31 · J03 · Ombres douces des nuages, et plus un point noir à l'horizon

- **Ombres au sol.** Leur bord tout ou rien faisait un escalier, et leur profondeur, comptée par pas de 90 m, un moutonnement. La profondeur était déjà rangée dans le volume de lumière : elle s'y relit. Le trajet vers le Soleil ne cherche plus que le bord, avec la pénombre du disque solaire et jamais plus fin que l'image. Le cœur d'un nuage épais fait maintenant une ombre vraiment sombre. Même temps de calcul.
- **Points noirs.** Une trouée d'un point ou deux entre deux nuages, vers l'horizon, devenait noire. L'accumulation ramenait l'image précédente vers ses voisins canal par canal : la transparence se refermait, sans rendre la lumière. Les quatre canaux reviennent maintenant ensemble. À l'arrêt, l'histoire garde aussi plus de liberté.
- **Fausse piste.** Le budget de pas, quoique épuisé sur ces rayons, n'y était pour rien : doublé ou terminé en moyenne, l'écart à une référence fine reste le même. Rien n'a été ajouté.
- **Preuve.** `aucune_trouee_ne_devient_noire` : 47 points noirs avec l'ancien code, 0 avec le nouveau. Contre une image de référence à 400 pas, vue d'avion : 0,82 % de points faux avant ce lot et le précédent, 0,21 % après.

## 2026-12-31 · J03 · Fissures dans les nuages proches

- **Défaut.** Des traits sombres et nets coupaient les bords des cumulus, vus du sol et d'avion. Les volumes proches rangeaient dans un même nombre la distance au bord et le vide sûr, avec un saut de valeur entre les deux. Le mélange entre cases voisines en faisait un bond de plusieurs centaines de mètres, par-dessus la lisière.
- **Correction.** Le vide sûr prend la place de l'extinction, en négatif, là où elle ne sert à rien. Mélangé, il ne peut que raccourcir. Coût dans le bruit de la mesure.
- **Pourquoi l'essai ne le voyait pas.** `les_sauts_ne_ratent_aucun_nuage` regardait depuis 370 km, et sa référence faisait les mêmes sauts dans les volumes proches. Il a maintenant une vue du sol et une d'avion, une référence qui ne fait jamais plus de 30 m d'un coup, et compte les points faux un par un : une fissure se perd dans la moyenne d'un carré.
- **Preuve.** Points faux, avant et après : du sol 0,040 % puis 0,001, d'avion 0,066 puis 0,008. L'ancien code échoue au nouvel essai.

## 2026-12-31 · J03 · Lune fine : couleur à 83 m, relief à 167 m

- **Données.** Deux fois plus fines que les précédentes, tirées des sources à 100 m (LROC WAC) et 118 m (LOLA et Kaguya, 60 m aux pôles). Recette `contenu/fabrique/lune.py`, exécutée sur GitHub, publication `tuiles-lune`. Le catalogue `contenu/FINES.tsv` dit désormais dans quelle publication se trouve chaque archive.
- **Regardé.** Cinq vues avant et après, de Copernic et de Tycho au limbe : remparts, terrasses et rayons plus nets, aucune couture. Coût égal sur M1 Max en 1 280 × 720 : 4,2 et 3,6 ms.
- **Prix.** 2,9 Go sur le disque. La carte graphique n'en garde pas plus : le nombre de tuiles présentes ne change pas.
- **Limites.** Par calcul, un point de couleur couvre un point d'écran vers 50 km de distance (720 lignes, champ de 60°) : plus près, le détail mesuré manque. La suite vient des images de NAC, à 2 m autour de Tycho.

## 2026-12-31 · J03 · Marche des nuages : du profil à la bonne structure

- **Point de départ.** Au sol, 100 ns par rayon pour une trentaine de lectures : dix fois trop. Baisser les réglages un par un ne donnait presque rien.
- **Ce que la mesure a montré**, dans l'ordre. L'éclairage ne pesait pas ce que je croyais. Les rayons traversaient l'air clair par petits pas : chaque volume calcule maintenant un vide sûr depuis ses niveaux réduits. Les volumes montaient à 15 km pour un cirrus à 150 km de là : leurs bornes se lisent case par case autour de la caméra, ce qui affine aussi leur hauteur. Un rayon sorti par le haut file droit au bord.
- **La vraie cause.** Le GPU avance par paquets de rayons, et chaque tour coûte à tous ce que fait le plus lent. Des boucles dans des boucles en faisaient trois cents pour trente utiles. La marche est coupée en deux, proche puis lointaine, chacune une seule boucle plate. Outil gardé pour la suite : le tracé des pas d'un rayon réel, pas une moyenne.
- **Essayé et retiré.** Attendre que des voisins demandent la même évaluation (Aila et Laine, HPG 2009, fonctions `subgroup`) : rien de plus que la boucle plate, et une dépendance au matériel. Sauter sous les bases plates : fissures dans les nuages. Allonger les pas dans les voiles minces : motifs aux bords.
- **Résultat, M1 Max, 1 280 × 720, un point sur neuf, image entière.** Vue de 17 km : 15,6 → 12,1 ms. Altocumulus : 23,6 → 17,6. Cirrus au couchant : 23,8 → 16,1. Plongeon filmé, médiane : 19,9 → 14,4. Vol au couchant : 15,1 → 13,9, avec l'horizon désormais complet : il manquait des nuages au-delà de 20 km.
- **Au ras d'un nuage.** `le_ciel_tient_du_sol_a_l_orbite` échouait à 3 630 m. En cherchant, j'ai trouvé et corrigé un pas qui pouvait enjamber 360 m de nuage juste au-dessus de la couche. L'échec, lui, était physique : la caméra y touche un nuage, et un mètre et demi de plus change l'image de 1,5 %. Dix altitudes voisines montrent une variation douce. L'essai compare maintenant deux altitudes plus proches : 0,4 % au pire.
- **Entre plateformes.** Le grain des nuages dépend des derniers bits de chaque GPU. La vue de référence se compare par carrés de quatre points, les autres point par point.

## 2026-12-31 · J03 · Nuages vus du sol et d'avion, de jour et sous la Lune

- **Demande de Sam.** « les nuages doivent être beaucoup mieux au sol, comme dans cloud-lab et black-hole-gpu », puis « encore mieux », et « corrects la nuit (lune) ».
- **Formes.** Un pavé de ciel de 24 km, sculpté au chargement (`formes.rs`), donne la distance au bord de quatre familles : cumulus, stratocumulus, cumulonimbus, altocumulus. La mesure satellite choisit la famille, l'épaisseur et la part de ciel. L'usure du bord, les bases plates et les filaments de glace suivent cloud-lab (Lovis Odin, MIT). Chaque niveau réduit du pavé a ses propres seuils : la même part de ciel reste couverte à toute distance.
- **Volumes proches** (`pres.rs`). Trois volumes emboîtés autour de la caméra, cases de 42, 146 et 500 m, gardent cette distance et la lumière. L'œil, la lumière et l'ombre au sol les relisent au lieu de refaire le calcul. La distance dit aussi de combien avancer dans l'air clair. Démarche de Nubis³ (Guerrilla, SIGGRAPH 2023), sans matériel particulier.
- **Mesure, M1 Max, 1 280 × 720, un point sur neuf, corps seuls, au plus court.** Vue de 17 km : 33,1 ms avant, 15,0 après. Du sol au couchant : 23,3 avant, 12,2 après. Sans nuages, 2,8 et 3,1.
- **Lumière.** Les bourgeons ont des creux, un nuage épais renvoie les trois quarts de la lumière, et le raccord avec l'éclairage lointain ne se voit plus. L'ombre au sol a la vraie forme du nuage, adoucie par le disque du Soleil.
- **Nuit.** Quand le Soleil est à huit degrés sous l'horizon, la Lune éclaire les nuages, les volumes et les ombres par le même calcul. L'exposition ne rattrape plus tout, et l'œil perd les couleurs sous un centième de cd/m² (`mesure.wgsl`, `sortie.wgsl`). Les villes gardent les leurs. Leur lumière sous les nuages reste à faire.
- **Trois défauts trouvés en mesurant.** Un peigne sur les bords proches venait de la reprise de l'image précédente : deux places sur la planète soustraites en simple précision, un tiers de point d'erreur. Les huit places de calcul d'une maille en oubliaient sur neuf : chaque point a maintenant son tour. Des pas trop longs rataient des nuages minces vus de plus de 50 km, et l'essai de contrôle, qui suivait les mêmes pas, ne le voyait pas. Il en fait désormais vingt fois plus, vingt fois plus courts.
- **Preuves.** 22 essais de scène. Sauts : écart moyen de 1,3 % au plus contre cette référence plus sévère, seuil porté de 1 à 1,5 %. Nappe et volume : de 0,97 à 1,06. Descente : pire écart de 2,0 % entre deux images. Mouvement, un point sur neuf : 4,0 et 4,8 %, contre 2,5 et 2,8 avec les anciennes formes, moins détaillées.
- **Tournée des familles.** Huit lieux tirés de la mesure. Les voiles minces étaient opaques et cotonneux : la densité prêtée au cœur d'un cumulus ne s'applique plus à eux, leurs filaments s'étirent avec le vent, et la lumière n'y rebondit presque plus.
- **Film.** Plongeon de 10 à 3 km d'altitude à 7 km/s, puis vol sous la couche au couchant : 19,9 et 15,1 ms par image en médiane, 1 280 × 720.
- **Limites.** Mac mini pas remesuré. Grain visible sur les nuages à plus de 50 km rasant l'horizon. Toujours une seule couche par colonne et pas de vent.

## 2026-12-31 · J03 · Nuages mesurés, en volume, du même éclat à toute distance

- **Données.** Une journée VIIRS (NOAA-20 et NOAA-21, 2 octobre 2026) à 750 m en entrée : couverture, sommet, base, part de lumière renvoyée. Dans le jeu, une case fait en moyenne 2,25 km pour la couverture et le sommet, 4,5 pour le reste. L'ancienne carte ne donnait qu'une blancheur. Recette `contenu/fabrique/nuages.py`, exécutée sur GitHub.
- **Volume.** Un bruit en trois dimensions donne la forme sous la finesse de la carte : bancs de dix kilomètres, cumulus bombés d'un ou deux, bourgeons, filaments de glace. Le rayon saute ce qui est vide à coup sûr, d'après le plus haut sommet et la plus basse base de chaque région. Un point sur quatre par image, les autres viennent des images précédentes ramenées à leur place.
- **Lumière.** Un volume de 320 × 320 × 16 garde la visibilité du Soleil et du ciel. Le premier kilomètre se calcule exactement. Les ordres multiples s'accordent à l'épaisseur mesurée de la colonne, si bien qu'un voile mince reste mince.
- **Preuves** (`crates/rendu/tests/scene.rs`). `les_sauts_ne_ratent_aucun_nuage` : contre un calcul dense, écart moyen de 0,6 % au plus, pire carré de dix points à 8,3 %. Témoin fautif à cinq pas : 35 %. `nappe_et_volume_ont_le_meme_eclat` : quatre scènes entre 0,89 et 1,08. `l_eclat_moyen_de_la_terre_suit_sa_loi` : sur un jour, le disque est à 7 à 12 % sous la loi du point lointain. `le_cache_suit_la_camera_et_le_soleil`, `un_point_retrouve_sa_place`, bornes à travers les arêtes du cube.
- **Descente.** `la_descente_n_a_pas_de_saut` : 194 images de 36 000 à 100 km, chacune comparée à la précédente agrandie. Écart médian 0,4 %, pire 1,6 %. Une bascule brusque de la nappe au volume en fait 22. L'essai a trouvé un vrai saut à 960 km, corrigé : l'ombre des nuages au sol changeait de méthode d'un coup.
- **Sous les nuages.** La caméra peut être sous la couche, dedans ou au-dessus, et regarder partout : ciel, Soleil voilé, étoiles effacées par le jour. `le_ciel_tient_du_sol_a_l_orbite` : de 300 m à 200 km et dans trois directions, franchir une limite de calcul change l'image de 0,5 % au plus. Le joueur reste borné à 150 km jusqu'à C3 (`kerr-capture … bornes=non` pour essayer).
- **En mouvement.** `les_nuages_tiennent_en_mouvement` : quarante images d'orbite ou de regard tournant, comparées au calcul complet. Un point sur quatre : 1,9 et 2,2 % d'écart en mouvement, 1,3 et 1,4 à l'arrêt. Un sur neuf : 2,5 et 2,8 contre 2,2 et 2,3. Un sur seize : 3,2 et 3,5 contre 3,1 et 3,2. Le noyau qui réunit les images a été choisi ainsi, un quart d'erreur en moins sans coût.
- **Défauts trouvés en chemin.** L'analyse indépendante avait raison : les sauts rataient des nuages (pire carré 58 %) et la nappe était jusqu'à deux fois plus claire que le volume. Trois causes : des pas qui s'allongeaient dès le début, un sommet absent de la mesure lu comme un nuage plat au sol (trous carrés), un décalage de carte qui changeait avec la hauteur (damiers au pied des nuages hauts).
- **Coût en 1 920 × 1 080, horodatages du GPU, image fixe.** « Finesse des nuages » : un point calculé sur 1, 4, 9 ou 16.

| Vue | M1 Max, tiers | M1 Max, quart | Mac mini M1, sans nuages | Mac mini, tiers | Mac mini, moitié |
|---|---:|---:|---:|---:|---:|
| Alpes | 13,9 ms | 10,9 | 13,0 | 35,1 | 56,3 |
| Tanganyika | 11,5 | 9,0 | 12,4 | 28,6 | 45,2 |
| Atlantique au couchant | 15,7 | 13,7 | 20,9 | 40,6 | 58,4 |
| Globe entier | – | – | 6,1 | 6,9 | 7,3 |

  Mac mini en ABBA, `--calm`, avant deux derniers allègements (3 à 4 % du total sur M1 Max). M1 Max sur machine partagée. « Tiers » devient le réglage normal : 60 images par seconde y tiennent sur M1 Max. Sur Mac mini, les 30 régulières ne tiennent pas encore. « Quart » n'y est pas mesuré.
- **Ombres du relief.** Au Soleil bas, chaque point de mer cherchait un sommet aussi haut que l'Everest. Il lit maintenant le plus haut sol des environs, d'un cube de bornes comme pour les nuages. Images identiques au bit près sur cinq vues, Terre et Lune. Couchant sur l'Atlantique : 15,7 ms avant, 13,8 après. Copernic à l'aube, vue de près : 10,7 avant, 11,1 après, le sol y est haut partout.
- **Film.** `kerr-capture … film=720 fin-distance=…` a tourné une descente de 36 000 à 1 km : 6,5 ms par image en médiane en 1 280 × 720, 19,5 au pire. Moitié, tiers et quart regardés côte à côte en vol : quart un peu plus doux, sans traînée visible.
- **Éclipse.** Le centre de la tache noire est à 21 km du lieu publié, droit vers le Soleil : l'air éclairé au-dessus du sol reçoit l'ombre avant lui. Tolérance portée de 20 à 25 km, témoin d'une minute de retard au-delà de 30.
- **Essayé et retiré.** Deux distances par rayon, l'une pour le mouvement, l'autre pour l'air placé devant, comme dans le jeu web : un niveau sur 255 d'écart au plus au limbe, au couchant et en vol, pour 5 % de temps. À reprendre quand une colonne portera plusieurs couches.
- **Mémoire.** Le compte des piles de tuiles vient du format de la texture. Il oubliait la moitié des hauteurs depuis leur passage au mètre (trouvé par l'analyse indépendante).
- **Mac mini du labo.** `outils/mini.sh` : copies et mesures y passent toutes par la file, contrôlé par `kerr-controle file`. Une copie lancée à côté avait gêné trente secondes le relevé d'une autre session.
- **Limites.** Une seule journée, sans vent, une seule couche par colonne. Reste à éprouver, d'après le [cahier 17](../../analyse-refonte-kerr/plan-rust/17-analyse-rendu-continu.md) : la transmission directe moyennée.

## 2026-12-31 · J00 · Rechercher les acquis et les solutions récentes

- À la demande de Sam, [CLAUDE.md](../CLAUDE.md) demande de confronter les enseignements de Black Hole GPU à une recherche externe avant chaque choix technique. Le lien AGENTS.md donne la même consigne aux autres agents.
- Études sur [les nuages et les arbres](../../analyse-refonte-kerr/plan-rust/18-recherche-rendu.md) et [la ville du survol au trottoir](../../analyse-refonte-kerr/plan-rust/19-ville.md). Les idées retenues pour comparaison restent à mesurer sur les deux Mac et sous Windows. Aucune intégration de code ou de ressource, aucune compilation ni campagne de tests dans cette étude documentaire.

## 2026-12-31 · J03 · Air et ombres un point sur quatre : un tiers plus rapide

- L'air et l'ombre des nuages varient doucement. Ils se calculent avec le volume, à demi-définition. Ce qui reste de la lumière jusqu'à la caméra vient de la table déjà prête. Le bord de la planète, sur douze points, se calcule toujours en entier.
- **Mesure ABBA, 40 images par relevé, M1 Max, 1 920 × 1 080, au plus court** : scène des Alpes 9,58 et 9,62 ms avant, 6,90 et 6,95 après. Terre entière 6,24 et 6,25 avant, 4,15 et 4,17 après. Pression thermique « Heavy » : le rapport tient, les valeurs absolues sont prudentes.
- **Écart d'image** : 0,14 niveau sur 255 en moyenne sur les Alpes. Seuls des bords d'ombre s'adoucissent. Références inchangées.
- **Direct3D** : son compilateur refusait un indice variable dans une boucle des petits cratères. Attrapé par la CI Windows, réécrit.
- **Captures dans la vraie fenêtre** : 73 à 86 ms par capture, au lieu de 600 à 1 500. Pendant ce passage, le jeu tournait à 38 images par seconde sur une machine partagée et chaude, avant cette accélération.

## 2026-12-31 · J03 · Lune de près, captures sans blocage, fabrique lunaire

- **Descente jusqu'à 15 km** au-dessus de la Lune, au lieu de 100 : juste au-dessus du plus haut sommet. Chaque corps dit sa marge dans la scène (`altitude-min`).
- **Détail sous les données** : petits cratères de tous âges et ondulations du sol, inventés mais fixes à leur place, avec leur pente et leur ombre. Réglage « Petits cratères ajoutés ». Coût à 20 km d'altitude : 2,2 ms sur M1 Max, GPU bridé par la chaleur ce soir-là. Le premier essai coûtait 8 ms et laissait passer de la lumière dans les ombres.
- **Captures d'écran** compressées et écrites sur un autre fil. Une image demandée juste avant de quitter finit de s'écrire.
- **Textes** cernés de sombre, lisibles sur un nuage en plein soleil. **Ombres des nuages** plus franches.
- **Hauteurs au mètre** : nouvelle écriture des tuiles de relief, l'ancienne se lit toujours.
- **Fabrique de la Lune fine** lancée sur GitHub : relief SLDEM2015 et LOLA à 167 m par point, couleur WAC_EMP à 83 m. Résultat à regarder avant de l'adopter.

## 2026-12-31 · J03 · Nuages en volume, réglages de l'image, scènes de validation

- **Nuages en volume** : couche de 1 à 11 km parcourue pas à pas. La carte satellite dit où, un bruit en trois dimensions dit la forme. Le Soleil s'affaiblit en les traversant, la lumière rebondit quatre fois au plus (Wrenninge, 2013). Le ciel éclaire les sommets, le sol les bases.
- **Ombres au sol** calculées à travers le même volume. Encore discrètes : le voile bleu de l'air les remplit.
- **Demi-définition par défaut**, puis remise à l'échelle. La pleine définition est un réglage. De loin, au-delà d'environ 1,5 km par point d'image, la couche plate prend le relais en fondu.
- **Panneau de réglages, touche R** : quinze lignes, quatre niveaux, gardé d'une partie à l'autre. Un test part toujours des réglages par défaut. Un essai vérifie que dix interrupteurs changent l'image là où ils doivent.
- **Développement de l'image** : contraste et couleur réglables, ligne « neutre » pour l'ancien rendu. Les épreuves de lumière en lux se font sans lui.
- **Défaut attrapé par un essai existant** : sous l'éclipse, le volume gardait la lumière du ciel. Corrigé.
- **Coût, M1 Max, 1 920 × 1 080**, au plus court sur 30 images : vue à 220 km, 7,6 ms avec des nuages plats, 8,5 avec 16 pas à demi-définition, 30,6 en pleine définition avec 24 pas sur une machine chargée. Scènes de validation, réglage « beau » : Terre 9,6 ms, Lune 6,3.
- **Dans la vraie fenêtre** (`outils/validation.sh`, 52 s) : médiane à 16,8 ms, soit 60 images par seconde, Terre et Lune. Images au-delà de 20,8 ms : 0,7 et 0,2 %. Les captures d'écran font des blocages de 0,3 à 1,5 s. **Machine non réservée, un seul passage** : ce n'est pas la mesure de référence. Rien sur Mac mini.
- **À reprendre** : textes peu lisibles sur les nuages clairs, ombres au sol à renforcer, sol de la Terre flou à 220 km.

## 2026-12-31 · J03 · Lot visuel, première passe : étoiles et nuages

- **Étoiles et Voie lactée visibles** à côté d'une Terre en plein soleil (D-032). Elles étaient dans les données, l'exposition les éteignait. Un essai vérifie que la Terre ne change pas. Touche E pour l'ancien rendu.
- **Nuages détaillés de près** : la carte a un point tous les 2,4 km. Un bruit accroché au lieu ajoute des formes de 10 km à 25 m, dans les bords et les voiles seulement, avec leur ombre au sol. Ce détail est inventé, la couverture reste celle du satellite.
- **Coût** : 0,35 ms de GPU sur M1 Max, vue à 600 km, 1 920 × 1 080, soit 5 %. Première version calculée à la volée : 2 ms environ, abandonnée. Rien de mesuré sur Mac mini.
- **Images communes** : seule la vue de nuit change, regardée puis réécrite.
- **Reste** : sol à 611 m par point, sans relief ombré à cette finesse ; Terre un peu délavée vue de haut ; Lune entière fade.

**Référence avant ces travaux, Mac mini M1**, `d8a3abb`, 1 920 × 1 018, écran à 60 Hz, trois passages, images par seconde : Terre entière 56, 56, 53 · Terre proche 34, 33, 31 · voyage 38, 40, 31 · Lune rasante 58, 57, 52 · Terre depuis la Lune 56, 57, 52. **Les 30 régulières ne sont pas tenues près de la Terre** : des tranches de 5 s tombent à 25. Le troisième passage est 8 % plus lent, cause non établie.

## 2026-12-31 · J03 · Une ou deux images d'avance, et un rythme qui remonte

**Mesure, M1 Max, 1 920 × 1 080, écran à 120 Hz, révision `814bb2d`**, `outils/reference.sh`, ordre 1, 2, 2, 1, puis le troisième passage refait à la place d'un relevé gêné par un autre travail. Charge 4,9 au départ, puis environ 3. Aucune alerte thermique.

| Images par seconde | 1 d'avance | 1 d'avance | 2 d'avance | 2 d'avance, refait | 2 d'avance, gêné, écarté |
|---|---|---|---|---|---|
| Terre entière | 47 | 59 | 118 | 92 | 70 |
| Terre proche | 41 | 41 | 115 | 60 | 60 |
| Voyage | 42 | 42 | 119 | 94 | 60 |
| Lune rasante | 41 | 40 | 120 | 116 | 60 |
| Terre depuis la Lune | 54 | 53 | 120 | 113 | 103 |
| Au-delà de 20,8 ms, au pire | 96 % | 96 % | 0,04 % | 0,5 % | 0,5 % |
| Geste à fin de l'image sur le GPU, médianes | 37 à 61 ms | 37 à 61 | 20 à 24 | 21 à 43 | 20 à 44 |

- **Deux images d'avance par défaut.** Avec une seule, le lot précédent avait empiré la vitesse près de la Terre : 41 images par seconde au lieu de 55.
- **Pourquoi deux passages valides diffèrent** : au rythme lent, le GPU ralentit son horloge et chaque image coûte plus cher. Même étape, survol de la Lune : 6,2 ms à 120 images par seconde, 8,5 à 60. Dans un même passage, Terre entière : 5,4 et 7,5. Pour remonter, le jeu exigeait 5,8 ms : une gêne passagère le bloquait à 60.
- **Horloge et température**, relevées toutes les 5 s par l'outil thermique du jeu actuel. Terre proche : environ 1 200 MHz et 72 °C dans le passage rapide, 880 MHz et 67 °C dans le lent. Le passage lent est le plus froid : la chaleur n'explique pas l'écart. Avec une image d'avance, 600 à 840 MHz. Maximum des cinq passages : 78 °C.
- **Correction** : le jeu essaie le rythme supérieur après 3 s, puis deux fois moins souvent à chaque échec, jusqu'à 48 s. Essais avec les durées mesurées. **Pas encore mesuré sur la machine.**
- **Portée** : deux passages valides par réglage. « 60 tenus » s'annoncera après la mesure de la version corrigée, avec la température.
- **Rectification du lot sur les défauts injectés** : hors de la table, 85 % étaient vus, et non 88. Série complète, douze lots : 2 614 vus, 21 trop longs, 451 non vus.

## 2026-12-31 · J03 · Hyperboles rapides, loi du mouvement figée

- **Défaut trouvé en figeant la loi** : 5 orbites sur 1 350 étaient refusées. Toutes à 23 km/s près de la Terre, suivies 231 jours. L'intervalle de départ est trop grand, et 40 pas de Newton n'en sortaient pas. Plus vite encore, le calcul débordait et un écart infini passait pour une convergence : l'état non fini était ensuite refusé.
- **Correction** : un troisième essai plus patient, seulement si les deux premiers échouent, et un débordement ne vaut plus solution. Vérifié jusqu'à 100 fois la vitesse circulaire et 100 ans : énergie conservée à 1e-12 près.
- **Aucune partie enregistrée ne change** (D-029) : l'ancienne et la nouvelle loi donnent les mêmes bits sur les 1 345 cas que l'ancienne savait résoudre. L'essai `la_loi_garde_tous_ses_bits` fige désormais les 1 350.
- **Compression de texture** : l'ajustement des deux couleurs d'un bloc est vérifié sur des couleurs calculées d'avance.
- `outils/reference.sh` prend le nombre d'images d'avance. `outils/windows` ne passe plus pour un paquet Rust.

## 2026-12-31 · J03 · Défauts injectés dans la caméra et les tuiles

Mutations sur `e44676f`, 11 lots sur 12 lus : 2 651 défauts vus, 18 trop longs, **2 760 non vus**.

- **2 384 dans une seule table**, `rotation_terre.rs` : un signe retiré à un nombre recopié passe sous la tolérance des essais d'orientation. Un essai compare maintenant l'empreinte des deux tables. La table sort des prochaines séries.
- **376 ailleurs**, soit 88 % de défauts vus sans la table. Les plus nombreux : conduite de la caméra 128, compression de texture 44, deux corps 43, tuiles 27.
- **Essais ajoutés** : arcs, ralentis, contournement d'un corps, orientations au plus court, durée d'un passage, portée exacte des gestes, suivi de la main, exposition, place de chaque tuile sur deux niveaux.
- **Pas encore prouvé** : le nouveau taux. La série est à relancer sur GitHub. Texture et deux corps restent à traiter.

## 2026-12-31 · J03 · Cent changements entre deux scènes, séance Windows lancée

**Épreuve d'autonomie réussie sur M1 Max** : `outils/autonomie.sh terre-lune,lune-seule 100 basse`, paquet isolé, code `a3c6364`.

- **Premier essai, 24 changements : échec.** Une texture et une vue de plus, et une mémoire en hausse. L'image dessinée quand la fenêtre est cachée naissait au milieu du compte. La mémoire était comparée depuis le lancement, avant les changements. L'image naît maintenant dès le départ d'un test, et la mémoire se relève pendant les changements seulement.
- **Objets GPU** : comptes identiques à chaque retour, 39 passages sur `lune-seule`, 41 sur `terre-lune`. Vingt changements coupés pendant un chargement, à six avancements différents. 0 tâche abandonnée, 8 fils rendus.
- **Mémoire du processus** : pic de 1 947 Mio dans la première moitié, 2 035 dans la seconde, soit 4,5 % pour 5 % admis. Elle oscille entre 895 et 2 035 Mio. Moyennes par tiers : 1 616, 1 420, 1 685. Pente de 3,4 Mio par relevé, que le hasard égale 59 fois sur 100. **Aucune fuite détectée, mais une fuite lente n'est pas exclue** : 43 relevés aussi dispersés ne la verraient pas.
- **Portée** : 1 961 images ont été dessinées fenêtre cachée. L'épreuve juge la tenue, pas la vitesse.
- **Windows avec GPU** : séance d'une heure accordée par Sam (D-031), confiée à une session à part. Paquet fabriqué par GitHub. Aucun résultat à cette heure.

## 2026-12-31 · J03 · Mesure de référence et relecture indépendante

**Mesure, M1 Max, 1 920 × 1 080, écran à 120 Hz, machine calme** (`outils/reference.sh`, deux passages concordants à 2 % près). Avant les corrections de ce lot.

| Étape | Images/s | Médiane | p95 | Pire | Au-delà de 20,8 ms | GPU médian, p95 |
|---|---|---|---|---|---|---|
| Terre entière | 74 à 77 | 15,4 ms | 19,5 | 51 | 3 à 4 % | 6,3 · 10,4 |
| Terre proche | 55 à 56 | 16,9 | 25,8 | 32 | 16 à 18 % | 10,4 · 14,2 |
| Voyage | 84 à 85 | 8,8 | 23,8 | 31 | 6 % | 5,0 · 12,2 |
| Lune rasante | 56 | 16,9 | 25,9 | 34 | 16 à 17 % | 9,3 · 14,0 |
| Terre depuis la Lune | 115 | 8,3 | 10,1 | 35 | 0,1 à 0,3 % | 2,8 · 4,0 |

**La cible de 60 images par seconde n'est pas tenue** près de la Terre ni au ras de la Lune. Une seule image en route : processeur et GPU s'additionnent, et dépasser 16,7 ms coûte un rafraîchissement entier.

**Relecture indépendante de `e44676f` : ne pas clore.** Dix constats, tous repris ici, chacun reproduit avant correction quand un essai le permettait.

| Constat | Correction | Preuve |
|---|---|---|
| Un blocage de plus d'une seconde disparaissait des mesures, un passage caché passait pour bon | Période de présentation à présentation, relevé refusé s'il est incomplet | `reference.sh` a refusé puis accepté |
| Les épreuves de changement de scène passaient avec des scènes vides | Comptes égaux exigés, tout refus arrête le test, seconde scène aux contenus différents, coupures à six avancements | `endurance.rs`, trois témoins fautifs |
| Un résultat fini puis annulé était appliqué | Génération contrôlée à la lecture | `un_resultat_pas_encore_lu_perime_aussi` |
| Une perte du GPU fermait le jeu | Le refus d'image attend l'annonce de la perte | Perte provoquée trois fois, scène revenue |
| Terre disparue vue de loin, Lune 6 magnitudes trop brillante | Sous 2 à 4 points de rayon, un point de flux connu | `un_corps_lointain_garde_son_flux` |
| Ombre de l'éclipse décalée de 48 km | Soleil à distance finie. Reste 17 km, l'ombre sur les nuages à 6 km d'altitude | `l_ombre_de_l_eclipse_est_centree` |
| Avis de licence manquants | `LICENCES-TIERS.txt` écrit dans chaque paquet, texte de BakingLab, liens HYG et nuages | `kerr-controle licences` échoue si un texte manque |
| Écran noir après un chargement raté, photo perdue sur disque plein | Rechargement, écriture d'un bloc | Lecture seulement |
| Ciel pris pour du sol au ras de l'équateur, îlots absents, Lune éclipsée encore brillante, marge des tuiles | Corrigés | Épreuves de lumière et images communes |

- **Cadence.** Le jeu choisit un rythme que la machine tient, 120, 60, 40 ou 30, au lieu d'alterner. Une ou deux images d'avance se comparent par `avance=`. À mesurer au calme.
- **Fenêtre.** Le jeu s'ouvre à la taille de l'écran. Un test dit pourquoi la sienne est petite.

## 2026-12-31 · J03 · Première passe de vitesse

Temps GPU au plus court sur 200 images fixes, 1 920 × 1 080, M1 Max partagé avec d'autres travaux (`kerr-capture … mesurer=200`). Images comparées avant et après.

| Vue | Avant | Après | Écart d'image |
|---|---|---|---|
| Terre entière | 5,6 ms | 3,2 ms | 2 niveaux au plus |
| Terre proche | 10,7 ms | 6,3 ms | 2 niveaux au plus |
| Limbe | 6,8 ms | 4,0 ms | 2 niveaux au plus |
| Lune rasante | 8,1 ms | 6,0 ms | 1 niveau au plus |

- **Moyens.** Une source négligeable n'est plus calculée. L'air prend 8, 3 et 20 pas au lieu de 14, 6 et 32, jugés contre 96, 48 et 192. La carte de relief de base n'est plus lue sous une tuile complète.
- **Défaut trouvé.** La table du ciel s'arrêtait à 11,5° sous l'horizon : un reste de crépuscule violet éclairait toute la nuit. Elle descend à 20°, la nuit n'a plus que la Lune et les villes.
- **Images communes.** Entre Metal et Direct3D 12, la Terre est passée de 1,13 à 0,04 niveau d'écart moyen.
- **Limite.** La mesure de référence attend un créneau calme, puis le Mac mini.

## 2026-12-31 · J03 · Tests expliqués à l'écran, même Terre partout

- **Bandeau de test.** Demande de Sam. Tout parcours dit à l'écran ce que fait l'étape, ce qu'on doit voir, le temps écoulé et la durée estimée. B garde l'instant et l'écran. Un parcours muet est refusé, avec son essai.
- **Terre différente selon la plateforme.** Les images communes l'ont vu dès le premier envoi : jusqu'à 5,6 % des points à plus de huit niveaux entre Metal et Direct3D 12, la Lune et le Soleil identiques. Cause : le filtrage anisotrope d'une carte en cube, laissé libre aux machines. Le moteur fait désormais ses prises lui-même.
- **Durées du GPU comptées deux fois.** Les passes se chevauchent sur Apple. Chaque étape va maintenant de la fin de la précédente à la sienne. Les chiffres GPU par étape publiés avant cette entrée sont faux par excès, la cadence reste juste.
- **Fenêtre cachée.** L'application n'avançait plus du tout derrière une autre. Le chargement continue, un parcours aussi, et ses images cachées sortent des mesures.
- **Terre à 611 m par point**, quatrième archive publiée.

## 2026-12-31 · J03 · Tuiles fines et autonomie

- **Tuiles.** Chaque face du cube se découpe en tuiles de 512 points avec marge. Le moteur demande celles que l'image réclame, garde 256 couches par carte, remplace la moins utile et fond la nouvelle dans l'ancienne en 0,35 s. Lecture et décodage hors de la fenêtre, quatre copies par image au plus.
- **Preuve du placement.** Une mire dont la couleur dit le lieu, sur les six faces : écart de 0,005 au pire, 0,128 si les tuiles sont posées en travers.
- **Images communes.** Huit vues écrites sur Metal, comparées à chaque envoi par la CI sur Direct3D 12.
- **Autonomie.** `outils/autonomie.sh` fabrique le paquet d'une scène, le lance dans un bac à sable qui interdit le réseau et la lecture du dépôt, joue le parcours de J03, change cent fois de scène dont vingt-cinq pendant un chargement, et compare les objets graphiques vivants.
- **Défauts trouvés.** L'encodeur de textures éclaircissait toute carte de 0,6 niveau : une couleur unie revient désormais exacte. Le Soleil vu de près donnait un écran blanc. Un essai de texture exigeait une borne jamais garantie, il est remplacé par un contrôle de teinte sur une vraie carte.
- **Limites.** Le Mac ne dit pas la mémoire graphique par objet : les objets sont comptés, la mémoire du processus est relevée à part. Nuages et nuit restent à 2 km par point.

## 2026-12-31 · J03 · Deux défauts trouvés par la CI

- **Orbites presque paraboliques.** Un essai tiré au hasard sous Linux a trouvé un état que `propager` abandonnait : `r − sin r` perd une soixantaine d'arrondis juste au-dessus du seuil des séries, le temps écoulé tremble plus que la tolérance et Newton ne conclut pas. Le calcul refait alors un essai avec les séries prolongées. Le premier essai ne change pas d'un bit, donc les parties enregistrées restent valables.
- **Preuve.** Le cas de la CI, plus 200 000 orbites entre 0,95 et 1,05 fois la vitesse de libération : aucune abandonnée. Rouge avant la correction.
- **Licence de police.** Fins de ligne Windows converties par Git, empreinte différente sur la CI. Le fichier est en fins de ligne Unix.

## 2026-12-30 · J03 · La fenêtre

- **Contribution.** `kerr` ouvre une fenêtre, charge la scène sans la bloquer, dessine, écoute souris et clavier, sauvegarde et rouvre. Parcours écrits, rejoués sur la vraie application, et relevé image par image.
- **Preuve.** Premier parcours sur M1 Max en 1 920 × 1 080, machine partagée avec d'autres sessions : 94 images par seconde, GPU 5,3 ms en médiane, 0,7 % d'images au-delà de 20,8 ms, dont celles des photos et de la réouverture. Ce n'est pas la mesure de référence.
- **Défaut trouvé par la CI.** Viser un corps presque au zénith déformait l'image d'un dix-milliardième. Le cas est ajouté.
- **Limites.** Le délai geste-image s'arrête à la fin du travail du GPU : la présentation réelle à l'écran n'est pas lisible depuis wgpu. Aucun essai sous Windows. Ni manette ni réglage des touches (J04).

## 2026-12-30 · J03 · La partie sans fenêtre

- **Contribution.** `kerr-jeu` réunit la scène, la session et la vue. Touches, automatisation et essais passent par les mêmes commandes, qui ont une forme écrite.
- **Preuve.** `crates/jeu/tests/partie.rs` : date choisie, Terre visée depuis la Lune, changement de corps, sauvegarde puis réouverture au même octet, bord des dates couvertes, 300 suites de commandes au hasard.
- **Défaut trouvé par le hasard.** Une latitude dépassait sa borne d'un arrondi en passant des étoiles au sol, puis changeait à la réouverture.
- **Limites.** Les commandes de caméra ne sont pas encore dans le catalogue que lira TARS.

## 2026-12-30 · J03 · Contenus, vue et moteur de la première scène

- **Contribution.** `kerr-contenu` lit les manifestes, les reliefs, les étoiles, et prépare les textures. `kerr-vue` place la caméra et rend un cliché immuable. `kerr-rendu` dessine : air à diffusion multiple, nuages, eau, villes, relief lunaire et ses ombres, éclipses, étoiles, exposition automatique. `kerr-capture` écrit une image sans fenêtre.
- **Preuve.** `crates/rendu/tests/scene.rs` mesure des quantités de lumière. Soleil à 1 % près, pleine Lune à 6 %, Terre à 12 % par couleur, étoiles à 6 % quel que soit le champ. Transmission de l'air à 0,002 près d'une intégrale fine. Éclipse du 12 août 2026 au lieu publié par la NASA, éclipse de Lune rouge, 60 vues sans valeur indéfinie. Chaque épreuve chiffrée a son témoin ou sa borne étroite.
- **Défauts trouvés par ces preuves.** Disque noir au zénith du Soleil : racine d'un arrondi négatif. Masque d'eau vide et neige prise pour des villes : recettes corrigées. Étoile de Barnard ralentie : HYG borne les mouvements propres à 9 999,99. Terre trop sombre de 20 %.
- **Limites.** Sol et nuages à 2 km par point : flous sous 1 000 km d'altitude. Nuages figés, d'un seul jour de 2002. Pas de réfraction dans l'air, pas de lueur nocturne, pas de surfaces glacées en hiver. Aucune mesure de cadence.

## 2026-12-30 · J03 · Positions et orientations des astres

- **Contribution.** `kerr-monde` lit un extrait de DE440 et oriente Terre, Lune et Soleil. Une vue tient compte du trajet de la lumière et de l'aberration. Provenance de chaque contenu contrôlée par `kerr-controle origines`.
- **Preuve.** `crates/monde/tests/astres.rs`, contre des tables écrites par SPICE et ERFA : 907 états, 816 vues, 608 orientations. Témoins vus : Terre au barycentre, trajet oublié, UT1 confondu avec TT, pôle oublié, fichier altéré.
- **Écarts.** Position sous 30 cm. Terre à 2 ms d'arc du modèle complet, plus 3,3 ms d'horloge au pire entre deux mesures, soit 1,6 m à l'équateur.
- **Limites.** Lune selon le modèle de l'IAU, à environ 150 m des axes exacts. Après novembre 2026, l'heure de rotation de la Terre est prolongée.

## 2026-12-30 · Projet · Campagne de mutations

- [Deuxième campagne](https://github.com/TheSamLePirate/kerr/actions/runs/52844575572) sur mesures, monde, session, services, simulation et hôte : 1 347 mutants vus, 14 délais dépassés, 103 survivants, soit 93 %. L'objectif est de 90 %. Les survivants examinés sont surtout équivalents dans le solveur képlérien et la géodésie. Une part de ceux de la session reste à examiner.

## 2026-12-30 · J02 · Adaptateurs graphiques minimaux

- **Contribution.** `kerr-rendu` ouvre le périphérique et décrit ce qui tourne vraiment. `kerr-sonde` joue cinq scènes au résultat connu (occultation, calcul indirect, texture, profondeur sur dix décades, 4 096 rayons sur la Terre), puis un shader invalide et une perte de périphérique.
- **Preuve.** `cargo run -p kerr-sonde` sur M1 Max. Sonde WARP dans la CI Windows. Chaque scène refuse son défaut injecté.
- **Défaut trouvé.** L'utilitaire `create_buffer_init` de wgpu panique quand le périphérique est perdu. Le projet passe par la file d'envoi.
- **Limites.** Aucune fenêtre, aucune présentation, aucune mesure de temps. WARP ne dit rien des pilotes ni des performances d'un PC.

## 2026-12-30 · J02 · Fils d'exécution, disque, traçage (`f176cab`)

- **Contribution.** `kerr-hote`, seul paquet à lire l'heure et à créer des fils. Écriture qui survit à une coupure. Suivi d'un ordre de sa réception à l'image qui le montre.
- **Preuve.** `crates/hote/tests/equipe.rs` : une panique reste dans sa tâche, une réponse de l'ancienne scène est périmée, cent fermetures en plein travail ne laissent ni fil ni tâche. `crates/services/tests/stockage.rs` : coupure à chaque opération, avec tous les états qu'un disque peut garder, et un disque menteur que l'exploration démasque. `kerr-banc trace` : latence exacte de 0 à 3 images de retard.
- **Limites.** La latence est calculée en temps virtuel : aucune mesure réelle d'affichage n'existe encore. Le modèle de disque ne couvre ni secteurs défectueux ni disques en réseau.

## 2026-12-30 · J02 · Archives de relecture (`6d48583`)

- **Contribution.** Première moitié du laboratoire : une archive contient un départ, ce qui a été accepté et des points de contrôle complets. `kerr-banc enregistrer` et `kerr-banc relire`.
- **Preuve.** `crates/session/tests/archive.rs`. `hotes/banc/archives/j01-v1.kerr` vient de macOS ARM et doit être conforme sur chaque hôte. Sa jumelle altérée de 1 µm/s doit être refusée, avec l'intervalle et le champ (`v0.x`, entre 152 et 1 152 s). La CI le fait sous Windows et Linux.
- **Corrigé en chemin.** Le gel du laboratoire comptait comme un état de la partie : une archive prise sous gel aurait divergé pour rien. L'empreinte J01 change pour cette seule raison.
- **Limites.** L'ajout ou le retrait d'une entité ferme l'archive : il faut en commencer une autre.

## 2026-12-30 · Projet · Licence et dépôt public

- GPL 2.0 ou ultérieure, règles d'entrée des ressources (D-012 à D-014). Aucune ressource de l'ancien jeu n'est dans ce dépôt.

## 2026-12-30 · J01 · Sauvegarde versionnée (`9befcc9`)

- **Contribution.** Contrat S05 du plan, partie format : la lecture construit une session neuve, une entité illisible est gardée intacte et réécrite telle quelle, un ordre déjà exécuté ne repasse pas.
- **Preuve.** `crates/session/tests/sauvegarde.rs` et `src/document.rs`. Toute troncature et tout bit inversé sont détectés, les contenus hostiles sont refusés sans paniquer. La partie J01 est fermée et rouverte par le banc. `tests/parties/v1.kerr` fige le format 1.
- **Limites.** Pas encore d'écriture sur disque : publication atomique, disque plein et coupure pendant l'écriture restent à faire en J03. L'import des parties de l'ancien jeu aussi (J04).

## 2026-12-30 · J01 · Opérations externes et files de travail (`8b0ac99`)

- **Contribution.** `kerr-services` : contrat J01.4 §5 (résultat inconnu, réconciliation, coût engagé) et J01.3 (classes, quotas, vieillissement).
- **Preuve.** `crates/services/tests/`. Les 46 656 suites de six gestes sur une opération suivent un modèle écrit à part. Le travail de fond passe en 1,1 s au plus sous un flot continu d'échéances. DG-1092 (réservations simultanées) a son essai.
- **Limites.** Aucun fil d'exécution ni réseau : l'hôte les apportera en J02 et J05. Le budget n'a pas encore de fenêtre glissante (J13).

## 2026-12-30 · J01 · Axes, événements dans le pas, lecture entre entités (`107a884`)

- **Contribution.** Axes tenus avec bornes, priorité, expiration et coupure. Le pas de la session s'arrête à l'instant exact d'un événement annoncé. Une entité lit une autre au début du pas.
- **Preuve.** `crates/session/tests/pas.rs`. Contact d'une chute à 2 ns près, identique à 7, 30, 60 et 144 Hz, et à la relecture. Témoins fautifs : événement hors du pas, rafale sans fin.
- **Limites.** L'expiration d'un axe se compte en temps simulé. Aucun appareil réel n'utilise encore ces axes.

## 2026-12-30 · J00 et J01 · Registre, oracles, noyau de session (`107a884`)

- **Contribution.** Registre de 5 438 entrées, ressources et droits, temps exact, WGS 84, ordres atomiques, relecture, corps libre képlérien.
- **Preuve.** [CI du commit](https://github.com/TheSamLePirate/kerr/actions/runs/52838257621) : la partie J01 donne la même empreinte sous Windows x64 MSVC, Linux, macOS ARM et macOS x86-64. SEC-EC130-01 est le premier défaut du registre à avoir son essai.
- **Défauts trouvés par mutation.** Le solveur képlérien repartait en bissection une fois convergé : 200 itérations au pire, 14 après correction. L'horloge pouvait disparaître du relevé d'état sans qu'aucun essai ne le voie.
- **Limites.** Campagne de mutations locale interrompue, à refaire sur la CI.
