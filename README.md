# Runa

Application bureau **100 % locale** : correction, traduction et reformulation via un LLM local (GGUF). Daemon tray + **popup rapide** (`Ctrl+C+C`) + **fenêtre principale**.

Pas de cloud d’inférence. Les mises à jour téléchargent uniquement des binaires signés et les métadonnées de release — jamais le texte utilisateur.

## Plateformes GA (v1.0)

| OS | Statut |
| --- | --- |
| Windows 10/11 | Supporté (installeur NSIS) |
| Linux | Supporté (`.deb` + AppImage) |
| macOS | Différé (sprint S6) |

## Installation

Téléchargez la dernière release : [GitHub Releases](https://github.com/Domaine-Tech/runa/releases/latest).

### Windows

1. Exécuter l’installeur **NSIS** (`.exe`).
2. Au premier lancement, Windows SmartScreen peut avertir (binaire non Authenticode — voir backlog BL-015). Choisir « Informations complémentaires » → exécuter quand même si vous faites confiance à la source.
3. **WebView2** est requis (bootstrap souvent inclus / déjà présent sur Windows 11).
4. Au **premier lancement** (fenêtre principale), le modèle GGUF se télécharge automatiquement s’il est absent (hash blake3). La barre « Modèle local » disparaît une fois installé. Le GGUF n’est **pas** dans l’installeur.
5. Par défaut, Runa **se lance au démarrage** de la session. Pour désactiver : fenêtre principale → Apparence → décocher **Lancer au démarrage**.

### Linux

- **AppImage** : `chmod +x Runa_*.AppImage` puis lancer. Autonome pour la plupart des distros.
- **`.deb`** (Debian/Ubuntu) : `sudo dpkg -i runa_*.deb` puis installer les dépendances WebKit si besoin (`libwebkit2gtk-4.1-0`, etc.). Hors dépôt apt officiel → avertissement « paquet non authentifié » possible.

Permissions / comportements utiles :

| Besoin | Windows | Linux |
| --- | --- | --- |
| Trigger `Ctrl+C+C` | Listener clipboard | Wayland data-control / X11 / portail raccourci |
| Remplacement 1 clic | `SendInput` Ctrl+V | X11 XTest ; Wayland → collage manuel (Ctrl+V) |
| Evdev (opt-in) | — | Config `linux_evdev_opt_in` uniquement |

## Mises à jour

- Au démarrage **et** via le tray (**Vérifier les mises à jour**), Runa propose un dialogue **Installer / Plus tard** — jamais d’install silencieuse.
- Si une correction/traduction est en cours, une **seconde confirmation** est demandée (la MAJ annule la tâche et redémarre).
- Signature **minisign** (pas Authenticode). Endpoint : GitHub `latest.json` (dépôt **public** requis pour les clients).

## Développement

Voir [`docs/COMMANDS.md`](docs/COMMANDS.md).

```powershell
# Windows — feature llama par défaut
.\scripts\dev.ps1
```

```bash
# Linux / macOS
./scripts/dev.sh
```

Harnais agents / architecture : [`AGENTS.md`](AGENTS.md) · [`docs/CODEBASE_MAP.md`](docs/CODEBASE_MAP.md) · [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) · sprints [`docs/product/SPRINTS.md`](docs/product/SPRINTS.md).

## Licence

[MIT](LICENSE)
