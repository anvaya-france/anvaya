import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import type { Apercu } from "../impression/impression.service";
import {
  Actualisation,
  AnalyseImport,
  AnalyseReleve,
  ApercuExport,
  ApercuValidation,
  Balance,
  BilanExport,
  BilanImport,
  BilanImportCompta,
  BilanValidation,
  Centralisateur,
  CompteMouvemente,
  Concordance,
  CorrespondanceCsv,
  DemandeExportCompta,
  DetailJournal,
  EchangeComptable,
  Ecriture,
  EtatRapprochement,
  ExerciceCompta,
  FiltreEtat,
  FiltreLettrage,
  GrandLivre,
  ModeImport,
  ParametresCompta,
  Referentiel,
  ReleveResume,
  ResultatLettrage,
  SaisieDepuisReleve,
  SaisieEcriture,
  SuggestionReleve,
  TableauEcritures,
  TableauLettrage,
  TableauRapprochement,
} from "./compta.model";

/** États imprimables. */
export type NomEtatComptable = "consultation" | "grand-livre" | "balance" | "journaux";

/** Comptabilité (phase 10) : toute lecture actualise d'abord les écritures automatiques. */
@Injectable({ providedIn: "root" })
export class ComptaService {
  readonly disponible = baseDisponible;

  tableau = () => appeler<TableauEcritures>("tableau_ecritures");
  lire = (id: number) => appeler<Ecriture>("lire_ecriture", { id });
  /** Les écritures de ces sources (`vente:12`, `ouv_vente:12`, `achat:7`…). */
  deLaSource = (sources: string[]) => appeler<Ecriture[]>("ecritures_source", { sources });
  recalculer = () => appeler<Actualisation>("recalculer_compta");
  lireParametres = () => appeler<ParametresCompta>("lire_parametres_compta");
  enregistrerParametres = (parametres: ParametresCompta) => appeler<ParametresCompta>("enregistrer_parametres_compta", { parametres });

  // Écritures saisies (étape 10C).
  referentiel = () => appeler<Referentiel>("referentiel_compta");
  /** Une écriture (formulaire) ou plusieurs (saisie au kilomètre) : toutes ou aucune. */
  creer = (ecritures: SaisieEcriture[]) => appeler<number[]>("creer_ecritures", { ecritures });
  modifier = (id: number, ecriture: SaisieEcriture) => appeler<Ecriture>("modifier_ecriture", { id, ecriture });
  supprimer = (id: number) => appeler<void>("supprimer_ecriture", { id });

  // États (étape 10C).
  consultation = (filtre: FiltreEtat) => appeler<CompteMouvemente>("consultation_compte", { filtre });
  grandLivre = (filtre: FiltreEtat) => appeler<GrandLivre>("grand_livre", { filtre });
  balance = (filtre: FiltreEtat) => appeler<Balance>("balance_comptable", { filtre });
  centralisateur = (filtre: FiltreEtat) => appeler<Centralisateur>("journal_centralisateur", { filtre });
  journal = (filtre: FiltreEtat) => appeler<DetailJournal>("detail_journal", { filtre });
  apercu = (nom: NomEtatComptable, filtre: FiltreEtat) => appeler<Apercu>("apercu_etat_comptable", { nom, filtre });

  // Lettrage (étape 10D).
  lettrage = (filtre: FiltreLettrage) => appeler<TableauLettrage>("lettrage_compte", { filtre });
  lettrer = (lignes: number[]) => appeler<ResultatLettrage>("lettrer_lignes", { lignes });
  delettrer = (lignes: number[]) => appeler<number>("delettrer_lignes", { lignes });
  lettrerParMontant = (compte: string, clientId: number | null, fournisseurId: number | null) =>
    appeler<number>("lettrer_par_montant", { compte, clientId, fournisseurId });

  // Validation (étape 10D).
  apercuValidation = (jusquAu: string) => appeler<ApercuValidation>("apercu_validation", { jusquAu });
  valider = (jusquAu: string, verrouiller: boolean) => appeler<BilanValidation>("valider_ecritures", { jusquAu, verrouiller });
  concordance = () => appeler<Concordance>("concordance_compta");
  exercices = () => appeler<ExerciceCompta[]>("exercices_compta");
  creerExerciceSuivant = () => appeler<ExerciceCompta[]>("creer_exercice_suivant");
  avertissementRestauration = (chemin: string) => appeler<string | null>("avertissement_restauration", { chemin });
  derniereValidation = () => appeler<string | null>("derniere_validation_compta");

  // Relevés bancaires et rapprochement (étape 10E).
  analyserReleve = (banqueId: number, chemin: string) => appeler<AnalyseReleve>("analyser_releve", { banqueId, chemin });
  importerReleve = (banqueId: number, chemin: string, correspondance: CorrespondanceCsv | null) =>
    appeler<BilanImport>("importer_releve", { banqueId, chemin, correspondance });
  releves = (banqueId: number) => appeler<ReleveResume[]>("releves_banque", { banqueId });
  supprimerReleve = (id: number) => appeler<void>("supprimer_releve", { id });
  rapprochement = (banqueId: number, avecPointages: boolean) => appeler<TableauRapprochement>("tableau_rapprochement", { banqueId, avecPointages });
  pointer = (banqueId: number, releve: number[], ecritures: number[]) => appeler<number>("pointer_rapprochement", { banqueId, releve, ecritures });
  depointer = (pointageId: number) => appeler<void>("depointer_rapprochement", { pointageId });
  pointerAutomatiquement = (banqueId: number) => appeler<number>("pointer_automatiquement", { banqueId });
  pointerAnterieures = (banqueId: number) => appeler<{ pointees: number; avertissement: string | null }>("pointer_anterieures", { banqueId });
  pointerOperation = (ligneId: number) => appeler<boolean>("pointer_operation", { ligneId });
  suggestionReleve = (ligneId: number) => appeler<SuggestionReleve>("suggestion_releve", { ligneId });
  creerEcritureReleve = (saisie: SaisieDepuisReleve) => appeler<number>("creer_ecriture_releve", { saisie });
  creerEcrituresConnues = (banqueId: number) => appeler<{ creees: number; erreurs: string[] }>("creer_ecritures_connues", { banqueId });
  etatRapprochement = (banqueId: number, au: string | null) => appeler<EtatRapprochement>("etat_rapprochement", { banqueId, au });
  apercuEtatRapprochement = (banqueId: number, au: string | null) => appeler<Apercu>("apercu_etat_rapprochement", { banqueId, au });

  // Exports et imports (étape 10F).
  apercuExport = (demande: DemandeExportCompta) => appeler<ApercuExport>("apercu_export_compta", { demande });
  exporter = (demande: DemandeExportCompta, chemin: string) => appeler<BilanExport>("exporter_compta", { demande, chemin });
  analyserImport = (chemin: string) => appeler<AnalyseImport>("analyser_import_compta", { chemin });
  importer = (chemin: string, mode: ModeImport, journaux: Record<string, string>) =>
    appeler<BilanImportCompta>("importer_compta", { chemin, mode, journaux });
  echanges = () => appeler<EchangeComptable[]>("echanges_comptables");
  annulerImport = (id: number) => appeler<number>("annuler_import_compta", { id });
}
