# Notch

Une pastille dynamique en haut de l'écran Windows, dans l'esprit de la Dynamic Island,
au style « Fluent natif » : elle pend du bord de l'écran comme un onglet, avec les coins,
l'échelle de texte et la couleur d'accentuation de Windows 11, et suit le thème clair ou sombre.

Écrite entièrement en Rust (crate [`windows`](https://github.com/microsoft/windows-rs)) :
fenêtre Win32, dessin Direct2D, texte DirectWrite, aucune interface web.

## Ce qu'elle fait

| Activité | Comportement |
| --- | --- |
| Repos | Petit onglet avec l'heure (peut être masqué depuis le menu). |
| Musique | Pochette, titre et égaliseur pour tout lecteur que Windows voit (Spotify, navigateurs, lecteur Windows…). Un clic ouvre le lecteur : position, précédent, lecture/pause, suivant. |
| Volume | S'affiche quand le volume change. La molette sur la pastille règle le volume. |
| Minuteur | Se lance depuis le menu (1 à 60 min). Anneau de progression, son de rappel à la fin, la pastille passe à la couleur d'accent. |
| Notifications | Affiche les nouvelles notifications Windows (appli, titre, texte) pendant 6 secondes. Un clic les ferme. |

La pastille se cache quand une appli est en plein écran (jeu, vidéo, présentation).

Le menu s'ouvre par clic droit sur la pastille ou sur l'icône dans la zone de notification :
minuteur, heure au repos, lancement au démarrage de Windows, accès aux notifications, journal, quitter.

## Télécharger

- **Version publiée** : onglet *Releases* du dépôt, fichier `notch-x64.exe` (ou `notch-arm64.exe`).
- **Dernière compilation** : onglet *Actions*, dernier passage vert, section *Artifacts*.

Le `.exe` se lance directement, sans installation. Windows SmartScreen peut avertir la
première fois, car l'exe n'est pas signé.

### Notifications

Windows demande l'autorisation de lire les notifications. Si la pastille ne les montre pas,
ouvre le menu puis « Autoriser l'accès aux notifications… », ou va dans
*Paramètres > Confidentialité et sécurité > Notifications*. Le journal indique l'état de l'accès.

## Compiler

Sous Windows, avec [Rust](https://rustup.rs) installé (la version est fixée dans `rust-toolchain.toml`) :

```powershell
cargo build --release
```

L'exe est dans `target\release\notch.exe`.

Depuis Linux ou macOS, on peut seulement vérifier que le code compile :

```bash
cargo check --target x86_64-pc-windows-msvc
```

## Publier une version

GitHub compile à chaque envoi. Pour publier une Release avec les `.exe`, crée un tag `v…` :

```bash
git tag v0.1.0
```

```bash
git push origin v0.1.0
```

## Où regarder en cas de souci

Le journal est dans `%LOCALAPPDATA%\Notch\notch.log` (menu « Ouvrir le dossier du journal »).
Il est remis à zéro à chaque lancement.

Les réglages sont dans le registre : `HKCU\Software\Notch` et, pour le lancement automatique,
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

## Organisation du code

| Fichier | Rôle |
| --- | --- |
| `src/app.rs` | Fenêtre, messages, choix de l'activité affichée, menu |
| `src/island.rs` | Tailles et dessin de chaque activité |
| `src/gfx.rs` | Direct2D, DirectWrite et fenêtre superposée transparente |
| `src/anim.rs` | Courbe de mouvement de Windows et interpolation |
| `src/theme.rs` | Couleurs Fluent, thème clair ou sombre, accent du système |
| `src/media.rs` | Musique (contrôles multimédias de Windows) |
| `src/volume.rs` | Volume de la sortie audio par défaut |
| `src/notify.rs` | Lecture des notifications Windows |
| `src/imaging.rs` | Décodage des pochettes et logos |
| `src/tray.rs` | Icône de la zone de notification et menu |
| `src/settings.rs` | Réglages dans le registre |
| `design/propositions/` | Les quatre propositions de style de départ (page HTML) |
