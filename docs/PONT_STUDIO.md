# Pont local MyVibes ↔ MyVibes Studio — protocole version 1

MyVibes Studio est une application séparée (son propre dépôt, `myvibes-studio`). Elle ne lit pas
la base de MyVibes et n'embarque pas son lecteur : elle passe par ce pont, servi par MyVibes
(`src-tauri/src/bridge.rs`). MyVibes reste propriétaire du lecteur, de la base et des thèmes.
Studio orchestre la session, filme la fenêtre, fabrique la vidéo, tient son historique.

## Transport

- **Tube nommé Windows** en mode octets, bidirectionnel, nom aléatoire
  `\\.\pipe\myvibes-bridge-<32 chiffres hexadécimaux>`, tiré à chaque démarrage de MyVibes.
- **ACL** : une seule entrée, accès complet pour l'utilisateur Windows qui lance MyVibes
  (SDDL `D:P(A;;GA;;;<SID>)`), rien d'hérité, personne d'autre. Clients distants refusés
  (`PIPE_REJECT_REMOTE_CLIENTS`). Aucun port réseau ouvert.
- **Premier exemplaire exclusif** (`FILE_FLAG_FIRST_PIPE_INSTANCE`) : si un tube porte déjà ce nom,
  MyVibes refuse de démarrer le pont (il appartiendrait à quelqu'un d'autre).
- **Découverte** : `%TEMP%\myvibes-bridge.json` (dossier temporaire de l'utilisateur, illisible par
  les autres comptes), écrit de façon atomique une fois le tube ouvert, supprimé à la fermeture
  de MyVibes :

  ```json
  { "protocol": 1, "pipe": "\\\\.\\pipe\\myvibes-bridge-…", "secret": "<64 hex>",
    "pid": 1234, "version": "0.6.0", "exe": "C:\\…\\Myvibes.exe" }
  ```

  Un fichier resté après un plantage est reconnu : le tube n'existe plus, la connexion échoue.
- **Trames** : un message JSON UTF-8 par ligne (`\n`), 1 Mio au plus par ligne.

## Messages

| Sens | Forme |
|---|---|
| requête (Studio → MyVibes) | `{"id": 7, "method": "tracks.search", "params": {…}}` |
| réponse | `{"id": 7, "result": {…}}` ou `{"id": 7, "error": {"code": "…", "message": "…"}}` |
| événement (MyVibes → Studio) | `{"event": "state", "data": {…}}` |

Codes d'erreur : `protocol` (version non prise en charge, la connexion est fermée), `auth`
(preuve refusée ou méthode avant l'authentification, connexion fermée), `bad_request`,
`not_found`, `busy` (une session existe déjà, ou ce client n'en a pas), `ui` (l'interface de
MyVibes n'a pas pu ouvrir le plein écran), `internal`. Les messages sont en français, pour
l'utilisateur.

## Poignée de main (obligatoire, une fois par connexion)

`preuve(label, nonce) = hex(SHA-256(secret ":" label ":" nonce))`

1. Studio → `hello` `{"protocol": 1, "client": "myvibes-studio", "version": "0.1.0", "nonce": "<32 hex>"}`
   MyVibes → `{"protocol": 1, "app": "myvibes", "version": "0.6.0", "proof": preuve("server", nonce), "challenge": "<32 hex>"}`
   Studio vérifie `proof` : un tube créé par un autre programme ne connaît pas le secret.
2. Studio → `auth` `{"proof": preuve("client", challenge)}` → `{}`.

Nonces neufs à chaque connexion : un échange enregistré ne peut pas être rejoué. Le libellé
(`server` / `client`) empêche de renvoyer à MyVibes sa propre preuve. Toute autre méthode avant
`auth` est refusée.

Limite assumée : un programme qui tourne déjà sous le même compte Windows peut lire le fichier de
découverte (comme il peut lire tous les fichiers de l'utilisateur). La frontière de sécurité est le
compte Windows ; le pont n'ajoute aucun accès qu'un tel programme n'aurait pas déjà, et n'expose
pas la base SQLite.

## Méthodes (après `auth`)

| Méthode | Paramètres | Résultat |
|---|---|---|
| `status` | — | `{"version", "session": bool}` |
| `tracks.search` | `{"query": "texte", "limit": 50}` (200 au plus) | `{"tracks": [Track]}` — morceaux présents seulement |
| `tracks.get` | `{"trackId": 42}` | `{"track": Track \| null}` |
| `themes.list` | — | `{"active": "id" \| null, "themes": [{"id", "name", "universe"}]}` (`active` null : thème par défaut) |
| `tools` | — | `{"ffmpeg": "chemin" \| null}` : la copie de MyVibes, sinon celle du PATH |
| `session.begin` | `{"trackId": 42, "theme": "id" \| absent}` | `{"track": Track, "path": "fichier audio", "window": {"hwnd", "width", "height"}}` |
| `session.play` | — | `{}` : lance la lecture (Studio l'appelle une fois la capture démarrée) |
| `session.end` | — | `{}` : quitte le plein écran, remet la file d'avant |

`Track` : `{"id", "title", "artist", "album", "duration", "genre", "year", "cover", "missing"}`
(`cover` : chemin de l'image extraite par MyVibes). Le chemin du fichier audio n'est donné qu'à
`session.begin`, au client qui ouvre la session : Studio en relit le son pour la vidéo.

### Session

- Une seule à la fois, toutes connexions confondues (`busy` sinon). Seul son client peut appeler
  `session.play` et `session.end`.
- `session.begin` : MyVibes vérifie que le fichier existe et se lit, note la file, la position et la
  répétition, met le morceau **seul** dans la file, **en pause à 0:00**, **répétition coupée**
  (le morceau finit, rien ne s'enchaîne). Sa fenêtre passe au premier plan (Studio, qui a le
  premier plan au moment du clic, l'y autorise avant l'appel, puis se réduit pendant la capture :
  Windows ne filme que ce qui change, mais un témoin qui couvre l'écran gâche l'expérience).
  L'interface applique le thème demandé (sans
  l'enregistrer), ouvre le mode plein écran, attend les polices puis 1,5 s, masque ses
  notifications et pose un voile qui ignore la souris. Réponse au plus tard 25 s après.
- Fin : `session.end`, ou la déconnexion du client (Studio fermé, planté). MyVibes quitte le plein
  écran, remet le thème d'avant, puis la file, la position et la répétition, **en pause**.

### Événements (au client de la session seulement)

- `state` `{"at": 1797365873.06, "status": "playing" | "paused" | "stopped", "position": 12.5, "duration": 247.0, "trackId": 42}`
  envoyé à chaque état du moteur (environ quatre par seconde en lecture). `at` : horloge murale
  (secondes Unix) au moment où le moteur l'émet. C'est la seule source de la position : Studio
  n'a pas de chronomètre à lui. À la fin naturelle du morceau, le moteur annonce `stopped`.
- `session` `{"open": false, "reason": "…"}` : le plein écran a été quitté (Échap, F11), la fenêtre
  réduite ou masquée, ou l'interface rechargée. Studio arrête et marque la vidéo incomplète.

## Compatibilité

`protocol` monte seulement si un message change de sens ou disparaît ; ajouter un champ ou une
méthode ne le change pas (les deux côtés ignorent ce qu'ils ne connaissent pas). Studio affiche
« version incompatible » quand MyVibes répond `protocol`, et « MyVibes absent » quand le fichier
de découverte manque ou que le tube ne répond pas.

## Tests

`cargo test bridge` (MyVibes) : preuves, ACL, poignée de main réelle sur un tube nommé, refus sans
secret, refus d'une autre version, une session à la fois, file rendue au départ du client, fichier
absent, interface en échec, nom déjà pris.
