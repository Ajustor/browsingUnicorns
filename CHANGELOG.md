# Changelog

Toutes les évolutions notables de browsingUnicorns. Format :
[Keep a Changelog](https://keepachangelog.com/fr/1.1.0/), versions
[SemVer](https://semver.org/lang/fr/).

## [Unreleased]

### Corrigé

- Le bloqueur de pubs n'utilisait qu'une partie des filtres d'uBlock Origin :
  il télécharge maintenant aussi ceux que ces listes rangent dans d'autres
  fichiers, et la liste « Unbreak » qui évite de casser des sites.
- Les filtres d'uBlock Origin prévus pour un autre navigateur ou pour un autre
  type d'appareil ne s'appliquent plus.
- Les scripts du navigateur laissaient dans les pages des noms qui n'existent
  que chez lui, auxquels un site pouvait le reconnaître : la plupart ont
  disparu.

## [0.42.2] - 2026-12-29

### Corrigé

- Avec le thème clair, l'infobulle d'un onglet au titre coupé était écrite en
  blanc sur blanc. Même correction pour la barre des sites installés et celle
  des pages d'extension.

## [0.42.1] - 2026-12-27

### Corrigé

- Sur Android, l'application ou ses pages pouvaient se figer : en changeant de
  page, pendant la synchro, en ouvrant un site installé depuis le navigateur,
  ou après avoir fermé puis rouvert l'application.
- Sur Android, l'application pouvait s'arrêter en ouvrant un lien dans un
  nouvel onglet ou quand une page jouait un son très court.
- Sur Android, la page affichée qu'Android a fermée faute de mémoire se
  recharge toute seule, au lieu d'annoncer qu'elle a planté.
- Sur Android 10 et plus, une page qui ne répond plus peut être arrêtée : elle
  bloquait aussi les autres onglets.

## [0.42.0] - 2026-12-25

### Ajouté

- Des groupes d'onglets dans des groupes (bureau) : clic droit sur un onglet
  groupé pour le mettre dans un nouveau sous-groupe, clic droit sur un groupe
  pour le déplacer dans un autre ou le sortir de son groupe parent. Avec les
  onglets à gauche, ils forment une arborescence ; replier un groupe replie
  tout ce qu'il contient.

### Modifié

- « Retirer du groupe » sort l'onglet d'un seul niveau : d'un sous-groupe, il
  passe dans le groupe qui le contient.

## [0.41.4] - 2026-12-25

### Corrigé

- Sous Windows, ouvrir un fichier de l'ordinateur (double-clic, ou son chemin
  dans la barre d'adresse) affiche le fichier au lieu de lancer une recherche.

## [0.41.3] - 2026-12-23

### Corrigé

- Sous Windows, le navigateur pouvait se figer en manipulant les onglets
  (ouvrir, fermer, changer) au moment où un champ de texte de la page prenait
  ou perdait le clavier.

## [0.41.2] - 2026-12-18

### Corrigé

- Sous Android, les fichiers téléchargés gardent leur nom et leur extension
  au lieu de devenir des `.bin`, y compris ceux générés par la page.

## [0.41.1] - 2026-12-17

### Corrigé

- Sous Windows, passer vite d'un onglet en sommeil à l'autre sans attendre
  qu'ils se rechargent ne fige plus le navigateur.

## [0.41.0] - 2026-12-17

### Modifié

- Un lien qui s'ouvre dans un nouvel onglet (`target="_blank"`,
  `window.open`) affiche maintenant cet onglet au lieu de le laisser
  derrière. Le clic molette, Ctrl+clic (Cmd+clic sur macOS) et « Ouvrir le
  lien dans un nouvel onglet » du menu clic droit l'ouvrent toujours
  derrière ; Ctrl+Maj+clic l'affiche, comme dans Chrome. Sur Android, rien
  ne change.

## [0.40.3] - 2026-12-16

### Modifié

- La synchro est plus espacée : 2 minutes après un changement (au lieu de
  15 s) et au moins toutes les 15 minutes (au lieu de 5), sur ordinateur
  comme sur Android. Chaque page visitée comptait comme un changement et
  épuisait le quota du relais en soirée. « Synchroniser maintenant » reste
  immédiat.

## [0.40.2] - 2026-12-13

### Corrigé

- Sous Windows, la fenêtre se déplace de nouveau par sa barre de titre
  quand le panneau de droite est ouvert : le clic y était souvent ignoré.

## [0.40.1] - 2026-12-11

### Corrigé

- Les popups d'extensions qui prennent leur taille une fois lancées
  (Bitwarden) ne restent plus étroites : elles s'élargissent à leur contenu.

## [0.40.0] - 2026-12-10

### Modifié

- Les fenêtres d'installation d'une appli et de mise à jour prennent
  l'apparence des fenêtres d'unicorns-ui : boutons à droite, le principal
  tout à droite. La fenêtre de mise à jour garde son bandeau violet.
- Passage à egui 0.38 (la bibliothèque qui dessine l'interface).

### Corrigé

- Dans l'historique, les favoris et les profils, un clic sur le titre d'une
  ligne l'ouvre : seul un clic à côté du texte le faisait.

## [0.39.1] - 2026-12-09

### Corrigé

- F11 met la fenêtre en plein écran, la page seule, et l'en sort : il
  n'avait aucun effet sur ordinateur.

## [0.39.0] - 2026-12-08

### Modifié

- Les onglets se distinguent mieux : chaque onglet inactif a un léger fond
  (plus marqué sous la souris), et l'onglet actif une barre cyan en haut.
- L'apparence du navigateur vient désormais d'unicorns-ui, la bibliothèque
  partagée par les applis Unicorns (couleurs, police, style des barres du
  haut, éléments du panneau latéral) : la même que Coding Unicorns.
- Les boutons du panneau latéral montrent le focus du clavier, et chaque
  interrupteur s'active avec Espace ou Entrée.
- Dans le panneau des téléchargements, le cyan de la progression est plus
  foncé en thème clair, donc lisible.

### Corrigé

- Un appui sur le bord de la fenêtre pour la redimensionner ne déclenche
  plus en même temps le bouton ou la barre de défilement qui est dessous
  (le bouton Fermer en haut à droite, notamment).

## [0.38.0] - 2026-12-08

### Ajouté

- Windows : l'adresse d'un lien survolé par la souris s'affiche en bas à
  gauche de la page, comme dans Chrome ou Edge.

## [0.37.2] - 2026-12-08

### Corrigé

- Android : la page des onglets s'ouvre sur l'onglet actif, au milieu de
  l'écran, au lieu du haut de la liste ; de même en passant des onglets
  normaux aux onglets privés.
- Le cœur de l'app Android se compile de nouveau sous Windows.

## [0.37.1] - 2026-12-08

### Ajouté

- Android : Google Pay (et les autres applis de paiement) dans les moyens de
  paiement des sites qui le proposent (API Payment Request de la WebView,
  avec une WebView 136 ou plus récente).
- Android : quand l'app s'est arrêtée ou a rencontré une erreur, son rapport
  (détails techniques, aucune donnée de navigation) est proposé au démarrage
  suivant, à partager pour la faire corriger. Les erreurs du cœur pendant le
  chargement des pages sont notées au lieu d'arrêter l'app.

### Corrigé

- Android : les sites qui se servent de cookies d'un autre domaine
  (connexion, paiement, panier servis par un autre site) les gardent : la
  WebView les refusait, Chrome les accepte. Les cookies sont aussi écrits
  sur le disque quand l'app passe en arrière-plan : une connexion juste
  avant qu'Android arrête l'app n'est plus perdue.
- Android : les boutons « Ouvrir l'application » des sites (Gmail…) ouvrent
  l'application : un lien `intent:` dans un nouvel onglet ou une fenêtre ne
  faisait rien, et un script lancé par le bouton n'était pas reconnu comme
  l'action de l'utilisateur. Un lien touché vers un site dont l'application
  est installée l'ouvre dans cette application, comme dans Chrome
  (Android 11+).
- Android : une fenêtre ouverte pour un lien dont la page s'arrête ne fait
  plus s'arrêter l'app.

## [0.37.0] - 2026-12-07

### Ajouté

- Android : installer un site comme application. Sur une application web
  progressive (un site avec un manifeste), un bouton cyan apparaît dans la
  barre d'adresse ; tout autre site s'installe depuis le menu (*Ajouter à
  l'écran d'accueil*). Le nom se choisit avant l'installation ; l'icône, la
  couleur, la page de départ et le périmètre viennent du manifeste, sinon de
  la page. Android demande ensuite de poser son raccourci sur l'écran
  d'accueil.
- Android : une application s'ouvre dans sa propre fenêtre, sans onglets ni
  barre d'adresse, avec sa propre entrée dans les applications récentes (son
  nom, son icône, sa couleur). Une barre fine à sa couleur : son icône pour
  revenir à sa page de départ, recharger, menu (ouvrir dans le navigateur,
  partager, copier l'adresse). Elle partage les cookies et les données des
  sites du navigateur : on y reste connecté. Les liens touchés vers un autre
  site s'ouvrent dans le navigateur ; hors de son périmètre, la barre montre
  le site affiché.
- Android : la vue *Applications* du menu liste celles installées : les
  ouvrir, remettre leur raccourci sur l'écran d'accueil, les désinstaller
  (leur raccourci est alors désactivé).

## [0.36.0] - 2026-12-06

### Ajouté

- Installer un site comme application (ordinateur). Sur une application web
  progressive (un site avec un manifeste), un bouton cyan apparaît à côté de
  l'étoile ; tout autre site s'installe depuis la nouvelle vue *Applications*
  du panneau de droite, qui liste aussi celles installées (ouvrir,
  désinstaller). Le nom se choisit avant l'installation ; l'icône, la couleur,
  la page de départ et le périmètre viennent du manifeste, sinon de la page.
- Une application s'ouvre dans sa propre fenêtre, sans onglets ni barre
  d'adresse : une barre de titre fine à sa couleur (icône pour revenir à sa
  page de départ, précédent, recharger, titre, menu : ouvrir dans le
  navigateur, copier l'adresse, rechercher, imprimer, désinstaller). Elle
  partage les cookies du profil : on y reste connecté comme dans le
  navigateur. Ses liens vers un autre site s'ouvrent dans le navigateur ;
  hors de son périmètre, la barre le dit et propose d'ouvrir la page dans le
  navigateur.
- Chaque application a son lanceur dans le menu du système, avec son icône :
  un fichier `.desktop` sur Linux (fenêtres regroupées sous son icône), un
  raccourci dans le menu Démarrer sur Windows (avec son propre
  AppUserModelID pour la barre des tâches), une app dans `~/Applications` sur
  macOS. `browsingUnicorns --profile <id> --app <id>` l'ouvre ; les lanceurs
  sont réécrits si le navigateur a changé de place (AppImage déplacée).

### Corrigé

- Linux : les sites suivent de nouveau le mode sombre du bureau
  (`prefers-color-scheme`). WebKitGTK ne lisait que le thème GTK, que le mode
  sombre de GNOME et KDE ne change plus ; le réglage du bureau (portail XDG
  `color-scheme`) est maintenant lu et suivi quand il change. Les panneaux du
  navigateur suivent eux aussi le bureau (X11 ne le leur disait pas).
- Android : les sites ne sont plus toujours en thème sombre. La WebView lisait
  le thème de l'app, sombre ; elle suit maintenant le mode clair ou sombre
  d'Android.
- Linux : une fenêtre ouverte depuis l'AppImage (onglet détaché, fenêtre
  privée) relance l'AppImage elle-même, et ne perd plus ses fichiers quand la
  première fenêtre se ferme.

## [0.35.1] - 2026-12-06

### Corrigé

- Linux : l'app démarre de nouveau sous Wayland. La fenêtre s'ouvre via
  XWayland (la vue web ne s'attache qu'à une fenêtre X11) au lieu de
  s'arrêter sur « could not open the first tab ».

## [0.35.0] - 2026-12-03

### Ajouté

- L'AppImage (et l'app macOS) ajoute la commande `browsingUnicorns` au `PATH` à chaque
  lancement : un lien dans `~/.local/bin` (ou `/usr/local/bin` sur macOS),
  ajouté au fichier de démarrage du shell (bash, zsh, fish) s'il le faut.
- `install.sh` ajoute lui-même `~/.local/bin` au `PATH` (bash, zsh, fish) au
  lieu d'afficher la ligne à copier ; `NO_MODIFY_PATH=1` s'en passe.

### Corrigé

- Linux : l'AppImage et le binaire seul démarrent de nouveau. Compilés sur la
  dernière Ubuntu, ils exigeaient une glibc trop récente (« version
  `GLIBC_2.43' not found ») ; ils le sont maintenant sur Ubuntu 22.04 et
  tournent sur toute distribution avec la glibc 2.35 ou plus récente (Ubuntu
  22.04+, Debian 12+, Fedora 36+…). La release vérifie ce plafond.
- Windows : les sites peuvent de nouveau envoyer des notifications. WebView2
  les refusait sans rien dire ; le bandeau d'autorisation (déjà présent sous
  Linux) demande maintenant, et la réponse vaut pour le site jusqu'à la
  fermeture.

## [0.34.2] - 2026-12-01

### Corrigé

- Une vidéo YouTube dont l'onglet est mis en veille reprend là où elle en
  était quand on y revient, au lieu de repartir du début.
- Windows : l'icône de l'application épinglée à la barre des tâches ne
  disparaît plus après une mise à jour. Une épingle déjà sans icône se
  répare en la désépinglant puis en la réépinglant.

## [0.34.1] - 2026-11-30

### Corrigé

- Windows : le navigateur ne se fige plus quand on change d'onglet pendant
  qu'un onglet en veille qu'on vient de rouvrir se charge.

## [0.34.0] - 2026-11-28

### Ajouté

- Android : appui long sur un lien ou une image : ouvrir dans un nouvel
  onglet (ou un onglet privé), copier ou partager le lien, ouvrir, copier
  ou télécharger l'image.
- Android : rechercher dans la page, partager la page, copier son adresse
  (menu).
- Android : « Version ordinateur », onglet par onglet.
- Android : « Pages sombres » (réglages) : les sites sans thème sombre sont
  assombris.
- Android : la musique et le son d'une page continuent quand l'application
  passe en arrière-plan, avec une notification pour mettre en pause ; un
  onglet qui joue n'est plus mis en veille.

### Corrigé

- Android : la touche Entrée du clavier fait de nouveau un retour à la
  ligne dans les zones de texte des pages.
- Android : les connexions par fenêtre (« Se connecter avec Google »,
  Apple...) aboutissent : la fenêtre s'ouvre par-dessus la page, qui garde
  le lien avec elle, et se ferme d'elle-même à la fin.

### Performances

- Android : les filtres cosmétiques du bloqueur arrivent avec ses
  scriptlets, site par site, au lieu d'un script de 45 Ko analysé dans
  chaque cadre de chaque page ; les onglets privés en profitent aussi.
- Android : la vignette d'un onglet est copiée par le GPU, en arrière-plan,
  au lieu d'un nouveau rendu logiciel de la page à chaque changement
  d'onglet.

## [0.33.0] - 2026-11-27

### Ajouté

- Android : un téléchargement terminé propose de l'ouvrir (« Ouvrir »),
  ou la liste des téléchargements si aucune application ne sait le lire.

### Sécurité

- Les mises à jour sont signées : le navigateur refuse une mise à jour
  dont la signature ne correspond pas à sa clé.
- Une page web ne peut plus lire les fichiers des extensions ni se faire
  passer pour l'une d'elles ; chaque extension a sa propre clé, et ce
  qu'une extension injecte dans une page n'a que les droits d'un script
  de contenu.
- Les paquets d'extension (.crx) sont vérifiés par leur signature ; un
  paquet ne peut plus prendre l'identité d'une autre extension. Leur
  taille une fois décompressés est bornée.
- Une extension ne peut plus lire de fichier hors de son dossier, ni
  atteindre le réseau local par une redirection.
- Une iframe (une pub, par exemple) ne peut plus proposer d'enregistrer
  ou de remplacer un mot de passe.
- La clé de synchronisation est chiffrée comme les mots de passe
  (Windows) ; sous macOS et Linux, le profil n'est lisible que par son
  utilisateur.
- Android : les fenêtres et les liens vers d'autres applications ne
  s'ouvrent qu'après un geste de l'utilisateur ; un téléchargement depuis
  un onglet privé n'envoie plus les cookies du profil normal.

### Corrigé

- Taper une adresse dans un onglet planté ou endormi ne faisait rien.
- Un fichier de session illisible faisait perdre tous les onglets ; il est
  mis de côté (`.bak`).
- « Jamais pour ce site » effaçait le mot de passe enregistré sans nom
  d'utilisateur.
- Le bloqueur prenait les sous-domaines de sites aux noms courts
  (`zdf.de`, `ovh.fr`, `t.co`) pour des tiers.
- Un historique plein était réécrit à chaque synchronisation, et un échec
  de synchronisation retardait la suivante de 5 minutes.
- Fermer un groupe d'onglets réveillait ses onglets endormis ; Ctrl+Maj+T
  rouvrait les fenêtres d'extension comme des onglets.
- Les dossiers de favoris de même nom pouvaient apparaître en double.
- Une option inconnue sur la ligne de commande était ouverte comme une
  adresse.
- Android : un changement de langue ou de taille de police lançait un
  second navigateur sur le même profil ; ouvrir un onglet depuis une
  extension pouvait planter ; l'APK universel s'installait sur les
  appareils 32 bits sans y démarrer ; la page de fond d'une extension ne
  revenait pas après un plantage ; un gros fichier généré par une page
  pouvait saturer la mémoire.

### Performances

- Au repos, le navigateur ne se réveille plus : plus de dessin 60 fois par
  seconde sous Linux, plus de réveil chaque seconde avec la synchro, ni
  pendant le chargement d'une page.
- Moins de travail à chaque image (session, favoris, bibliothèque,
  bloqueur, icônes) et plus d'écriture disque sur le fil de l'interface.
- Icônes de sites réduites à 32 px et gardées pour les onglets ouverts
  seulement.
- macOS et Linux : les règles du bloqueur ne sont recompilées que si elles
  changent, et le moteur ne garde que les règles cosmétiques.
- La synchronisation n'envoie plus rien quand rien n'a changé.
- Android : APK d'environ 8 Mo plus léger ; les pages sont mises en pause
  quand l'application passe en arrière-plan.

## [0.32.0] - 2026-11-26

### Ajouté

- Rechercher dans la page (Ctrl+F, Cmd+F sur macOS) et imprimer (Ctrl+P,
  Cmd+P) sur macOS et Linux : une barre de recherche sous la barre
  d'outils (Entrée : suivant, Maj+Entrée : précédent, Échap : fermer).
  Sous Windows, la page garde la barre de recherche et l'aperçu avant
  impression de WebView2.
- Linux : un bandeau demande avant qu'un site utilise la caméra, le micro,
  l'écran, la position ou les notifications ; la réponse vaut pour le site
  jusqu'à la fermeture. Ils étaient refusés sans rien dire (pas de
  visioconférence possible).
- Android : la caméra, le micro et la position se demandent site par site,
  puis à Android ; ils étaient refusés sans rien dire.

### Corrigé

- Android : envoyer un fichier depuis une page (`<input type="file">`) ne
  faisait rien. Le sélecteur de fichiers d'Android s'ouvre.
- macOS : l'application était fermée par le système dès qu'un site
  demandait la caméra ou le micro, et un site pouvait les utiliser sans
  qu'on le lui accorde. macOS demande maintenant, site par site.

## [0.31.0] - 2026-11-26

### Ajouté

- Les onglets endormis (restaurés au démarrage, ou mis en veille) gardent
  l'icône de leur site au lieu d'un globe, sans recharger leur page.
  L'icône de chaque site est gardée sur le disque, en petit ; rien n'est
  gardé des onglets privés.

### Modifié

- Android : un APK par processeur, plus léger à télécharger (14 Mo au lieu
  de 20).
  `browsingUnicorns-android-arm64.apk` pour les téléphones et tablettes,
  `browsingUnicorns-android-x86_64.apk` pour les émulateurs. La mise à jour
  intégrée télécharge celui de l'appareil ; l'APK universel reste publié.
- Les barres de défilement des listes et des panneaux sont plus larges
  quand le curseur est dessus, plus faciles à voir et à attraper.

## [0.30.0] - 2026-11-26

### Ajouté

- Le navigateur consomme beaucoup moins de mémoire : au démarrage, les
  onglets restaurés gardent leur titre mais ne chargent leur page qu'une
  fois affichés, et un onglet resté 30 minutes sans être affiché se met en
  veille (sa page est déchargée, puis rechargée quand on y revient). Les
  onglets endormis apparaissent grisés. Restent éveillés l'onglet affiché,
  son voisin d'écran scindé, ceux qui jouent du son et les pages
  d'extension. *Réglages › Onglets* permet de couper la mise en veille.
  Sur Android, les onglets s'endorment aussi quand le système manque de
  mémoire.
- Une page qui plante affiche « Cette page a planté » avec un bouton
  Recharger, au lieu de rester blanche. Si tout le moteur de pages plante
  (Windows), l'onglet affiché repart tout seul.
- Les fenêtres que les extensions ouvrent (la fenêtre de passkey de
  Bitwarden…) flottent au milieu de la page, à leur taille, avec leur titre
  et un bouton de fermeture, au lieu de s'ouvrir dans un onglet. Les fermer
  ramène à l'onglet d'où elles viennent.
- macOS et Linux : cliquer dans l'autre page de l'écran scindé la rend
  active, et cliquer dans une page ferme les menus ouverts, comme sous
  Windows.

### Corrigé

- Android : une page qui plantait, ou que le système arrêtait faute de
  mémoire, fermait toute l'application.
- La largeur de la colonne d'onglets retombait au minimum à chaque
  lancement : elle ne change plus que lorsqu'on tire son bord.

## [0.29.0] - 2026-11-26

### Modifié

- Une mise à jour trouvée au démarrage s'annonce dans une fenêtre, à la
  place du bandeau en bas : ce qu'elle apporte, puis « Mettre à jour »,
  « Plus tard » ou « Ignorer cette version », le téléchargement, et le
  redémarrage (sur Android, l'installation). Une recherche faite à la main
  ne l'ouvre pas : sur ordinateur, À propos et le bouton de la barre
  d'outils proposent la mise à jour ; sur Android, l'entrée du menu devient
  « Mettre à jour vers la … ».

## [0.28.1] - 2026-11-26

### Corrigé

- Le menu du clic droit sur un onglet restait ouvert quand on cliquait
  dans la page : il se ferme désormais (Windows).

## [0.28.0] - 2026-11-26

### Ajouté

- Écran scindé : deux onglets côte à côte. Dans le menu d'un onglet,
  « Afficher à côté de l'onglet actif », ou « Scinder avec un nouvel
  onglet » sur l'onglet actif. La barre entre les deux pages se tire pour
  changer leurs largeurs (double-clic : moitié-moitié), la page active est
  entourée, et cliquer dans l'autre la rend active (Windows). Les deux
  onglets restent l'un à côté de l'autre, et l'écran scindé est retrouvé au
  prochain lancement. « Fermer l'écran scindé » (ou déplacer, épingler,
  fermer l'un des deux) les sépare.

## [0.27.0] - 2026-11-26

### Ajouté

- Les onglets peuvent s'afficher dans une colonne à gauche plutôt qu'en
  haut : *Réglages › Onglets › Position*, ou le menu d'un onglet. La
  barre d'outils devient alors la barre de titre (on y attrape la
  fenêtre, ses boutons sont à droite). Dans la colonne : les onglets
  épinglés en icônes, puis un onglet par ligne sous l'en-tête de son
  groupe (cliquer l'en-tête replie le groupe). Son bord se tire pour
  l'élargir, et elle se replie sur les seules icônes. Glisser un onglet
  le déplace, le met dans un groupe, ou l'ouvre dans sa propre fenêtre.

## [0.26.0] - 2026-11-26

### Ajouté

- Quand une mise à jour est là, le panneau À propos propose directement
  « Mettre à jour » puis « Redémarrer », à la place de « Rechercher des
  mises à jour ».

### Corrigé

- La fenêtre de passkey de Bitwarden (PayPal, Amazon…) s'ouvrait vide :
  une page d'extension ouverte dans un onglet ne recevait pas les messages
  de son extension. Elle les reçoit désormais, comme la popup de la barre.
- Les pages des extensions ne reçoivent plus les scripts injectés dans les
  sites (ceux des extensions, du bloqueur et des mots de passe), comme dans
  Chrome.
- Le titre d'un onglet trop long ne s'affiche plus deux fois au survol.

## [0.25.0] - 2026-11-25

### Ajouté

- YouTube : les passages sponsorisés des vidéos (sponsors lus par le
  vidéaste, autopromo) sont sautés tout seuls, grâce aux segments de
  [SponsorBlock](https://sponsor.ajay.app). Une note « Sponsor passé » sur
  le lecteur propose de revenir en arrière. La vidéo regardée n'est pas
  révélée : seuls les 4 premiers caractères de l'empreinte de son
  identifiant sont envoyés. Rien n'est sauté pendant une pub.
- YouTube : les vidéos sponsorisées sont retirées de l'accueil, des
  recherches et des suggestions, ainsi que les bannières promotionnelles.
  *Bloquer sur ce site* coupe les deux, comme le reste du bloqueur.

### Corrigé

- Bitwarden efface au démarrage ses données de session périmées, au lieu
  d'échouer à les déchiffrer (`chrome.storage.*.getKeys`).

## [0.24.1] - 2026-11-25

### Corrigé

- Bitwarden ne remplissait plus rien depuis la 0.21.0 : ni icône ni menu
  dans les champs, et le bouton Remplir sans effet. Le premier message
  qu'une extension envoie en se chargeant dans une page se perdait.
- « Rechercher des mises à jour » ne faisait rien quand une mise à jour
  téléchargée avait été remise à plus tard : son bandeau réapparaît.

### Modifié

- Une mise à jour disponible se voit davantage : un bouton « Mettre à
  jour » (puis « Redémarrer ») dans la barre d'outils, qui reste affiché
  même remis à plus tard, un bandeau violet en bas de la fenêtre dont le
  bouton Nouveautés ouvre les notes de la version, et un point sur
  l'icône À propos du panneau de droite.

## [0.24.0] - 2026-11-25

### Ajouté

- Nouveautés : une nouvelle vue du panneau de droite présente les notes
  de chaque version, avec la version installée signalée. Après une mise
  à jour, le panneau s'ouvre de lui-même sur ce qui a changé ; un point
  sur son icône rappelle les notes pas encore lues.
- À propos : les notes de la version disponible s'affichent sous le
  bouton de mise à jour.

### Modifié

- Les onglets se réduisent désormais par défaut quand ils ne tiennent
  plus dans la barre (Réglages > Onglets pour revenir au défilement).
- Le panneau de droite a été redessiné : les vues sont choisies dans une
  barre d'icônes, l'historique est rangé par période (dernière heure,
  24 heures, semaine, mois), chaque page a une pastille aux couleurs de
  son site, et la synchronisation, les extensions, les scripts, les
  profils et la page À propos sont présentés en cartes, avec des
  interrupteurs pour activer ou désactiver les extensions et les
  scripts.

## [0.23.1] - 2026-11-25

### Modifié

- Les réglages ont été redessinés : une carte par section avec son
  icône, des interrupteurs au lieu des cases à cocher, un choix en deux
  boutons pour les onglets (défiler ou réduire), des menus et des champs
  de la même largeur et de la même hauteur.

## [0.23.0] - 2026-11-25

### Ajouté

- Réglages > Onglets : quand les onglets ne tiennent plus dans la barre,
  choisir entre les faire défiler (comme avant) ou les réduire pour
  qu'ils tiennent ; trop étroits, ils n'affichent plus que leur icône.
  Réglage propre à chaque appareil.
- Un onglet déposé sur l'étiquette d'un groupe rejoint ce groupe, même
  replié.

## [0.22.0] - 2026-11-25

### Ajouté

- Onglets épinglés : clic droit sur un onglet, *Épingler l'onglet*. Ils
  restent en tête de la barre, réduits à leur icône, sans bouton de
  fermeture.
- Groupes d'onglets : clic droit sur un onglet, *Ajouter à un nouveau
  groupe* ou *Ajouter au groupe*. Chaque groupe a un nom et une couleur ;
  un clic sur son étiquette le replie ou le déplie, un clic droit permet
  de le renommer, d'en changer la couleur, de le dissocier ou de le
  fermer. Un onglet déposé entre deux onglets d'un groupe le rejoint, et
  les liens ouverts depuis un onglet groupé restent dans son groupe.
- Les onglets épinglés et les groupes sont retrouvés au redémarrage.
- Recherche dans les onglets ouverts (Ctrl+Shift+A, ou la loupe de la
  barre d'onglets), comme « aller au fichier » d'un éditeur : les lettres
  tapées, dans l'ordre, sur le titre et l'adresse ; ↑↓ puis Entrée pour
  aller à l'onglet.

## [0.21.1] - 2026-11-24

### Corrigé

- Les cadres qu'une extension insère dans une page (menu de
  remplissage, fenêtre de connexion…) étaient bloqués par les sites
  dont la politique de sécurité (CSP) n'autorise que leurs propres
  cadres, comme la page de connexion d'arte.tv (« Ce contenu a été
  bloqué »). Comme dans Chrome, les pages des extensions sont désormais
  admises (Windows).
- La proposition d'enregistrer un mot de passe ne s'affiche plus que
  dans l'onglet où il a été saisi, au lieu de suivre d'un onglet à
  l'autre.

## [0.21.0] - 2026-11-24

### Ajouté

- Import depuis un autre navigateur (*Settings* > « Importer depuis un
  autre navigateur », sur ordinateur) : un clic sur Chrome, Edge, Brave,
  Vivaldi ou Firefox importe ses favoris et son historique (pas besoin de
  le fermer). Firefox est désormais lu directement, sans passer par un
  export HTML.
- Import des mots de passe depuis le fichier CSV qu'exportent Chrome,
  Edge, Firefox ou Bitwarden : seuls les identifiants pas encore
  enregistrés sont ajoutés, et ils se synchronisent ensuite comme les
  autres.

### Corrigé

- Les scripts d'extension qui prennent leur API dans `chrome` ou
  `browser` au chargement (extensions construites avec WXT ou le
  polyfill webextension, comme heylogin) tombaient sur le `chrome` de la
  page, sans `runtime` sur certains postes : le script plantait et
  heylogin.app demandait d'installer l'extension. Ils voient désormais
  l'API de leur extension, comme dans Chrome.

## [0.20.4] - 2026-11-24

### Corrigé

- Les scripts d'extension prévus « au tout début de la page »
  (`document_start`) pouvaient s'exécuter avant que la page ait son
  élément racine `<html>`, selon la vitesse du poste : ceux qui y
  ajoutent un élément plantaient (heylogin ne se signalait alors jamais à
  heylogin.app, qui demandait d'installer l'extension). Ils attendent
  désormais cet élément, comme dans Chrome.

## [0.20.3] - 2026-11-24

### Corrigé

- Un message d'une extension qui n'arrivait jamais à destination (page de
  fond en train de se recharger, ou pas encore démarrée) laissait
  l'expéditeur attendre indéfiniment : il reçoit désormais « pas de
  réponse » après 3 secondes, ou une erreur si la page de fond ne démarre
  pas dans les 10 secondes, comme dans Chrome. heylogin.app pouvait
  ainsi ne jamais apprendre que l'extension était installée.
- Une page de fond d'extension qui redémarre (après une mise à jour) ou
  se recharge n'était plus attendue : les messages envoyés pendant ce
  temps se perdaient. Ils sont désormais gardés jusqu'à ce qu'elle
  écoute, et ceux qu'elle traitait au moment de s'arrêter reçoivent
  « pas de réponse ».

## [0.20.2] - 2026-11-24

### Ajouté

- Les extensions installées depuis le Chrome Web Store ou Edge Add-ons se
  mettent à jour toutes seules : une fois par jour (30 secondes après le
  démarrage), la boutique est consultée et une version plus récente est
  installée, sa page de fond redémarrée. Une extension restée dans une
  vieille version n'était plus reconnue par son site (heylogin.app
  demandait d'installer l'extension). Les extensions chargées depuis un
  dossier ne sont pas touchées.

## [0.20.1] - 2026-11-24

### Corrigé

- Une page ouverte depuis le popup d'une extension (`window.open`) ne
  s'ouvrait pas : le bouton « Log in now » de heylogin, par exemple, ne
  faisait rien. Elle s'ouvre maintenant dans un nouvel onglet.

## [0.20.0] - 2026-11-24

### Ajouté

- Gestionnaire de mots de passe intégré, sur Windows, macOS, Linux et
  Android : après une connexion, une barre propose d'enregistrer le mot de
  passe (« Jamais » pour ce site, « Mettre à jour » s'il a changé) ; il est
  rempli à la visite suivante, y compris dans les connexions en deux étapes
  (identifiant puis mot de passe). Liste, copie et suppression dans
  *Settings* > *Mots de passe*. Sur Windows le fichier est chiffré pour
  l'utilisateur (DPAPI). Remplace l'enregistrement de WebView2.
- Synchronisation des comptes : les mots de passe enregistrés passent d'un
  appareil à l'autre (chiffrés de bout en bout, comme le reste), ainsi que
  les cookies des sites visités, pour rester connecté sur les autres
  appareils. Un cookie n'est importé qu'une fois : se déconnecter sur un
  appareil n'est pas annulé par la synchro suivante. Désactivable
  (« Rester connecté aux sites sur mes appareils synchronisés »).
  Certains sites (Google, banques…) peuvent quand même redemander la
  connexion.
- Android : en faisant défiler la page vers le bas, la barre d'adresse se
  réduit au nom du site et la barre du bas se cache ; elles reviennent en
  remontant, au changement de page ou d'un appui sur le nom du site.
- Android : tirer la page vers le bas depuis son haut la recharge.

## [0.19.0] - 2026-11-21

### Ajouté

- Windows : *Settings* > *Vidéos protégées*, « Réinitialiser les DRM et
  redémarrer ». Quand Netflix ou un autre site de streaming charge sans fin
  alors qu'il marche en fenêtre privée, les données DRM (Widevine,
  PlayReady) du profil sont abîmées, et effacer les données du site n'y
  touche pas. L'appli redémarre, les efface avant de rouvrir les pages, et
  rouvre les onglets ; les sites restent connectés.

### Corrigé

- Après une mise à jour sans installateur (exécutable seul, AppImage,
  macOS), l'appli redémarrait sur le profil par défaut au lieu de celui
  qui était ouvert.

## [0.18.1] - 2026-11-21

### Corrigé

- Windows : l'icône de l'appli manquait dans la barre des tâches et dans
  Alt+Tab (seule la petite icône de la fenêtre était donnée).

## [0.18.0] - 2026-11-21

### Ajouté

- Netflix (offre avec pub) : le bloqueur coupe le son des coupures pub et
  les accélère (×3 sous Windows, ×8 ailleurs), puis remet la vitesse et le
  son d'avant ; la pub affichée sur une vidéo en pause est fermée. Les pubs
  de Netflix viennent avec le film, aucune liste ne peut les bloquer. Suit
  le bouclier : coupé pour Netflix, le script ne tourne pas.

## [0.17.4] - 2026-11-20

### Modifié

- Android : l'app s'appelle désormais `ajustor.browsingunicorns`, l'identifiant
  enregistré auprès de la vérification des développeurs Android. C'est une
  nouvelle app pour le système : l'ancienne ne peut pas se mettre à jour
  vers elle. Installez cet APK à la main, récupérez vos données par la
  synchronisation, puis désinstallez l'ancienne.

## [0.17.3] - 2026-11-20

### Ajouté

- Android : l'app apparaît dans le menu *Partager* (« Ouvrir dans
  browsingUnicorns »). Un lien partagé depuis une autre app s'ouvre dans un
  nouvel onglet ; d'un texte « titre + lien », c'est le lien qui est
  ouvert, et un texte sans lien est cherché.

## [0.17.2] - 2026-11-20

### Corrigé

- Une vidéo mise en plein écran depuis une fenêtre maximisée laissait une
  bande en haut ou sur les côtés de l'écran (par exemple une barre de
  titre sur Disney+, un liseré sur Crunchyroll) : la fenêtre quitte
  maintenant l'état maximisé le temps du plein écran et le retrouve
  après (Windows).

## [0.17.1] - 2026-11-20

### Modifié

- Android : les mises à jour de l'app s'installent comme le font les
  boutiques d'applications (session d'installation d'Android) au lieu
  d'ouvrir le fichier téléchargé. Après une première mise à jour faite
  ainsi, les suivantes peuvent s'installer sans confirmation (Android 12 et
  plus). Un échec d'installation est expliqué.

## [0.17.0] - 2026-11-20

### Ajouté

- L'interface existe en français et en anglais, avec les messages d'erreur.
  Sur ordinateur, *Réglages > Langue* : *Automatique* (la langue du
  système), *English* ou *Français* ; le choix vaut pour tout l'appareil
  et s'applique tout de suite. Sur Android, l'app suit la langue du
  système, ou celle choisie pour elle dans les réglages d'Android (13 et
  plus).

## [0.16.0] - 2026-11-20

### Ajouté

- Les publicités YouTube sont bloquées : le bloqueur reprend les listes
  *uBlock filters* et *Quick fixes* d'uBlock Origin, avec leurs scriptlets
  (de petits scripts lancés avant ceux de la page pour retirer les
  publicités). Cela vaut pour tous les sites que ces listes couvrent, sur
  ordinateur comme sur Android. *Bloquer sur ce site* les désactive comme le
  reste.
- Les publicités Twitch sont contournées, sur ordinateur comme sur Android,
  avec le script *vaft* de TwitchAdSolutions. Twitch glisse ses publicités
  dans le flux vidéo lui-même : le plus souvent, la coupure est remplacée
  par le flux en basse qualité (360p) plutôt que retirée. *Bloquer sur ce
  site* le désactive comme le reste.

### Corrigé

- Les infobulles et les menus de l'interface (barre d'outils, onglets,
  favoris, téléchargements, liste du moteur de recherche) étaient cachés
  par la page : ils passent maintenant par-dessus (Windows).
- Certaines extensions du Chrome Web Store ne s'installaient pas (par
  exemple heylogin, qui demande un navigateur récent) : la boutique
  répondait « aucune extension avec cet identifiant ».
- Les extensions de Microsoft Edge Add-ons s'installent désormais, avec leur
  lien ou leur identifiant.
- Le bouton « Ajouter à Chrome » de la boutique installe maintenant
  l'extension (son téléchargement échouait). La boutique affiche encore son
  message « téléchargement annulé », mais l'extension est bien installée.

## [0.15.1] - 2026-11-19

### Corrigé

- La barre des téléchargements : les cartes descendaient en escalier
  au lieu d'être alignées, et les boutons *Open folder*, *Clear* et la
  croix restaient en haut au lieu d'être centrés sur elles.

## [0.15.0] - 2026-11-18

### Ajouté

- Rouvrir le dernier onglet fermé : Ctrl+Maj+T, clic droit sur le `+`, ou
  *Reopen closed tab* dans le menu sur Android. Il revient à sa place ; les
  onglets privés ne reviennent pas.
- Un onglet *Settings* dans le panneau latéral (un écran *Settings* sur
  Android) :
  - page d'accueil et moteur de recherche (DuckDuckGo, Google, Bing,
    Brave, Ecosia, Qwant, Startpage) ;
  - téléchargements : le dossier où ils arrivent, ou demander où
    enregistrer chaque fichier ;
  - proposer d'enregistrer les mots de passe tapés dans les pages
    (Windows ; une extension comme Bitwarden marche dans tous les cas) ;
  - le zoom retenu pour chaque site, et le remettre à 100 % ;
  - effacer l'historique, les cookies et données des sites, le cache.
  Le dossier de téléchargement, les mots de passe et le zoom restent
  propres à chaque appareil ; la page d'accueil et le moteur de recherche
  se synchronisent.
- Zoom par site (Windows) : Ctrl+molette ou Ctrl +/- sur un site est
  retenu pour ses pages suivantes ; la barre d'outils affiche le zoom
  quand il n'est pas à 100 %, un clic le remet à 100 %.
- Les vidéos en plein écran (YouTube…) prennent tout l'écran, sans les
  barres du navigateur ; Échap ou le bouton de la vidéo en sort (Windows
  et Android).
- L'icône des sites dans les onglets (Windows).
- Un haut-parleur sur les onglets qui jouent du son ; un clic coupe le
  son de l'onglet, un autre le remet (Windows).
- Dossiers de favoris : chaque favori peut être rangé dans un dossier
  (bouton dossier dans la liste des favoris) ; la barre de favoris montre
  les dossiers, qui s'ouvrent dans le panneau latéral. Synchronisés (une
  version plus ancienne les ignore).
- Importer les favoris d'un autre navigateur (onglet *Settings*) : Chrome,
  Edge, Brave et Vivaldi sont lus directement, Firefox, Safari et les
  autres par le fichier HTML qu'ils exportent. Ils arrivent dans un
  dossier « Imported from … », avec leurs propres dossiers.

### Corrigé

- Certains sites restaient bloqués avec le bloqueur de pubs, par exemple
  une bannière de cookies impossible à fermer sur monnaiedeparis.fr : un
  script bloqué renvoie maintenant un script vide plutôt qu'une erreur,
  comme uBlock Origin, et les sites qui chargent leurs scripts en chaîne
  ne cassent plus.

## [0.14.5] - 2026-11-18

### Modifié

- Android : toucher la barre d'adresse sélectionne toute l'adresse, comme
  sur ordinateur.

## [0.14.4] - 2026-11-18

### Modifié

- Un clic dans la barre d'adresse (ou Tab jusqu'à elle) sélectionne toute
  l'adresse, prête à être remplacée ; un second clic place le curseur.

### Corrigé

- « Set as default » ouvrait le dossier Documents au lieu de la page des
  applications par défaut dans les Paramètres (Windows).

## [0.14.3] - 2026-11-18

### Corrigé

- La barre d'adresse ne suivait pas les sites qui changent de page sans
  recharger (YouTube d'une vidéo à l'autre, et beaucoup d'applications
  web) : elle garde maintenant l'adresse de la page affichée, et
  Précédent/Suivant suivent (Windows).
- Le bouton pour annuler un téléchargement (et celui pour l'afficher dans
  son dossier) ne réagissait pas : la carte du téléchargement prenait le
  clic à sa place.

## [0.14.2] - 2026-11-17

### Corrigé

- Les popups (connexion avec Google, paiement…) s'ouvraient dans un onglet,
  coupées de la page qui les avait ouvertes : la connexion n'aboutissait
  pas. Elles s'ouvrent maintenant dans leur propre fenêtre, et se ferment
  d'elles-mêmes une fois terminé (Windows). Les liens restent en onglet.

## [0.14.1] - 2026-11-17

### Ajouté

- Recharger sans le cache : Ctrl+Shift+R, Ctrl+F5, Maj+F5, ou Maj+clic sur
  le bouton Recharger.

### Corrigé

- Le bouton « Fill » de Bitwarden ne remplissait pas vraiment : les valeurs
  s'affichaient, mais les sites en React (et ce qui fonctionne pareil)
  ne les voyaient pas et envoyaient des champs vides. Une valeur posée par
  une extension passe désormais par le champ lui-même, comme dans Chrome.
- Les onglets rouverts au démarrage n'avaient pas Bitwarden (ni
  remplissage ni menu) tant qu'on ne les rechargeait pas : leur message
  partait avant que l'extension écoute. Il attend maintenant qu'elle soit
  prête.
- Les petits menus de Bitwarden sous les champs restaient vides : ils
  vérifient être servis depuis `chrome-extension:`, et sous Windows leur
  cadre ne pouvait pas parler au navigateur. Les deux sont réglés.

## [0.14.0] - 2026-11-17

### Ajouté

- browsingUnicorns propose de devenir le navigateur par défaut : une barre
  au démarrage (« Set as default », « Not now », « Don't ask again ») et
  une ligne dans « About ». Sous Windows, il s'inscrit comme navigateur
  pour l'utilisateur puis ouvre sa page dans les Paramètres, où Windows
  veut qu'on le choisisse ; sous Linux, il passe par `xdg-settings`. Pas
  sous macOS, où les liens arrivent par Apple Events, que la fenêtre ne
  reçoit pas encore.
- Un lien ouvert par une autre application arrive dans la fenêtre déjà
  ouverte du profil, dans un nouvel onglet, et la fenêtre passe devant ;
  avant, chaque lien lançait une nouvelle fenêtre complète.

## [0.13.0] - 2026-11-17

### Ajouté

- Une barre de téléchargements en bas de la fenêtre, à la place de la
  ligne d'état : une carte par fichier, avec son icône, où il en est
  (« 730 MB of 1.00 GB · 71% », barre de progression), et ce qu'on peut en
  faire : l'annuler pendant le transfert (Windows), l'ouvrir (clic sur la
  carte) ou le montrer dans son dossier une fois fini, le retélécharger
  s'il a échoué. « Open folder » ouvre le dossier des téléchargements,
  « Clear » retire ceux qui sont finis.
- Un bouton Téléchargements dans la barre d'outils, cyan pendant un
  transfert, rouvre ou ferme cette barre.

La progression et l'annulation n'existent que sous Windows : ailleurs, la
barre de progression est animée sans pourcentage.

## [0.12.7] - 2026-11-17

### Ajouté

- Quand des onglets sont cachés d'un côté de la barre, une ombre et une
  flèche (‹ ou ›) le signalent sur ce bord ; la molette les fait défiler.

## [0.12.6] - 2026-11-17

### Modifié

- Les boutons sans cadre (barre d'outils, extensions, onglets, favoris,
  panneaux) prennent un fond arrondi sous le pointeur, plus marqué pendant
  le clic, et le curseur devient une main : on voit enfin quel bouton est
  survolé.

## [0.12.5] - 2026-11-17

### Modifié

- La barre de défilement des onglets n'apparaît plus : elle gênait les
  clics sur les onglets et le déplacement de la fenêtre. La molette fait
  défiler les onglets (sans Maj), et l'onglet actif est ramené en vue.
- Un peu plus d'espace au-dessus des onglets, pour saisir la fenêtre et la
  déplacer.

## [0.12.4] - 2026-11-17

### Corrigé

- Quand les onglets dépassent la largeur de la barre, un nouvel onglet (ou
  celui activé par Ctrl+Tab ou par une extension) restait hors de vue : la
  barre défile désormais jusqu'à l'onglet actif dès qu'il change.

## [0.12.3] - 2026-11-17

### Corrigé

- Impossible de se connecter à Amazon (et aux sites qui proposent une
  passkey) avec Bitwarden : Bitwarden ouvrait sa fenêtre de passkey, puis
  attendait sa fermeture pour rendre la main au site, mais le navigateur
  n'avait pas de vraies fenêtres (`windows.create` ouvrait un onglet
  anonyme, `windows.onRemoved` n'arrivait jamais). Un onglet ouvert par
  `windows.create` est désormais une fenêtre pour les extensions : son
  identifiant et son type, `windows.get`/`update`/`remove`, et
  `windows.onRemoved` quand il se ferme. Fermer la fenêtre de Bitwarden
  rend donc la connexion au site.

## [0.12.2] - 2026-11-16

### Corrigé

- Le remplissage automatique de Bitwarden ne marchait pas, pour deux
  raisons :
  - les scripts qu'une extension injecte à la demande
    (`scripting.executeScript`, c'est ainsi que Bitwarden pose son
    remplissage) tournaient sans `chrome.*` : ils plantaient au démarrage.
    Ils reçoivent désormais l'API de l'extension, comme ses content scripts ;
  - quand plusieurs scripts d'une extension sont dans la page, le premier
    qui n'avait rien à répondre à un `tabs.sendMessage` fermait l'échange
    avant que celui qui répond le fasse. Comme dans Chrome, « pas de
    réponse » ne vaut plus qu'une fois tous les scripts passés.

## [0.12.1] - 2026-11-16

### Corrigé

- La popup de Bitwarden restait noire : le navigateur répondait « oui » à
  toute question sur les permissions, Bitwarden croyait donc avoir la
  permission optionnelle `privacy` et appelait `chrome.privacy`, qui
  n'existe pas ici. Les extensions n'ont désormais que les permissions de
  leur manifest et celles accordées ensuite, jamais celles d'une API que le
  navigateur n'a pas.

## [0.12.0] - 2026-11-16

### Ajouté

- Un onglet glissé hors de la fenêtre (ou lâché bien sous la barre
  d'onglets, quand la fenêtre est agrandie) s'ouvre dans une nouvelle
  fenêtre, à l'endroit lâché. Pas dans une fenêtre privée, ni pour le
  dernier onglet. Cette fenêtre partage le profil (cookies, historique,
  favoris) mais ses onglets ne sont pas rouverts au lancement suivant.

### Modifié

- La barre d'onglets fait office de barre de titre, dans le dégradé de
  l'interface : plus de barre de titre système sous Windows et Linux, des
  boutons réduire / agrandir / fermer dessinés par le navigateur ; on
  déplace la fenêtre par l'espace vide de la barre (double-clic : agrandir)
  et on la redimensionne par ses bords. Sous macOS, les boutons du système
  restent, posés sur le dégradé.
- Historique et favoris sont fusionnés avec le fichier à l'enregistrement,
  pour que plusieurs fenêtres d'un même profil ne s'écrasent pas.

## [0.11.0] - 2026-11-16

### Ajouté

- Réorganisation des onglets : glisser-déposer dans la barre d'onglets sur
  ordinateur, appui long puis glisser sur l'écran des onglets Android.
- Suggestions dans la barre d'adresse : les recherches déjà faites
  (retrouvées dans l'historique, quel que soit le moteur courant ou un moteur
  connu) puis les pages de l'historique, classées par début de saisie,
  fréquence et récence. ↑/↓ et Entrée, ou un clic, sur ordinateur.
- Navigation privée. Sur ordinateur, une fenêtre privée (Ctrl+Shift+N ou le
  bouton masque à gauche de l'avatar) : rien n'est écrit dans le profil, ni
  historique ni onglets à rouvrir ; cookies, cache et stockage des sites
  vont dans un dossier temporaire supprimé à sa fermeture (ou au lancement
  suivant après un plantage) ; les favoris se lisent sans se modifier, les
  réglages changés le restent en mémoire, et extensions, scripts
  utilisateur, synchro et mises à jour automatiques sont coupés. Elle se
  reconnaît à son gris anthracite et à sa pastille « Private ». Sur Android,
  des onglets privés : une bascule *Normal / Private* sur l'écran des
  onglets, une WebView à part dont les cookies et données sont supprimés
  avec le dernier onglet privé, hors historique, session et synchro.

### Modifié

- Un nouvel onglet (Ctrl+T, `+`) s'ouvre en dernière position.
- Un lien ouvert dans un nouvel onglet (`target="_blank"`, clic molette,
  `window.open`) s'ouvre juste après sa page, en arrière-plan : on reste sur
  la page courante. Sur Android, un message le signale.

## [0.10.0] - 2026-11-16

### Ajouté

- Bloqueur de pubs intégré, sans extension à installer, sur ordinateur et
  Android : les listes EasyList et EasyPrivacy (moteur `adblock-rust` de
  Brave), téléchargées au premier lancement puis vérifiées une fois par
  jour, bloquent publicités et traqueurs ; les emplacements de pub des sites
  que les listes nomment sont masqués. Un bouclier à côté du cadenas compte
  ce qui est bloqué sur la page (sauf sous macOS et Linux) et coupe le
  blocage pour un site ou partout ; ces réglages se synchronisent.

### Corrigé

- La popup des extensions s'ouvrait trop étroite (Bitwarden) : sa largeur
  était mesurée avant que sa page ait ses styles. Elle est remesurée jusqu'à
  ce que la page soit chargée et stable.

## [0.9.4] - 2026-11-16

### Corrigé

- Les popups d'extension clignotaient encore (Bitwarden) : replacées à
  chaque image, elles reprenaient leur taille par défaut puis étaient
  remesurées. Leur taille n'est plus oubliée tant qu'elles restent ouvertes,
  et elles ne bougent que si leur place change.

## [0.9.3] - 2026-11-16

### Corrigé

- Extensions : comme dans Chrome, leurs pages joignent les sites couverts par
  leurs permissions sans contrôle CORS (le navigateur fait la requête pour
  elles). La connexion à Bitwarden échouait (« Failed to fetch », ou erreur
  de déchiffrement dans la popup).

## [0.9.2] - 2026-11-16

### Corrigé

- Les popups d'extension clignotaient (Bitwarden) : leur page était remise
  en page toutes les 400 ms pour mesurer sa largeur. La largeur est mesurée
  une fois à l'ouverture, ensuite seule la hauteur est suivie.

## [0.9.1] - 2026-11-16

### Corrigé

- Extensions : `runtime.connect` et `tabs.connect` ouvrent de vrais ports
  entre les pages de l'extension et ses scripts (messages dans les deux sens,
  `onDisconnect`). La popup de Bitwarden, qui attend sa page de fond sur ces
  ports, restait en chargement.
- Extensions : les messages des pages de l'extension (popup, page de fond)
  portent leur origine, comme dans Chrome ; les extensions qui la vérifient
  (Bitwarden) ignoraient ces messages.

## [0.9.0] - 2026-11-16

### Ajouté

- Extensions : messagerie native (`runtime.connectNative`,
  `runtime.sendNativeMessage`), comme dans Chrome. Une extension qui a la
  permission `nativeMessaging` parle au programme installé qui l'accepte
  (Bitwarden Desktop, KeePassXC…), déclaré là où Chrome, Edge ou Chromium le
  cherchent (registre sous Windows, dossiers `NativeMessagingHosts` sur macOS
  et Linux). Pas sur Android.

### Corrigé

- Les croix des onglets ne fermaient pas l'onglet.
- Le `+` de nouvel onglet et les croix se voient au survol.

## [0.8.0] - 2026-11-16

### Modifié

- Nouveau look « licorne », sur ordinateur (Windows, macOS, Linux) et
  Android : dégradé violet → cyan de l'icône derrière les onglets (Android :
  derrière la barre d'adresse et les en-têtes), barres nuit, barre d'adresse
  en pilule, accents cyan. Le panneau latéral, les bandeaux et les écrans
  secondaires suivent le thème clair ou sombre du système. Sur ordinateur,
  la police de l'interface est celle du système (Segoe UI sous Windows).
- Android : les onglets s'affichent en grille de cartes, avec un aperçu de
  chaque page et son icône ; les couleurs ne suivent plus le fond d'écran.

### Corrigé

- Extensions sous Windows : leurs pages n'avaient pas `crypto.subtle`
  (Bitwarden et d'autres ne démarraient pas : « Could not locate Subtle
  crypto »). Ce qu'une extension gardait dans le stockage de ses propres
  pages (IndexedDB, localStorage) repart de zéro ; son `chrome.storage` est
  conservé.

### Retiré

- Le panneau latéral des outils de développement (0.6.0) : il demandait au
  moteur un port de débogage local ouvert en permanence. Les outils de
  développement s'ouvrent de nouveau dans leur fenêtre, sans port.

## [0.7.0] - 2026-11-16

### Ajouté

- Extensions installées à la main : *Choose .crx…* (un paquet) et *Load
  unpacked…* (le dossier d'une extension décompressée, comme « Charger
  l'extension non empaquetée » de Chrome) dans l'onglet *Extensions* ; le
  chemin d'un dossier marche aussi dans le champ. Recharger le même dossier
  met l'extension à jour.

### Corrigé

- Extensions : celles dont le script de fond est découpé en morceaux
  (webpack) ne démarraient jamais (« Unexpected identifier 'found' »).
- Windows : ce qu'on tapait dans la barre d'adresse partait dans les champs
  de la page.
- Le bouton `+` de nouvel onglet suit le dernier onglet au lieu d'être au
  bout de la barre.

## [0.6.1] - 2026-11-16

### Corrigé

- Android : la version 0.6.0 n'a pas pu être construite (lint de la demande
  de permission des téléchargements) ; 0.6.1 publie ses nouveautés.

## [0.6.0] - 2026-11-16

### Ajouté

- Outils de développement dans un panneau à droite de la page (Windows) :
  F12, Ctrl+Shift+I et le bouton `</>` l'affichent ou le masquent, il suit
  l'onglet actif ; clic droit sur le bouton (ou bouton du panneau) pour les
  ouvrir dans une fenêtre. Le moteur ouvre pour cela un port de débogage
  local (127.0.0.1).
- Cadenas : un clic montre si la connexion est chiffrée, son protocole et
  son chiffrement, et la chaîne de certificats du site (émis pour, par,
  domaines couverts, validité, numéro de série, SHA-256). Windows et Android.
- Android : sur la page d'une extension du Chrome Web Store, un bandeau
  propose de l'installer, sans copier le lien.

### Corrigé

- Windows : les raccourcis (Ctrl+T, Ctrl+W, Ctrl+L, F5...) ne marchaient pas
  quand la page avait le focus clavier.
- Téléchargements : sur ordinateur, les fichiers arrivaient dans
  Téléchargements sans rien dire ; la barre de notification annonce leur
  début et leur fin (*Open*, *Show in folder*). Sur Android, ils ne
  marchaient pas du tout.
- Android : la barre d'adresse perdait le focus pendant la saisie.

## [0.5.1] - 2026-11-15

### Ajouté

- Android : mises à jour automatiques. L'app regarde `latest.json` une fois
  par jour, propose la nouvelle version dans un bandeau (installer, plus
  tard, ignorer), télécharge l'APK, vérifie son SHA-256 et lance
  l'installateur d'Android ; *Check for updates* dans le menu force la
  vérification. Android demande une fois d'autoriser l'installation d'apps
  depuis le navigateur.

## [0.5.0] - 2026-11-15

### Ajouté

- Profils : chacun a son historique, ses favoris, ses onglets, ses
  extensions, ses cookies, ses réglages et sa synchro, et s'ouvre dans sa
  propre fenêtre. Avatar à droite de la barre d'outils, onglet *Profiles* du
  panneau latéral (ajouter, ouvrir, renommer, couleur, supprimer) ; nom du
  profil dans le titre de la fenêtre ; `--profile <id>` en ligne de commande.
- Outils de développement : F12, Ctrl+Shift+I (Cmd+Option+I sur macOS) ou le
  bouton `</>` de la barre d'outils ouvrent l'inspecteur de l'onglet actif,
  aussi dans les versions publiées ; *Inspect* dans l'onglet *Extensions*
  inspecte la page de fond d'une extension.
- Android : option *Web debugging* du menu, pour inspecter les pages depuis
  `chrome://inspect` sur un ordinateur (débogage USB).

### Modifié

- Rust 1.89 minimum.

## [0.4.1] - 2026-11-15

### Ajouté

- Les extensions qui ont un popup ont un bouton à côté de l'étoile des
  favoris ; leur popup s'ouvre dessous, à la taille de son contenu, voit
  l'onglet actif et se ferme d'un clic ailleurs.

### Modifié

- Sous Windows aussi, le navigateur fait tourner les extensions lui-même (le
  blocage passe par WebView2), ce qui permet leurs popups.
  `BU_EXTENSIONS=native` revient au moteur de WebView2.

### Corrigé

- Une entrée de l'historique occupait toute la hauteur du panneau.

## [0.4.0] - 2026-11-15

### Ajouté

- Pages de fond des extensions (service worker MV3 ou scripts MV2) sur
  Android, macOS et Linux, avec les messages entre scripts de page, page de
  fond et popup (`runtime.sendMessage`, `tabs.sendMessage`), `tabs.*`,
  `scripting.*` (`executeScript`, `insertCSS`, `registerContentScripts`),
  `declarativeNetRequest` (jeux de règles, règles dynamiques et de session),
  `alarms`, `storage.onChanged`, `tabs.on*`, `runtime.onInstalled`.
- Popup des extensions dans le panneau latéral (une fenêtre sur Android), qui
  voit l'onglet actif ; pages d'options dans un onglet. Les fichiers des
  extensions sont servis sur leur propre origine (`runtime.getURL`).
- `BU_EXTENSIONS=builtin` : sous Windows, faire tourner les extensions par le
  navigateur au lieu de WebView2 (pour essayer ce que font les autres
  plateformes).

## [0.3.2] - 2026-11-15

### Ajouté

- Scripts utilisateur (format Greasemonkey / Tampermonkey) sur toutes les
  plateformes : installation depuis l'adresse d'un `.user.js` (Greasy Fork…)
  dans l'onglet *Extensions*, `@match` / `@include` / `@exclude`, `@run-at`,
  `@require`, `GM_addStyle`, `GM_getValue` / `GM_setValue` (gardés dans le
  profil), `GM.*`, `GM_xmlhttpRequest` (limité par CORS).
- Scripts de page des extensions (`content_scripts` : JS, CSS, `run_at`,
  `all_frames`) sur Android, macOS et Linux, avec `chrome.storage`,
  `chrome.i18n` et `chrome.runtime` ; sous Windows, WebView2 les exécute
  lui-même.

### Corrigé

- Les scripts injectés manquaient la première page d'un nouvel onglet.

## [0.3.1] - 2026-11-15

### Ajouté

- Bloqueurs de pub et de pistage (uBlock Origin Lite, AdGuard…) sur Android,
  macOS et Linux : le navigateur applique lui-même les règles réseau
  (`declarativeNetRequest`) des extensions installées. Écran *Extensions* dans
  le menu de l'app Android. Les autres fonctions des extensions ne tournent
  que sur Windows.

## [0.3.0] - 2026-11-15

### Ajouté

- Extensions Chrome sur Windows : onglet *Extensions* du panneau latéral.
  Installation depuis un lien du Chrome Web Store, un id ou un fichier `.crx`,
  activation / désactivation, suppression ; popup et page d'options dans un
  onglet. Testé avec uBlock Origin Lite.
- `BU_PROFILE_DIR` : utiliser un autre dossier de profil.

### Corrigé

- Le panneau de l'historique s'élargissait à chaque mouvement de la souris.

## [0.2.1] - 2026-11-15

### Corrigé

- L'application installée par le `.msi` ne démarrait pas : WebView2 voulait
  écrire ses données (cookies, cache) dans Program Files. Elles sont maintenant
  dans le profil, `<data>/browsing-unicorns/webview`.

## [0.2.0] - 2026-11-15

### Ajouté

- Application Android (Kotlin + Jetpack Compose) sur le même cœur Rust que la
  version de bureau : onglets, barre d'adresse, historique, favoris, ouverture
  des liens venant des autres apps. L'APK est publié avec les autres fichiers.
- Synchro chiffrée de bout en bout entre appareils (favoris, historique,
  onglets ouverts, réglages) : onglet *Sync* du panneau latéral, appairage par
  code ou QR code. Les onglets des autres appareils peuvent être rouverts.
- Relais de synchro sur Cloudflare Workers (`relay/sync`) : il ne stocke que
  des données chiffrées, effacées après 180 jours sans mise à jour.

## [0.1.0] - 2026-11-15

Première version.

### Ajouté

- Navigation par onglets : nouvel onglet (Ctrl+T), fermeture (Ctrl+W, clic
  molette), passage de l'un à l'autre (Ctrl+Tab). Les liens « nouvelle
  fenêtre » s'ouvrent dans un onglet.
- Barre d'adresse : adresse complète, nom de site ou recherche (DuckDuckGo par
  défaut), Ctrl+L ; précédent / suivant, recharger, accueil ; cadenas HTTPS.
- Favoris : étoile dans la barre d'adresse (Ctrl+D) et barre de favoris.
- Historique avec recherche (Ctrl+H), effaçable.
- Les onglets ouverts sont rouverts au démarrage.
- `browsingUnicorns <adresse>` ouvre l'adresse dans un nouvel onglet.
- Mises à jour automatiques : vérification quotidienne, bandeau pour installer,
  remettre à plus tard ou ignorer une version ; « Check for updates » dans
  l'onglet About du panneau latéral.
- Installateur Windows (.msi), version portable (.exe), AppImage Linux et image
  disque macOS (.dmg).
