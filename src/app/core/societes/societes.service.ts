import { Injectable, inject, signal } from "@angular/core";
import { Router } from "@angular/router";

import { appeler, baseDisponible } from "../commande";

/** Miroir de src-tauri/src/societes/commands.rs. */
export interface InfoSociete {
  id: string;
  nom: string;
  siren: string | null;
  cheminBase: string;
  taille: number;
  /** La base n'est plus à son emplacement. */
  introuvable: boolean;
  ouverte: boolean;
  principale: boolean;
  creeeLe: string | null;
  ouverteLe: string | null;
  dossierSauvegardes: string;
  derniereSauvegarde: string | null;
  /** Logo de sa fiche entreprise (URL `data:`), s'il y en a un. */
  logo: string | null;
  /** Ajout depuis une sauvegarde : la société de la liste qui a déjà ce SIREN. */
  memeSirenQue?: string;
}

export interface SocieteActive {
  id: string;
  nom: string;
  /** Nombre de sociétés de la liste. */
  nombre: number;
  /** Base de la dernière société introuvable au démarrage : la principale a été ouverte. */
  avertissement: string | null;
}

/** Ce qui a été repris de la société ouverte (étape 14B). */
export interface BilanCopie {
  articles: number;
  cataloguesFournisseurs: number;
  fournisseurs: number;
  produitsConfigurables: number;
}

export interface SocieteCreee {
  societe: InfoSociete;
  copie: BilanCopie | null;
}

/** Message à afficher après le rechargement qui suit un changement de société. */
export const CLE_SOCIETE_OUVERTE = "anvaya.societe-ouverte";


/**
 * Plusieurs sociétés (phase 14) : une base par société, une seule ouverte à la fois. Changer de
 * société recharge l'application : chaque service repart de la nouvelle base.
 */
@Injectable({ providedIn: "root" })
export class SocietesService {
  private readonly router = inject(Router);

  /** La société ouverte (barre du haut). */
  readonly active = signal<SocieteActive | null>(null);
  /** Toutes les sociétés (menu de la barre du haut, page Sociétés). */
  readonly liste = signal<InfoSociete[]>([]);

  /** La société ouverte et la liste ; l'avertissement du démarrage n'est donné qu'une fois. */
  async charger(): Promise<SocieteActive | null> {
    if (!baseDisponible) return null;
    const [active, liste] = await Promise.all([
      appeler<SocieteActive>("societe_ouverte"),
      appeler<InfoSociete[]>("lister_societes"),
    ]);
    this.active.set({ ...active, nombre: liste.length });
    this.liste.set(liste);
    return active;
  }

  async lister(): Promise<InfoSociete[]> {
    const liste = await appeler<InfoSociete[]>("lister_societes");
    this.liste.set(liste);
    const active = this.active();
    if (active) this.active.set({ ...active, nombre: liste.length });
    return liste;
  }

  /**
   * Ouvre une autre société. L'écran en cours est d'abord quitté (une saisie non enregistrée le
   * demande) ; `false` si l'utilisateur reste. Sinon l'application se recharge.
   */
  async changer(id: string, complement = ""): Promise<boolean> {
    if (!(await this.quitterEcran())) return false;
    const active = await appeler<SocieteActive>("ouvrir_societe", { id });
    const message = $localize`:accord avec « société »|:« ${active.nom}:nom: » est ouverte.`;
    this.recharger(complement ? `${message} ${complement}` : message);
    return true;
  }

  /** Crée une société, vide ou (`catalogue`) avec le catalogue et les réglages de la société ouverte. */
  async creer(nom: string, catalogue: boolean, essai = false, horodatage = true): Promise<SocieteCreee> {
    const creee = await appeler<SocieteCreee>("creer_societe", { nom, catalogue, essai, horodatage });
    await this.lister();
    return creee;
  }

  async ajouterDepuisSauvegarde(chemin: string): Promise<InfoSociete> {
    const ajoutee = await appeler<InfoSociete>("ajouter_societe_sauvegarde", { chemin });
    await this.lister();
    return ajoutee;
  }

  /** Retire une société de la liste : renvoie l'emplacement de son dossier mis de côté. */
  async retirer(id: string): Promise<string | null> {
    const destination = await appeler<string | null>("retirer_societe", { id });
    await this.lister();
    return destination;
  }

  /** Quitte l'écran en cours pour le tableau de bord (déjà dessus : rien à quitter). */
  private async quitterEcran(): Promise<boolean> {
    if (this.router.url.split(/[?#]/)[0] === "/tableau") return true;
    return (await this.router.navigateByUrl("/tableau")) !== false;
  }

  /** Repart de zéro : la conversation de Clippy et les messages en attente appartenaient à l'autre société. */
  private recharger(message: string): void {
    sessionStorage.clear();
    sessionStorage.setItem(CLE_SOCIETE_OUVERTE, message);
    location.assign("/");
  }
}
