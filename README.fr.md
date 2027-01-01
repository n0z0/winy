<p align="center"><img src="assets/winy.svg" alt="Winy" width="96"></p>

<h1 align="center">Winy</h1>

<p align="center"><b>Un Windows plus léger et plus privé.</b></p>

<p align="center"><a href="https://github.com/n0z0/winy/releases/latest"><b>Télécharger</b></a> · <a href="https://n0z0.if.co.id/winy/">Site web</a></p>

<p align="center"><a href="README.md">English</a> · <a href="README.ru.md">Русский</a> · <a href="README.uk.md">Українська</a> · <a href="README.ja.md">日本語</a> · <a href="README.pt-BR.md">Português (Brasil)</a> · <a href="README.zh.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文（台灣）</a> · <a href="README.ko.md">한국어</a> · <b>Français</b> · <a href="README.tr.md">Türkçe</a></p>

Winy remplace la barre des tâches, la recherche de fichiers, l’Explorateur et le Gestionnaire des tâches par de petits programmes rapides, et coupe les données que Windows envoie à Microsoft. Gratuit, pour Windows 10 et 11 (x64).

<p align="center"><img src="docs/screenshots/taskbar.webp" alt="Winy" width="100%"></p>

## Signé ne veut pas dire sûr

Une signature Windows dit qui a fait un programme, pas ce qu’il fait. Winy ne demande pas votre confiance au nom d’un certificat. Vous pouvez vérifier :

- **Une signature ouverte.** Chaque version est signée avec la propre clé de Winy. La [clé publique](update-key.pub), le code source et la compilation sont publics, l’installation et les mises à jour refusent tout le reste, et chacun peut [vérifier un téléchargement](CODE_SIGNING.md#check-a-download-yourself).
- **Windows est audité aussi.** Winy montre quels programmes se connectent où et combien ils envoient, y compris Windows et les programmes correctement signés : **Paramètres → Sécurité → Ce que contactent les programmes**. La liste reste sur votre PC.

## Winy ou WinRust ?

Winy est construit à partir de [WinRust](https://github.com/HuhDept/WinRust), de Lemxy et de ses contributeurs, sous les mêmes licences libres. La barre des tâches, la recherche, le gestionnaire de fichiers et le Gestionnaire des tâches en viennent. Les deux sont gratuits, n’envoient aucune télémétrie propre, signent leurs mises à jour et peuvent être supprimés. WinRust mise sur la vitesse et l’apparence. Winy ajoute le contrôle de vos données :

- **Vous voyez où les programmes se connectent**, Windows et programmes signés compris, et pas seulement combien ils envoient.
- **Windows envoie moins.** Les adresses de sa télémétrie sont bloquées sur le PC, et chaque heure Winy coupe de nouveau ce que Windows a réactivé.
- **Les documents de travail sont protégés.** Une autre personne peut emprunter le PC sans pouvoir les ouvrir, et Firefox ne les envoie pas vers d’autres sites.

WinRust a plus de styles, plus de langues et plus de personnes qui y travaillent, et ses nouveautés n’arrivent pas d’elles-mêmes dans Winy. Comparé à WinRust 0.9.0 en décembre 2026.

## À lire d’abord

- Winy modifie des parties importantes de Windows. Créez d’abord un point de restauration ou essayez-le sur un autre PC.
- Le programme n’est pas encore signé : SmartScreen ou votre antivirus peut vous avertir. Téléchargez-le uniquement depuis cette page.
- **La suppression d’applications** efface définitivement les applications fournies avec Windows. C’est irréversible.

## Installer

Ouvrez PowerShell, collez cette ligne et appuyez sur Entrée. Choisissez **Oui** quand Windows demande l’autorisation.

```powershell
irm https://n0z0.if.co.id/winy/install.ps1 | iex
```

La commande vérifie le téléchargement, réduit ce que Windows envoie à Microsoft et ouvre Winy. Sans PowerShell : téléchargez `Winy.exe` depuis la [dernière version](https://github.com/n0z0/winy/releases/latest) et exécutez-le en tant qu’administrateur.

Un doute ? Choisissez l’essai de 15 minutes sans installation.

## Que choisir

Ne cochez pas tout d’un coup. Vous pourrez en ajouter plus tard en rouvrant Winy.

| Choix | Composants |
|---|---|
| **Commencez par** | Analyse du disque, visionneuse de photos, Paramètres et Winy Drop. Ils ne remplacent rien dans Windows ; seul Win+I ouvre les Paramètres de Winy. Winy Drop échange des fichiers avec votre téléphone, équipé de l’application gratuite LocalSend. |
| **Facultatif** | Barre des tâches, Gestionnaire des tâches, recherche et gestionnaire de fichiers. En les retirant, ceux de Windows reviennent. |
| **Utilisateurs avancés** | Remplacer l’Explorateur comme bureau. |
| **À éviter** | La suppression d’applications, sauf si vous êtes sûr. |

## Mettre à jour

Winy cherche les mises à jour toutes les heures et les installe tout seul. Une petite fenêtre indique quand la mise à jour est en cours puis terminée. Une flèche verte sur la barre de Winy signale qu’une mise à jour attend ou que des applications utilisent encore l’ancienne version : un clic les met à jour et les redémarre. Pour voir la version, faites un clic droit sur une zone vide de la barre de Winy.

## Désinstaller

- Ouvrez Winy et choisissez **Désinstaller Winy**, ou allez dans **Paramètres → Applications → Applications installées → Winy → Désinstaller**. Les anciens réglages de Windows reviennent ; les applications supprimées, non.
- Plus de barre des tâches ni de bureau ? Ctrl+Alt+Suppr → **Gestionnaire des tâches** → **Exécuter une nouvelle tâche**, tapez `explorer.exe`, puis supprimez Winy.

## Confidentialité

Winy n’a pas de télémétrie. Les cas où il utilise le réseau sont décrits dans les [notes de confidentialité](CODE_SIGNING.md#privacy). Windows Update, Defender et SmartScreen restent actifs, car ils protègent votre PC.

**Paramètres → Sécurité → Fuites connues** ferme des failles utilisées par de vraies attaques, et Winy avertit avant de lancer une commande ou un raccourci piégé. Il signale aussi un programme qui démarre tout seul avec une signature qui ne correspond pas à son fichier, et une exclusion qui empêche Defender de vérifier un disque entier ou PowerShell. Ce sont des indices, pas un antivirus.

## Aide

Un problème ? [Ouvrez une issue](https://github.com/n0z0/winy/issues/new) en indiquant votre version de Windows et ce que vous avez installé.

Développeurs : voir [DEV.md](DEV.md).

[Politique de signature du code (Code signing policy)](CODE_SIGNING.md)

## Licence

[MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE). Basé sur le travail de [Lemxy et des contributeurs](CONTRIBUTORS.md).

L’utilisation de ce projet par Anthropic pour entraîner une IA est refusée : [déclaration](ANTHROPIC-AI-TRAINING-REFUSAL.md).
