# Architecture

Le navigateur suit une clean architecture : toutes les dépendances pointent
vers le domaine. `application` et `domain` ne connaissent ni egui, ni wry, ni
les fichiers, ni le réseau.

```
┌─ BUREAU (src/) ───────────────────────────────┐  ┌─ ANDROID ─────────────────────────────────────┐
│ ┌──────────────────┐  ┌─────────────────────┐ │  │ ┌────────────────┐     ┌────────────────────┐ │
│ │ src/ui (egui)    │  │ bootstrap.rs        │ │  │ │ android/       │ ffi │ crates/mobile      │ │
│ │ fenêtres, menus  │  │ + main.rs           │ │  │ │ Kotlin, WebView│───▶ │ (uniffi)           │ │
│ │ parle aux ports  │  │ assemblage : crée   │ │  │ │                │     │ assemblage Android │ │
│ │                  │  │ les adaptateurs     │ │  │ │                │     │                    │ │
│ └─┬────────────┬───┘  └─────┬─────────────┬─┘ │  │ └────────────────┘     └─────────┬────────┬─┘ │
└───┼────────────┆────────────┼─────────────┆───┘  └──────────────────────────────────┼────────┼───┘
    │            ┆ ! Hub,     │             ┆                               construit │        │
    │ appelle    ┆ ! Engine   │ construit   ┆ ! main.rs → launcher                    │appelle │
    │            ▼   = Wry    ▼             ▼                                         ▼        │
    │     ┌─ INFRASTRUCTURE — adaptateurs ──────────────────────────────────────────────┐      │
    │     │ WryEngine / WebView2 / WebKit · fichiers JSON/TOML · relais sync chiffré    │      │
    │     │ bloqueur adblock · import navigateurs                                       │      │
    │     │ feature « desktop » (wry, windows) absente sur Android                      │      │
    │     └──────────────┬────────────────────────────────────────────┬─────────────────┘      │
    │                    │                                            │                        │
    │                    │ utilise les types                          │ implémente les ports   │
    ▼                    ▼                                            ▼                        ▼
┌─ APPLICATION ────────────────────────────────────────────────────────────────────────────────────┐
│ ┌─────────────────────────────────────────────┐  ┌─────────────────────────────────────────────┐ │
│ │ cas d'usage : Browser, sync, webapps,       │  │ ports.rs : 17 traits                        │ │
│ │ extensions, profils, bloqueur, import       │  │ Repository, Clock, WebEngine,               │ │
│ │                                             │  │ DesktopEngine, AdBlocker…                   │ │
│ └─────────────────────────────────────────────┘  └─────────────────────────────────────────────┘ │
└───────────────────────────────────────┬──────────────────────────────────────────────────┬───────┘
                                        ▼ utilise                                          ▼
              ┌─ DOMAIN ────────────────────────────────────────────────────────┐     ┌──────────┐
              │ onglets, favoris, réglages, adresses, synchro,                  │────▶│  i18n    │
              │ propositions d'appli                                            │     │          │
              └─────────────────────────────────────────────────────────────────┘     └──────────┘

  ───▶  dépendance conforme (vers l'intérieur)     ┆ !  exception : l'interface touche un adaptateur
```

## Les règles et comment les vérifier

| Règle | Comment le vérifier |
|---|---|
| `domain` ne dépend que d'`i18n` (plus `url`, `percent-encoding`) | `crates/domain/Cargo.toml` |
| `application` ne dépend que de `domain`, `i18n` et `log` | `crates/application/Cargo.toml` |
| Pas de fichiers, réseau, threads ni horloge système dans le cœur | `grep -rnE "std::(fs\|net\|process)\|thread::spawn\|SystemTime::now" crates/domain/src crates/application/src` (seul résultat attendu : le parse d'IPv4 de `omnibox.rs`, sans effet) |
| L'interface ne contourne pas le port moteur | les méthodes propres de `WryEngine` sont `pub(crate)` : la compilation le garantit |
| L'interface n'importe pas l'infrastructure | `grep -rn "infrastructure::" src/ui` : seules les exceptions ci-dessous doivent sortir |
| Seuls les points d'assemblage créent les adaptateurs | `src/bootstrap.rs` (bureau), `crates/mobile` (Android) |

## Ports et adaptateurs

| Port (`application::ports`) | Adaptateur (`infrastructure`) |
|---|---|
| `WebEngine` | `WryEngine` (bureau), `HostEngine` (Android, `crates/mobile`) |
| `DesktopEngine` | `WryEngine` |
| `Repository<T>` | `JsonRepository`, `TomlSettingsRepository`, `CredentialsRepository`, `ProfileList`, `DeviceFile`, `FlagFile`, `UpdateClock`, `UserScriptRepository`, `MemoryRepository` |
| `Clock` | `SystemClock` |
| `SyncStore` | `EncryptedSyncStore`, `NoStore` |
| `SyncGroups` | `SyncGroupsFile` |
| `ExtensionPackages` | `ExtensionFolder`, `NoPackages` |
| `UserScriptPackages` | `UserScriptFolder`, `NoPackages` |
| `ProfileStore` | `ProfileDirs` |
| `Windows` | `ProcessWindows` |
| `ProtectedMedia` | `DrmReset` |
| `DefaultBrowserSetting` | `SystemDefaultBrowser` |
| `BrowserImports` | `LocalBrowsers` |
| `WebAppIcons` | `FileIcons` |
| `AppLaunchers` | `SystemLaunchers` |
| `AppManifests` | `DownloadedManifests` |
| `AdBlocker` | `BlockerService` |

## Exceptions connues

- **Hub d'extensions** (`Hub`, `BrowserHub`) : utilisé directement par
  `src/ui/app.rs`. Le mettre derrière un port est un chantier à part.
- **Type du moteur** : `src/engine.rs` définit `Engine = infrastructure::WryEngine`.
  Les appels passent par le port `DesktopEngine`, mais le type reste concret
  dans `ui/app.rs` et `ui/extensions.rs`.
- **`main.rs`** appelle `infrastructure::webapps::launcher` au démarrage :
  compté comme partie de l'assemblage.
- **`domain → i18n`**, et les tests de `src/ui/sync.rs` qui utilisent les vrais
  adaptateurs.
