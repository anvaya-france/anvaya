import { Injectable, signal } from "@angular/core";

import { MESSAGE_HORS_TAURI, appeler, baseDisponible, versErreurApp } from "../commande";
import { FournisseurDetail, FournisseurResume, SaisieFournisseur } from "./fournisseur.model";

/** Accès aux fournisseurs (commandes Rust de src-tauri/src/fournisseurs). */
@Injectable({ providedIn: "root" })
export class FournisseursService {
  readonly disponible = baseDisponible;

  private readonly _fournisseurs = signal<FournisseurResume[]>([]);
  private readonly _chargement = signal(false);
  private readonly _erreur = signal<string | null>(null);
  private readonly _inclureArchives = signal(false);

  readonly fournisseurs = this._fournisseurs.asReadonly();
  readonly chargement = this._chargement.asReadonly();
  readonly erreur = this._erreur.asReadonly();
  readonly inclureArchives = this._inclureArchives.asReadonly();

  async charger(inclureArchives = this._inclureArchives()): Promise<void> {
    this._inclureArchives.set(inclureArchives);
    if (!this.disponible) {
      this._erreur.set(MESSAGE_HORS_TAURI);
      return;
    }
    this._chargement.set(true);
    try {
      this._fournisseurs.set(await appeler<FournisseurResume[]>("lister_fournisseurs", { inclureArchives }));
      this._erreur.set(null);
    } catch (e) {
      this._erreur.set(versErreurApp(e).message);
    } finally {
      this._chargement.set(false);
    }
  }

  lire = (id: number) => appeler<FournisseurDetail>("lire_fournisseur", { id });

  async creer(fournisseur: SaisieFournisseur): Promise<FournisseurResume> {
    const cree = await appeler<FournisseurResume>("creer_fournisseur", { fournisseur });
    this._fournisseurs.update((liste) => [cree, ...liste]);
    return cree;
  }

  modifier = (id: number, fournisseur: SaisieFournisseur) =>
    appeler<FournisseurDetail>("modifier_fournisseur", { id, fournisseur });

  async archiver(id: number): Promise<void> {
    await appeler<void>("archiver_fournisseur", { id });
    await this.charger();
  }

  async restaurer(id: number): Promise<void> {
    await appeler<void>("restaurer_fournisseur", { id });
    await this.charger();
  }
}
