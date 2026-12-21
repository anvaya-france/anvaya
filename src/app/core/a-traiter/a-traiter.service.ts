import { Injectable, computed, inject, signal } from "@angular/core";

import { AchatsService } from "../achats/achats.service";
import { baseDisponible } from "../commande";
import { ConformiteService } from "../conformite/conformite.service";
import { MiseAJourService } from "../mise-a-jour/mise-a-jour.service";
import { ParametresService } from "../parametres/parametres.service";
import { PdpService } from "../pdp/pdp.service";
import { RelancesService } from "../relances/relances.service";
import { VentesService } from "../ventes/ventes.service";
import { SourcesATraiter, elementsATraiter } from "./a-traiter";

type Comptes = Omit<SourcesATraiter, "mentionsManquantes">;

const VIDE: Comptes = {
  relances: null,
  facturesFournisseursEnRetard: null,
  facturesRecues: null,
  aTransmettre: null,
  refusPlateforme: null,
  devisExpires: null,
  exercicesSansArchive: null,
};

/** Relu au plus toutes les 30 s en naviguant ; toujours à l'ouverture du panneau. */
const INTERVALLE = 30_000;

/** Cloche « À traiter » : compte, dans la base de la société ouverte, ce qui attend une action. */
@Injectable({ providedIn: "root" })
export class ATraiterService {
  private readonly relances = inject(RelancesService);
  private readonly achats = inject(AchatsService);
  private readonly pdp = inject(PdpService);
  private readonly ventes = inject(VentesService);
  private readonly parametres = inject(ParametresService);
  private readonly conformite = inject(ConformiteService);

  private readonly comptes = signal<Comptes>(VIDE);
  private derniere = 0;
  private enCours: Promise<void> | null = null;

  private readonly miseAJour = inject(MiseAJourService);

  readonly elements = computed(() =>
    elementsATraiter({
      ...this.comptes(),
      mentionsManquantes: (this.parametres.etat()?.mentionsManquantes ?? []).map((m) => m.libelle),
      miseAJour: this.miseAJour.nouvelle()?.version ?? null,
    }),
  );
  readonly urgents = computed(() => this.elements().filter((e) => e.urgent).length);

  /** Relit les compteurs ; sans `forcer`, pas plus d'une fois toutes les 30 s. */
  actualiser(forcer = false): Promise<void> {
    if (!baseDisponible) return Promise.resolve();
    if (this.enCours) return this.enCours;
    if (!forcer && Date.now() - this.derniere < INTERVALLE) return Promise.resolve();
    this.derniere = Date.now();
    this.enCours = this.lire().finally(() => (this.enCours = null));
    return this.enCours;
  }

  private async lire(): Promise<void> {
    // Une source illisible (module pas encore configuré, erreur) est simplement ignorée.
    const [relances, echeances, recues, suivi, tableau, archives] = await Promise.allSettled([
      this.relances.aFaire(),
      this.achats.echeancesOuvertes(),
      this.pdp.listerRecues(),
      this.pdp.listerATransmettre(),
      this.ventes.tableauDeBord(),
      this.conformite.exercicesSansArchive(),
    ]);
    const lu = <T, R>(r: PromiseSettledResult<T>, f: (v: T) => R): R | null => (r.status === "fulfilled" ? f(r.value) : null);
    this.comptes.set({
      relances: lu(relances, (p) => p.length),
      facturesFournisseursEnRetard: lu(echeances, (e) => e.filter((x) => x.enRetard).length),
      facturesRecues: lu(recues, (f) => f.filter((x) => x.etat === "a_traiter").length),
      aTransmettre: lu(suivi, (s) => s.factures.filter((f) => f.etat === "non_transmise" && f.obligatoire && !f.annulee).length),
      refusPlateforme: lu(suivi, (s) => s.factures.filter((f) => (f.etat === "refusee" || f.etat === "rejetee") && !f.annulee).length),
      devisExpires: lu(tableau, (t) => t.devisExpires),
      exercicesSansArchive: lu(archives, (a) => a.length),
    });
  }
}
