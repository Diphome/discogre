# discogre sous Windows — design

Date : 2026-12-04 · Statut : à valider

## 1. Objectif

Publier un `discogre.exe` natif pour Windows 10/11 x86_64, destiné aux
utilisateurs publics du projet, offrant les mêmes commandes que sous Linux
(`rip`, `info`, `drives`, `doctor`, `watch`, `tui`).

- **Priorité 1 — DVD** : détection des lecteurs (`D:`), rip DVD (lecteur, ISO,
  dossier `VIDEO_TS`), éjection, TUI, notifications, `doctor`.
- **Priorité 2 — CD audio** : lecture de la TOC, extraction `cd-paranoia`,
  FLAC, tags, AccurateRip. Livrée dans le même chantier mais après le DVD.

Critère de réussite : sur un Windows vierge, dézipper l'archive de release,
lancer `discogre rip` dans Windows Terminal avec un DVD du commerce (CSS)
dans le lecteur produit le même MKV que sous Linux, sans rien installer
d'autre.

**Hors périmètre** : encodage matériel sous Windows (QSV/NVENC/AMF/D3D11),
Blu-ray, installeur MSI/winget, ARM64, `conhost` legacy (on cible Windows
Terminal), signature de code. Linux ne doit pas régresser.

## 2. Décisions

| Sujet | Décision | Raison |
|---|---|---|
| Distribution | Zip « tout-en-un » : exe + DLL + `ffmpeg.exe`, `ffprobe.exe`, `flac.exe`, `metaflac.exe`, `cd-paranoia.exe`, `libdvdcss-2.dll` | prêt à l'emploi pour un public non technique |
| Toolchain | cible `x86_64-pc-windows-gnu`, construite dans MSYS2 **UCRT64** | MSYS2 fournit libdvdread, libdvdcss, ffmpeg (dvdnav), flac, libcdio-paranoia |
| Organisation du code | modules `cfg` par crate ; API publiques inchangées | changement minimal, suit la structure existante |
| API Win32 | crate `windows-sys` 0.61 (déjà dans `Cargo.lock`), dépendance `cfg(windows)` | pas de nouvelle famille de dépendances |
| `nix` | déplacé en dépendance `cfg(unix)` dans chaque crate | ne compile pas sous Windows |
| Notifications | `notify-rust` en dépendance `cfg(windows)` (toast) ; Linux garde `notify-send` | évite du code WinRT maison, Linux inchangé |

Risque juridique : le zip redistribue libdvdcss (comme VLC). Le README le
signale ; c'est un choix assumé du mainteneur.

## 3. Modèle de lecteur

Un lecteur Windows est désigné par sa lettre, forme canonique `D:` (stockée
telle quelle dans le `PathBuf` partout dans le code). C'est la forme
acceptée par `DVDOpen` (libdvdread → libdvdcss ouvre `\\.\D:`), par
`ffmpeg -f dvdvideo -i D:` et par `cd-paranoia -d D:` (libcdio win32).

- `discogre_detect::normalize_drive(&Path) -> Option<PathBuf>` : `d:`, `D:`,
  `D:\`, `D:/`, `\\.\D:` → `Some("D:")` ; tout le reste → `None`. Fonction
  pure, compilée et testée sur toutes les plateformes.
- `\\.\D:` (chemin de périphérique Win32) n'est construit qu'au moment
  d'ouvrir un handle pour les ioctl.
- Point critique : `std::fs::metadata("D:")` désigne le *répertoire courant
  du lecteur D*, pas le périphérique. `DiscInfo::detect` et `eject`
  testent donc « est-ce un lecteur ? » **avant** `metadata()`.
- La CLI normalise `--device` et `device.path` dès leur lecture : la suite
  du programme ne voit que `D:`.

## 4. Détection et contrôle des lecteurs (`discogre-detect`)

Réorganisation :

```
src/lib.rs            API publique (inchangée) + logique commune
src/drive_path.rs     normalize_drive (toutes plateformes)
src/linux/{mod,ioctl,udev,device}.rs   code actuel déplacé, cfg(target_os = "linux")
src/windows/{mod,ioctl,device}.rs      nouveau, cfg(windows)
```

Interface interne commune (`mod sys`, ré-export du module de la plateforme) :

```rust
fn is_drive(path: &Path) -> bool;
fn scan() -> Vec<OpticalDrive>;
fn drive_status(path: &Path) -> io::Result<DriveStatus>;
fn probe(path: &Path) -> io::Result<DriveProbe>;   // type, label, taille
fn eject(path: &Path) -> io::Result<()>;
```

`DriveProbe { disc_type: DiscType, label: Option<String>, size_bytes: u64 }`.

| Fonction | Linux | Windows |
|---|---|---|
| `is_drive` | `is_block_device` | `normalize_drive` + `GetDriveTypeW("D:\") == DRIVE_CDROM` |
| `scan` | `/sys/class/block/sr*` | `GetLogicalDrives`, filtre `DRIVE_CDROM`, vendor/model via `IOCTL_STORAGE_QUERY_PROPERTY` (`StorageDeviceProperty`) |
| `drive_status` | `CDROM_DRIVE_STATUS` | `IOCTL_STORAGE_CHECK_VERIFY2` : succès → `Ready`, `ERROR_NOT_READY` → `NoDisc`, autre → `NoInfo` |
| type de disque | udev puis `CDROM_DISC_STATUS` | profil courant via `IOCTL_CDROM_GET_CONFIGURATION` (BD 0x40–0x4F, DVD 0x10–0x2F) ; sinon TOC `IOCTL_CDROM_READ_TOC` : audio seul → `CdAudio`, audio + données → `CdMixed`, données → `DataDisc` |
| label | udev `ID_FS_LABEL` | `GetVolumeInformationW("D:\")` |
| taille | `/sys/class/block/*/size` | `IOCTL_DISK_GET_LENGTH_INFO`, 0 si échec |
| `eject` | `CDROM_LOCKDOOR` + `CDROMEJECT` | `IOCTL_STORAGE_MEDIA_REMOVAL` (déverrouillage, erreur ignorée) + `IOCTL_STORAGE_EJECT_MEDIA` |

Handle : `CreateFileW("\\.\D:", GENERIC_READ, FILE_SHARE_READ |
FILE_SHARE_WRITE, OPEN_EXISTING)` enveloppé dans un `OwnedHandle`. Lecture
seule, pas besoin d'administrateur.

Décodage pur, testé partout : `classify_profile(u16) -> Option<DiscType>`,
`classify_toc(&[TocTrack]) -> DiscType`, parsing du `STORAGE_DEVICE_DESCRIPTOR`
(offsets vendor/product dans un tampon).

Erreurs : le message de `DetectError::Permission` devient spécifique à la
plateforme (Linux : groupe `optical` ; Windows : « lecteur utilisé par une
autre application »).

## 5. Lecture TOC CD (`discogre-cd`)

`device.rs` → `device/linux.rs` (actuel) + `device/windows.rs`.
Windows : `IOCTL_CDROM_READ_TOC` (format TOC, MSF) remplit `CDROM_TOC`
(`FirstTrack`, `LastTrack`, `TrackData[100]` de 8 octets : `Control:4|Adr:4`,
`TrackNumber`, `Address[4]` = 0,M,S,F). LBA = `(M×60 + S)×75 + F − 150`.
Piste de données : `Control & 0x04`. Le décodage `parse_cdrom_toc(&[u8]) ->
Result<(u8, Vec<u32>, u32, Vec<u32>), CdError>` est pur et testé partout ;
il alimente `Toc::from_offsets` comme sous Linux.

`cd-paranoia -d D:` ; les arguments sont inchangés.

## 6. Processus externes (`discogre-process`)

- **Résolution des outils** : nouvelle `pub fn command(program: &str) -> Command`
  qui résout via `which`. Tous les `Command::new("ffmpeg" | "ffprobe" | "flac"
  | "metaflac" | "cd-paranoia")` passent par elle.
- **`which`** : cherche d'abord dans le dossier de `current_exe()`, puis le
  `PATH`. Sous Windows, essaie les extensions de `PATHEXT` (défaut
  `.COM;.EXE;.BAT;.CMD`) et considère « exécutable » tout fichier existant ;
  un nom contenant `\` ou `/` est pris tel quel. Sous Unix, chercher à côté
  de l'exe est inoffensif (paquet Arch : `/usr/bin`).
- **Annulation** : Unix inchangé (SIGTERM puis SIGKILL) ; Windows :
  `child.kill()` (`TerminateProcess`) directement — les fichiers partiels
  sont déjà gérés par le pipeline.
- **Fenêtres console** : les enfants héritent de la console ; aucun drapeau
  `CREATE_NO_WINDOW` (discogre est lui-même une application console).
- Tests qui utilisent `sh` : `cfg(unix)` ; équivalents Windows avec
  `cmd /C`.

## 7. Système de fichiers et configuration

- **Espace libre** (`discogre-core/space.rs`) : `statvfs` (Unix) /
  `GetDiskFreeSpaceExW` (Windows).
- **Déplacement inter-volumes** (`deliver.rs`) :
  `e.kind() == io::ErrorKind::CrossesDevices` (stable depuis Rust 1.85,
  couvre `EXDEV` et `ERROR_NOT_SAME_DEVICE`), supprime l'usage de `nix`.
- **Dossiers** (`discogre-config`) sous Windows :
  - config : `%APPDATA%\discogre\config.toml` ;
  - `home_dir()` : `%USERPROFILE%` (pour `~` dans la config) ;
  - `general.temp_dir` par défaut : `%LOCALAPPDATA%\discogre\cache` ;
  - `general.output_dir` : `~/Rips` inchangé (→ `C:\Users\x\Rips`) ;
  - `bluray.aacs_keydb_path` : `%APPDATA%\aacs\KEYDB.cfg` ;
  - `XDG_CONFIG_HOME` ignoré.
- **Lecteur par défaut** : `device.path` vaut `/dev/sr0` sous Linux et
  `""` sous Windows. Une chaîne vide signifie « premier lecteur trouvé par
  `OpticalDrive::scan()` », résolu par la CLI/TUI ; si aucun lecteur,
  erreur explicite « aucun lecteur optique détecté ; précisez --device ».
- **VAAPI** : `dvd.vaapi_device` par défaut `""` sous Windows ;
  `encoder = "vaapi"` est refusé par la validation de config sous Windows
  (« encodage matériel non pris en charge sous Windows ») ; `auto` choisit
  le logiciel.
- **Nommage** : `sanitize_value` couvre déjà `<>:"/\|?*`. Ajouts (toutes
  plateformes, pour que les rips soient portables) : suppression des points
  et espaces finaux, et suffixe `_` sur les noms réservés (`CON`, `PRN`,
  `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`, insensible à la casse, avec ou
  sans extension).

## 8. DVD (`discogre-dvd`)

- `reader.rs` : le chemin passé à `DVDOpen` est encodé en UTF-8
  (`path.to_str()`, erreur `DvdError::Open` sinon) au lieu de
  `OsStrExt::as_bytes` (Unix seulement). libdvdread ≥ 6.1 convertit l'UTF-8
  en UTF-16 sous Windows.
- `geometry.rs` : le repli `cfg(not(target_os = "linux"))` (pas
  d'information de couche) est conservé sous Windows ; limitation
  documentée.
- `libdvdread-sys/build.rs` : `pkg-config` fonctionne sous MSYS2. Message
  d'erreur complété (`pacman -S mingw-w64-ucrt-x86_64-libdvdread`). Variable
  `DISCOGRE_FFI_NO_LINK=1` : n'émet aucune directive de liaison (permet
  `cargo check --target x86_64-pc-windows-gnu` depuis Linux) ; ignorée si
  absente.

## 9. TUI (`discogre-tui`)

`StderrRedirect` : sous Windows, `libc::dup`/`libc::dup2` (CRT UCRT, fd 2)
— même logique que sous Unix — plus `SetStdHandle(STD_ERROR_HANDLE)` vers
le fichier de log pour les écritures Win32 directes, restauré au `Drop`.
Le reste (ratatui/crossterm) est déjà multiplateforme.

## 10. Notifications (`discogre-core/notify.rs`)

`notify_desktop` : Linux → `notify-send` (inchangé) ; Windows →
`notify_rust::Notification::new().summary("discogre").body(..).show()`,
erreurs journalisées en `debug`. Webhook inchangé.

## 11. `discogre doctor`

- Les conseils d'installation deviennent `&'static [(&str, &str)]` :
  Linux → Arch/Debian/Fedora (inchangé) ; Windows → une seule ligne
  « inclus dans l'archive discogre ; sinon `pacman -S …` sous MSYS2 ».
- Détection de libdvdcss sous Windows : `libdvdcss-2.dll` dans le dossier de
  l'exe ou dans un dossier du `PATH`.
- `ldconfig` et dossiers `/usr/lib` : `cfg(unix)`.

## 12. Build, CI et release

- **CI** : nouveau job `windows` (`windows-2025`) avec `msys2/setup-msys2`
  (UCRT64), paquets `mingw-w64-ucrt-x86_64-{rust,pkgconf,libdvdread,
  libdvdcss,ffmpeg,flac,libcdio-paranoia}` ; `cargo clippy --workspace
  --all-targets -- -D warnings` et `cargo test --workspace`. Job Linux
  inchangé + étape `cargo check --target x86_64-pc-windows-gnu` avec
  `DISCOGRE_FFI_NO_LINK=1` pour un retour rapide.
- **Release** : job `build-windows` : build release dans MSYS2, script
  `packaging/windows/bundle.sh` qui copie l'exe, les outils, `libdvdcss-2.dll`
  (chargée par `LoadLibrary`, invisible pour `ldd`), puis toutes les DLL
  `/ucrt64/bin` listées par `ldd` sur chaque exe (fermeture transitive),
  README/LICENSE/CHANGELOG, un `LISEZMOI-Windows.txt`, et produit
  `discogre-<v>-windows-x86_64.zip` + `.sha256`. Contrôle de fumée dans le
  job : `discogre.exe --version`, `discogre.exe doctor` sur l'arbre
  dézippé avec un `PATH` réduit à `C:\Windows\System32`, et
  `ffmpeg.exe -hide_banner -demuxers` contient `dvdvideo`.
- Le job `release` attache les deux archives.

## 13. Documentation

README FR/EN : section « Windows » (téléchargement du zip, Windows
Terminal recommandé, `discogre drives`, `discogre rip D:`, avertissement
libdvdcss, compilation depuis MSYS2). CHANGELOG. `discogre --help` :
exemple `D:` sous Windows.

## 14. Tests

- Fonctions pures (normalisation, décodages TOC/profil/descripteur,
  nommage, `which` avec `PATHEXT` simulé) : tests unitaires exécutés sur
  Linux et Windows.
- Appels Win32 : CI Windows, sans lecteur (chemins d'erreur :
  `scan()` vide sans panique, `drive_status("Q:")` en erreur `NotFound`).
- Tests de bout en bout existants (`cd_image`) : exécutés sous Windows si
  les outils sont présents (ils le sont via MSYS2).
- Validation manuelle sur matériel (DVD CSS, CD audio) avant la release,
  consignée dans la PR.

## 15. Risques

| Risque | Parade |
|---|---|
| ffmpeg MSYS2 sans `dvdvideo` ou ne chargeant pas libdvdcss | vérifié dès la tâche 1 du plan (spike CI) ; repli : build ffmpeg statique GPL tiers si dvdvideo présent |
| Taille du zip (ffmpeg MSYS2 tire beaucoup de DLL) | mesurée au spike ; acceptable jusqu'à ~250 Mo, sinon ffmpeg statique |
| `cd-paranoia -d D:` non reconnu par libcdio win32 | essai manuel au spike ; repli `-d \\.\D:` |
| Antivirus / SmartScreen sur exe non signé | documenté dans le README |
