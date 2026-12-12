import { DatePipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";

import { NOM_APPLICATION } from "../../core/application";
import { MESSAGE_HORS_TAURI, baseDisponible, versErreurApp } from "../../core/commande";
import { choisirDossier, choisirFichierAEnregistrer, choisirFichierAOuvrir, nomFichier } from "../../core/dialogues";
import { afficherDansLeDossier } from "../../core/externe";
import { PreferencesService } from "../../core/preferences.service";
import {
  EtatGoogleDrive,
  InfoSauvegarde,
  InfosBase,
  SauvegardeDrive,
  SauvegardeService,
  tailleLisible,
} from "../../core/sauvegarde.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { SectionFormulaireComponent } from "../../shared/ui/mise-en-page";
import { NotificationService } from "../../shared/ui/notifications";

const FILTRE_SAUVEGARDE = { name: `Sauvegarde ${NOM_APPLICATION}`, extensions: ["sqlite"] };
const CLE_RESTAURATION = "anvaya.restauration";

/** Fichier › Sauvegarde : sauvegardes manuelles, automatiques, Google Drive et restauration. */
const LIBELLES_ORIGINE: Record<string, string> = {
  automatique: "Automatique",
  avant_restauration: "Avant restauration",
  avant_mise_a_jour: "Avant mise à jour",
  avant_import: "Avant import",
};

@Component({
  selector: "app-sauvegarde",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DatePipe,
    FormsModule,
    IconComponent,
    PageHeaderComponent,
    SectionFormulaireComponent,
    ListeComponent,
    CelluleDirective,
    ActionsLigneDirective,
    ListeVideDirective,
  ],
  templateUrl: "./sauvegarde.component.html",
})
export class SauvegardeComponent {
  protected readonly libellesOrigine = LIBELLES_ORIGINE;
  private readonly service = inject(SauvegardeService);
  private readonly preferences = inject(PreferencesService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly horsTauri = baseDisponible ? null : MESSAGE_HORS_TAURI;
  protected readonly infos = signal<InfosBase | null>(null);
  protected readonly automatiques = signal<InfoSauvegarde[]>([]);
  protected readonly occupe = signal(false);
  protected readonly tailleLisible = tailleLisible;
  protected readonly afficherDansLeDossier = afficherDansLeDossier;

  // --- État Google Drive ---
  protected readonly gdrive = signal<EtatGoogleDrive | null>(null);
  protected readonly sauvegardesDrive = signal<SauvegardeDrive[]>([]);
  protected readonly gdriveOccupe = signal(false);
  protected readonly gdriveErreurListe = signal<string | null>(null);
  protected readonly clientIdSaisie = signal("");
  protected readonly clientSecretSaisie = signal("");

  protected readonly cle = (s: InfoSauvegarde) => s.chemin;
  protected readonly colonnes: ColonneListe<InfoSauvegarde>[] = [
    { id: "date", libelle: "Date", type: "date", valeur: (s) => s.date },
    {
      id: "origine",
      libelle: "Origine",
      type: "statut",
      valeur: (s) => s.origine,
      texte: (s) => LIBELLES_ORIGINE[s.origine],
    },
    { id: "taille", libelle: "Taille (Ko)", type: "nombre", valeur: (s) => Math.max(1, Math.round(s.taille / 1024)) },
    { id: "nom", libelle: "Fichier", valeur: (s) => s.nom, visible: false },
  ];

  constructor() {
    void this.charger();
    const securite = sessionStorage.getItem(CLE_RESTAURATION);
    if (securite) {
      sessionStorage.removeItem(CLE_RESTAURATION);
      this.notifications.succes(`Sauvegarde restaurée. Copie de sécurité de l'ancienne base : ${nomFichier(securite)}`);
    }
  }

  private async charger(): Promise<void> {
    if (!baseDisponible) return;
    try {
      const [infos, automatiques, etatDrive] = await Promise.all([
        this.service.infos(),
        this.service.listerAutomatiques(),
        this.service.etatGoogleDrive(),
      ]);
      this.infos.set(infos);
      this.automatiques.set(automatiques);
      this.gdrive.set(etatDrive);
      if (etatDrive.connecte) {
        void this.chargerListeDrive();
      } else {
        this.sauvegardesDrive.set([]);
        this.gdriveErreurListe.set(null);
      }
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  private async chargerListeDrive(): Promise<void> {
    this.gdriveErreurListe.set(null);
    try {
      this.sauvegardesDrive.set(await this.service.listerGoogleDrive());
    } catch (e) {
      this.gdriveErreurListe.set(versErreurApp(e).message);
    }
  }

  /** Exécute une action en affichant les erreurs, puis recharge les informations. */
  private async executer(action: () => Promise<void>): Promise<void> {
    if (!baseDisponible) {
      this.notifications.erreur(MESSAGE_HORS_TAURI);
      return;
    }
    this.occupe.set(true);
    try {
      await action();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.occupe.set(false);
      await this.charger();
    }
  }

  private async executerDrive(action: () => Promise<void>): Promise<void> {
    if (!baseDisponible) {
      this.notifications.erreur(MESSAGE_HORS_TAURI);
      return;
    }
    this.gdriveOccupe.set(true);
    try {
      await action();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.gdriveOccupe.set(false);
      await this.charger();
    }
  }

  protected sauvegarderSous(): Promise<void> {
    return this.executer(async () => {
      const maintenant = new Date();
      const p = (n: number) => String(n).padStart(2, "0");
      const nom = `anvaya-${maintenant.getFullYear()}-${p(maintenant.getMonth() + 1)}-${p(maintenant.getDate())}-${p(maintenant.getHours())}${p(maintenant.getMinutes())}.sqlite`;
      const chemin = await choisirFichierAEnregistrer({
        titre: "Enregistrer une sauvegarde",
        nomParDefaut: nom,
        filtres: [FILTRE_SAUVEGARDE],
      });
      if (!chemin) return;
      await this.service.sauvegarder(chemin);
      this.notifications.succes(`Sauvegarde enregistrée : ${nomFichier(chemin)}`, {
        libelle: "Afficher",
        executer: () => void afficherDansLeDossier(chemin),
      });
    });
  }

  protected sauvegarderMaintenant(): Promise<void> {
    return this.executer(async () => {
      const chemin = await this.service.sauvegarderMaintenant();
      this.notifications.succes(`Sauvegarde automatique créée : ${nomFichier(chemin)}`);
    });
  }

  protected async restaurerFichier(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({ titre: "Restaurer une sauvegarde", filtres: [FILTRE_SAUVEGARDE] });
    if (chemin) await this.restaurer(chemin);
  }

  protected async restaurer(chemin: string): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Restaurer cette sauvegarde ?",
      message: `Toutes les données actuelles seront remplacées par celles de « ${nomFichier(chemin)} ». Une copie de sécurité de la base actuelle est faite juste avant.`,
      libelleConfirmer: "Restaurer",
      danger: true,
    });
    if (!ok) return;
    await this.executer(async () => {
      const securite = await this.service.restaurer(chemin);
      // Toutes les données ont changé : l'application est rechargée.
      sessionStorage.setItem(CLE_RESTAURATION, securite);
      location.reload();
    });
  }

  protected changerDossier(): Promise<void> {
    return this.executer(async () => {
      const dossier = await choisirDossier("Dossier des sauvegardes automatiques");
      if (dossier) await this.preferences.ecrire("sauvegarde.dossier", dossier);
    });
  }

  protected dossierParDefaut(): Promise<void> {
    return this.executer(() => this.preferences.ecrire("sauvegarde.dossier", null));
  }

  protected changerConserver(valeur: string): Promise<void> {
    const n = Math.round(Number(valeur));
    if (!Number.isFinite(n) || n < 1 || n > 100) {
      this.notifications.erreur("Indiquez un nombre de sauvegardes entre 1 et 100.");
      return Promise.resolve();
    }
    return this.executer(() => this.preferences.ecrire("sauvegarde.conserver", n));
  }

  // --- Actions Google Drive ---

  protected enregistrerConfigDrive(): Promise<void> {
    const clientId = this.clientIdSaisie().trim();
    const clientSecret = this.clientSecretSaisie().trim();
    if (!clientId) {
      this.notifications.erreur("Saisissez votre Client ID Google Cloud (type Application de bureau).");
      return Promise.resolve();
    }
    return this.executerDrive(async () => {
      const etat = await this.service.enregistrerConfigGoogleDrive({
        clientId,
        clientSecret: clientSecret || undefined,
      });
      this.gdrive.set(etat);
      this.clientIdSaisie.set("");
      this.clientSecretSaisie.set("");
      this.notifications.succes("Identifiants Google Cloud enregistrés dans le coffre Windows.");
    });
  }

  protected async effacerConfigDrive(): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Effacer la configuration Google Drive ?",
      message: "Les identifiants OAuth et les jetons enregistrés dans le coffre Windows seront supprimés. Vos fichiers déjà présents sur Google Drive ne sont pas touchés.",
      libelleConfirmer: "Effacer",
      danger: true,
    });
    if (!ok) return;
    await this.executerDrive(async () => {
      const etat = await this.service.enregistrerConfigGoogleDrive({ effacerConfig: true });
      this.gdrive.set(etat);
      this.sauvegardesDrive.set([]);
      this.notifications.succes("Configuration Google Drive effacée.");
    });
  }

  protected connecterDrive(): Promise<void> {
    return this.executerDrive(async () => {
      const etat = await this.service.connecterGoogleDrive();
      this.gdrive.set(etat);
      const qui = etat.compteEmail || etat.compteNom || "votre compte";
      this.notifications.succes(`Connecté à Google Drive (${qui}).`);
    });
  }

  protected async deconnecterDrive(): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Déconnecter Google Drive ?",
      message: "Les jetons d'accès seront retirés du coffre Windows. Vos sauvegardes déjà envoyées restent intactes sur Google Drive.",
      libelleConfirmer: "Déconnecter",
    });
    if (!ok) return;
    await this.executerDrive(async () => {
      const etat = await this.service.deconnecterGoogleDrive();
      this.gdrive.set(etat);
      this.sauvegardesDrive.set([]);
      this.notifications.succes("Compte Google Drive déconnecté.");
    });
  }

  protected sauvegarderSurDrive(): Promise<void> {
    return this.executerDrive(async () => {
      const creee = await this.service.sauvegarderSurGoogleDrive();
      this.notifications.succes(`Sauvegarde envoyée sur Google Drive : ${creee.nom}`);
    });
  }

  protected actualiserDrive(): Promise<void> {
    return this.executerDrive(async () => {
      await this.chargerListeDrive();
    });
  }

  protected basculerAutoSyncDrive(actif: boolean): Promise<void> {
    return this.executerDrive(async () => {
      const etat = await this.service.enregistrerConfigGoogleDrive({ autoSync: actif });
      this.gdrive.set(etat);
    });
  }

  protected changerConserverDrive(valeur: string): Promise<void> {
    const n = Math.round(Number(valeur));
    if (!Number.isFinite(n) || n < 1 || n > 50) {
      this.notifications.erreur("Indiquez un nombre de sauvegardes Google Drive entre 1 et 50.");
      return Promise.resolve();
    }
    return this.executerDrive(async () => {
      const etat = await this.service.enregistrerConfigGoogleDrive({ conserver: n });
      this.gdrive.set(etat);
    });
  }

  protected async restaurerDrive(s: SauvegardeDrive): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Restaurer cette sauvegarde Google Drive ?",
      message: `Toutes les données actuelles seront remplacées par « ${s.nom} » téléchargée depuis Google Drive. Une copie de sécurité locale de la base actuelle est créée juste avant.`,
      libelleConfirmer: "Restaurer",
      danger: true,
    });
    if (!ok) return;
    await this.executerDrive(async () => {
      const securite = await this.service.restaurerDepuisGoogleDrive(s.id);
      sessionStorage.setItem(CLE_RESTAURATION, securite);
      location.reload();
    });
  }

  protected async supprimerDrive(s: SauvegardeDrive): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Supprimer cette sauvegarde de Google Drive ?",
      message: `Le fichier « ${s.nom} » sera définitivement supprimé de votre dossier Google Drive.`,
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok) return;
    await this.executerDrive(async () => {
      await this.service.supprimerGoogleDrive(s.id);
      this.notifications.succes(`Sauvegarde supprimée de Google Drive : ${s.nom}`);
    });
  }
}
