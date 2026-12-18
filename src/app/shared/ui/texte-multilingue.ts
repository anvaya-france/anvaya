import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  computed,
  effect,
  inject,
  input,
  isDevMode,
  signal,
  untracked,
} from "@angular/core";
import { AbstractControl } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { infoLangue } from "../../core/i18n/langue";
import { LangueTraduction, TextesTraduitsService } from "../../core/i18n/textes-traduits.service";
import { NotificationService } from "./notifications";

type Onglet = "fr" | LangueTraduction;

const TRADUCTIONS: readonly LangueTraduction[] = ["en-GB", "es-ES"];

/**
 * Texte configurable dans les trois langues des documents (étape 4d) : des onglets FR / EN / ES
 * au-dessus du champ. FR est le champ existant du formulaire, projeté tel quel (même id, même
 * `formControlName`, même comportement) ; EN et ES lisent et enregistrent leur traduction
 * (`textes_traduits`) : lecture à l'ouverture, enregistrement à la perte du focus. Un onglet vide
 * laisse le document reprendre le texte français.
 *
 *   <app-champ libelle="Conditions générales de vente">
 *     <app-texte-multilingue table="parametres_documents" [ligneId]="1" champ="conditions_generales"
 *                            [controle]="form.controls.conditionsGenerales" multiligne>
 *       <textarea id="conditionsGenerales" class="input" formControlName="conditionsGenerales"></textarea>
 *     </app-texte-multilingue>
 *   </app-champ>
 *
 * Visible en mode développement seulement, comme le choix de la langue, tant que les traductions
 * ne sont pas livrées : sinon le champ français s'affiche seul, exactement comme avant.
 */
@Component({
  selector: "app-texte-multilingue",
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { "[class]": "visible ? 'block' : 'contents'" },
  template: `
    @if (visible) {
      <div class="mb-1.5 flex flex-wrap items-center gap-1" role="group" [attr.aria-label]="libelleGroupe" data-texte-multilingue="langues">
        @for (o of onglets; track o.code) {
          <button
            type="button"
            class="rounded px-2 py-0.5 text-xs font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-50"
            [class]="onglet() === o.code ? 'bg-brand-100 text-brand-800' : 'text-zinc-500 hover:bg-zinc-100 hover:text-zinc-700'"
            [attr.aria-pressed]="onglet() === o.code"
            [attr.data-langue-texte]="o.code"
            [title]="o.nom"
            [disabled]="o.code !== 'fr' && sansLigne()"
            (click)="onglet.set(o.code)"
          >
            {{ o.libelle }}@if (o.code !== "fr" && traduit(o.code)) {<span aria-hidden="true"> •</span>}
          </button>
        }
        @if (sansLigne()) {
          <span class="text-xs text-zinc-400" data-texte-multilingue="sans-ligne" i18n>Enregistrez d'abord le texte français.</span>
        }
      </div>
    }
    <div [class]="!visible || onglet() === 'fr' ? 'contents' : 'hidden'">
      <ng-content />
    </div>
    @if (visible && onglet() !== "fr") {
      @if (multiligne()) {
        <textarea
          class="input resize-y"
          [class]="classeChamp()"
          [rows]="lignes()"
          [attr.lang]="onglet()"
          [attr.aria-label]="libelleChamp()"
          [attr.maxlength]="longueurMax()"
          [attr.data-texte-traduit]="onglet()"
          [disabled]="francaisDesactive()"
          [value]="texteCourant()"
          (input)="saisir($event)"
          (blur)="enregistrer()"
        ></textarea>
      } @else {
        <input
          class="input"
          [class]="classeChamp()"
          [attr.lang]="onglet()"
          [attr.aria-label]="libelleChamp()"
          [attr.maxlength]="longueurMax()"
          [attr.data-texte-traduit]="onglet()"
          [disabled]="francaisDesactive()"
          [value]="texteCourant()"
          (input)="saisir($event)"
          (blur)="enregistrer()"
        />
      }
      @if (!texteCourant().trim()) {
        <p class="champ-aide text-zinc-400" data-texte-multilingue="vide" i18n>Vide : le texte français est utilisé.</p>
      }
    }
  `,
})
export class TexteMultilingueComponent {
  private readonly service = inject(TextesTraduitsService);
  private readonly notifications = inject(NotificationService);

  /** Table du texte (`modeles_email`, `parametres_documents`…), liste blanche côté Rust. */
  readonly table = input.required<string>();
  /** Ligne du texte ; 1 pour un paramètre unique ; `null` tant que la ligne n'est pas enregistrée. */
  readonly ligneId = input<number | null | undefined>(null);
  /** Colonne du texte français (`conditions_generales`, `objet`…). */
  readonly champ = input.required<string>();
  readonly multiligne = input(false, { transform: (v: boolean | "") => v === "" || v });
  readonly lignes = input(3);
  /** Contrôle du champ français projeté (formulaire réactif) : EN et ES sont désactivés avec lui. */
  readonly controle = input<AbstractControl | null>(null);
  /** Classes ajoutées au champ EN / ES, pour qu'il ressemble au champ français (`font-mono`…). */
  readonly classeChamp = input("");
  /** Longueur maximale, comme le champ français. */
  readonly longueurMax = input<number | null>(null);

  protected readonly visible = isDevMode();
  protected readonly libelleGroupe = $localize`Langue du texte`;
  protected readonly onglets: readonly { code: Onglet; libelle: string; nom: string }[] = [
    { code: "fr", libelle: $localize`:Onglet, abréviation de français:FR`, nom: infoLangue("fr").nom },
    { code: "en-GB", libelle: $localize`:Onglet, abréviation d'anglais:EN`, nom: infoLangue("en-GB").nom },
    { code: "es-ES", libelle: $localize`:Onglet, abréviation d'espagnol:ES`, nom: infoLangue("es-ES").nom },
  ];

  protected readonly onglet = signal<Onglet>("fr");
  /** Textes affichés et textes enregistrés, par langue. */
  private readonly textes = signal<Record<LangueTraduction, string>>({ "en-GB": "", "es-ES": "" });
  private readonly enregistres = signal<Record<LangueTraduction, string>>({ "en-GB": "", "es-ES": "" });
  private lecture = 0;

  protected readonly sansLigne = computed(() => this.ligneId() === null || this.ligneId() === undefined);
  protected readonly texteCourant = computed(() => {
    const o = this.onglet();
    return o === "fr" ? "" : this.textes()[o];
  });
  protected readonly libelleChamp = computed(() => {
    const o = this.onglet();
    return $localize`Texte en ${infoLangue(o).nom}:langue:`;
  });

  constructor() {
    // Lecture à l'ouverture et à chaque changement de ligne.
    effect(() => {
      const table = this.table();
      const ligne = this.ligneId();
      untracked(() => void this.charger(table, ligne ?? null));
    });
    // Un texte saisi juste avant de quitter l'écran est enregistré.
    inject(DestroyRef).onDestroy(() => void this.enregistrer());
  }

  protected traduit(langue: LangueTraduction): boolean {
    return !!this.textes()[langue].trim();
  }

  protected francaisDesactive(): boolean {
    return !!this.controle()?.disabled;
  }

  protected saisir(e: Event): void {
    const o = this.onglet();
    if (o === "fr") return;
    const valeur = (e.target as HTMLInputElement | HTMLTextAreaElement).value;
    this.textes.update((t) => ({ ...t, [o]: valeur }));
  }

  private async charger(table: string, ligne: number | null): Promise<void> {
    const n = ++this.lecture;
    const vides = { "en-GB": "", "es-ES": "" };
    this.textes.set(vides);
    this.enregistres.set(vides);
    if (ligne === null) {
      this.onglet.set("fr");
      return;
    }
    if (!this.visible || !this.service.disponible) return;
    try {
      const lus = await this.service.lire(table, ligne);
      if (n !== this.lecture) return;
      const champ = this.champ();
      const textes = { ...vides };
      for (const t of lus) if (t.champ === champ && TRADUCTIONS.includes(t.langue)) textes[t.langue] = t.texte;
      this.textes.set(textes);
      this.enregistres.set(textes);
    } catch (e) {
      if (n === this.lecture) this.notifications.erreur(versErreurApp(e).message);
    }
  }

  /** Enregistre les deux traductions du champ si l'une a changé. */
  protected async enregistrer(): Promise<void> {
    const ligne = this.ligneId();
    const textes = this.textes();
    const enregistres = this.enregistres();
    if (ligne === null || ligne === undefined || !this.visible || !this.service.disponible) return;
    if (TRADUCTIONS.every((l) => textes[l] === enregistres[l])) return;
    const champ = this.champ();
    try {
      await this.service.enregistrer(
        this.table(),
        ligne,
        TRADUCTIONS.map((langue) => ({ champ, langue, texte: textes[langue].trim() ? textes[langue] : "" })),
      );
      this.enregistres.set(textes);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
