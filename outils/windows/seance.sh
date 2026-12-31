#!/bin/sh
# Une séance d'essai de Kerr sur Windows avec une vraie carte graphique, chez Google. FACTURE : accord de Sam à chaque fois.
#   sh outils/windows/seance.sh creer      réseau sans aucune règle entrante, puis machine spot supprimée seule après 60 min
#   sh outils/windows/seance.sh plan       renvoie plan.txt et outils.ps1 à la machine en marche
#   sh outils/windows/seance.sh arret NOM  interrompt l'étape NOM
#   sh outils/windows/seance.sh detruire   supprime machine, disque et réseau, puis le prouve
# Relève : python3 outils/windows/releve.py <dossier> --machine kerr-essai --zone europe-west1-b
# Le projet est celui de gcloud. Un seul GPU autorisé : jamais en même temps que kerr-cloud.
set -eu
cd "$(dirname "$0")"
nom=kerr-essai zone=europe-west1-b region=europe-west1
g() { gcloud compute "$@" --quiet; }
case "${1:-}" in
creer)
  autres=$(g instances list --filter="status!=TERMINATED" --format="value(name,status)")
  [ -z "$autres" ] || { echo "✗ une machine tourne déjà : $autres" >&2; exit 1; }
  g networks describe $nom >/dev/null 2>&1 || g networks create $nom --subnet-mode=custom
  g networks subnets describe $nom --region $region >/dev/null 2>&1 || g networks subnets create $nom --network=$nom --region=$region --range=10.77.0.0/28
  regles=$(g firewall-rules list --filter="network~/$nom\$" --format="value(name)")
  [ -z "$regles" ] || { echo "✗ le réseau a des règles : $regles" >&2; exit 1; }
  date -u '+demande %FT%TZ'
  g instances create $nom --zone=$zone --machine-type=g2-standard-8 --accelerator=type=nvidia-l4-vws,count=1 \
    --provisioning-model=SPOT --instance-termination-action=DELETE --max-run-duration=3600s \
    --maintenance-policy=TERMINATE --no-restart-on-failure \
    --image-family=windows-2022 --image-project=windows-cloud \
    --boot-disk-size=100GB --boot-disk-type=pd-balanced --boot-disk-auto-delete \
    --network=$nom --subnet=$nom --no-service-account --no-scopes \
    --metadata-from-file=windows-startup-script-ps1=agent.ps1,outils=outils.ps1,plan=plan.txt
  date -u '+créée %FT%TZ'
  g instances describe $nom --zone=$zone --format="yaml(status,creationTimestamp,lastStartTimestamp,machineType.basename(),scheduling,disks[].autoDelete,serviceAccounts,guestAccelerators[].acceleratorCount)"
  ;;
plan) g instances add-metadata $nom --zone=$zone --metadata-from-file=outils=outils.ps1,plan=plan.txt ;;
arret) g instances add-metadata $nom --zone=$zone --metadata=arret="$2" ;;
detruire)
  date -u '+suppression %FT%TZ'
  ! g instances describe $nom --zone=$zone >/dev/null 2>&1 || g instances delete $nom --zone=$zone --delete-disks=all
  date -u '+supprimée %FT%TZ'
  ! g networks subnets describe $nom --region $region >/dev/null 2>&1 || g networks subnets delete $nom --region=$region
  ! g networks describe $nom >/dev/null 2>&1 || g networks delete $nom
  for x in instances disks networks firewall-rules addresses snapshots; do echo "— $x"; g $x list --format="value(name,status)"; done
  ;;
*) sed -n '2,8p' "$0"; exit 2 ;;
esac
