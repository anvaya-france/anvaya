import { ChangeDetectionStrategy, Component, DestroyRef, computed, effect, inject, input, signal } from "@angular/core";
import { ReactiveFormsModule } from "@angular/forms";
import { Subscription } from "rxjs";

import { ACTIVITES, vocabulaire } from "../../../core/parametres/activite";
import { FORMES_AVEC_CAPITAL, FORMES_JURIDIQUES, estIndividuelle, nomLegal } from "../../../core/parametres/parametres.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { compacter, siretValide, tvaFr } from "../../../core/validation/identifiants";
import { IconComponent } from "../../../shared/icon.component";
import { AutocompletionAdresseDirective } from "../../../shared/ui/autocompletion-adresse";
import { ChampComponent } from "../../../shared/ui/champ";
import { messageErreur } from "../../../shared/ui/erreurs";
import { FormulaireSociete, ligneQualification } from "./formulaire-societe";

/** Qualifications courantes du bâtiment, proposées à la saisie (étape G3). */
export const QUALIFICATIONS_CONNUES = [
  "RGE Qualibat",
  "Qualifelec",
  "RGE Qualifelec",
  "QualiPAC",
  "QualiSol",
  "QualiPV",
  "Qualibois",
  "Qualigaz",
  "Eco Artisan",
  "Handibat",
];

/**
 * Sections de la fiche entreprise, partagées par l'assistant de démarrage et
 * Préférences › Société. Chacune reçoit le même `FormGroup`.
 */

/** Suit les changements du formulaire sous forme de signal (pour les valeurs dérivées). */
function suivre(form: () => FormulaireSociete) {
  const version = signal(0);
  const destroy = inject(DestroyRef);
  let abonnement: Subscription | undefined;
  effect(() => {
    abonnement?.unsubscribe();
    abonnement = form().valueChanges.subscribe(() => version.update((v) => v + 1));
  });
  destroy.onDestroy(() => abonnement?.unsubscribe());
  return version;
}

@Component({
  selector: "app-societe-identite",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, ChampComponent],
  template: `
    <div class="grid gap-5 sm:grid-cols-2" [formGroup]="form()">
      <app-champ class="sm:col-span-2" libelle="Activité" [aide]="descriptionActivite()" requis>
        <select id="activite" class="input" formControlName="activite">
          @for (a of activites; track a.code) {
            <option [value]="a.code">{{ a.libelle }}</option>
          }
        </select>
      </app-champ>
      @if (travaux()) {
        <app-champ class="sm:col-span-2" libelle="Métier principal" aide="Propose le code APE, le catalogue de départ et le texte de gestion des déchets.">
          <select id="metier" class="input" formControlName="metier">
            <option value="">— À choisir —</option>
            @for (m of metiers(); track m.code) {
              <option [value]="m.code">{{ m.libelle }}</option>
            }
          </select>
        </app-champ>
        @if (form().controls.metier.value) {
          <fieldset class="sm:col-span-2" data-societe="autres-metiers">
            <legend class="label">Autres métiers <span class="font-normal text-zinc-500">(facultatif)</span></legend>
            <div class="grid gap-x-4 gap-y-2 sm:grid-cols-2 lg:grid-cols-3">
              @for (m of autresPossibles(); track m.code) {
                <label class="flex cursor-pointer items-center gap-2 text-sm text-zinc-700">
                  <input
                    type="checkbox"
                    class="size-4 accent-brand-600"
                    [checked]="autres().includes(m.code)"
                    [attr.data-autre-metier]="m.code"
                    (change)="basculerAutre(m.code)"
                  />
                  {{ m.libelle }}
                </label>
              }
            </div>
          </fieldset>
        }
      }
      <app-champ libelle="Forme juridique" requis>
        <select id="formeJuridique" class="input" formControlName="formeJuridique">
          @for (f of formes; track f.valeur) {
            <option [value]="f.valeur">{{ f.libelle }}</option>
          }
        </select>
      </app-champ>
      <app-champ
        [libelle]="individuelle() ? 'Nom et prénom de l\\'entrepreneur' : 'Raison sociale'"
        [aide]="individuelle() && nom() ? 'Sur vos documents : ' + nom() : null"
        requis
      >
        <input id="raisonSociale" class="input" formControlName="raisonSociale" autocomplete="off" />
      </app-champ>
      <app-champ libelle="Nom commercial (enseigne)" aide="Facultatif, affiché à côté du nom.">
        <input id="nomCommercial" class="input" formControlName="nomCommercial" autocomplete="off" />
      </app-champ>
      <app-champ libelle="Code APE" [aide]="aideApe()">
        <input id="codeApe" class="input font-mono uppercase" formControlName="codeApe" autocomplete="off" />
      </app-champ>
      <app-champ libelle="SIRET">
        <input id="siret" class="input font-mono" formControlName="siret" inputmode="numeric" autocomplete="off" />
      </app-champ>
      <app-champ
        libelle="N° de TVA intracommunautaire"
        [aide]="form().controls.regimeTva.value === 'franchise' && !suggestionTva() ? 'Facultatif en franchise de TVA.' : null"
      >
        <input id="tvaIntracom" class="input font-mono uppercase" formControlName="tvaIntracom" autocomplete="off" />
        @if (suggestionTva(); as suggestion) {
          <p aide class="champ-aide">
            Déduit du SIRET :
            <button
              type="button"
              class="font-mono font-medium text-brand-700 underline underline-offset-2"
              (click)="utiliser(suggestion)"
            >
              utiliser {{ suggestion }}
            </button>
          </p>
        }
      </app-champ>
      <app-champ libelle="Immatriculation" aide="Ex. « RCS Lyon 123 456 789 » ou « RM 69 123 456 789 ».">
        <input id="immatriculation" class="input" formControlName="immatriculation" autocomplete="off" />
      </app-champ>
      @if (avecCapital()) {
        <app-champ libelle="Capital social (€)">
          <input id="capital" type="number" min="0" step="0.01" class="input" formControlName="capital" />
        </app-champ>
      }
    </div>
  `,
})
export class SocieteIdentiteComponent {
  readonly form = input.required<FormulaireSociete>();
  private readonly parametres = inject(ParametresService);
  protected readonly formes = FORMES_JURIDIQUES;
  protected readonly activites = ACTIVITES;
  protected readonly metiers = this.parametres.metiers;
  private readonly version = suivre(this.form);
  protected readonly travaux = computed(() => (this.version(), this.form().controls.activite.value === "travaux"));
  protected readonly autres = computed(() => (this.version(), this.form().controls.autresMetiers.value));
  protected readonly autresPossibles = computed(() => {
    this.version();
    const principal = this.form().controls.metier.value;
    return this.metiers().filter((m) => m.code !== principal);
  });
  /** Le code APE est celui que suggère le métier principal. */
  protected readonly apeSuggere = computed(() => {
    this.version();
    const c = this.form().controls;
    const ape = this.metiers().find((m) => m.code === c.metier.value)?.codeApe;
    return !!ape && compacter(c.codeApe.value) === ape;
  });
  protected readonly aideApe = computed(() =>
    this.apeSuggere() ? "Suggéré d'après votre métier, modifiable." : "Ex. 43.32A (menuiserie), 47.41Z (informatique), 47.64Z (cycles).",
  );
  protected readonly descriptionActivite = computed(
    () => (this.version(), ACTIVITES.find((a) => a.code === this.form().controls.activite.value)?.description ?? null),
  );

  protected readonly individuelle = computed(() => (this.version(), estIndividuelle(this.form().controls.formeJuridique.value)));
  protected readonly avecCapital = computed(
    () => (this.version(), FORMES_AVEC_CAPITAL.includes(this.form().controls.formeJuridique.value)),
  );
  protected readonly nom = computed(() => {
    this.version();
    const c = this.form().controls;
    return nomLegal(c.raisonSociale.value, c.formeJuridique.value);
  });
  protected readonly suggestionTva = computed(() => {
    this.version();
    const c = this.form().controls;
    const siret = compacter(c.siret.value);
    return !compacter(c.tvaIntracom.value) && siretValide(siret) ? tvaFr(siret.slice(0, 9)) : null;
  });

  constructor() {
    void this.parametres.chargerMetiers();
    // La cohérence TVA ↔ SIRET est revérifiée quand le SIRET change.
    effect((nettoyage) => {
      const c = this.form().controls;
      const abonnement = c.siret.valueChanges.subscribe(() => c.tvaIntracom.updateValueAndValidity({ emitEvent: false }));
      nettoyage(() => abonnement.unsubscribe());
    });
    // Le métier principal choisi propose son code APE quand le champ est vide ou garde celui du
    // métier précédent ; il quitte la liste des autres métiers. Pas au chargement de la fiche
    // (contrôle non modifié par l'utilisateur).
    effect((nettoyage) => {
      const c = this.form().controls;
      let precedent = c.metier.value;
      const abonnement = c.metier.valueChanges.subscribe((metier) => {
        if (!c.metier.dirty) {
          precedent = metier;
          return;
        }
        const ape = (code: string) => this.metiers().find((m) => m.code === code)?.codeApe ?? null;
        const actuel = compacter(c.codeApe.value);
        const nouveau = ape(metier);
        if (nouveau && (!actuel || actuel === ape(precedent))) {
          c.codeApe.setValue(nouveau);
          c.codeApe.markAsDirty();
        }
        if (c.autresMetiers.value.includes(metier)) c.autresMetiers.setValue(c.autresMetiers.value.filter((m) => m !== metier));
        precedent = metier;
      });
      nettoyage(() => abonnement.unsubscribe());
    });
  }

  protected basculerAutre(code: string): void {
    const c = this.form().controls.autresMetiers;
    c.setValue(c.value.includes(code) ? c.value.filter((m) => m !== code) : [...c.value, code]);
    c.markAsDirty();
  }

  protected utiliser(tva: string): void {
    this.form().controls.tvaIntracom.setValue(tva);
    this.form().controls.tvaIntracom.markAsDirty();
  }
}

@Component({
  selector: "app-societe-coordonnees",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, ChampComponent, AutocompletionAdresseDirective],
  template: `
    <div class="grid gap-5 sm:grid-cols-6" [formGroup]="form()">
      <app-champ class="sm:col-span-6" libelle="Adresse du siège">
        <input
          id="adresseLigne1"
          class="input"
          formControlName="adresseLigne1"
          placeholder="N° et rue"
          autocomplete="off"
          appAutocompletionAdresse
          [groupeAdresse]="form()"
        />
      </app-champ>
      <app-champ class="sm:col-span-6" libelle="Complément d'adresse">
        <input id="adresseLigne2" class="input" formControlName="adresseLigne2" autocomplete="off" />
      </app-champ>
      <app-champ class="sm:col-span-2" libelle="Code postal">
        <input
          id="codePostal"
          class="input"
          formControlName="codePostal"
          autocomplete="off"
          appAutocompletionAdresse="codePostal"
          [groupeAdresse]="form()"
        />
      </app-champ>
      <app-champ class="sm:col-span-2" libelle="Ville">
        <input id="ville" class="input" formControlName="ville" autocomplete="off" />
      </app-champ>
      <app-champ class="sm:col-span-2" libelle="Pays">
        <input id="pays" class="input" formControlName="pays" autocomplete="off" />
      </app-champ>
      <app-champ class="sm:col-span-2" libelle="Téléphone">
        <input id="telephone" type="tel" class="input" formControlName="telephone" autocomplete="off" />
      </app-champ>
      <app-champ class="sm:col-span-2" libelle="Email">
        <input id="email" type="email" class="input" formControlName="email" autocomplete="off" />
      </app-champ>
      <app-champ class="sm:col-span-2" libelle="Site web">
        <input id="siteWeb" class="input" formControlName="siteWeb" autocomplete="off" />
      </app-champ>
    </div>
  `,
})
export class SocieteCoordonneesComponent {
  readonly form = input.required<FormulaireSociete>();

  constructor() {
    effect((nettoyage) => {
      const c = this.form().controls;
      const abonnement = c.pays.valueChanges.subscribe(() => c.codePostal.updateValueAndValidity({ emitEvent: false }));
      nettoyage(() => abonnement.unsubscribe());
    });
  }
}

@Component({
  selector: "app-societe-assurance",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, ChampComponent, IconComponent],
  template: `
    <div class="grid gap-5 sm:grid-cols-2" [formGroup]="form()">
      <app-champ [libelle]="vocabulaire().assureur" [aide]="vocabulaire().aideAssureur">
        <input id="assuranceNom" class="input" formControlName="assuranceNom" autocomplete="off" />
      </app-champ>
      <app-champ libelle="N° de contrat">
        <input id="assurancePolice" class="input" formControlName="assurancePolice" autocomplete="off" />
      </app-champ>
      <app-champ libelle="Adresse de l'assureur">
        <input id="assuranceAdresse" class="input" formControlName="assuranceAdresse" autocomplete="off" />
      </app-champ>
      <app-champ libelle="Couverture géographique" aide="Ex. « France métropolitaine ».">
        <input id="assuranceZone" class="input" formControlName="assuranceZone" autocomplete="off" />
      </app-champ>
      <app-champ libelle="Médiateur de la consommation" aide="Obligatoire si vous travaillez pour des particuliers.">
        <input id="mediateurNom" class="input" formControlName="mediateurNom" autocomplete="off" />
      </app-champ>
      <app-champ libelle="Site du médiateur">
        <input id="mediateurSite" class="input" formControlName="mediateurSite" autocomplete="off" />
      </app-champ>

      <div class="sm:col-span-2" formArrayName="qualifications" data-societe="qualifications">
        <p class="label">Qualifications</p>
        <p class="champ-aide mb-3">
          RGE, Qualibat, Qualifelec… imprimées au pied de vos devis et factures (les aides à la rénovation les demandent).
          Une qualification échue n'est plus imprimée.
        </p>
        <datalist id="qualifications-connues">
          @for (q of connues; track q) {
            <option [value]="q"></option>
          }
        </datalist>
        @for (ligne of lignes().controls; track ligne; let i = $index) {
          <div class="mb-3 grid gap-3 rounded-lg border border-zinc-200 p-3 sm:grid-cols-12" [formGroupName]="i" data-qualification>
            <app-champ class="sm:col-span-4" libelle="Nom" requis>
              <input [id]="'qualification-nom-' + i" class="input" formControlName="nom" list="qualifications-connues" autocomplete="off" />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="N°">
              <input [id]="'qualification-numero-' + i" class="input" formControlName="numero" autocomplete="off" />
            </app-champ>
            <app-champ class="sm:col-span-3" libelle="Domaine">
              <input [id]="'qualification-domaine-' + i" class="input" formControlName="domaine" placeholder="Ex. isolation" autocomplete="off" />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="Valable jusqu'au">
              <input [id]="'qualification-date-' + i" type="date" class="input" formControlName="valideJusquAu" />
            </app-champ>
            <div class="flex items-end sm:col-span-1">
              <button type="button" class="btn btn-secondary px-2" title="Retirer la qualification" aria-label="Retirer la qualification" (click)="retirer(i)">
                <app-icon name="trash" class="size-4" />
              </button>
            </div>
          </div>
        }
        @if (erreurQualifications(); as m) {
          <p class="champ-erreur mb-3" data-societe="erreur-qualifications">{{ m }}</p>
        }
        <button type="button" class="btn btn-secondary" data-societe="ajouter-qualification" (click)="ajouter()">
          <app-icon name="plus" class="size-4" />
          Ajouter une qualification
        </button>
      </div>
    </div>
  `,
})
export class SocieteAssuranceComponent {
  readonly form = input.required<FormulaireSociete>();
  private readonly version = suivre(this.form);
  protected readonly connues = QUALIFICATIONS_CONNUES;
  /** Décennale pour les travaux du bâtiment, RC Pro sinon (étape G2). */
  protected readonly vocabulaire = computed(() => (this.version(), vocabulaire(this.form().controls.activite.value)));
  protected readonly lignes = computed(() => (this.version(), this.form().controls.qualifications));
  /** Erreur renvoyée par Rust pour la liste (nom manquant, date invalide). */
  protected readonly erreurQualifications = computed(() => {
    this.version();
    const liste = this.form().controls.qualifications;
    return liste.hasError("serveur") ? messageErreur(liste.errors) : null;
  });

  protected ajouter(): void {
    this.form().controls.qualifications.push(ligneQualification());
    this.form().controls.qualifications.markAsDirty();
  }

  protected retirer(i: number): void {
    this.form().controls.qualifications.removeAt(i);
    this.form().controls.qualifications.markAsDirty();
  }
}

@Component({
  selector: "app-societe-fiscalite",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, ChampComponent],
  template: `
    <div class="grid gap-5" [formGroup]="form()">
      <fieldset class="grid gap-3 sm:grid-cols-2">
        <legend class="label">Régime de TVA</legend>
        <label
          class="flex cursor-pointer gap-3 rounded-lg border p-4"
          [class]="form().controls.regimeTva.value === 'normal' ? 'border-brand-500 bg-brand-50/50' : 'border-zinc-200'"
        >
          <input type="radio" class="mt-0.5 accent-brand-600" formControlName="regimeTva" value="normal" />
          <span>
            <span class="block text-sm font-medium text-zinc-900">Assujetti à la TVA</span>
            <span class="block text-sm text-zinc-500">Vous facturez la TVA (régime réel ou simplifié).</span>
          </span>
        </label>
        <label
          class="flex cursor-pointer gap-3 rounded-lg border p-4"
          [class]="form().controls.regimeTva.value === 'franchise' ? 'border-brand-500 bg-brand-50/50' : 'border-zinc-200'"
        >
          <input type="radio" class="mt-0.5 accent-brand-600" formControlName="regimeTva" value="franchise" />
          <span>
            <span class="block text-sm font-medium text-zinc-900">Franchise en base de TVA</span>
            <span class="block text-sm text-zinc-500">« TVA non applicable, art. 293 B du CGI » sur vos factures.</span>
          </span>
        </label>
      </fieldset>
      @if (form().controls.regimeTva.value === "normal") {
        <label class="flex cursor-pointer gap-3 rounded-lg border border-zinc-200 p-4">
          <input type="checkbox" class="mt-0.5 size-4 accent-brand-600" formControlName="tvaSurDebits" />
          <span>
            <span class="block text-sm font-medium text-zinc-900">Option pour le paiement de la TVA d'après les débits</span>
            <span class="block text-sm text-zinc-500">
              Pour les prestations et travaux, la TVA est due à l'encaissement, sauf si vous avez opté pour les débits.
              Cette option figure alors sur vos factures.
            </span>
          </span>
        </label>
      }
      <app-champ libelle="Identifiant créancier SEPA (ICS)" aide="Seulement si vous prélevez vos clients.">
        <input id="ics" class="input font-mono uppercase" formControlName="ics" autocomplete="off" />
      </app-champ>
    </div>
  `,
})
export class SocieteFiscaliteComponent {
  readonly form = input.required<FormulaireSociete>();
}
