#!/usr/bin/env python3
"""Relève les comptes rendus d'une machine d'essai Windows, au fil de l'eau, par sa console série.

    releve.py <dossier> --machine <nom> --zone <zone>   jusqu'à l'arrêt du programme ou la disparition de la machine
    releve.py <dossier> --fichier <série.txt>           relit une capture (répétition)

Une ligne : « KERR1 démarrage rang longueur type reste ». Types : B démarrage, D début d'étape, T texte, R fin d'étape,
G annonce d'un fichier, F morceau, V signe de vie. Rang et longueur montrent une perte, SHA-256 un fichier abîmé.
"""
import argparse, base64, hashlib, json, pathlib, subprocess, sys, time


class Releve:
    def __init__(self, dossier):
        self.d = pathlib.Path(dossier)
        (self.d / "fichiers").mkdir(parents=True, exist_ok=True)
        self.rangs, self.fichiers, self.restes, self.fautes = {}, {}, {}, 0
        self.journal = open(self.d / "journal.txt", "a", encoding="utf-8")

    def dire(self, t):
        self.journal.write(t + "\n")
        self.journal.flush()
        print(t, flush=True)

    def faute(self, t):
        self.fautes += 1
        self.dire(f"✗ RELEVÉ : {t}")

    def texte(self, t, port=0):
        *lignes, self.restes[port] = (self.restes.get(port, "") + t).split("\n")
        for l in lignes:
            l = l.strip("\r")
            if l.startswith("KERR1 "):
                try:
                    self.ligne(l)
                except (ValueError, KeyError) as e:
                    self.faute(f"ligne illisible ({e}) : {l[:60]}")

    def ligne(self, l):
        _, boot, rang, longueur, corps = l.split(" ", 4)
        rang = int(rang)
        if len(corps) != int(longueur):
            return self.faute(f"ligne {rang} tronquée")
        attendu = self.rangs.get(boot, 0) + 1
        if rang != attendu:
            self.faute(f"rang {rang} au lieu de {attendu}")
        self.rangs[boot] = rang
        t, reste = corps.split(" ", 1)
        clair = lambda x: base64.b64decode(x).decode("utf-8", "replace")
        if t == "B":
            quand, quoi = reste.split(" ")
            self.dire(f"== démarrage {quand} UTC, {clair(quoi)}")
        elif t == "D":
            ident, quand, titre = reste.split(" ")
            self.dire(f"-- {ident} {quand[11:]} UTC | {clair(titre)}")
        elif t == "T":
            ident, de, octets = reste.split(" ")
            octets = base64.b64decode(octets)
            with open(self.d / f"{ident}.txt", "ab") as f:
                f.write(octets)
            self.dire(octets.decode("utf-8", "replace").rstrip("\r\n").replace("\r", ""))
        elif t == "R":
            ident, code, duree = reste.split(" ")
            self.dire(f"-- {ident} fini, code {code}, {duree} s")
        elif t == "G":
            nom, taille, somme = reste.split(" ")
            self.fichiers[nom] = [int(taille), somme, bytearray()]
        elif t == "F":
            nom, de, octets = reste.split(" ")
            f = self.fichiers[nom]
            if int(de) != len(f[2]):
                self.faute(f"{nom} : morceau {de} au lieu de {len(f[2])}")
            f[2] += base64.b64decode(octets)
            if len(f[2]) >= f[0]:
                bon = hashlib.sha256(f[2]).hexdigest() == f[1]
                chemin = self.d / "fichiers" / pathlib.PurePath(nom.replace("\\", "/")).name
                chemin.write_bytes(f[2])
                self.dire(f"   fichier {nom}, {f[0]} octets") if bon else self.faute(f"{nom} abîmé")


def suivre(r, machine, zone):
    ou = {3: 0, 1: 0}
    tour = muet = 0
    while True:
        for port in ou:
            if port == 1 and tour % 6:
                continue
            c = subprocess.run(
                ["gcloud", "compute", "instances", "get-serial-port-output", machine, "--zone", zone, "--port", str(port),
                 "--start", str(ou[port]), "--format=json"], capture_output=True, text=True)
            if c.returncode:
                muet += 1
                if "was not found" in c.stderr or muet > 20:
                    return r.dire(f"== machine absente : {c.stderr.strip()[:200]}")
                continue
            muet = 0
            j = json.loads(c.stdout)
            if int(j.get("start", 0)) > ou[port]:
                r.faute(f"port {port} : {int(j['start']) - ou[port]} octets passés avant la relève")
            ou[port] = int(j["next"])
            texte = j.get("contents", "")
            with open(r.d / f"port{port}.brut", "a", encoding="utf-8") as f:
                f.write(texte)
            r.texte(texte, port)
        tour += 1
        time.sleep(4)


a = argparse.ArgumentParser()
a.add_argument("dossier")
a.add_argument("--machine")
a.add_argument("--zone")
a.add_argument("--fichier")
o = a.parse_args()
r = Releve(o.dossier)
if o.fichier:
    r.texte(pathlib.Path(o.fichier).read_text(encoding="utf-8") + "\n")
    sys.exit(1 if r.fautes else 0)
suivre(r, o.machine, o.zone)
