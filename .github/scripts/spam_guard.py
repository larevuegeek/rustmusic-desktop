"""Garde anti-spam des issues, PR et commentaires.

Repère les messages qui poussent à lancer un script ou un exécutable (commande
PowerShell, lien vers un .ps1 ou un .exe, archive protégée par mot de passe),
puis masque le commentaire, ou étiquette et ferme l'issue ou la PR.

Ne lit que le texte de l'événement : aucun code d'une PR n'est récupéré ni
exécuté. Bibliothèque standard seule. `DRY_RUN=1` : affiche sans agir.
"""

import json
import os
import re
import sys
import urllib.request
from urllib.parse import urlparse, unquote

# Auteurs jamais filtrés.
TRUSTED = {"OWNER", "MEMBER", "COLLABORATOR"}
LABEL = "spam-suspect"
# Installeurs connus qu'un utilisateur peut citer (« curl … | sh ») sans être un bot.
KNOWN_INSTALLERS = {"tailscale.com", "sh.rustup.rs", "get.docker.com", "raw.githubusercontent.com/tailscale"}
# Rang dans COMMANDS du « téléchargement exécuté à la volée ».
PIPE = 1

COMMANDS = [
    ("exécution PowerShell (iex)", re.compile(r"\b(iex|invoke-expression)\b", re.I)),
    ("téléchargement exécuté à la volée",
     re.compile(r"\b(irm|iwr|invoke-restmethod|invoke-webrequest|curl|wget)\b[^\n]{0,300}\|\s*(iex|invoke-expression|powershell|pwsh|cmd|sh|bash)\b", re.I)),
    ("commande PowerShell encodée",
     re.compile(r"\b(powershell|pwsh)(\.exe)?\b[^\n]{0,120}\s-(e|ec|enc|encodedcommand)\s+[A-Za-z0-9+/=]{20,}", re.I)),
    ("décodage base64", re.compile(r"frombase64string", re.I)),
    ("outil Windows détourné",
     re.compile(r"\b(mshta|regsvr32|rundll32)\b[^\n]{0,80}https?://|\bcertutil\b[^\n]{0,60}-urlcache|\bbitsadmin\b[^\n]{0,60}/transfer", re.I)),
    ("lancement d'un processus distant", re.compile(r"start-process[^\n]{0,120}https?://", re.I)),
]

URL = re.compile(r"https?://[^\s<>()\"'`\]\[]+", re.I)
RUNNABLE = re.compile(r"\.(ps1|psm1|bat|cmd|vbs|vbe|jse?|hta|scr|exe|msi|lnk|reg|com|pif|sh|run|bin|appimage|deb|rpm)$", re.I)
ARCHIVE = re.compile(r"\.(zip|rar|7z|tar|gz|tgz|iso|img)$", re.I)
PASSWORD = re.compile(r"\b(password|passwd|pass|pw|mot de passe|mdp)\s*[:=]", re.I)


def ours(host: str, path: str) -> bool:
    """Liens du projet : rustmusic.dev, les pages GitHub et les images Docker du compte."""
    host = host.lower()
    if host == "rustmusic.dev" or host.endswith(".rustmusic.dev"):
        return True
    return host in ("github.com", "ghcr.io") and path.lower().startswith("/larevuegeek/")


def known_installer(snippet: str) -> bool:
    """« curl … | sh » vers un installeur connu ou vers le projet : pas un piège."""
    urls = [urlparse(u) for u in URL.findall(snippet)]
    if not urls:
        return False
    for u in urls:
        host = (u.hostname or "").lower()
        if ours(host, u.path):
            continue
        if not any(f"{host}{u.path}".startswith(k) or host == k for k in KNOWN_INSTALLERS):
            return False
    return True


def reasons(text: str) -> list[str]:
    """Motifs trouvés dans le texte ; vide s'il est sain."""
    found = []
    for name, rx in COMMANDS:
        m = rx.search(text)
        if m and not (rx is COMMANDS[PIPE][1] and known_installer(m.group(0))):
            found.append(name)
    password = bool(PASSWORD.search(text))
    for raw in URL.findall(text):
        url = urlparse(raw.rstrip(".,;:!?*_)"))
        path = unquote(url.path)
        if ours(url.hostname or "", path) or known_installer(raw):
            continue
        if RUNNABLE.search(path):
            found.append(f"lien vers un exécutable : {url.hostname}{path}")
        elif ARCHIVE.search(path):
            # Une archive jointe sur GitHub (journaux) reste permise, sauf avec un mot de passe.
            attachment = (url.hostname or "").lower() == "github.com" and path.startswith("/user-attachments/")
            if password or not attachment:
                found.append(f"lien vers une archive : {url.hostname}{path}")
    return found


def warning(repo: str) -> str:
    # Sources officielles propres au dépôt (winget, image Docker…), données par le workflow.
    extra = os.environ.get("OFFICIAL_SOURCES", "").strip()
    sources = f"the [Releases](https://github.com/{repo}/releases), [rustmusic.dev](https://rustmusic.dev)"
    sources += f" or {extra}" if extra else ""
    return WARNING.replace("{sources}", sources)


WARNING = """\
⚠️ **This message was flagged automatically**: it pushes readers to run a script or download a file from outside the project.

**Do not run it.** RustMusic maintainers will never ask you to run a command or download a "fix" from anywhere other than {sources}.

*Ce message a été signalé automatiquement : il pousse à lancer un script ou à télécharger un fichier hors du projet. **Ne l'exécutez pas.** Si c'est une erreur, un mainteneur le rouvrira.*
"""


def call(method: str, url: str, body: dict | None = None) -> dict:
    req = urllib.request.Request(url, method=method, data=json.dumps(body).encode() if body is not None else None)
    req.add_header("Authorization", f"Bearer {os.environ['GITHUB_TOKEN']}")
    req.add_header("Accept", "application/vnd.github+json")
    req.add_header("X-GitHub-Api-Version", "2022-11-28")
    with urllib.request.urlopen(req, timeout=30) as res:
        raw = res.read()
    return json.loads(raw) if raw else {}


def graphql(query: str, variables: dict) -> dict:
    api = os.environ.get("GITHUB_GRAPHQL_URL", "https://api.github.com/graphql")
    out = call("POST", api, {"query": query, "variables": variables})
    if out.get("errors"):
        raise RuntimeError(out["errors"])
    return out


def main() -> int:
    event_name = os.environ["GITHUB_EVENT_NAME"]
    with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8") as f:
        event = json.load(f)
    if event_name == "issue_comment":
        item, kind = event["comment"], "comment"
        text = item.get("body") or ""
    elif event_name == "issues":
        item, kind = event["issue"], "issue"
        text = f"{item.get('title') or ''}\n{item.get('body') or ''}"
    elif event_name in ("pull_request_target", "pull_request"):
        item, kind = event["pull_request"], "pr"
        text = f"{item.get('title') or ''}\n{item.get('body') or ''}"
    else:
        return 0

    login = item["user"]["login"]
    if item.get("author_association") in TRUSTED or login == "github-actions[bot]":
        return 0
    found = reasons(text)
    if not found:
        return 0

    summary = f"Message de @{login} signalé ({kind}) : " + " ; ".join(found)
    print(summary)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as f:
            f.write(summary + "\n")
    if os.environ.get("DRY_RUN"):
        return 0

    api = os.environ.get("GITHUB_API_URL", "https://api.github.com")
    repo = os.environ["GITHUB_REPOSITORY"]
    if kind == "comment":
        # Masqué comme spam : il reste visible d'un clic pour les mainteneurs.
        graphql(
            "mutation($id: ID!) { minimizeComment(input: {subjectId: $id, classifier: SPAM}) { clientMutationId } }",
            {"id": item["node_id"]},
        )
    else:
        number = item["number"]
        call("POST", f"{api}/repos/{repo}/issues/{number}/labels", {"labels": [LABEL]})
        call("POST", f"{api}/repos/{repo}/issues/{number}/comments", {"body": warning(repo)})
        close = {"state": "closed"} if kind == "pr" else {"state": "closed", "state_reason": "not_planned"}
        call("PATCH", f"{api}/repos/{repo}/{'pulls' if kind == 'pr' else 'issues'}/{number}", close)
    return 0


if __name__ == "__main__":
    sys.exit(main())
