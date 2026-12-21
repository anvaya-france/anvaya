import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";

import { NOM_APPLICATION } from "../../core/application";
import { MESSAGE_HORS_TAURI, baseDisponible, versErreurApp } from "../../core/commande";
import { ComptaService } from "../../core/compta/compta.service";
import { choisirDossier, choisirFichierAEnregistrer, choisirFichierAOuvrir, nomFichier } from "../../core/dialogues";
import { afficherDansLeDossier } from "../../core/externe";
import { PreferencesService } from "../../core/preferences.service";
import {
  AnalyseRestauration,
  EtatDestination,
  EtatGoogleDrive,
  InfoSauvegarde,
  InfosBase,
  SauvegardeDistante,
  SauvegardeDrive,
  SauvegardeService,
  tailleLisible,
} from "../../core/sauvegarde.service";
import { DialogueDestinationComponent } from "../../shared/sauvegarde/dialogue-destination";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { SectionFormulaireComponent } from "../../shared/ui/mise-en-page";
import { NotificationService } from "../../shared/ui/notifications";
import { localeCourante } from "../../core/i18n/langue";
import { DateAppPipe, formaterDate } from "../../core/i18n/dates";
import { selonNombre } from "../../core/i18n/pluriel";

const FILTRE_SAUVEGARDE = { name: $localize`Sauvegarde ${NOM_APPLICATION}:application:`, extensions: ["sqlite"] };
const CLE_RESTAURATION = "anvaya.restauration";

/** Paramètres › Sauvegarde : sauvegardes manuelles, automatiques, Google Drive et restauration. */
const LIBELLES_ORIGINE: Record<string, string> = {
  automatique: $localize`:accord avec « sauvegarde »|Origine d'une sauvegarde:Automatique`,
  avant_restauration: $localize`:Origine d'une sauvegarde:Avant restauration`,
  avant_mise_a_jour: $localize`:Origine d'une sauvegarde:Avant mise à jour`,
  avant_import: $localize`:Origine d'une sauvegarde:Avant import`,
  avant_validation: $localize`:Origine d'une sauvegarde:Avant validation comptable`,
  avant_prix: $localize`:Origine d'une sauvegarde:Avant opération sur les prix`,
};

@Component({
  selector: "app-sauvegarde",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DateAppPipe,
    FormsModule,
    IconComponent,
    PageHeaderComponent,
    SectionFormulaireComponent,
    ListeComponent,
    CelluleDirective,
    ActionsLigneDirective,
    ListeVideDirective,
    DialogueDestinationComponent,
  ],
  templateUrl: "./sauvegarde.component.html",
})
export class SauvegardeComponent {
  protected readonly libellesOrigine = LIBELLES_ORIGINE;
  private readonly service = inject(SauvegardeService);
  private readonly preferences = inject(PreferencesService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);
  private readonly comptabilite = inject(ComptaService);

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

  // --- Chiffrement Google Drive (Zéro-Connaissance age) ---
  protected readonly phraseChiffrementSaisie = signal("");
  protected readonly afficherPhraseChiffrement = signal(false);
  protected readonly confirmationCleSauvee = signal(false);
  protected readonly restaurationChiffree = signal<SauvegardeDrive | null>(null);
  protected readonly phraseRestaurationSaisie = signal("");
  protected readonly erreurRestaurationChiffree = signal<string | null>(null);

  // --- Destinations hors site (FTPS, SFTP) ---
  protected readonly destinations = signal<EtatDestination[]>([]);
  protected readonly dialogueDestination = signal<{ existante: EtatDestination | null } | null>(null);
  protected readonly distantes = signal<{ id: string; liste: SauvegardeDistante[] } | null>(null);
  protected readonly destinationOccupee = signal(false);

  protected readonly cle = (s: InfoSauvegarde) => s.chemin;
  protected readonly colonnes: ColonneListe<InfoSauvegarde>[] = [
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (s) => s.date },
    {
      id: "origine",
      libelle: $localize`:Colonne:Origine`,
      type: "statut",
      valeur: (s) => s.origine,
      texte: (s) => LIBELLES_ORIGINE[s.origine],
    },
    { id: "taille", libelle: $localize`:Colonne:Taille (Ko)`, type: "nombre", valeur: (s) => Math.max(1, Math.round(s.taille / 1024)) },
    { id: "nom", libelle: $localize`:Colonne:Fichier`, valeur: (s) => s.nom, visible: false },
  ];

  constructor() {
    void this.charger();
    const securite = sessionStorage.getItem(CLE_RESTAURATION);
    if (securite) {
      sessionStorage.removeItem(CLE_RESTAURATION);
      this.notifications.succes($localize`Sauvegarde restaurée. Copie de sécurité de l'ancienne base : ${nomFichier(securite)}:fichier:`);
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
      void this.chargerDestinations();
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
        titre: $localize`Enregistrer une sauvegarde`,
        nomParDefaut: nom,
        filtres: [FILTRE_SAUVEGARDE],
      });
      if (!chemin) return;
      await this.service.sauvegarder(chemin);
      this.notifications.succes($localize`Sauvegarde enregistrée : ${nomFichier(chemin)}:fichier:`, {
        libelle: $localize`Afficher`,
        executer: () => void afficherDansLeDossier(chemin),
      });
    });
  }

  protected sauvegarderMaintenant(): Promise<void> {
    return this.executer(async () => {
      const chemin = await this.service.sauvegarderMaintenant();
      this.notifications.succes($localize`Sauvegarde automatique créée : ${nomFichier(chemin)}:fichier:`);
      // Vers les serveurs FTPS ou SFTP, en arrière-plan (la copie attend s'ils ne répondent pas).
      void this.service
        .envoyerDestinationsEnAttente()
        .then(() => this.chargerDestinations())
        .catch((e) => console.error(e));
    });
  }

  // --- Destinations hors site ---

  protected async chargerDestinations(): Promise<void> {
    try {
      this.destinations.set(await this.service.listerDestinations());
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected ouvrirDestination(existante: EtatDestination | null): void {
    this.dialogueDestination.set({ existante });
  }

  protected async supprimerDestination(d: EtatDestination): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Titre de la confirmation:Retirer « ${d.nom}:nom: » ?`,
      message: $localize`:Avant de retirer une destination hors site:Plus rien ne partira vers ce serveur ; son mot de passe est retiré du coffre Windows. Les fichiers déjà envoyés y restent.`,
      libelleConfirmer: $localize`:Bouton qui retire une destination:Retirer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimerDestination(d.id);
      if (this.distantes()?.id === d.id) this.distantes.set(null);
      await this.chargerDestinations();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async envoyerDestination(d: EtatDestination): Promise<void> {
    this.destinationOccupee.set(true);
    try {
      const b = await this.service.envoyerDestination(d.id);
      if (b.erreurs.length) this.notifications.erreur(b.erreurs.join(" "));
      else this.notifications.succes($localize`:Envoi vers une destination hors site réussi:Envoyé vers « ${d.nom}:nom: ».`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.destinationOccupee.set(false);
      await this.chargerDestinations();
    }
  }

  protected async listerDistantes(d: EtatDestination): Promise<void> {
    if (this.distantes()?.id === d.id) {
      this.distantes.set(null);
      return;
    }
    this.destinationOccupee.set(true);
    try {
      this.distantes.set({ id: d.id, liste: await this.service.listerDistantes(d.id) });
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.destinationOccupee.set(false);
    }
  }

  /**
   * Restaure une sauvegarde d'un serveur : comme pour Google Drive, la phrase secrète est demandée
   * si le coffre de ce poste ne l'a pas, et un motif si des ventes ou des règlements seraient écartés.
   */
  protected async restaurerDepuisDestination(d: EtatDestination, nom: string): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Titre de la confirmation:Restaurer cette sauvegarde ?`,
      message: $localize`:Avant de restaurer une sauvegarde d'un serveur:Toutes les données actuelles seront remplacées par la sauvegarde « ${nom}:fichier: », téléchargée depuis « ${d.nom}:destination: ». Une copie de sécurité locale de la base actuelle est faite juste avant.`,
      libelleConfirmer: $localize`Restaurer`,
      danger: true,
    });
    if (!ok) return;
    let phrase: string | null = null;
    let motif: string | null = null;
    this.destinationOccupee.set(true);
    try {
      for (;;) {
        try {
          const securite = await this.service.restaurerDepuisDestination(d.id, nom, phrase, motif);
          sessionStorage.setItem(CLE_RESTAURATION, securite);
          location.reload();
          return;
        } catch (e) {
          const err = versErreurApp(e);
          if (err.champ === "chiffrement" && phrase === null) {
            phrase = await this.confirmation.demanderMotif({
              titre: $localize`:Titre de la demande de phrase secrète:Sauvegarde chiffrée`,
              message: err.message,
              libelleConfirmer: $localize`:Bouton qui déchiffre et restaure:Déchiffrer et restaurer`,
              motif: { libelle: $localize`:Champ, phrase secrète d'une sauvegarde:Phrase secrète ou clé de récupération` },
            });
            if (phrase === null) return;
          } else if (err.champ === "motif" && motif === null) {
            motif = await this.confirmation.demanderMotif({
              titre: $localize`:Titre de la confirmation:Restaurer cette sauvegarde ?`,
              message: err.message,
              libelleConfirmer: $localize`Restaurer`,
              danger: true,
              motif: { libelle: $localize`:Champ, motif d'une restauration qui écarte des ventes:Motif de la restauration`, placeholder: $localize`:Exemple de motif de restauration:ex. Base abîmée après une panne` },
            });
            if (motif === null) return;
          } else {
            this.notifications.erreur(err.message);
            return;
          }
        }
      }
    } finally {
      this.destinationOccupee.set(false);
    }
  }

  protected async restaurerFichier(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({ titre: $localize`Restaurer une sauvegarde`, filtres: [FILTRE_SAUVEGARDE] });
    if (chemin) await this.restaurer(chemin);
  }

  /** Écritures validées depuis cette sauvegarde (étape 10D) : elles seraient perdues. */
  private async avertissementCompta(chemin: string | null, date: string | null): Promise<string> {
    try {
      if (chemin) {
        const a = await this.comptabilite.avertissementRestauration(chemin);
        return a ? ` ${a}` : "";
      }
      const derniere = await this.comptabilite.derniereValidation();
      if (!derniere || (date && date >= derniere)) return "";
      const le = formaterDate(derniere.slice(0, 10), "courte");
      return ` ${$localize`Cette sauvegarde date d'avant la dernière validation comptable (le ${le}:date:) : les écritures validées depuis seront perdues.`}`;
    } catch {
      return "";
    }
  }

  /**
   * Confirmation d'une restauration (conformité anti-fraude) : si des ventes ou des règlements
   * seraient écartés, ils sont cités et un motif est demandé. `null` : on renonce ; sinon le motif
   * (vide s'il n'en faut pas).
   */
  private async confirmerRestauration(titre: string, message: string, ecartees: string[] | null): Promise<string | null> {
    if (!ecartees?.length) {
      const ok = await this.confirmation.confirmer({ titre, message, libelleConfirmer: $localize`Restaurer`, danger: true });
      return ok ? "" : null;
    }
    const liste = ecartees.slice(0, 10).join(", ") + (ecartees.length > 10 ? " …" : "");
    const n = ecartees.length;
    const ecart = selonNombre(n, {
      one: $localize`:Avant une restauration qui écarte une pièce:${n}:nombre: vente ou règlement enregistré depuis sera écarté (${liste}:liste:) : il reste consultable dans Aide › Conformité, son numéro n'est pas réattribué, et la restauration est scellée.`,
      other: $localize`:Avant une restauration qui écarte des pièces:${n}:nombre: ventes ou règlements enregistrés depuis seront écartés (${liste}:liste:) : ils restent consultables dans Aide › Conformité, leurs numéros ne sont pas réattribués, et la restauration est scellée.`,
    });
    return this.confirmation.demanderMotif({
      titre,
      message: `${message} ${ecart}`,
      libelleConfirmer: $localize`Restaurer`,
      danger: true,
      motif: { libelle: $localize`:Champ, motif d'une restauration qui écarte des ventes:Motif de la restauration`, placeholder: $localize`:Exemple de motif de restauration:ex. Base abîmée après une panne` },
    });
  }

  protected async restaurer(chemin: string): Promise<void> {
    let analyse: AnalyseRestauration;
    try {
      analyse = await this.service.analyserRestauration(chemin);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
      return;
    }
    if (!analyse.memeSociete) {
      this.notifications.erreur(
        $localize`Cette sauvegarde est celle d'une autre société (SIREN ${analyse.sirenSauvegarde ?? ""}:siren:) : ajoutez-la plutôt comme une nouvelle société (Paramètres › Sociétés).`,
      );
      return;
    }
    const compta = await this.avertissementCompta(chemin, null);
    const motif = await this.confirmerRestauration(
      $localize`Restaurer cette sauvegarde ?`,
      $localize`Toutes les données actuelles seront remplacées par celles de « ${nomFichier(chemin)}:fichier: ». Une copie de sécurité de la base actuelle est faite juste avant.` + compta,
      analyse.ecartees.map((p) => p.numero),
    );
    if (motif === null) return;
    await this.executer(async () => {
      const securite = await this.service.restaurer(chemin, motif || null);
      // Toutes les données ont changé : l'application est rechargée.
      sessionStorage.setItem(CLE_RESTAURATION, securite);
      location.reload();
    });
  }

  protected changerDossier(): Promise<void> {
    return this.executer(async () => {
      const dossier = await choisirDossier($localize`Dossier des sauvegardes automatiques`);
      if (dossier) await this.preferences.ecrire("sauvegarde.dossier", dossier);
    });
  }

  protected dossierParDefaut(): Promise<void> {
    return this.executer(() => this.preferences.ecrire("sauvegarde.dossier", null));
  }

  protected changerConserver(valeur: string): Promise<void> {
    const n = Math.round(Number(valeur));
    if (!Number.isFinite(n) || n < 1 || n > 100) {
      this.notifications.erreur($localize`Indiquez un nombre de sauvegardes entre 1 et 100.`);
      return Promise.resolve();
    }
    return this.executer(() => this.preferences.ecrire("sauvegarde.conserver", n));
  }

  // --- Actions Google Drive ---

  protected enregistrerConfigDrive(): Promise<void> {
    const clientId = this.clientIdSaisie().trim();
    const clientSecret = this.clientSecretSaisie().trim();
    if (!clientId) {
      this.notifications.erreur($localize`Saisissez votre Client ID Google Cloud (type Application de bureau).`);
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
      this.notifications.succes($localize`Identifiants Google Cloud enregistrés dans le coffre Windows.`);
    });
  }

  protected async effacerConfigDrive(): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Effacer la configuration Google Drive ?`,
      message: $localize`Les identifiants OAuth et les jetons enregistrés dans le coffre Windows seront supprimés. Vos fichiers déjà présents sur Google Drive ne sont pas touchés.`,
      libelleConfirmer: $localize`Effacer`,
      danger: true,
    });
    if (!ok) return;
    await this.executerDrive(async () => {
      const etat = await this.service.enregistrerConfigGoogleDrive({ effacerConfig: true });
      this.gdrive.set(etat);
      this.sauvegardesDrive.set([]);
      this.notifications.succes($localize`Configuration Google Drive effacée.`);
    });
  }

  protected connecterDrive(): Promise<void> {
    return this.executerDrive(async () => {
      const etat = await this.service.connecterGoogleDrive();
      this.gdrive.set(etat);
      const qui = etat.compteEmail || etat.compteNom;
      this.notifications.succes(
        qui ? $localize`Connecté à Google Drive (${qui}:compte:).` : $localize`Connecté à Google Drive (votre compte).`,
      );
    });
  }

  protected async deconnecterDrive(): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Déconnecter Google Drive ?`,
      message: $localize`Les jetons d'accès seront retirés du coffre Windows. Vos sauvegardes déjà envoyées restent intactes sur Google Drive.`,
      libelleConfirmer: $localize`Déconnecter`,
    });
    if (!ok) return;
    await this.executerDrive(async () => {
      const etat = await this.service.deconnecterGoogleDrive();
      this.gdrive.set(etat);
      this.sauvegardesDrive.set([]);
      this.notifications.succes($localize`Compte Google Drive déconnecté.`);
    });
  }

  protected sauvegarderSurDrive(): Promise<void> {
    return this.executerDrive(async () => {
      const creee = await this.service.sauvegarderSurGoogleDrive();
      this.notifications.succes($localize`Sauvegarde envoyée sur Google Drive : ${creee.nom}:fichier:`);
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
      this.notifications.erreur($localize`Indiquez un nombre de sauvegardes Google Drive entre 1 et 50.`);
      return Promise.resolve();
    }
    return this.executerDrive(async () => {
      const etat = await this.service.enregistrerConfigGoogleDrive({ conserver: n });
      this.gdrive.set(etat);
    });
  }

  protected async restaurerDrive(s: SauvegardeDrive): Promise<void> {
    this.erreurRestaurationChiffree.set(null);
    // Si la sauvegarde est chiffrée et qu'aucune clé n'est présente dans le coffre Windows (ex. nouveau PC),
    // demander directement la phrase secrète à l'utilisateur.
    if (s.chiffree && !this.gdrive()?.cleChiffrementEnregistree) {
      this.restaurationChiffree.set(s);
      this.phraseRestaurationSaisie.set("");
      return;
    }

    const compta = await this.avertissementCompta(null, s.date);
    const ok = await this.confirmation.confirmer({
      titre: $localize`Restaurer cette sauvegarde Google Drive ?`,
      message:
        $localize`Toutes les données actuelles seront remplacées par « ${s.nom}:fichier: » téléchargée depuis Google Drive. Une copie de sécurité locale de la base actuelle est créée juste avant.` +
        compta,
      libelleConfirmer: $localize`Restaurer`,
      danger: true,
    });
    if (!ok) return;

    this.gdriveOccupe.set(true);
    try {
      const securite = await this.restaurerDriveAvecMotif(s);
      if (securite === null) return;
      sessionStorage.setItem(CLE_RESTAURATION, securite);
      location.reload();
    } catch (e) {
      const err = versErreurApp(e);
      if (s.chiffree && err.champ === "chiffrement") {
        // La clé du coffre ne correspond pas à cette archive (ancienne clé) : proposer une saisie manuelle.
        this.restaurationChiffree.set(s);
        this.phraseRestaurationSaisie.set("");
        this.erreurRestaurationChiffree.set(
          $localize`La clé actuelle du coffre Windows ne correspond pas à cette sauvegarde. Saisissez la phrase secrète utilisée lors de sa création.`,
        );
      } else {
        this.notifications.erreur(err.message);
      }
    } finally {
      this.gdriveOccupe.set(false);
    }
  }

  protected async confirmerRestaurationChiffree(): Promise<void> {
    const s = this.restaurationChiffree();
    const phrase = this.phraseRestaurationSaisie().trim();
    if (!s) return;
    if (!phrase) {
      this.erreurRestaurationChiffree.set($localize`Saisissez votre phrase secrète ou clé de récupération.`);
      return;
    }
    const ok = await this.confirmation.confirmer({
      titre: $localize`Déchiffrer et restaurer cette sauvegarde ?`,
      message: $localize`Toutes les données actuelles seront remplacées par « ${s.nom}:fichier: ». Une copie de sécurité locale de la base actuelle est créée juste avant.`,
      libelleConfirmer: $localize`Déchiffrer et restaurer`,
      danger: true,
    });
    if (!ok) return;

    this.erreurRestaurationChiffree.set(null);
    this.gdriveOccupe.set(true);
    try {
      const securite = await this.restaurerDriveAvecMotif(s, phrase);
      if (securite === null) return;
      this.restaurationChiffree.set(null);
      this.phraseRestaurationSaisie.set("");
      sessionStorage.setItem(CLE_RESTAURATION, securite);
      location.reload();
    } catch (e) {
      const err = versErreurApp(e);
      if (err.champ === "chiffrement") {
        this.erreurRestaurationChiffree.set(err.message);
      } else {
        this.notifications.erreur(err.message);
      }
    } finally {
      this.gdriveOccupe.set(false);
    }
  }

  /**
   * Restaure une sauvegarde Google Drive. Elle n'est analysée qu'une fois téléchargée : si elle
   * écarterait des ventes ou des règlements, anvaya le dit (erreur sur `motif`) ; le motif est
   * alors demandé et la restauration relancée. `null` : on renonce.
   */
  private async restaurerDriveAvecMotif(s: SauvegardeDrive, phrase?: string): Promise<string | null> {
    try {
      return await this.service.restaurerDepuisGoogleDrive(s.id, phrase);
    } catch (e) {
      const err = versErreurApp(e);
      if (err.champ !== "motif") throw e;
      const motif = await this.confirmation.demanderMotif({
        titre: $localize`Restaurer cette sauvegarde Google Drive ?`,
        message: err.message,
        libelleConfirmer: $localize`Restaurer`,
        danger: true,
        motif: { libelle: $localize`:Champ, motif d'une restauration qui écarte des ventes:Motif de la restauration`, placeholder: $localize`:Exemple de motif de restauration:ex. Base abîmée après une panne` },
      });
      if (motif === null) return null;
      return this.service.restaurerDepuisGoogleDrive(s.id, phrase, motif);
    }
  }

  protected annulerRestaurationChiffree(): void {
    this.restaurationChiffree.set(null);
    this.phraseRestaurationSaisie.set("");
    this.erreurRestaurationChiffree.set(null);
  }

  protected async genererCleChiffrementDrive(): Promise<void> {
    if (!baseDisponible) {
      this.notifications.erreur(MESSAGE_HORS_TAURI);
      return;
    }
    try {
      const cle = await this.service.genererCleChiffrement();
      this.phraseChiffrementSaisie.set(cle);
      this.afficherPhraseChiffrement.set(true);
      this.confirmationCleSauvee.set(false);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async copierPhraseChiffrement(): Promise<void> {
    const phrase = this.phraseChiffrementSaisie().trim();
    if (!phrase) return;
    try {
      await navigator.clipboard.writeText(phrase);
      this.notifications.succes($localize`Phrase secrète copiée dans le presse-papiers.`);
    } catch {
      this.notifications.erreur($localize`Impossible de copier automatiquement dans le presse-papiers.`);
    }
  }

  protected telechargerFicheSecours(): void {
    const phrase = this.phraseChiffrementSaisie().trim();
    if (!phrase) return;
    const date = new Date().toLocaleDateString(localeCourante());
    const contenu = [
      $localize`:Fiche de secours, titre:ANVAYA® - FICHE DE SECOURS (CHIFFREMENT GOOGLE DRIVE)`,
      $localize`:Fiche de secours:Date : ${date}:date:`,
      $localize`:Fiche de secours:Format : age (age-encryption.org/v1 · fichiers .sqlite.age)`,
      ``,
      $localize`:Fiche de secours:CLÉ / PHRASE SECRÈTE :`,
      phrase,
      ``,
      $localize`:Fiche de secours:IMPORTANT :`,
      $localize`:Fiche de secours:- Conservez cette fiche hors de cet ordinateur (gestionnaire de mots de passe, coffre ou copie papier).`,
      $localize`:Fiche de secours:- Sans cette clé, personne (ni Google, ni l'équipe anvaya) ne peut déchiffrer vos sauvegardes .sqlite.age.`,
      $localize`:Fiche de secours:- En dehors d'anvaya, vous pouvez aussi déchiffrer un fichier .sqlite.age avec l'outil libre "age" (age -d).`,
    ].join("\r\n");
    const blob = new Blob([contenu], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "anvaya-cle-recuperation-gdrive.txt";
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    this.notifications.succes($localize`Fiche de secours téléchargée : rangez-la hors de cet ordinateur.`);
  }

  protected activerOuMajChiffrementDrive(): Promise<void> {
    const phrase = this.phraseChiffrementSaisie().trim();
    const dejaCle = !!this.gdrive()?.cleChiffrementEnregistree;
    if (!phrase && !dejaCle) {
      this.notifications.erreur($localize`Saisissez une phrase secrète (12 caractères minimum) ou générez une clé de récupération.`);
      return Promise.resolve();
    }
    if (phrase && phrase.length < 12) {
      this.notifications.erreur($localize`La phrase secrète doit contenir au moins 12 caractères.`);
      return Promise.resolve();
    }
    if (phrase && !this.confirmationCleSauvee()) {
      this.notifications.erreur($localize`Confirmez d'abord avoir conservé votre phrase secrète hors de cet ordinateur.`);
      return Promise.resolve();
    }
    return this.executerDrive(async () => {
      const etat = await this.service.enregistrerConfigGoogleDrive({
        chiffrementActif: true,
        phraseChiffrement: phrase || undefined,
      });
      this.gdrive.set(etat);
      this.phraseChiffrementSaisie.set("");
      this.afficherPhraseChiffrement.set(false);
      this.confirmationCleSauvee.set(false);
      this.notifications.succes(
        $localize`Chiffrement Google Drive activé : vos prochaines sauvegardes seront chiffrées (.sqlite.age) avant l'envoi.`,
      );
    });
  }

  protected desactiverChiffrementDrive(): Promise<void> {
    return this.executerDrive(async () => {
      const etat = await this.service.enregistrerConfigGoogleDrive({ chiffrementActif: false });
      this.gdrive.set(etat);
      this.notifications.info(
        $localize`Chiffrement désactivé pour les prochains envois. La clé reste dans le coffre Windows pour restaurer vos anciennes copies chiffrées.`,
      );
    });
  }

  protected async effacerCleChiffrementDrive(): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Effacer la clé de chiffrement du coffre Windows ?`,
      message: $localize`Le chiffrement sera désactivé et la clé sera retirée de ce poste. Assurez-vous d'avoir conservé votre phrase secrète si vous souhaitez restaurer vos sauvegardes .sqlite.age déjà présentes sur Google Drive.`,
      libelleConfirmer: $localize`Effacer la clé`,
      danger: true,
    });
    if (!ok) return;
    await this.executerDrive(async () => {
      const etat = await this.service.enregistrerConfigGoogleDrive({ effacerPhraseChiffrement: true });
      this.gdrive.set(etat);
      this.notifications.succes($localize`Clé de chiffrement retirée du coffre Windows.`);
    });
  }

  protected async supprimerDrive(s: SauvegardeDrive): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer cette sauvegarde de Google Drive ?`,
      message: $localize`Le fichier « ${s.nom}:fichier: » sera définitivement supprimé de votre dossier Google Drive.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok) return;
    await this.executerDrive(async () => {
      await this.service.supprimerGoogleDrive(s.id);
      this.notifications.succes($localize`Sauvegarde supprimée de Google Drive : ${s.nom}:fichier:`);
    });
  }
}
