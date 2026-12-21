import { Injectable, computed, signal } from "@angular/core";

import { Activite, vocabulaire } from "./activite";
import { appeler, baseDisponible } from "../commande";
import {
  Banque,
  Compte,
  CompteDefaut,
  ConditionPaiement,
  EtatConfiguration,
  Exercice,
  Journal,
  Metier,
  MoyenPaiement,
  ParametresDocuments,
  SaisieTaux,
  Sequence,
  Societe,
  TauxTva,
} from "./parametres.model";

/**
 * Accès aux paramètres (commandes Rust de src-tauri/src/parametres).
 * Garde en mémoire, sous forme de signaux, ce qui s'affiche partout :
 * état de configuration (nom, mentions manquantes), logo, taux de TVA.
 */
@Injectable({ providedIn: "root" })
export class ParametresService {
  readonly disponible = baseDisponible;

  readonly etat = signal<EtatConfiguration | null>(null);
  readonly logo = signal<string | null>(null);
  readonly tauxTva = signal<TauxTva[]>([]);
  readonly comptes = signal<Compte[]>([]);

  readonly tauxActifs = computed(() => this.tauxTva().filter((t) => t.actif));
  /** Taux actifs distincts en pourcent, du plus élevé au plus faible (champs simples : client, grille). */
  readonly pourcentagesActifs = computed(() =>
    [...new Set(this.tauxActifs().map((t) => t.taux / 100))].sort((a, b) => b - a),
  );
  /** Activité de l'entreprise et son vocabulaire (étape G2). */
  readonly activite = computed<Activite>(() => this.etat()?.activite ?? "travaux");
  /** Métier principal (étape G3) : « intervention » plutôt que « chantier » pour les dépanneurs. */
  readonly metier = computed(() => this.etat()?.metier ?? null);
  readonly vocabulaire = computed(() => vocabulaire(this.activite(), this.etat()?.intervention ?? false));
  /** Métiers du bâtiment, chargés une fois (`chargerMetiers`). */
  readonly metiers = signal<Metier[]>([]);
  readonly tauxParDefaut = computed(() => (this.tauxTva().find((t) => t.parDefaut)?.taux ?? 2000) / 100);

  /** Charge ce qui s'affiche partout (au démarrage et après une modification). */
  async chargerEssentiel(): Promise<void> {
    if (!this.disponible) return;
    const [etat, logo, taux] = await Promise.all([
      appeler<EtatConfiguration>("etat_configuration"),
      appeler<string | null>("logo_societe"),
      appeler<TauxTva[]>("lister_taux_tva"),
    ]);
    this.etat.set(etat);
    this.logo.set(logo);
    this.tauxTva.set(taux);
  }

  async chargerMetiers(): Promise<Metier[]> {
    if (this.disponible && !this.metiers().length) this.metiers.set(await appeler<Metier[]>("lister_metiers"));
    return this.metiers();
  }

  async chargerComptes(): Promise<Compte[]> {
    const comptes = await appeler<Compte[]>("lister_comptes");
    this.comptes.set(comptes);
    return comptes;
  }

  // --- Société ---------------------------------------------------------------
  lireSociete = () => appeler<Societe>("lire_societe");
  async enregistrerSociete(societe: Societe): Promise<Societe> {
    const lue = await appeler<Societe>("enregistrer_societe", { societe });
    await this.chargerEssentiel();
    return lue;
  }
  async definirLogo(chemin: string): Promise<void> {
    await appeler<void>("definir_logo_societe", { chemin });
    this.logo.set(await appeler<string | null>("logo_societe"));
  }
  async supprimerLogo(): Promise<void> {
    await appeler<void>("supprimer_logo_societe");
    this.logo.set(null);
  }

  // --- Assistant ---------------------------------------------------------------
  async terminerAssistant(saisie: {
    societe: Societe;
    dateDebutExercice: string;
    dateFinExercice: string;
    banque: Banque | null;
    /** Horodatage du journal chez un tiers (case de l'assistant). */
    horodatage?: boolean;
  }): Promise<void> {
    this.etat.set(await appeler<EtatConfiguration>("terminer_assistant", { saisie }));
  }
  async ignorerAssistant(): Promise<void> {
    await appeler<void>("ignorer_assistant");
    this.etat.update((e) => (e ? { ...e, ignoree: true } : e));
  }

  // --- Exercices -----------------------------------------------------------------
  listerExercices = () => appeler<Exercice[]>("lister_exercices");
  modifierExercice = (id: number, dateDebut: string, dateFin: string) =>
    appeler<void>("modifier_exercice", { id, dateDebut, dateFin });

  // --- Numérotation ----------------------------------------------------------------
  listerSequences = () => appeler<Sequence[]>("lister_sequences");
  modifierSequence = (s: Sequence) =>
    appeler<void>("modifier_sequence", { cle: s.cle, format: s.format, remiseAZero: s.remiseAZero, prochain: s.prochain });
  apercuNumero = (format: string, prochain: number) => appeler<string>("apercu_numero", { format, prochain });

  // --- TVA ---------------------------------------------------------------------------
  async chargerTaux(): Promise<TauxTva[]> {
    const taux = await appeler<TauxTva[]>("lister_taux_tva");
    this.tauxTva.set(taux);
    return taux;
  }
  async enregistrerTaux(taux: SaisieTaux): Promise<number> {
    const id = await appeler<number>("enregistrer_taux_tva", { taux });
    await this.chargerTaux();
    return id;
  }
  async definirTauxParDefaut(id: number): Promise<void> {
    await appeler<void>("definir_taux_tva_par_defaut", { id });
    await this.chargerTaux();
  }
  async supprimerTaux(id: number): Promise<void> {
    await appeler<void>("supprimer_taux_tva", { id });
    await this.chargerTaux();
  }

  // --- Règlements ----------------------------------------------------------------------
  listerMoyens = () => appeler<MoyenPaiement[]>("lister_moyens_paiement");
  modifierMoyen = (code: string, compte: string | null, actif: boolean) =>
    appeler<void>("modifier_moyen_paiement", { code, compte, actif });
  listerConditions = () => appeler<ConditionPaiement[]>("lister_conditions_paiement");
  enregistrerCondition = (condition: ConditionPaiement) => appeler<number>("enregistrer_condition_paiement", { condition });
  supprimerCondition = (id: number) => appeler<void>("supprimer_condition_paiement", { id });

  // --- Banques -------------------------------------------------------------------------
  listerBanques = () => appeler<Banque[]>("lister_banques");
  enregistrerBanque = (banque: Banque, creerCompte: boolean) => appeler<number>("enregistrer_banque", { banque, creerCompte });
  supprimerBanque = (id: number) => appeler<void>("supprimer_banque", { id });

  // --- Plan comptable, journaux, comptes par défaut ----------------------------------------
  creerCompte = (numero: string, libelle: string) => appeler<void>("creer_compte", { numero, libelle });
  renommerCompte = (numero: string, libelle: string) => appeler<void>("renommer_compte", { numero, libelle });
  changerActifCompte = (numero: string, actif: boolean) => appeler<void>("changer_actif_compte", { numero, actif });
  supprimerCompte = (numero: string) => appeler<void>("supprimer_compte", { numero });
  listerJournaux = () => appeler<Journal[]>("lister_journaux_comptables");
  enregistrerJournal = (journal: Journal) => appeler<void>("enregistrer_journal_comptable", { journal });
  listerComptesDefaut = () => appeler<CompteDefaut[]>("lister_comptes_defaut");
  enregistrerComptesDefaut = (defauts: CompteDefaut[]) => appeler<void>("enregistrer_comptes_defaut", { defauts });

  // --- Documents commerciaux ------------------------------------------------------------------
  lireDocuments = () => appeler<ParametresDocuments>("lire_parametres_documents");
  enregistrerDocuments = (parametres: ParametresDocuments) =>
    appeler<ParametresDocuments>("enregistrer_parametres_documents", { parametres });
}
