import { Injectable, inject } from "@angular/core";

import { ColonneListe } from "../shared/liste/liste.types";
import { dateLocale, typeDe, valeurExport } from "../shared/liste/liste.logique";
import { NotificationService } from "../shared/ui/notifications";
import { MESSAGE_HORS_TAURI, appeler, baseDisponible, versErreurApp } from "./commande";
import { choisirFichierAEnregistrer, nomFichier } from "./dialogues";
import { afficherDansLeDossier } from "./externe";

export type FormatExport = "csv" | "xlsx";

const FILTRES = {
  csv: { name: $localize`:Type de fichier dans la fenêtre d'enregistrement:CSV pour Excel`, extensions: ["csv"] },
  xlsx: { name: $localize`:Type de fichier dans la fenêtre d'enregistrement:Classeur Excel`, extensions: ["xlsx"] },
};

/** Export des colonnes et lignes d'une liste vers un fichier choisi par l'utilisateur. */
@Injectable({ providedIn: "root" })
export class ExportService {
  private readonly notifications = inject(NotificationService);

  async exporter<T>(format: FormatExport, titre: string, colonnes: ColonneListe<T>[], lignes: readonly T[]): Promise<void> {
    if (!baseDisponible) {
      this.notifications.erreur(MESSAGE_HORS_TAURI);
      return;
    }
    const chemin = await choisirFichierAEnregistrer({
      titre: $localize`:Titre de la fenêtre d'enregistrement:Exporter la liste`,
      nomParDefaut: `${titre} ${dateLocale(new Date())}.${format}`,
      filtres: [FILTRES[format]],
    });
    if (!chemin) return;

    try {
      await appeler<void>("exporter_liste", {
        demande: {
          format,
          chemin,
          titre,
          colonnes: colonnes.map((c) => ({ libelle: c.libelle, type: typeDe(c), decimales: c.decimales ?? null })),
          lignes: lignes.map((l) => colonnes.map((c) => valeurExport(c, l))),
        },
      });
      this.notifications.succes($localize`Export enregistré : ${nomFichier(chemin)}:fichier:`, {
        libelle: $localize`:Bouton qui montre le fichier exporté dans son dossier:Afficher`,
        executer: () => void afficherDansLeDossier(chemin),
      });
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
