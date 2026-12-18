# Notes de version

## 0.8.1

- **Bouton panique retiré** de la page Photos, avec son raccourci Ctrl+Alt+H. La page reste protégée par le mot de passe, le bouton « Verrouiller », le verrouillage automatique et le verrouillage à la fermeture de la fenêtre.

## 0.8.0

- **Photos du téléphone sur le PC** (nouvelle page « Photos ») : toute la galerie en miniatures, classée par mois, avec filtres Tout / Photos / Vidéos et par album. Un clic ouvre la photo en grand (flèches ← → pour passer à la suivante). « Télécharger l'original » ou Ctrl + clic pour en choisir plusieurs : les originaux arrivent dans le dossier de réception sans question.
- **Protégée par un mot de passe** : demandé pour ouvrir la page, jamais enregistré en clair (Argon2id). Après 5 essais faux, attente croissante (jusqu'à 15 min, même après redémarrage). La page se reverrouille seule après 5 min sans activité (réglable : 1, 5, 15 ou 30 min) et dès que la fenêtre est fermée.
- **Bouton panique** : le bouton rouge « Panique », ou **Ctrl+Alt+H** même quand la fenêtre est au second plan. Il efface les images de la mémoire, reverrouille, revient à l'accueil et cache la fenêtre.
- **Accord sur le téléphone** : la première fois, une notification « … veut voir vos photos » demande d'autoriser ce PC (et l'autorisation Android « Photos et vidéos », accès partiel possible). L'accès se retire dans Réglages › Photos sur le PC. La clé d'accès du PC est chiffrée avec le mot de passe : mot de passe oublié → réinitialisation → le téléphone redemande son accord.
- Aucune image n'est écrite sur le disque du PC, sauf les originaux téléchargés.

## 0.7.1

Appli Android plus pratique à une main :
- **Accueil repensé** : le PC et sa liaison en haut, puis quatre grandes tuiles à portée de pouce — Envoyer des fichiers, Presse-papiers, Télécommande, Son du PC (allumée quand le son du PC sort sur le téléphone). Avec plusieurs PC connectés, des puces permettent de choisir le PC visé.
- **Les demandes d'envoi du PC s'affichent sur l'accueil** avec Accepter / Refuser, sans changer d'onglet.
- **Barre du bas** avec de vraies icônes en points et un compteur sur Transferts (demandes en attente et envois en cours). Retoucher l'onglet ouvert remonte en haut ; chaque onglet garde sa position.
- **Bouton retour** : depuis Transferts ou Réglages, il revient à l'accueil au lieu de quitter l'appli.
- **Transferts** : boutons Pause / Reprendre / Annuler plus grands, « Voir les fichiers reçus » et « Effacer les terminés ».
- **Réglages** : toute la ligne d'un réglage se touche (plus seulement l'interrupteur), puces de langue plus grandes.
- **Association** : le clavier ne cache plus le bouton « Associer », la touche OK du clavier lance l'association, et si un seul PC est trouvé il est choisi d'office.
- **Télécommande** : puces du chronomètre plus grandes, défilement si l'écran est étroit.
- Zones à toucher d'au moins 48 dp partout, libellés de la barre du bas qui suivent le changement de langue.

## 0.7.0

- **Télécommande de présentation** (téléphone : écran « Télécommande de présentation », aussi en raccourci de l'icône) : diapositive suivante et précédente, lancer, lancer depuis la diapositive actuelle, écran noir, terminer. Les **touches de volume + et −** changent de diapositive tant que la télécommande est ouverte. Chronomètre avec objectif de durée et vibration. Fonctionne avec PowerPoint, Google Slides, les lecteurs PDF…
- **Clic droit › Envoyer au téléphone** sur les fichiers et dossiers dans l'Explorateur (sous Windows 11 : « Afficher plus d'options »).
- **Raccourci clavier global** (Ctrl+Alt+P par défaut, modifiable) : envoie au téléphone ce qui est copié — texte, lien, fichiers copiés dans l'Explorateur ou image (capture Win+Maj+S) — même fenêtre fermée.
- **Mode économie de batterie** pour l'écran étendu : sous 20 % hors charge, 30 images/s et qualité réduite ; retour normal à 25 % ou dès que le téléphone charge. Réglage « Batterie faible ».
- **Assistant de premier lancement** sur le PC : pare-feu, appli Android (QR code de téléchargement ou installation par câble), association, options (outils USB, pilote d'écran). Relançable depuis les Paramètres.
- **Thème clair** (ou celui de Windows) et **taille du texte** (normale, grande, très grande).
- **5 langues** : français, anglais, espagnol, allemand, italien, sur le PC et sur le téléphone (Paramètres › Langue ; par défaut celle du système). Les notifications Windows et les messages envoyés par le téléphone suivent la langue du PC.

## 0.6.0

- **Liens partagés ouverts sur le PC** : sur le téléphone, Partager › NOTHING CONNECT depuis YouTube, le navigateur, Maps… et le lien s'ouvre dans le navigateur du PC. Réglage « Quand un lien arrive » : l'ouvrir ou le copier. Les partages « titre + lien » sont reconnus. Seuls les liens http et https sont ouverts.
- **Partagés depuis le téléphone** sur l'accueil du PC : les derniers liens et textes reçus, avec Ouvrir et Copier.
- **Partage direct** : chaque PC associé apparaît en tête du menu Partager d'Android. Si le PC n'est pas encore connecté, le téléphone attend jusqu'à 5 s au lieu d'échouer.
- **Diagnostic exportable** (Paramètres › Diagnostic) : un .zip dans Téléchargements\NOTHING CONNECT avec l'état du PC (Windows, processeur, carte graphique, réseau), la latence mesurée avec chaque téléphone, l'écran étendu, l'USB, le pare-feu, les journaux du PC et le rapport du téléphone (autorisations, liaison, décodeurs vidéo, journal de l'appli). Aucune clé.

## 0.5.1

- **Le pilote d'écran étendu n'est plus à réinstaller après une mise à jour.** Lancé par-dessus une version installée, l'installateur proposait « Désinstaller avant d'installer » (choix par défaut) et l'ancien désinstalleur retirait alors le pilote, la règle du pare-feu, les outils USB et le démarrage automatique. L'installateur garde maintenant tout cela, comme la mise à jour depuis l'application. La désinstallation depuis les Paramètres Windows retire toujours tout.

## 0.5.0

- **Encodage vidéo par la carte graphique** (NVIDIA, AMD, Intel via Media Foundation) pour l'écran étendu : beaucoup moins de charge processeur et moins de latence. Si la carte n'en propose pas ou échoue, retour automatique à l'encodeur logiciel ; réglage « Encodage » (Carte graphique / Processeur) et encodeur utilisé affiché dans les mesures.
- **Capture et encodage en parallèle** : la capture de l'image suivante se fait pendant l'encodage de la précédente, et seule l'image la plus récente est envoyée (pas de retard qui s'accumule).
- **File d'envoi bornée** : si le Wi-Fi ralentit, les images en retard sont abandonnées au lieu de s'empiler.
- **Pause automatique** : quand le téléphone quitte l'écran étendu (accueil, autre appli, écran éteint), le PC arrête d'encoder et d'envoyer ; reprise immédiate au retour.
- **Revenir à l'écran étendu** : notification « Écran étendu de … » sur le téléphone (la toucher y ramène, bouton « Débrancher »), bouton « Revenir à l'écran étendu » dans l'appli, et l'écran étendu apparaît dans les applis récentes.
- **Détection du câble USB améliorée** : le PC réagit dès qu'un téléphone est branché (notification Windows au lieu d'une vérification toutes les 3 s), le téléphone sonde le câble dès qu'il détecte le branchement, et le passage Wi-Fi ↔ USB se fait sans couper l'écran étendu ni le son.
- **Outils USB installés en un clic** : s'ils manquent, le PC propose de télécharger les outils officiels de Google (≈ 7 Mo) dans son dossier ; rappel sur l'accueil quand le téléphone attend l'autorisation « débogage USB ». Le désinstalleur les supprime.

## 0.4.1

- **Association plus fiable** : le QR code contient toutes les adresses du PC (plusieurs cartes réseau, VPN, partage de connexion) et le téléphone les essaie toutes en même temps ; si aucune ne répond, il essaie le câble USB (débogage USB activé), même pour la première association.
- **Pare-feu Windows** : sur un réseau « Public » (partage de connexion, Wi-Fi public) ou si une règle bloque NOTHING CONNECT, la fenêtre d'association le signale et propose « Autoriser dans le pare-feu » (une autorisation administrateur). Le désinstalleur retire cette règle.
- Messages d'échec clairs sur le téléphone : PC injoignable, code incorrect ou expiré, demande refusée.
- Écran étendu : quand le clavier du téléphone est ouvert, le bouton flottant passe au-dessus et le masque d'un toucher.

## 0.4.0

- **Écran étendu tactile** : le téléphone devient un vrai écran tactile pour Windows (toucher multipoint) : glisser pour défiler, pincer pour zoomer, appui long pour le clic droit, déplacer une fenêtre par sa barre de titre. Le mode souris reste disponible (réglage « Toucher »).
- **Gestes façon smartphone** : 3 doigts vers le haut = vue des tâches, vers le bas = bureau, à gauche/droite = application suivante/précédente ; 4 doigts à gauche/droite = bureau virtuel.
- **Retour d'Android** = page précédente dans Windows (l'écran ne se ferme plus par erreur).
- **Bouton flottant** sur le téléphone (déplaçable) : clavier du téléphone (ce qui est tapé s'écrit sur le PC), clavier tactile de Windows, débrancher l'écran.
- Protocole plus tolérant : un message d'une version plus récente est ignoré au lieu de couper la connexion.

## 0.3.1

- Écran étendu : Windows plaçait souvent l'écran virtuel à 60 Hz même pour un téléphone à 90 ou 120 Hz, ce qui plafonnait l'affichage à 60 images/s. La fréquence du téléphone est maintenant imposée et vérifiée ; le compteur « Hz » de l'accueil affiche la fréquence réellement appliquée par Windows.
- « Images par seconde » est réglé sur « Max » par défaut.

## 0.3.0

- **Écran étendu beaucoup plus rapide** : vidéo H.264 au lieu d'images JPEG. Seules les différences entre images sont envoyées (débit divisé par 10 à 100 sur un bureau) et le téléphone décode avec son circuit vidéo matériel. Mesuré sur un bureau en 2400×1080 : 274 Ko par image en JPEG contre quelques Ko en H.264.
- **Fréquence maximale du téléphone** : l'écran virtuel prend la fréquence de l'écran du téléphone (90, 120 Hz…) et le téléphone passe en mode rapide ; choix « Max » dans les images par seconde.
- **Réglages enregistrés automatiquement** (écran étendu et miroir), conservés après les mises à jour ; qualité et images/s modifiables pendant une session.
- **Mesures en direct** : images/s, fréquence, débit, définition.
- **Nouvelle interface** : l'écran étendu se pilote depuis l'accueil (l'onglet séparé disparaît), barre latérale avec pictogrammes en points, état du téléphone (USB/Wi-Fi, batterie) toujours visible, sélecteurs rapides à la place des listes déroulantes.
- **Nouvelle icône** : monogramme NC en matrice de points.
- Compatibilité : un PC ou un téléphone resté en 0.2 continue de fonctionner (images JPEG).

## 0.2.1

- Écran étendu : le moniteur virtuel prend exactement le format de l'écran du téléphone (l'image remplit tout l'écran) et le toucher tombe au bon endroit, même s'il reste des bandes noires.

## 0.2.0

- **Miroir de l'écran du téléphone** sur le PC (H.264 matériel, jusqu'à 60 i/s), avec le son, et **contrôle** depuis le PC (clic, appui long, balayage, molette, retour/accueil/applis récentes, saisie de texte).
- **Écran étendu** : le téléphone devient un écran supplémentaire de Windows (portrait ou paysage, toucher = souris). Pilote intégré installé sans mode test, ou Virtual Display Driver (libre et signé).
- **Son dans les deux sens** : son du téléphone sur le PC, son du PC sur le téléphone.
- **Presse-papiers partagé** : automatique du PC vers le téléphone, d'un toucher du téléphone vers le PC (tuile des réglages rapides).
- **USB** : connexion par câble (ADB) prioritaire et automatique, installation de l'appli Android par câble depuis le PC (contourne le blocage Play Protect).
- **Bluetooth LE** : le téléphone trouve le PC même quand le Wi-Fi bloque la découverte.
- Les capacités du téléphone se mettent à jour sans reconnexion.

## 0.1.0 — première version

- Association sécurisée par code à 6 chiffres ou QR code (SPAKE2 + Noise), confirmation sur le PC, révocation immédiate.
- Connexion Wi-Fi locale chiffrée, découverte automatique (mDNS), reconnexion automatique.
- Transferts de fichiers et dossiers dans les deux sens : pause, reprise, annulation, reprise après coupure, vérification SHA-256, gestion des conflits, historique.
- Partage rapide : glisser-déposer, « Envoyer vers » de l'Explorateur, menu Partager d'Android, textes et liens.
- Notifications Android sur Windows : filtre par application, réponse rapide, ouvrir/ignorer, masquage du contenu sensible, historique.
- Centre de contrôle et commandes (sonner, vibrer, volume, Ne pas déranger), contrôle multimédia.
- Fonctionnement en arrière-plan, démarrage avec Windows, mises à jour signées.
