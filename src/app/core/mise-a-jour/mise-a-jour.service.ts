import { Injectable, computed, inject, isDevMode, signal } from "@angular/core";
import { Router } from "@angular/router";
import { isTauri } from "@tauri-apps/api/core";

import { ConfirmationService } from "../../shared/ui/confirmation";
import { Langue, langueCourante } from "../i18n/langue";
import { PagesAffichees } from "../../shared/ui/garde-modifications";
import { NotificationService } from "../../shared/ui/notifications";

/**
 * Mises à jour d'anvaya (plugin Tauri updater) : le `latest.json` de la dernière release GitHub
 * annonce la version ; l'installeur est téléchargé, sa signature vérifiée (clé publique dans
 * tauri.conf.json), installé, puis anvaya redémarre. La base est sauvegardée au premier
 * démarrage de la nouvelle version, avant ses migrations (`avant-mise-a-jour-`).
 * Règles : docs/mises-a-jour.md.
 */
export type EtatMiseAJour = "jamais" | "recherche" | "a-jour" | "disponible" | "installation" | "erreur";

export interface NouvelleVersion {
  version: string;
  /** Notes de version dans la langue de l'interface (sinon en français), s'il y en a. */
  notes: string | null;
  date: string | null;
}

/** Ce qu'il faut du plugin : `check()` et l'objet `Update` (remplaçable dans les tests). */
interface MiseAJourPlugin {
  version: string;
  body?: string;
  date?: string;
  /** Le `latest.json` tel que publié (dont `notes_langues`). */
  rawJson?: Record<string, unknown>;
  downloadAndInstall(
    surEvenement: (e: { event: "Started"; data: { contentLength?: number } } | { event: "Progress"; data: { chunkLength: number } } | { event: "Finished" }) => void,
  ): Promise<void>;
}

/** Délai avant la recherche automatique : le démarrage n'attend jamais le réseau. */
const DELAI_DEMARRAGE = 5_000;

/**
 * Notes de version à afficher dans `langue`. Le `latest.json` (scripts/construire-version.mjs)
 * garde le français dans `notes` (lu par le plugin, et par les versions d'anvaya antérieures aux
 * traductions) et les autres langues dans `notes_langues` : `{ "en-GB": "…", "es-ES": "…" }`.
 * Une langue absente se replie sur le français.
 */
export function notesDansLangue(francais: string | null | undefined, manifeste: Record<string, unknown> | null | undefined, langue: Langue): string | null {
  const autres = manifeste?.["notes_langues"];
  const traduites = autres && typeof autres === "object" ? (autres as Record<string, unknown>)[langue] : undefined;
  if (langue !== "fr" && typeof traduites === "string" && traduites.trim()) return traduites.trim();
  return francais?.trim() || null;
}

/** Message lisible d'une erreur du plugin (réseau, release sans latest.json, signature…). */
export function messageErreurMiseAJour(e: unknown): string {
  const brut = String((e as { message?: string })?.message ?? e ?? "");
  if (/signature/i.test(brut)) return $localize`La mise à jour téléchargée n'a pas une signature valide : elle n'a pas été installée.`;
  if (/404|not found|valid release JSON/i.test(brut)) return $localize`Aucune mise à jour n'est publiée pour l'instant.`;
  if (/dns|connect|network|timed? ?out|request|offline|resolve/i.test(brut))
    return $localize`Impossible de joindre le serveur des mises à jour : vérifiez la connexion à Internet.`;
  return brut ? $localize`La recherche de mise à jour a échoué : ${brut}:erreur:` : $localize`La recherche de mise à jour a échoué.`;
}

@Injectable({ providedIn: "root" })
export class MiseAJourService {
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly pages = inject(PagesAffichees);
  private readonly router = inject(Router);

  /**
   * Seulement dans l'application installée : en développement (`tauri dev`, tests de bout en
   * bout), installer remplacerait l'anvaya installé par une version publiée.
   */
  readonly active = isTauri() && !isDevMode();

  readonly etat = signal<EtatMiseAJour>("jamais");
  readonly nouvelle = signal<NouvelleVersion | null>(null);
  readonly erreur = signal<string | null>(null);
  readonly derniereVerification = signal<Date | null>(null);
  /** Téléchargement : 0 à 1, ou `null` si la taille est inconnue. */
  readonly progression = signal<number | null>(null);
  readonly occupe = computed(() => this.etat() === "recherche" || this.etat() === "installation");

  private mise: MiseAJourPlugin | null = null;
  private demarree = false;

  /** Au démarrage (une fois par session) : recherche discrète, puis un avis si une version existe. */
  demarrer(): void {
    if (!this.active || this.demarree) return;
    this.demarree = true;
    setTimeout(async () => {
      if (!(await this.rechercher(true))) return;
      const v = this.nouvelle()!.version;
      this.notifications.info($localize`anvaya ${v}:version: est disponible.`, {
        libelle: $localize`Voir`,
        executer: () => void this.router.navigate(["/a-propos"], { fragment: "mises-a-jour" }),
      });
    }, DELAI_DEMARRAGE);
  }

  /**
   * Interroge le serveur. `silencieux` : une erreur n'est que notée (démarrage sans réseau,
   * aucune release publiée), jamais affichée en notification.
   * @returns vrai si une nouvelle version est disponible.
   */
  async rechercher(silencieux = false): Promise<boolean> {
    if (!this.active || this.occupe()) return this.etat() === "disponible";
    this.etat.set("recherche");
    this.erreur.set(null);
    try {
      const { check } = await import("@tauri-apps/plugin-updater");
      const mise = (await check()) as MiseAJourPlugin | null;
      this.mise = mise;
      this.derniereVerification.set(new Date());
      this.nouvelle.set(mise ? { version: mise.version, notes: notesDansLangue(mise.body, mise.rawJson, langueCourante()), date: mise.date ?? null } : null);
      this.etat.set(mise ? "disponible" : "a-jour");
      return !!mise;
    } catch (e) {
      this.etat.set("erreur");
      this.erreur.set(messageErreurMiseAJour(e));
      if (!silencieux) this.notifications.erreur(this.erreur()!);
      return false;
    }
  }

  /** Télécharge, vérifie et installe, puis redémarre anvaya (après confirmation). */
  async installer(): Promise<void> {
    const mise = this.mise;
    const v = this.nouvelle();
    if (!mise || !v || this.occupe()) return;
    const ok = await this.confirmation.confirmer({
      titre: $localize`Installer anvaya ${v.version}:version: ?`,
      message: this.pages.modifiees()
        ? $localize`Une saisie de cette page n'est pas enregistrée : elle sera perdue. anvaya va se fermer pendant l'installation puis redémarrer. Vos données sont sauvegardées automatiquement avant la mise à jour de la base.`
        : $localize`anvaya va se fermer pendant l'installation puis redémarrer. Vos données sont sauvegardées automatiquement avant la mise à jour de la base.`,
      libelleConfirmer: $localize`Installer et redémarrer`,
      danger: this.pages.modifiees(),
    });
    if (!ok) return;
    this.etat.set("installation");
    this.progression.set(0);
    let total = 0;
    let recu = 0;
    try {
      await mise.downloadAndInstall((e) => {
        if (e.event === "Started") {
          total = e.data.contentLength ?? 0;
          this.progression.set(total ? 0 : null);
        } else if (e.event === "Progress") {
          recu += e.data.chunkLength;
          if (total) this.progression.set(Math.min(1, recu / total));
        } else {
          this.progression.set(1);
        }
      });
      // Sous Windows, l'installeur ferme anvaya et le relance lui-même ; ailleurs, on redémarre.
      const { relaunch } = await import("@tauri-apps/plugin-process");
      await relaunch();
    } catch (e) {
      this.etat.set("erreur");
      this.erreur.set(messageErreurMiseAJour(e));
      this.notifications.erreur(this.erreur()!);
    }
  }
}
