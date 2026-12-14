import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, ElementRef, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { euros, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import {
  Referentiel,
  SaisieEcriture,
  genreTiers,
  positionErreur,
  texteMontant,
  texteTiers,
  tiersSaisi,
  totauxSaisie,
} from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { jourIso } from "../../core/reglements/reglements.logique";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { NotificationService } from "../../shared/ui/notifications";

/** Ligne en cours de saisie (montants tels que tapés). */
interface LigneEdition {
  cle: number;
  compte: string;
  tiers: string;
  libelle: string;
  echeance: string;
  debit: string;
  credit: string;
}

type Colonne = "compte" | "tiers" | "libelle" | "echeance" | "debit" | "credit";

let sequence = 0;
const ligneVide = (debit = "", credit = ""): LigneEdition => ({ cle: ++sequence, compte: "", tiers: "", libelle: "", echeance: "", debit, credit });

/**
 * « + Nouveau › Écriture comptable » (étape 10C, docs/comptabilite.md) : journal, date, pièce,
 * libellé, lignes (compte, client ou fournisseur sur un compte 41 ou 40, débit ou crédit),
 * équilibre affiché en direct. Sert aussi à modifier une écriture saisie pas encore validée.
 */
@Component({
  selector: "app-editeur-ecriture",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <app-page-header
      [title]="id() ? 'Modifier l’écriture' : 'Nouvelle écriture comptable'"
      subtitle="Frais bancaires, emprunts, salaires, dotations, à-nouveaux… Les factures et les règlements font leurs écritures eux-mêmes."
    >
      @if (!id()) {
        <a routerLink="/ecritures/saisie" class="btn btn-secondary" data-action="saisie-kilometre">
          <app-icon name="columns" class="size-4" />
          Saisie au kilomètre
        </a>
      }
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-ecriture="erreur">{{ message }}</div>
    }
    @if (ref(); as r) {
      <section class="card mb-4 grid gap-4 p-5 sm:grid-cols-2 lg:grid-cols-[12rem_10rem_12rem_1fr]">
        <label class="flex flex-col gap-1 text-sm text-zinc-600">
          Journal
          <select class="input" data-champ="journal" [value]="journal()" (change)="poser(journal, $any($event.target).value)">
            @for (j of journauxActifs(); track j.code) {
              <option [value]="j.code" [selected]="j.code === journal()">{{ j.code }} · {{ j.libelle }}</option>
            }
          </select>
        </label>
        <label class="flex flex-col gap-1 text-sm text-zinc-600">
          Date
          <input type="date" class="input" data-champ="date" [value]="date()" (change)="poser(date, $any($event.target).value)" />
        </label>
        <label class="flex flex-col gap-1 text-sm text-zinc-600">
          Pièce
          <input class="input" data-champ="pieceRef" placeholder="Relevé, facture…" [value]="pieceRef()" (input)="poser(pieceRef, $any($event.target).value)" />
        </label>
        <label class="flex flex-col gap-1 text-sm text-zinc-600">
          Libellé
          <input class="input" data-champ="libelle" placeholder="Frais de tenue de compte" [value]="libelle()" (input)="poser(libelle, $any($event.target).value)" />
        </label>
      </section>

      <section class="card mb-4 overflow-x-auto">
        <table class="data-table" data-ecriture="saisie">
          <thead>
            <tr>
              <th scope="col" class="w-56">Compte</th>
              <th scope="col" class="w-56">Client ou fournisseur</th>
              <th scope="col">Libellé</th>
              <th scope="col" class="w-36">Échéance</th>
              <th scope="col" class="w-32 text-right">Débit</th>
              <th scope="col" class="w-32 text-right">Crédit</th>
              <th scope="col" class="w-10"><span class="sr-only">Actions</span></th>
            </tr>
          </thead>
          <tbody>
            @for (l of lignes(); track l.cle; let i = $index) {
              <tr [attr.data-ligne]="i" [class.bg-rose-50]="ligneErreur() === i" (keydown.enter)="entree($event, i)">
                <td class="align-top">
                  <input class="input font-mono" list="comptes-saisie" autocomplete="off" data-col="compte" [attr.aria-label]="'Compte, ligne ' + (i + 1)" [value]="l.compte" (input)="changer(i, 'compte', $any($event.target).value)" />
                  <p class="mt-1 truncate text-xs" [class]="libelleCompte(l.compte) === null && l.compte ? 'text-rose-600' : 'text-zinc-500'">
                    {{ libelleCompte(l.compte) ?? (l.compte ? "Compte inconnu ou désactivé" : "") }}
                  </p>
                </td>
                <td class="align-top">
                  @if (genre(l.compte); as g) {
                    <input class="input" autocomplete="off" data-col="tiers" [attr.list]="g === 'client' ? 'clients-saisie' : 'fournisseurs-saisie'" [attr.aria-label]="'Tiers, ligne ' + (i + 1)" [placeholder]="g === 'client' ? 'Code client' : 'Code fournisseur'" [value]="l.tiers" (input)="changer(i, 'tiers', $any($event.target).value)" />
                    @if (l.tiers && !tiers(l)) {
                      <p class="mt-1 text-xs text-rose-600">{{ g === "client" ? "Client inconnu" : "Fournisseur inconnu" }}</p>
                    } @else if (!l.tiers && collectif(l.compte)) {
                      <p class="mt-1 text-xs text-zinc-500">Obligatoire sur ce compte collectif</p>
                    }
                  }
                </td>
                <td class="align-top">
                  <input class="input" data-col="libelle" [attr.aria-label]="'Libellé, ligne ' + (i + 1)" [placeholder]="libelle()" [value]="l.libelle" (input)="changer(i, 'libelle', $any($event.target).value)" />
                </td>
                <td class="align-top">
                  @if (genre(l.compte)) {
                    <input type="date" class="input" data-col="echeance" [attr.aria-label]="'Échéance, ligne ' + (i + 1)" [value]="l.echeance" (change)="changer(i, 'echeance', $any($event.target).value)" />
                  }
                </td>
                <td class="align-top">
                  <input class="input text-right tabular-nums" inputmode="decimal" autocomplete="off" data-col="debit" [attr.aria-label]="'Débit, ligne ' + (i + 1)" [value]="l.debit" (input)="changer(i, 'debit', $any($event.target).value)" (blur)="normaliser(i, 'debit')" />
                </td>
                <td class="align-top">
                  <input class="input text-right tabular-nums" inputmode="decimal" autocomplete="off" data-col="credit" [attr.aria-label]="'Crédit, ligne ' + (i + 1)" [value]="l.credit" (input)="changer(i, 'credit', $any($event.target).value)" (blur)="normaliser(i, 'credit')" />
                </td>
                <td class="align-top">
                  <button type="button" class="btn-icon" data-action="supprimer-ligne" [disabled]="lignes().length <= 2" [attr.aria-label]="'Supprimer la ligne ' + (i + 1)" (click)="retirer(i)">
                    <app-icon name="trash" class="size-4" />
                  </button>
                </td>
              </tr>
            }
          </tbody>
          <tfoot>
            <tr>
              <td colspan="4">
                <button type="button" class="btn btn-secondary" data-action="ajouter-ligne" (click)="ajouter()">
                  <app-icon name="plus" class="size-4" />
                  Ajouter une ligne
                </button>
                <span class="ml-3 text-xs text-zinc-500">Entrée sur la dernière ligne en ajoute une, avec le montant qui équilibre.</span>
              </td>
              <td class="text-right font-medium tabular-nums" data-total="debit">{{ euros(totaux().debit) | currency: "EUR" }}</td>
              <td class="text-right font-medium tabular-nums" data-total="credit">{{ euros(totaux().credit) | currency: "EUR" }}</td>
              <td></td>
            </tr>
            <tr>
              <td colspan="4" class="text-right text-sm">
                @if (totaux().ecart !== 0) {
                  <button type="button" class="btn btn-secondary" data-action="equilibrer" (click)="equilibrer()">Équilibrer sur la dernière ligne</button>
                }
              </td>
              <td colspan="2" class="text-right text-sm" data-total="ecart">
                @if (totaux().ecart === 0) {
                  <span class="text-emerald-700">Équilibrée</span>
                } @else {
                  <span class="text-rose-700">Écart {{ euros(abs(totaux().ecart)) | currency: "EUR" }}</span>
                }
              </td>
              <td></td>
            </tr>
          </tfoot>
        </table>
      </section>

      @if (toucheTiers()) {
        <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" data-ecriture="avertissement-tiers">
          Cette écriture touche un compte client ou fournisseur. Elle ne règle aucune facture dans anvaya : pour un règlement,
          passez par <a routerLink="/encaissements/nouveau" class="font-medium underline">Règlement reçu</a> ou un paiement fournisseur,
          sinon les factures non payées et le solde du compte ne concorderont plus.
        </div>
      }

      <div class="flex flex-wrap items-center justify-end gap-2">
        @if (id()) {
          <button type="button" class="btn btn-secondary mr-auto text-rose-700" data-action="supprimer-ecriture" [disabled]="envoi()" (click)="supprimer()">Supprimer l'écriture</button>
        }
        <a [routerLink]="id() ? ['/ecritures', id()] : '/ecritures'" class="btn btn-secondary">Annuler</a>
        <button type="button" class="btn btn-primary" data-action="enregistrer-ecriture" [disabled]="envoi() || !modifiable()" (click)="enregistrer()">Enregistrer</button>
      </div>

      <datalist id="comptes-saisie">
        @for (c of comptesActifs(); track c.numero) {
          <option [value]="c.numero">{{ c.numero }} · {{ c.libelle }}</option>
        }
      </datalist>
      <datalist id="clients-saisie">
        @for (t of clients(); track t.id) {
          <option [value]="texte(t)"></option>
        }
      </datalist>
      <datalist id="fournisseurs-saisie">
        @for (t of fournisseurs(); track t.id) {
          <option [value]="texte(t)"></option>
        }
      </datalist>
    }
  `,
})
export class EditeurEcritureComponent implements AvecModificationsNonEnregistrees {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(ComptaService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly hote = inject<ElementRef<HTMLElement>>(ElementRef);

  protected readonly id = toSignal(this.route.paramMap.pipe(map((p) => (p.get("id") ? Number(p.get("id")) : null))), { requireSync: true });
  protected readonly ref = signal<Referentiel | null>(null);
  protected readonly journal = signal("OD");
  protected readonly date = signal(jourIso());
  protected readonly pieceRef = signal("");
  protected readonly libelle = signal("");
  protected readonly lignes = signal<LigneEdition[]>([ligneVide(), ligneVide()]);
  protected readonly erreur = signal<string | null>(null);
  protected readonly ligneErreur = signal<number | null>(null);
  protected readonly envoi = signal(false);
  protected readonly modifiable = signal(true);
  private readonly modifie = signal(false);
  private enregistre = false;

  protected readonly euros = euros;
  protected readonly abs = Math.abs;
  protected readonly texte = texteTiers;
  protected readonly genre = genreTiers;

  protected readonly journauxActifs = computed(() => this.ref()?.journaux.filter((j) => j.actif) ?? []);
  protected readonly comptesActifs = computed(() => this.ref()?.comptes.filter((c) => c.actif) ?? []);
  private readonly comptes = computed(() => new Map(this.comptesActifs().map((c) => [c.numero, c])));
  protected readonly clients = computed(() => this.ref()?.tiers.filter((t) => t.genre === "client" && !t.archive) ?? []);
  protected readonly fournisseurs = computed(() => this.ref()?.tiers.filter((t) => t.genre === "fournisseur" && !t.archive) ?? []);
  protected readonly totaux = computed(() => totauxSaisie(this.lignes().map((l) => ({ debit: this.montant(l.debit), credit: this.montant(l.credit) }))));
  protected readonly toucheTiers = computed(() => this.lignes().some((l) => genreTiers(l.compte.trim()) !== null));

  constructor() {
    void this.charger();
  }

  modificationsNonEnregistrees(): boolean {
    return this.modifie() && !this.enregistre;
  }

  protected libelleCompte(numero: string): string | null {
    return this.comptes().get(numero.trim())?.libelle ?? null;
  }

  protected collectif(numero: string): boolean {
    return this.comptes().get(numero.trim())?.collectif ?? false;
  }

  protected tiers(l: LigneEdition) {
    return tiersSaisi(this.ref()?.tiers ?? [], genreTiers(l.compte.trim()), l.tiers);
  }

  private montant(texte: string): number {
    return Math.max(0, versUnites(texte, 2) ?? 0);
  }

  protected poser(champ: { set: (v: string) => void }, valeur: string): void {
    champ.set(valeur);
    this.modifie.set(true);
  }

  protected changer(i: number, colonne: Colonne, valeur: string): void {
    this.lignes.update((liste) =>
      liste.map((l, j) => {
        if (j !== i) return l;
        const suite = { ...l, [colonne]: valeur };
        // Un débit efface le crédit de la ligne, et inversement.
        if (colonne === "debit" && valeur.trim()) suite.credit = "";
        if (colonne === "credit" && valeur.trim()) suite.debit = "";
        if (colonne === "compte" && genreTiers(valeur.trim()) !== genreTiers(l.compte.trim())) {
          suite.tiers = "";
          suite.echeance = "";
        }
        return suite;
      }),
    );
    this.modifie.set(true);
  }

  /** « 1234,5 » → « 1234,50 » en quittant le champ ; un négatif passe dans l'autre colonne. */
  protected normaliser(i: number, colonne: "debit" | "credit"): void {
    const brut = this.lignes()[i][colonne];
    const v = versUnites(brut, 2);
    if (v === null || !brut.trim()) return;
    const autre = colonne === "debit" ? "credit" : "debit";
    const texte = v === 0 ? "" : texteMontant(Math.abs(v));
    this.lignes.update((liste) => liste.map((l, j) => (j !== i ? l : v < 0 ? { ...l, [colonne]: "", [autre]: texte } : { ...l, [colonne]: texte })));
  }

  /** Nouvelle ligne avec le montant qui équilibre. */
  protected ajouter(): void {
    const ecart = this.totaux().ecart;
    this.lignes.update((l) => [...l, ecart > 0 ? ligneVide("", texteMontant(ecart)) : ecart < 0 ? ligneVide(texteMontant(-ecart)) : ligneVide()]);
    this.modifie.set(true);
    setTimeout(() => this.focaliser(this.lignes().length - 1, "compte"));
  }

  protected retirer(i: number): void {
    this.lignes.update((l) => l.filter((_, j) => j !== i));
    this.modifie.set(true);
  }

  /** L'écart passe sur la dernière ligne (au débit ou au crédit). */
  protected equilibrer(): void {
    const liste = this.lignes();
    const i = liste.length - 1;
    const d = this.montant(liste[i].debit) - this.montant(liste[i].credit) - this.totaux().ecart;
    const texte = texteMontant(Math.abs(d));
    this.lignes.update((l) => l.map((x, j) => (j === i ? { ...x, debit: d > 0 ? texte : "", credit: d < 0 ? texte : "" } : x)));
    this.modifie.set(true);
  }

  /** Entrée sur la dernière ligne : une ligne de plus ; ailleurs, rien (pas d'envoi). */
  protected entree(evenement: Event, i: number): void {
    evenement.preventDefault();
    if (i === this.lignes().length - 1) this.ajouter();
    else this.focaliser(i + 1, "compte");
  }

  private focaliser(i: number, colonne: Colonne): void {
    this.hote.nativeElement.querySelector<HTMLInputElement>(`tr[data-ligne="${i}"] [data-col="${colonne}"]`)?.focus();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    try {
      const ref = await this.service.referentiel();
      this.ref.set(ref);
      const id = this.id();
      if (id === null) {
        this.journal.set(ref.journalOd);
        return;
      }
      const e = await this.service.lire(id);
      if (e.origine !== "manuelle" || e.validee) {
        this.modifiable.set(false);
        this.erreur.set(
          e.validee ? "Cette écriture est validée : elle ne change plus." : "Cette écriture est calculée depuis sa pièce : corrigez la pièce.",
        );
      }
      this.journal.set(e.journal);
      this.date.set(e.date);
      this.pieceRef.set(e.pieceRef);
      this.libelle.set(e.libelle);
      const parId = new Map(ref.tiers.map((t) => [`${t.genre}:${t.id}`, t]));
      this.lignes.set(
        e.lignes.map((l) => {
          const t = l.clientId ? parId.get(`client:${l.clientId}`) : l.fournisseurId ? parId.get(`fournisseur:${l.fournisseurId}`) : undefined;
          return {
            cle: ++sequence,
            compte: l.compte,
            tiers: t ? texteTiers(t) : "",
            libelle: l.libelle === e.libelle ? "" : l.libelle,
            echeance: l.echeance ?? "",
            debit: l.debit ? texteMontant(l.debit) : "",
            credit: l.credit ? texteMontant(l.credit) : "",
          };
        }),
      );
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  /** L'écriture à envoyer ; un tiers ou un montant illisible : le message, la ligne. */
  private saisie(): { ecriture: SaisieEcriture } | { message: string; ligne: number } {
    const lignes = [];
    for (const [i, l] of this.lignes().entries()) {
      if (!l.compte.trim() && !l.debit.trim() && !l.credit.trim() && !l.tiers.trim()) {
        lignes.push({ compte: "", clientId: null, fournisseurId: null, libelle: "", debit: 0, credit: 0, echeance: null });
        continue;
      }
      const genre = genreTiers(l.compte.trim());
      const t = genre ? this.tiers(l) : null;
      if (genre && l.tiers.trim() && !t) return { message: `Ligne ${i + 1} : ${genre === "client" ? "client" : "fournisseur"} inconnu.`, ligne: i };
      const [debit, credit] = [versUnites(l.debit, 2), versUnites(l.credit, 2)];
      if ((l.debit.trim() && debit === null) || (l.credit.trim() && credit === null)) return { message: `Ligne ${i + 1} : montant illisible.`, ligne: i };
      lignes.push({
        compte: l.compte.trim(),
        clientId: t?.genre === "client" ? t.id : null,
        fournisseurId: t?.genre === "fournisseur" ? t.id : null,
        libelle: l.libelle.trim(),
        debit: debit ?? 0,
        credit: credit ?? 0,
        echeance: genre && l.echeance ? l.echeance : null,
      });
    }
    return { ecriture: { journal: this.journal(), date: this.date(), pieceRef: this.pieceRef().trim(), libelle: this.libelle().trim(), lignes } };
  }

  protected async enregistrer(): Promise<void> {
    const s = this.saisie();
    if ("message" in s) {
      this.erreur.set(s.message);
      this.ligneErreur.set(s.ligne);
      return;
    }
    this.envoi.set(true);
    try {
      const id = this.id();
      let cible: number;
      if (id === null) {
        [cible] = await this.service.creer([s.ecriture]);
      } else {
        await this.service.modifier(id, s.ecriture);
        cible = id;
      }
      this.enregistre = true;
      this.notifications.succes(id === null ? "Écriture enregistrée." : "Écriture modifiée.");
      void this.router.navigate(["/ecritures", cible]);
    } catch (e) {
      const erreur = versErreurApp(e);
      this.erreur.set(erreur.message);
      this.ligneErreur.set(positionErreur(erreur.champ).ligne);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async supprimer(): Promise<void> {
    const id = this.id();
    if (id === null) return;
    const ok = await this.confirmation.confirmer({
      titre: "Supprimer cette écriture ?",
      message: "L'écriture et ses lignes seront supprimées. Le journal d'audit en garde la trace.",
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok) return;
    this.envoi.set(true);
    try {
      await this.service.supprimer(id);
      this.enregistre = true;
      this.notifications.succes("Écriture supprimée.");
      void this.router.navigate(["/ecritures"]);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
