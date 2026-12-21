import { ChangeDetectionStrategy, Component, ElementRef, Injector, computed, inject, signal } from "@angular/core";
import { AbstractControl, FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";
import { Router } from "@angular/router";

import { NOM_APPLICATION } from "../../core/application";
import { DEPARTS, Depart, departsProposes } from "../../core/catalogue/departs";
import { appeler, versErreurApp } from "../../core/commande";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import { changerLangue } from "../../core/i18n/chargement";
import { LANGUES, Langue, LangueDocument, langueCourante } from "../../core/i18n/langue";
import { selonNombre } from "../../core/i18n/pluriel";
import { ParametresService } from "../../core/parametres/parametres.service";
import { bicValidator, ibanValidator } from "../../core/validation/identifiants";
import { CaseHorodatageComponent } from "../../shared/conformite/case-horodatage";
import { IconComponent } from "../../shared/icon.component";
import { ChampComponent } from "../../shared/ui/champ";
import { allerALaPremiereErreur, appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { NotificationService } from "../../shared/ui/notifications";
import { creerFormulaireSociete, remplirSociete, versSociete } from "../parametres/societe/formulaire-societe";
import {
  SocieteAssuranceComponent,
  SocieteCoordonneesComponent,
  SocieteFiscaliteComponent,
  SocieteIdentiteComponent,
} from "../parametres/societe/sections-societe";

/** Champs de la fiche validés à chaque étape. */
const CHAMPS_ETAPE: Record<number, string[]> = {
  1: ["activite", "metier", "autresMetiers", "formeJuridique", "raisonSociale", "nomCommercial", "siret", "tvaIntracom", "codeApe",
      "immatriculation", "capital"],
  2: ["adresseLigne1", "adresseLigne2", "codePostal", "ville", "pays", "telephone", "email", "siteWeb",
      "assuranceNom", "assuranceAdresse", "assurancePolice", "assuranceZone", "mediateurNom", "mediateurSite", "qualifications"],
  3: ["regimeTva", "tvaSurDebits", "ics"],
};

/** Assistant de démarrage : 4 étapes pour renseigner l'entreprise et choisir un catalogue de départ. */
@Component({
  selector: "app-assistant",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    IconComponent,
    ChampComponent,
    SocieteIdentiteComponent,
    SocieteCoordonneesComponent,
    SocieteAssuranceComponent,
    SocieteFiscaliteComponent,
    CaseHorodatageComponent,
  ],
  host: { class: "block min-h-screen bg-zinc-50" },
  template: `
    <header class="border-b border-zinc-200 bg-white">
      <div class="mx-auto flex max-w-3xl items-center gap-3 px-6 py-5">
        <div class="flex size-11 shrink-0 items-center justify-center rounded-xl border border-zinc-200/80 bg-zinc-50 p-1.5">
          <img src="assets/logo-anvaya.png" alt="Logo ANVAYA" i18n-alt class="h-8 w-auto object-contain" />
        </div>
        <div>
          <p class="text-base font-semibold text-zinc-900" i18n>Bienvenue dans {{ nomApplication // i18n(ph="application") }}</p>
          <p class="text-sm text-zinc-500" i18n>Quelques informations sur votre entreprise pour établir vos devis et factures.</p>
        </div>
        <!-- Langue de l'interface, détectée au premier lancement : à choisir avant de saisir quoi que ce soit
             (la fenêtre se recharge). -->
        @if (etape() === 1) {
          <div class="ml-auto flex shrink-0 gap-1" role="radiogroup" aria-label="Langue de l'interface" i18n-aria-label data-assistant="langue">
            @for (l of langues; track l.code) {
              <button
                type="button"
                role="radio"
                class="rounded-lg px-2.5 py-1.5 text-sm font-medium transition disabled:cursor-wait"
                [class]="l.code === langue ? 'bg-brand-100 text-brand-800' : 'text-zinc-600 hover:bg-zinc-100'"
                [attr.aria-checked]="l.code === langue"
                [attr.lang]="l.code"
                [attr.data-langue]="l.code"
                [disabled]="changementLangue()"
                (click)="choisirLangue(l.code)"
              >
                {{ l.nom }}
              </button>
            }
          </div>
        }
      </div>
    </header>

    <main class="mx-auto max-w-3xl px-6 py-8">
      <ol class="mb-8 grid grid-cols-4 gap-3" aria-label="Étapes" i18n-aria-label="Étapes de l'assistant de démarrage">
        @for (e of etapes; track e.n) {
          <li class="flex flex-col gap-2" [attr.aria-current]="etape() === e.n ? 'step' : null">
            <span class="h-1.5 rounded-full" [class]="etape() >= e.n ? 'bg-brand-500' : 'bg-zinc-200'"></span>
            <span class="text-sm" [class]="etape() === e.n ? 'font-semibold text-zinc-900' : 'text-zinc-500'">
              {{ e.n }}. {{ e.titre }}
            </span>
          </li>
        }
      </ol>

      <div class="card p-6" data-assistant="etape" [attr.data-etape]="etape()">
        @switch (etape()) {
          @case (1) {
            <h1 class="mb-5 text-lg font-semibold text-zinc-900" i18n>Identité de l'entreprise</h1>
            <app-societe-identite [form]="form" />
          }
          @case (2) {
            <h1 class="mb-5 text-lg font-semibold text-zinc-900" i18n>Coordonnées, assurance et qualifications</h1>
            <app-societe-coordonnees [form]="form" />
            <div class="my-6 border-t border-zinc-100"></div>
            <app-societe-assurance [form]="form" />
            <div class="mt-6 flex flex-wrap items-center gap-4">
              <div class="flex size-16 items-center justify-center overflow-hidden rounded-lg border border-dashed border-zinc-300 bg-zinc-50">
                @if (service.logo(); as logo) {
                  <img [src]="logo" alt="Logo" i18n-alt="Logo de l'entreprise" class="max-h-full max-w-full object-contain" data-assistant="apercu-logo" />
                } @else {
                  <app-icon name="building-2" class="size-6 text-zinc-300" />
                }
              </div>
              <button type="button" class="btn btn-secondary" data-assistant="logo" (click)="choisirLogo()">
                <app-icon name="upload" class="size-4" />
                @if (service.logo()) {
                  <ng-container i18n>Changer le logo…</ng-container>
                } @else {
                  <ng-container i18n>Ajouter votre logo… (facultatif)</ng-container>
                }
              </button>
            </div>
          }
          @case (3) {
            <h1 class="mb-5 text-lg font-semibold text-zinc-900" i18n>TVA, exercice et banque</h1>
            <app-societe-fiscalite [form]="form" />
            <div class="my-6 border-t border-zinc-100"></div>
            <div class="grid gap-5 sm:grid-cols-2" [formGroup]="exercice">
              <app-champ libelle="Début de l'exercice comptable" i18n-libelle requis>
                <input id="dateDebut" type="date" class="input" formControlName="dateDebut" />
              </app-champ>
              <app-champ libelle="Fin de l'exercice comptable" i18n-libelle requis aide="Le premier exercice peut durer jusqu'à 24 mois." i18n-aide>
                <input id="dateFin" type="date" class="input" formControlName="dateFin" />
              </app-champ>
            </div>
            <div class="my-6 border-t border-zinc-100"></div>
            <p class="mb-3 text-sm font-medium text-zinc-900" i18n>Banque principale <span class="font-normal text-zinc-500">(facultatif)</span></p>
            <div class="grid gap-5 sm:grid-cols-6" [formGroup]="banque">
              <app-champ class="sm:col-span-2" libelle="Banque" i18n-libelle>
                <input id="banqueNom" class="input" formControlName="nom" placeholder="Ex. Crédit Agricole" i18n-placeholder />
              </app-champ>
              <app-champ class="sm:col-span-3" libelle="IBAN">
                <input id="iban" class="input font-mono uppercase" formControlName="iban" autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-1" libelle="BIC">
                <input id="bic" class="input font-mono uppercase" formControlName="bic" autocomplete="off" />
              </app-champ>
            </div>
            <div class="my-6 border-t border-zinc-100"></div>
            <app-case-horodatage [actif]="horodatage()" (actifChange)="horodatage.set($event)" />
          }
          @case (4) {
            <h1 class="mb-1 text-lg font-semibold text-zinc-900" i18n>Catalogues de départ</h1>
            <p class="mb-5 text-sm text-zinc-500" i18n>
              Des articles et des ouvrages d'exemple aux prix indicatifs, à modifier ou à supprimer. Cochez-en un ou plusieurs ;
              sans rien cocher, votre catalogue reste vide. Vous pourrez en ajouter d'autres depuis la Bibliothèque.
            </p>
            @if (catalogueRempli()) {
              <p class="mb-5 rounded-lg border border-zinc-200 bg-zinc-50 p-3 text-sm text-zinc-700" data-assistant="catalogue-rempli" i18n>
                Votre catalogue contient déjà des articles : n'ajoutez un catalogue de départ que si vous le souhaitez.
              </p>
            }
            <div class="grid gap-3 sm:grid-cols-2" role="group" aria-label="Catalogues de départ" i18n-aria-label>
              @for (x of departsAffiches(); track x.code) {
                <button
                  type="button"
                  role="checkbox"
                  class="flex gap-3 rounded-xl border p-4 text-left transition"
                  [class]="departs().includes(x.code) ? 'border-brand-500 bg-brand-50 ring-1 ring-brand-500' : 'border-zinc-200 bg-white hover:bg-zinc-50'"
                  [attr.aria-checked]="departs().includes(x.code)"
                  [attr.data-depart]="x.code"
                  (click)="basculer(x.code)"
                >
                  <app-icon [name]="departs().includes(x.code) ? 'check-circle' : 'circle'" class="mt-0.5 size-5 shrink-0 text-brand-600" />
                  <span>
                    <span class="block text-sm font-semibold text-zinc-900">{{ x.titre }}</span>
                    <span class="mt-1 block text-sm text-zinc-500">{{ x.description }}</span>
                  </span>
                </button>
              }
            </div>
          }
        }
      </div>

      <div class="mt-6 flex flex-wrap items-center gap-3">
        <button type="button" class="text-sm text-zinc-500 underline-offset-2 hover:text-zinc-800 hover:underline" data-assistant="passer" (click)="passer()" i18n>
          Passer pour l'instant
        </button>
        <div class="ml-auto flex gap-3">
          @if (etape() > 1) {
            <button type="button" class="btn btn-secondary" (click)="etape.set(etape() - 1)" i18n="Étape précédente">Précédent</button>
          }
          @if (etape() < 4) {
            <button type="button" class="btn btn-primary" data-assistant="suivant" (click)="suivant()">
              <ng-container i18n="Étape suivante">Suivant</ng-container>
              <app-icon name="arrow-right" class="size-4" />
            </button>
          } @else {
            <button type="button" class="btn btn-primary" data-assistant="terminer" [disabled]="envoi()" (click)="terminer()">
              <app-icon name="check" class="size-4" />
              @if (envoi()) {
                <ng-container i18n>Enregistrement…</ng-container>
              } @else {
                <ng-container i18n="Fin de l'assistant de démarrage">Terminer</ng-container>
              }
            </button>
          }
        </div>
      </div>
    </main>
  `,
})
export class AssistantComponent {
  protected readonly service = inject(ParametresService);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);
  private readonly hote = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly injector = inject(Injector);

  protected readonly etapes = [
    { n: 1, titre: $localize`:Étape de l'assistant de démarrage:Identité` },
    { n: 2, titre: $localize`:Étape de l'assistant de démarrage:Coordonnées et assurance` },
    { n: 3, titre: $localize`:Étape de l'assistant de démarrage:TVA et exercice` },
    { n: 4, titre: $localize`:Étape de l'assistant de démarrage:Catalogue` },
  ];
  protected readonly nomApplication = NOM_APPLICATION;
  /** Langues proposées, chacune écrite dans sa langue ; la courante est celle détectée au premier lancement. */
  protected readonly langues = LANGUES;
  protected readonly langue = langueCourante();
  protected readonly changementLangue = signal(false);
  /** Enregistre la langue et recharge la fenêtre (remplacé dans les tests). */
  protected changer: (langue: Langue) => Promise<void> = changerLangue;
  /** Bâtiment d'abord pour des travaux, les autres exemples d'abord sinon. */
  protected readonly departsAffiches = computed(() =>
    this.activiteChoisie() === "travaux" ? DEPARTS : [...DEPARTS.filter((d) => !d.batiment), ...DEPARTS.filter((d) => d.batiment)],
  );
  /** Cochés à l'étape 4 ; proposés d'après l'activité et les métiers (étape G3). */
  protected readonly departs = signal<Depart[]>([]);
  /** Une société créée avec le catalogue d'une autre (étape 14B) : rien n'est coché d'office. */
  protected readonly catalogueRempli = computed(() => this.service.etat()?.catalogueVide === false);
  private readonly activiteChoisie = signal<string>("travaux");
  /** Activité et métiers de la dernière proposition : la proposition suit leurs changements. */
  private cleProposition: string | null = null;
  protected readonly etape = signal(1);
  protected readonly envoi = signal(false);
  /** Horodatage du journal chez un tiers (conformité anti-fraude) : coché par défaut. */
  protected readonly horodatage = signal(true);
  protected readonly form = creerFormulaireSociete();
  protected readonly exercice = new FormGroup({
    dateDebut: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    dateFin: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
  });
  protected readonly banque = new FormGroup({
    nom: new FormControl("", { nonNullable: true }),
    iban: new FormControl("", { nonNullable: true, validators: [ibanValidator] }),
    bic: new FormControl("", { nonNullable: true, validators: [bicValidator] }),
  });

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    const [societe, exercices] = await Promise.all([this.service.lireSociete(), this.service.listerExercices()]);
    remplirSociete(this.form, societe);
    const courant = exercices.find((e) => !e.cloture);
    if (courant) this.exercice.reset({ dateDebut: courant.dateDebut, dateFin: courant.dateFin });
  }

  /** Valide les champs de l'étape ; renvoie vrai s'ils sont corrects. */
  private etapeValide(n: number): boolean {
    if (n === 4) return true;
    const controles: AbstractControl[] = CHAMPS_ETAPE[n].map((c) => this.form.get(c)!);
    if (n === 3) controles.push(this.exercice, this.banque);
    controles.forEach((c) => effacerErreursServeur(c));
    controles.forEach((c) => c.markAllAsTouched());
    if (controles.some((c) => c.invalid)) {
      allerALaPremiereErreur(this.hote.nativeElement, this.injector);
      return false;
    }
    return true;
  }

  protected suivant(): void {
    if (!this.etapeValide(this.etape())) return;
    this.etape.update((e) => e + 1);
    if (this.etape() === 4) this.proposerDeparts();
  }

  /** Coche les catalogues des métiers choisis, sauf si rien n'a changé depuis la dernière fois. */
  private proposerDeparts(): void {
    const s = versSociete(this.form);
    const cle = JSON.stringify([s.activite, s.metier, s.autresMetiers]);
    this.activiteChoisie.set(s.activite);
    if (cle === this.cleProposition) return;
    this.cleProposition = cle;
    this.departs.set(this.catalogueRempli() ? [] : departsProposes(s.activite, s.metier, s.autresMetiers, this.service.metiers()));
  }

  protected basculer(code: Depart): void {
    this.departs.update((liste) => (liste.includes(code) ? liste.filter((d) => d !== code) : [...liste, code]));
  }

  protected async choisirLogo(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: $localize`Logo de l'entreprise`,
      filtres: [{ name: $localize`:Filtre de fichiers:Images`, extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    if (!chemin) return;
    try {
      await this.service.definirLogo(chemin);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async terminer(): Promise<void> {
    if (!this.etapeValide(3)) return;
    const b = this.banque.getRawValue();
    const e = this.exercice.getRawValue();
    this.envoi.set(true);
    try {
      await this.service.terminerAssistant({
        societe: versSociete(this.form),
        dateDebutExercice: e.dateDebut,
        dateFinExercice: e.dateFin,
        banque: b.nom.trim()
          ? { id: null, nom: b.nom, domiciliation: null, iban: b.iban || null, bic: b.bic || null, compte: null, journal: null, parDefaut: true, actif: true }
          : null,
        horodatage: this.horodatage(),
      });
      await this.service.chargerEssentiel();
      this.notifications.succes($localize`Votre entreprise est prête. Bienvenue dans ${NOM_APPLICATION}:application: !`);
      await this.installerDepart();
      await this.router.navigateByUrl("/tableau");
    } catch (err) {
      this.afficherErreur(versErreurApp(err));
    } finally {
      this.envoi.set(false);
    }
  }

  /** Replace l'erreur du serveur sous le bon champ, à la bonne étape. */
  private afficherErreur(erreur: { champ?: string; message: string; type: "validation" | "doublon" | "base" }): void {
    const champ = erreur.champ ?? "";
    const etape = Object.entries(CHAMPS_ETAPE).find(([, champs]) => champs.includes(champ))?.[0];
    const cible = etape ? this.form : ["dateDebut", "dateFin"].includes(champ) ? this.exercice : ["iban", "bic"].includes(champ) ? this.banque : null;
    if (cible && appliquerErreurServeur(cible, erreur)) {
      this.etape.set(etape ? Number(etape) : 3);
      allerALaPremiereErreur(this.hote.nativeElement, this.injector);
    } else {
      this.notifications.erreur(erreur.message);
    }
  }

  /** Les catalogues cochés, l'un après l'autre ; l'entreprise reste enregistrée si l'un échoue. */
  private async installerDepart(): Promise<void> {
    const ordre = DEPARTS.map((d) => d.code).filter((code) => this.departs().includes(code));
    for (const depart of ordre) {
      try {
        const b = await appeler<{ nom: string; articles: number }>("installer_catalogue_depart", { depart });
        this.notifications.succes(
          selonNombre(b.articles, {
            one: $localize`Catalogue « ${b.nom}:nom: » installé : ${b.articles}:nombre: article.`,
            other: $localize`Catalogue « ${b.nom}:nom: » installé : ${b.articles}:nombre: articles.`,
          }),
        );
      } catch (e) {
        this.notifications.erreur(versErreurApp(e).message);
      }
    }
  }

  /**
   * Change la langue de l'interface et recharge la fenêtre. La société est encore vierge : ses
   * libellés par défaut (unités, moyens de paiement, modèles…) suivent la nouvelle langue (Rust).
   */
  protected async choisirLangue(langue: LangueDocument): Promise<void> {
    if (langue === this.langue || this.changementLangue()) return;
    this.changementLangue.set(true);
    try {
      await this.changer(langue);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
      this.changementLangue.set(false);
    }
  }

  protected async passer(): Promise<void> {
    await this.service.ignorerAssistant();
    await this.router.navigateByUrl("/tableau");
  }
}
