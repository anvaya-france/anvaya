import { Injectable, signal } from "@angular/core";

import { MESSAGE_HORS_TAURI, appeler, baseDisponible, versErreurApp } from "../commande";
import { ClientDetail, ClientResume, SaisieClient } from "./client.model";

export { MESSAGE_HORS_TAURI, versErreurApp } from "../commande";

/** Accès aux clients enregistrés dans la base SQLite (commandes Rust). */
@Injectable({ providedIn: "root" })
export class ClientsService {
  readonly disponible = baseDisponible;

  private readonly _clients = signal<ClientResume[]>([]);
  private readonly _chargement = signal(false);
  private readonly _erreur = signal<string | null>(null);
  private readonly _inclureArchives = signal(false);

  readonly clients = this._clients.asReadonly();
  readonly chargement = this._chargement.asReadonly();
  readonly erreur = this._erreur.asReadonly();
  /** Les clients archivés sont-ils inclus dans la liste chargée ? */
  readonly inclureArchives = this._inclureArchives.asReadonly();

  async charger(inclureArchives = this._inclureArchives()): Promise<void> {
    this._inclureArchives.set(inclureArchives);
    if (!this.disponible) {
      this._erreur.set(MESSAGE_HORS_TAURI);
      return;
    }
    this._chargement.set(true);
    try {
      this._clients.set(await appeler<ClientResume[]>("lister_clients", { inclureArchives }));
      this._erreur.set(null);
    } catch (e) {
      this._erreur.set(versErreurApp(e).message);
    } finally {
      this._chargement.set(false);
    }
  }

  /** Enregistre le client. En cas d'échec, rejette avec une `ErreurApp`. */
  async creer(client: SaisieClient): Promise<ClientResume> {
    const cree = await appeler<ClientResume>("creer_client", { client });
    this._clients.update((liste) => [cree, ...liste]);
    return cree;
  }

  lire = (id: number) => appeler<ClientDetail>("lire_client", { id });

  /** Enregistre les modifications ; la liste sera rechargée à la prochaine visite. */
  async modifier(id: number, client: SaisieClient): Promise<ClientDetail> {
    const fiche = await appeler<ClientDetail>("modifier_client", { id, client });
    this._clients.update((liste) =>
      liste.map((c) => (c.id === id ? { ...c, nomAffiche: fiche.nomAffiche, bloque: fiche.bloque, type: fiche.type } : c)),
    );
    return fiche;
  }

  async archiver(id: number): Promise<void> {
    await appeler<void>("archiver_client", { id });
    await this.charger();
  }

  async restaurer(id: number): Promise<void> {
    await appeler<void>("restaurer_client", { id });
    await this.charger();
  }
}
