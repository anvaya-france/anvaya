import { Injectable, signal } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import type { Apercu } from "../impression/impression.service";
import { ArchiveFiscale, BilanHorodatage, EtatConformite, EtatHorodatage, LigneJournal, Operateur, Rapport, RapportArchive, TotauxPeriode } from "./conformite.model";

/** Journal scellé, vérification, opérateur (commandes Rust de src-tauri/src/conformite). */
@Injectable({ providedIn: "root" })
export class ConformiteService {
  readonly disponible = baseDisponible;
  /** Dernier état lu : le bandeau de l'application le suit. */
  readonly etatCourant = signal<EtatConformite | null>(null);

  async etat(): Promise<EtatConformite> {
    const e = await appeler<EtatConformite>("etat_conformite");
    this.etatCourant.set(e);
    return e;
  }

  /** Vérification complète : la chaîne, puis chaque pièce face à son contenu scellé. */
  verifier = () => appeler<Rapport>("verifier_conformite");
  journal = () => appeler<LigneJournal[]>("lister_journal_scelle");
  /** Le nom choisi (vide : le compte Windows) ; la barre du haut suit. */
  async definirOperateur(nom: string | null): Promise<Operateur> {
    const operateur = await appeler<Operateur>("definir_operateur", { nom });
    this.etatCourant.update((e) => (e ? { ...e, operateur } : e));
    return operateur;
  }
  totaux = (du: string, au: string, base: "piece" | "enregistrement") => appeler<TotauxPeriode>("totaux_periode", { du, au, base });
  genererArchive = (du: string, au: string) => appeler<ArchiveFiscale>("generer_archive_fiscale", { du, au });
  archives = () => appeler<ArchiveFiscale[]>("lister_archives_fiscales");
  verifierArchive = (chemin: string) => appeler<RapportArchive>("verifier_archive_fiscale", { chemin });
  /** PDF des totaux d'une période (à remettre lors d'un contrôle). */
  apercuTotaux = (du: string, au: string, base: "piece" | "enregistrement") => appeler<Apercu>("apercu_totaux_periode", { du, au, base });
  /** PDF du rapport de vérification complète. */
  apercuVerification = () => appeler<Apercu>("apercu_verification");
  /** PDF de l'attestation de l'éditeur, volet 2 prérempli pour la société ouverte. */
  apercuAttestation = () => appeler<Apercu>("apercu_attestation");
  /** L'attestation signée par l'éditeur, intégrée à cette version. */
  apercuAttestationSignee = () => appeler<Apercu>("apercu_attestation_signee");
  /** Le volet 2 seul, prérempli pour la société ouverte, à signer par l'entreprise. */
  apercuVolet2 = () => appeler<Apercu>("apercu_attestation_volet2");
  /** Horodatage chez un tiers : réglage, demandes et jetons (étape F7). */
  horodatage = () => appeler<EtatHorodatage>("horodatage_etat");
  definirHorodatage = (actif: boolean, autorite: string | null) => appeler<EtatHorodatage>("definir_horodatage", { actif, autorite });
  /** Envoie ce qui attend (sans effet dans un build de développement, ni option coupée). */
  horodaterEnAttente = () => appeler<BilanHorodatage>("horodater_en_attente");
  horodaterMaintenant = () => appeler<BilanHorodatage>("horodater_maintenant");
  marquerHorodatageInforme = () => appeler<void>("marquer_horodatage_informe");
  /** Exercices terminés sans archive fiscale (cloche « À traiter »). */
  exercicesSansArchive = () => appeler<{ du: string; au: string }[]>("lister_exercices_sans_archive");

  async declarerEssai(): Promise<EtatConformite> {
    const e = await appeler<EtatConformite>("declarer_societe_essai");
    this.etatCourant.set(e);
    return e;
  }
}
