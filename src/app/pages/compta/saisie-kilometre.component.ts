import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, ElementRef, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import {
  Referentiel,
  SaisieEcriture,
  genreTiers,
  pieceSuivante,
  positionErreur,
  texteMontant,
  texteTiers,
  tiersSaisi,
} from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { selonNombre } from "../../core/i18n/pluriel";
import { jourIso } from "../../core/reglements/reglements.logique";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { NotificationService } from "../../shared/ui/notifications";

/** Ligne de la grille (montants tels que tapés). */
interface LigneGrille {
  cle: number;
  jour: string;
  piece: string;
  compte: string;
  tiers: string;
  libelle: string;
  debit: string;
  credit: string;
}

/** Les lignes consécutives de même jour et même pièce : une écriture. */
interface PieceGrille {
  debut: number;
  fin: number;
  jour: string;
  piece: string;
  ecart: number;
}

const COLONNES = ["jour", "piece", "compte", "tiers", "libelle", "debit", "credit"] as const;
type Colonne = (typeof COLONNES)[number];

let sequence = 0;
const vide = (l: Partial<LigneGrille> = {}): LigneGrille => ({
  cle: ++sequence,
  jour: "",
  piece: "",
  compte: "",
  tiers: "",
  libelle: "",
  debit: "",
  credit: "",
  ...l,
});

const estVide = (l: LigneGrille) => !l.compte.trim() && !l.debit.trim() && !l.credit.trim() && !l.tiers.trim() && !l.libelle.trim();

/**
 * « Saisie au kilomètre » (étape 10C, comme OpenConcerto) : un journal et un mois, puis des lignes
 * tapées à la suite (jour, pièce, compte, tiers, libellé, débit, crédit). Les lignes consécutives
 * de même jour et même pièce forment une écriture, enregistrée équilibrée ; tout s'enregistre en
 * une fois. Entrée passe au champ suivant ; en fin de ligne, une ligne nouvelle reprend la pièce
 * et propose le montant qui l'équilibre, ou commence la pièce suivante.
 */
@Component({
  selector: "app-saisie-kilometre",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <app-page-header
      title="Saisie au kilomètre"
      i18n-title="Saisie rapide d'écritures, ligne après ligne"
      subtitle="Des écritures à la suite, au clavier, dans un journal et un mois."
      i18n-subtitle="journal comptable|Sous-titre de la saisie au kilomètre"
    >
      <a routerLink="/ecritures/nouvelle" class="btn btn-secondary" i18n="écriture comptable|Bouton vers la saisie d'une seule écriture">Écriture seule</a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-saisie="erreur">{{ message }}</div>
    }
    @if (ref(); as r) {
      <section class="card mb-4 flex flex-wrap items-end gap-4 p-4 text-sm">
        <label class="flex flex-col gap-1 text-zinc-600">
          <ng-container i18n="journal comptable|Champ">Journal</ng-container>
          <select class="input w-56" data-champ="journal" (change)="journal.set($any($event.target).value)">
            @for (j of journauxActifs(); track j.code) {
              <option [value]="j.code" [selected]="j.code === journal()">{{ j.code }} · {{ j.libelle }}</option>
            }
          </select>
        </label>
        <label class="flex flex-col gap-1 text-zinc-600">
          <ng-container i18n="Champ">Mois</ng-container>
          <input type="month" class="input w-auto" data-champ="mois" [value]="mois()" (change)="$any($event.target).value && mois.set($any($event.target).value)" />
        </label>
        <p class="pb-2 text-xs text-zinc-500" i18n="Raccourcis clavier, Entrée est la touche du clavier">Entrée : champ suivant · ↑ ↓ : ligne précédente ou suivante · une ligne vide est ignorée.</p>
      </section>

      <section class="card mb-4 overflow-x-auto">
        <table class="data-table" data-saisie="grille">
          <thead>
            <tr>
              <th scope="col" class="w-16" i18n="Colonne, jour du mois">Jour</th>
              <th scope="col" class="w-32" i18n="Colonne, pièce comptable">Pièce</th>
              <th scope="col" class="w-32" i18n="Colonne, numéro de compte">Compte</th>
              <th scope="col" class="w-44" i18n="Colonne, client ou fournisseur">Tiers</th>
              <th scope="col" i18n="Colonne">Libellé</th>
              <th scope="col" class="w-28 text-right" i18n="Colonne">Débit</th>
              <th scope="col" class="w-28 text-right" i18n="Colonne">Crédit</th>
              <th scope="col" class="w-28" i18n="Colonne">État</th>
              <th scope="col" class="w-10"><span class="sr-only" i18n="Colonne des boutons d'action">Actions</span></th>
            </tr>
          </thead>
          <tbody>
            @for (l of lignes(); track l.cle; let i = $index) {
              <tr [attr.data-ligne]="i" [class.bg-rose-50]="ligneErreur() === i" [class.border-t-2]="debutPiece(i)" [class.border-zinc-300]="debutPiece(i)" (keydown)="clavier($event, i)">
                <td class="py-1"><input class="input px-2 tabular-nums" inputmode="numeric" data-col="jour" [attr.aria-label]="textes.jour(i + 1)" [value]="l.jour" (input)="changer(i, 'jour', $any($event.target).value)" /></td>
                <td class="py-1"><input class="input px-2" data-col="piece" [attr.aria-label]="textes.piece(i + 1)" [value]="l.piece" (input)="changer(i, 'piece', $any($event.target).value)" /></td>
                <td class="py-1">
                  <input class="input px-2 font-mono" list="comptes-grille" autocomplete="off" data-col="compte" [attr.aria-label]="textes.compte(i + 1)" [title]="libelleCompte(l.compte) ?? ''" [class.text-rose-600]="l.compte && !libelleCompte(l.compte)" [value]="l.compte" (input)="changer(i, 'compte', $any($event.target).value)" />
                </td>
                <td class="py-1">
                  <input class="input px-2" autocomplete="off" data-col="tiers" [attr.aria-label]="textes.tiers(i + 1)" [attr.list]="genre(l.compte) === 'client' ? 'clients-grille' : genre(l.compte) === 'fournisseur' ? 'fournisseurs-grille' : null" [disabled]="!genre(l.compte)" [class.text-rose-600]="l.tiers && !tiers(l)" [value]="l.tiers" (input)="changer(i, 'tiers', $any($event.target).value)" />
                </td>
                <td class="py-1"><input class="input px-2" data-col="libelle" [attr.aria-label]="textes.libelle(i + 1)" [value]="l.libelle" (input)="changer(i, 'libelle', $any($event.target).value)" /></td>
                <td class="py-1"><input class="input px-2 text-right tabular-nums" inputmode="decimal" autocomplete="off" data-col="debit" [attr.aria-label]="textes.debit(i + 1)" [value]="l.debit" (input)="changer(i, 'debit', $any($event.target).value)" /></td>
                <td class="py-1"><input class="input px-2 text-right tabular-nums" inputmode="decimal" autocomplete="off" data-col="credit" [attr.aria-label]="textes.credit(i + 1)" [value]="l.credit" (input)="changer(i, 'credit', $any($event.target).value)" /></td>
                <td class="py-1 text-xs">
                  @if (finPiece(i); as p) {
                    @if (p.ecart === 0) {
                      <span class="text-emerald-700" [attr.data-piece-etat]="'equilibree'" i18n="accord avec « écriture »|Débit égal au crédit">Équilibrée</span>
                    } @else {
                      <span class="text-rose-700" [attr.data-piece-etat]="'ecart'" i18n="Écart entre débit et crédit"
                        >Écart {{ euros(abs(p.ecart)) | currency: "EUR" // i18n(ph="montant") }}</span
                      >
                    }
                  }
                </td>
                <td class="py-1">
                  <button type="button" class="btn-icon" data-action="supprimer-ligne" [attr.aria-label]="textes.supprimerLigne(i + 1)" (click)="retirer(i)">
                    <app-icon name="trash" class="size-4" />
                  </button>
                </td>
              </tr>
            }
          </tbody>
          <tfoot>
            <tr>
              <td colspan="5" class="text-sm text-zinc-600" data-saisie="resume">
                <ng-container i18n="écriture comptable|Nombre d'écritures de la grille"
                  >{pieces().length, plural, one {{{ pieces().length }} écriture} other {{{ pieces().length }} écritures}}</ng-container
                >
                @if (desequilibrees() > 0) {
                  ·
                  <span class="text-rose-700" i18n="accord avec « écriture »|Écritures dont le débit n'égale pas le crédit"
                    >{desequilibrees(), plural, one {{{ desequilibrees() }} déséquilibrée} other {{{ desequilibrees() }} déséquilibrées}}</span
                  >
                }
              </td>
              <td class="text-right font-medium tabular-nums" data-total="debit">{{ euros(totaux().debit) | currency: "EUR" }}</td>
              <td class="text-right font-medium tabular-nums" data-total="credit">{{ euros(totaux().credit) | currency: "EUR" }}</td>
              <td colspan="2"></td>
            </tr>
          </tfoot>
        </table>
      </section>

      <div class="flex flex-wrap items-center justify-end gap-2">
        <button type="button" class="btn btn-secondary mr-auto" data-action="ajouter-ligne" (click)="nouvelleLigne(lignes().length - 1)">
          <app-icon name="plus" class="size-4" />
          <ng-container i18n>Ajouter une ligne</ng-container>
        </button>
        <a routerLink="/ecritures" class="btn btn-secondary" i18n="bouton annuler|Quitte la saisie sans enregistrer">Annuler</a>
        <button type="button" class="btn btn-primary" data-action="enregistrer-saisie" [disabled]="envoi() || !pieces().length || desequilibrees() > 0" (click)="enregistrer()">
          <ng-container i18n="écriture comptable|Bouton de la saisie au kilomètre"
            >{pieces().length, plural, one {Enregistrer l'écriture} other {Enregistrer les {{ pieces().length }} écritures}}</ng-container
          >
        </button>
      </div>

      <datalist id="comptes-grille">
        @for (c of comptesActifs(); track c.numero) {
          <option [value]="c.numero">{{ c.numero }} · {{ c.libelle }}</option>
        }
      </datalist>
      <datalist id="clients-grille">
        @for (t of clients(); track t.id) {
          <option [value]="texte(t)"></option>
        }
      </datalist>
      <datalist id="fournisseurs-grille">
        @for (t of fournisseurs(); track t.id) {
          <option [value]="texte(t)"></option>
        }
      </datalist>
    }
  `,
})
export class SaisieKilometreComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ComptaService);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);
  private readonly hote = inject<ElementRef<HTMLElement>>(ElementRef);

  protected readonly ref = signal<Referentiel | null>(null);
  protected readonly journal = signal("OD");
  protected readonly mois = signal(jourIso().slice(0, 7));
  protected readonly lignes = signal<LigneGrille[]>([vide({ jour: String(new Date().getDate()) })]);
  protected readonly erreur = signal<string | null>(null);
  protected readonly ligneErreur = signal<number | null>(null);
  protected readonly envoi = signal(false);

  protected readonly textes = {
    jour: (n: number) => $localize`:Libellé accessible d'un champ de la ligne:Jour, ligne ${n}:ligne:`,
    piece: (n: number) => $localize`:Libellé accessible d'un champ de la ligne:Pièce, ligne ${n}:ligne:`,
    compte: (n: number) => $localize`:Libellé accessible d'un champ de la ligne:Compte, ligne ${n}:ligne:`,
    tiers: (n: number) => $localize`:Libellé accessible, le client ou le fournisseur de la ligne:Tiers, ligne ${n}:ligne:`,
    libelle: (n: number) => $localize`:Libellé accessible d'un champ de la ligne:Libellé, ligne ${n}:ligne:`,
    debit: (n: number) => $localize`:Libellé accessible d'un champ de la ligne:Débit, ligne ${n}:ligne:`,
    credit: (n: number) => $localize`:Libellé accessible d'un champ de la ligne:Crédit, ligne ${n}:ligne:`,
    supprimerLigne: (n: number) => $localize`:Libellé accessible du bouton:Supprimer la ligne ${n}:ligne:`,
  };
  protected readonly euros = euros;
  protected readonly abs = Math.abs;
  protected readonly texte = texteTiers;
  protected readonly genre = (compte: string) => genreTiers(compte.trim());

  protected readonly journauxActifs = computed(() => this.ref()?.journaux.filter((j) => j.actif) ?? []);
  protected readonly comptesActifs = computed(() => this.ref()?.comptes.filter((c) => c.actif) ?? []);
  private readonly comptes = computed(() => new Map(this.comptesActifs().map((c) => [c.numero, c])));
  protected readonly clients = computed(() => this.ref()?.tiers.filter((t) => t.genre === "client" && !t.archive) ?? []);
  protected readonly fournisseurs = computed(() => this.ref()?.tiers.filter((t) => t.genre === "fournisseur" && !t.archive) ?? []);

  /** Les écritures de la grille (lignes vides exclues). */
  protected readonly pieces = computed<PieceGrille[]>(() => {
    const liste: PieceGrille[] = [];
    this.lignes().forEach((l, i) => {
      if (estVide(l)) return;
      const montant = this.montant(l.debit) - this.montant(l.credit);
      const derniere = liste.at(-1);
      if (derniere && derniere.jour === l.jour.trim() && derniere.piece === l.piece.trim() && this.suivantes(derniere.fin, i)) {
        derniere.fin = i;
        derniere.ecart += montant;
      } else {
        liste.push({ debut: i, fin: i, jour: l.jour.trim(), piece: l.piece.trim(), ecart: montant });
      }
    });
    return liste;
  });
  protected readonly desequilibrees = computed(() => this.pieces().filter((p) => p.ecart !== 0).length);
  protected readonly totaux = computed(() => ({
    debit: this.lignes().reduce((t, l) => t + this.montant(l.debit), 0),
    credit: this.lignes().reduce((t, l) => t + this.montant(l.credit), 0),
  }));

  constructor() {
    void this.charger();
  }

  modificationsNonEnregistrees(): boolean {
    return this.lignes().some((l) => !estVide(l));
  }

  /** Seules des lignes vides séparent `a` de `b`. */
  private suivantes(a: number, b: number): boolean {
    return this.lignes()
      .slice(a + 1, b)
      .every(estVide);
  }

  protected debutPiece(i: number): boolean {
    return this.pieces().some((p) => p.debut === i && i > 0);
  }

  protected finPiece(i: number): PieceGrille | undefined {
    return this.pieces().find((p) => p.fin === i);
  }

  protected libelleCompte(numero: string): string | null {
    return this.comptes().get(numero.trim())?.libelle ?? null;
  }

  protected tiers(l: LigneGrille) {
    return tiersSaisi(this.ref()?.tiers ?? [], genreTiers(l.compte.trim()), l.tiers);
  }

  private montant(texte: string): number {
    return Math.max(0, versUnites(texte, 2) ?? 0);
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    try {
      const ref = await this.service.referentiel();
      this.ref.set(ref);
      this.journal.set(ref.journalOd);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected changer(i: number, colonne: Colonne, valeur: string): void {
    this.lignes.update((liste) =>
      liste.map((l, j) => {
        if (j !== i) return l;
        const suite = { ...l, [colonne]: valeur };
        if (colonne === "debit" && valeur.trim()) suite.credit = "";
        if (colonne === "credit" && valeur.trim()) suite.debit = "";
        if (colonne === "compte" && !genreTiers(valeur.trim())) suite.tiers = "";
        return suite;
      }),
    );
  }

  protected retirer(i: number): void {
    this.lignes.update((l) => (l.length > 1 ? l.filter((_, j) => j !== i) : [vide({ jour: l[0].jour, piece: l[0].piece })]));
  }

  private focaliser(i: number, colonne: Colonne): void {
    const champ = this.hote.nativeElement.querySelector<HTMLInputElement>(`tr[data-ligne="${i}"] [data-col="${colonne}"]`);
    champ?.focus();
    champ?.select();
  }

  /**
   * Ligne après `i` : dans une pièce déséquilibrée, même jour, pièce et libellé, avec le montant qui
   * l'équilibre (curseur sur le compte) ; sinon, la pièce suivante le même jour (curseur sur le jour).
   */
  nouvelleLigne(i: number): void {
    const l = this.lignes()[i];
    const p = this.pieces().find((x) => x.debut <= i && i <= x.fin) ?? this.pieces().at(-1);
    let nouvelle: LigneGrille;
    let curseur: Colonne;
    if (p && p.ecart !== 0) {
      const montant = texteMontant(Math.abs(p.ecart));
      nouvelle = vide({ jour: p.jour, piece: p.piece, libelle: this.lignes()[p.debut].libelle, debit: p.ecart < 0 ? montant : "", credit: p.ecart > 0 ? montant : "" });
      curseur = "compte";
    } else {
      nouvelle = vide({ jour: l?.jour ?? "", piece: pieceSuivante(p?.piece ?? l?.piece ?? "") });
      curseur = "jour";
    }
    this.lignes.update((liste) => [...liste.slice(0, i + 1), nouvelle, ...liste.slice(i + 1)]);
    setTimeout(() => this.focaliser(i + 1, curseur));
  }

  /** Entrée : champ suivant (un débit saisi saute le crédit) ; ↑ ↓ : même colonne, autre ligne. */
  protected clavier(evenement: KeyboardEvent, i: number): void {
    const cible = evenement.target as HTMLElement;
    const colonne = cible.getAttribute("data-col") as Colonne | null;
    if (!colonne) return;
    if (evenement.key === "ArrowDown" || evenement.key === "ArrowUp") {
      // Laisser les suggestions d'un champ s'ouvrir au clavier : seulement sans Alt.
      if (evenement.altKey) return;
      evenement.preventDefault();
      const j = i + (evenement.key === "ArrowDown" ? 1 : -1);
      if (j >= 0 && j < this.lignes().length) this.focaliser(j, colonne);
      return;
    }
    if (evenement.key !== "Enter") return;
    evenement.preventDefault();
    const l = this.lignes()[i];
    let k = COLONNES.indexOf(colonne) + 1;
    while (k < COLONNES.length && COLONNES[k] === "tiers" && !genreTiers(l.compte.trim())) k++;
    const finLigne = k >= COLONNES.length || (colonne === "debit" && l.debit.trim() !== "");
    if (!finLigne) {
      this.focaliser(i, COLONNES[k]);
    } else if (i < this.lignes().length - 1) {
      this.focaliser(i + 1, "compte");
    } else {
      this.nouvelleLigne(i);
    }
  }

  /** Les écritures à envoyer, ou le message et la ligne d'une erreur vue avant l'envoi. */
  private saisies(): { ecritures: SaisieEcriture[] } | { message: string; ligne: number } {
    const [annee, mois] = this.mois().split("-").map(Number);
    const dernierJour = new Date(annee, mois, 0).getDate();
    const ecritures: SaisieEcriture[] = [];
    for (const p of this.pieces()) {
      const jour = Number(p.jour);
      if (!Number.isInteger(jour) || jour < 1 || jour > dernierJour) return { message: $localize`:Erreur de la saisie au kilomètre:Ligne ${p.debut + 1}:ligne: : jour invalide (1 à ${dernierJour}:dernierJour:).`, ligne: p.debut };
      const lignes = [];
      for (let i = p.debut; i <= p.fin; i++) {
        const l = this.lignes()[i];
        if (estVide(l)) continue;
        const genre = genreTiers(l.compte.trim());
        const t = genre ? this.tiers(l) : null;
        if (genre && l.tiers.trim() && !t) {
          const message =
            genre === "client"
              ? $localize`:Erreur de saisie d'une écriture:Ligne ${i + 1}:ligne: : client inconnu.`
              : $localize`:Erreur de saisie d'une écriture:Ligne ${i + 1}:ligne: : fournisseur inconnu.`;
          return { message, ligne: i };
        }
        const [debit, credit] = [versUnites(l.debit, 2), versUnites(l.credit, 2)];
        if ((l.debit.trim() && debit === null) || (l.credit.trim() && credit === null)) return { message: $localize`:Erreur de saisie d'une écriture:Ligne ${i + 1}:ligne: : montant illisible.`, ligne: i };
        lignes.push({
          compte: l.compte.trim(),
          clientId: t?.genre === "client" ? t.id : null,
          fournisseurId: t?.genre === "fournisseur" ? t.id : null,
          libelle: l.libelle.trim(),
          debit: debit ?? 0,
          credit: credit ?? 0,
          echeance: null,
        });
      }
      const libelle = this.lignes()
        .slice(p.debut, p.fin + 1)
        .map((l) => l.libelle.trim())
        .find((x) => x) ?? p.piece;
      ecritures.push({ journal: this.journal(), date: `${this.mois()}-${String(jour).padStart(2, "0")}`, pieceRef: p.piece, libelle, lignes });
    }
    return { ecritures };
  }

  /** Ligne de la grille d'une erreur renvoyée (`pieces.P.lignes.N…`). */
  private ligneDe(champ: string | undefined): number | null {
    const { piece, ligne } = positionErreur(champ);
    const p = this.pieces()[piece ?? 0];
    if (!p) return null;
    if (ligne === null) return p.debut;
    const lignesPiece = this.lignes()
      .map((l, i) => ({ l, i }))
      .slice(p.debut, p.fin + 1)
      .filter(({ l }) => !estVide(l));
    return lignesPiece[ligne]?.i ?? p.debut;
  }

  protected async enregistrer(): Promise<void> {
    const s = this.saisies();
    if ("message" in s) {
      this.erreur.set(s.message);
      this.ligneErreur.set(s.ligne);
      return;
    }
    this.envoi.set(true);
    try {
      const ids = await this.service.creer(s.ecritures);
      const derniere = this.pieces().at(-1);
      const message = selonNombre(ids.length, {
        one: $localize`Écriture enregistrée.`,
        other: $localize`:écriture comptable|Après la saisie au kilomètre:${ids.length}:nombre: écritures enregistrées.`,
      });
      this.notifications.succes(message, {
        libelle: $localize`:écriture comptable|Lien vers la liste des écritures:Voir les écritures`,
        executer: () => void this.router.navigate(["/ecritures"]),
      });
      this.lignes.set([vide({ jour: derniere?.jour ?? "", piece: pieceSuivante(derniere?.piece ?? "") })]);
      this.erreur.set(null);
      this.ligneErreur.set(null);
      setTimeout(() => this.focaliser(0, "jour"));
    } catch (e) {
      const erreur = versErreurApp(e);
      // Une erreur unique (une seule pièce) n'a pas de préfixe : c'est la pièce 0.
      this.erreur.set(erreur.message);
      this.ligneErreur.set(this.ligneDe(erreur.champ));
    } finally {
      this.envoi.set(false);
    }
  }
}
