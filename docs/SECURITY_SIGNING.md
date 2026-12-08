# Signature de Code & Notarisation — Runa (BL-015)

> **TL;DR** : Signatures minisign pour l'updater Tauri (`TAURI_SIGNING_PRIVATE_KEY` en GitHub Secrets) et prérequis de signature Authenticode Windows / notarisation Apple Developer pour supprimer les alertes SmartScreen / Gatekeeper.

Ce document décrit la configuration et la gestion des certificats de signature de code (Windows Authenticode et Apple Developer) pour la publication des binaires Runa.

---

## 1. Contexte & Enjeux

Runa utilise `tauri-plugin-updater` avec des signatures cryptographiques **minisign** (clé privée locale chiffrée, clé publique dans `tauri.conf.json`) pour sécuriser les mises à jour automatiques.

Pour les **installeurs initiaux** téléchargés par les utilisateurs depuis le web :
- **Windows (SmartScreen)** : Sans certificat de signature de code (Authenticode), Windows SmartScreen affiche un avertissement bleu *"Windows a protégé votre ordinateur"*.
- **macOS (Gatekeeper)** : Sans signature Apple Developer et notarisation, macOS refuse d'ouvrir l'application sans manipulation explicite dans les Préférences Système.

---

## 2. Windows Authenticode

### Secrets GitHub Actions requis

| Secret | Description |
| --- | --- |
| `AUTHENTICODE_PFX` | Certificat de signature exporté au format `.pfx` encodé en base64 (`[Convert]::ToBase64String([IO.File]::ReadAllBytes('cert.pfx'))`) |
| `AUTHENTICODE_PASSWORD` | Mot de passe protégeant la clé privée du fichier PFX |

### Comportement du pipeline

Le pipeline `.github/workflows/release.yml` intègre une étape conditionnelle :
- Si `AUTHENTICODE_PFX` est configuré dans les secrets du dépôt, `signtool.exe` applique la signature avec horodatage RFC 3161 (`http://timestamp.digicert.com`).
- Si le secret est absent, le build se poursuit normalement sans bloquer, produisant des installeurs fonctionnels non signés commercialement.

---

## 3. macOS Notarisation (Sprint S6)

### Secrets GitHub Actions

| Secret | Description |
| --- | --- |
| `APPLE_CERTIFICATE` | Certificat Developer ID Application exporté en `.p12` encodé en base64 |
| `APPLE_CERTIFICATE_PASSWORD` | Mot de passe du certificat |
| `APPLE_ID` | Identifiant Apple Developer (adresse e-mail) |
| `APPLE_PASSWORD` | Mot de passe spécifique à l'application (généré sur appleid.apple.com) |
| `APPLE_TEAM_ID` | Team ID Apple (10 caractères) |

---

## 4. Rotation et renouvellement des clés

1. Générer le nouveau certificat auprès de l'autorité de certification (ex. Sectigo, DigiCert, SSL.com).
2. Mettre à jour les secrets dans les paramètres du dépôt GitHub : `Settings` → `Secrets and variables` → `Actions`.
3. Vérifier la validité en déclenchant un workflow de release sur un tag de test.

