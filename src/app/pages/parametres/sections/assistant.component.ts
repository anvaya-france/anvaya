import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule } from "@angular/forms";

import { MODELES_GEMINI, ParametresClippy, VitesseSimulation } from "../../../core/clippy/clippy.model";
import { ClippyService } from "../../../core/clippy/clippy.service";
import { versErreurApp } from "../../../core/commande";
import { IconComponent } from "../../../shared/icon.component";
import { ChampComponent } from "../../../shared/ui/champ";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";

/**
 * Préférences › Assistant (Clippy) : clé API Gemini (stockée dans le gestionnaire d'identifiants
 * de Windows, jamais dans la base), choix du modèle et vitesse des simulations guidées.
 */
@Component({
  selector: "app-param-assistant",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent, SectionFormulaireComponent, BarreActionsComponent],
  template: `
    <form [formGroup]="form" (ngSubmit)="enregistrer()" novalidate class="space-y-8" data-clippy-param="formulaire">
      <app-section-formulaire
        titre="Connexion à l'API Google Gemini"
        i18n-titre
        description="Votre clé API reste enregistrée uniquement dans le gestionnaire d'identifiants de Windows : jamais dans la base SQLite ni dans vos sauvegardes."
        i18n-description
      >
        <div class="card grid gap-5 p-6 sm:grid-cols-6">
          <app-champ
            class="sm:col-span-6"
            libelle="Clé API Gemini"
            i18n-libelle
            [aide]="aideCle()"
          >
            <div class="flex gap-2">
              <input
                id="clippy-cle-api"
                type="password"
                class="input font-mono"
                formControlName="cleApi"
                autocomplete="new-password"
                [placeholder]="lus()?.cleEnregistree && !effacer() ? textes.cleEnregistree : 'AIza…'"
              />
              @if (lus()?.cleEnregistree && !effacer()) {
                <button
                  type="button"
                  class="btn btn-secondary whitespace-nowrap"
                  data-clippy-param="effacer-cle"
                  (click)="effacerCle()"
                  i18n="Bouton, supprime la clé API enregistrée"
                >
                  Supprimer
                </button>
              }
            </div>
          </app-champ>

          <app-champ
            class="sm:col-span-3"
            libelle="Modèle Gemini"
            i18n-libelle
            [aide]="modelesLus() ? textes.modelesDisponibles : textes.testerPourModeles"
          >
            <select id="clippy-modele" class="input" formControlName="modele" data-clippy-param="modele">
              @for (m of modeles(); track m.valeur) {
                <option [value]="m.valeur">{{ m.libelle }}</option>
              }
            </select>
          </app-champ>

          <app-champ class="sm:col-span-3" libelle="Rythme des simulations guidées" i18n-libelle>
            <select id="clippy-vitesse" class="input" formControlName="vitesse">
              <option value="normale" i18n="Rythme des simulations guidées">Automatique - rythme normal</option>
              <option value="rapide" i18n="Rythme des simulations guidées">Automatique - rapide</option>
              <option value="manuel" i18n="Rythme des simulations guidées ; « Suivant » est le bouton de Clippy">Pas à pas manuel (clic « Suivant »)</option>
            </select>
          </app-champ>
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Ce que Clippy envoie à Google"
        i18n-titre
        description="Seulement avec une clé API : sans clé, Clippy répond sur votre ordinateur et rien ne sort."
        i18n-description
      >
        <div class="card space-y-2 p-6 text-sm text-zinc-700" data-clippy-param="confidentialite">
          <p i18n>À chaque question, Clippy envoie à Google Gemini :</p>
          <ul class="list-disc space-y-1 pl-5">
            <li i18n="Élément d'une liste">votre question, telle que vous l'avez écrite ;</li>
            <li i18n="Élément d'une liste ; « Fiche client » est le titre d'écran affiché à la place d'un nom">
              la structure de l'écran affiché : titres, libellés des boutons, des liens et des champs. Les noms des clients et
              des documents sont remplacés par leur type (« Fiche client »), les montants, emails, téléphones et numéros
              (SIRET, IBAN) par des repères ;
            </li>
            <li i18n="Élément d'une liste">des compteurs (nombre de clients, de devis…), jamais de nom ni de montant.</li>
          </ul>
          <p i18n>Le contenu des champs que vous remplissez n'est jamais envoyé.</p>
          <p class="text-zinc-500" i18n>
            Avec une clé gratuite, Google peut utiliser les échanges pour améliorer ses services (conditions de l'API Gemini).
            Pour des questions sensibles, utilisez une clé d'un projet avec facturation activée.
          </p>
        </div>
      </app-section-formulaire>

      <app-barre-actions>
        <button
          type="button"
          class="btn btn-secondary"
          data-clippy-param="tester"
          [disabled]="envoi()"
          (click)="tester()"
        >
          <app-icon name="send" class="size-4" />
          <ng-container i18n>Tester la connexion</ng-container>
        </button>
        <button type="submit" class="btn btn-primary" [disabled]="envoi()">
          <app-icon name="check" class="size-4" />
          <ng-container i18n>Enregistrer</ng-container>
        </button>
      </app-barre-actions>
    </form>
  `,
})
export class AssistantParamComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(ClippyService);
  private readonly notifications = inject(NotificationService);

  /** Modèles lus pour la clé (« Tester la connexion »), sinon la liste de départ. */
  protected readonly modelesLus = signal<{ valeur: string; libelle: string }[] | null>(null);
  protected readonly lus = signal<ParametresClippy | null>(null);
  protected readonly modeles = computed(() => {
    const liste: { valeur: string; libelle: string }[] = [...(this.modelesLus() ?? MODELES_GEMINI)];
    // Le modèle enregistré reste choisi, même s'il n'est plus proposé.
    const actuel = this.lus()?.modele;
    if (actuel && !liste.some((m) => m.valeur === actuel)) liste.unshift({ valeur: actuel, libelle: actuel });
    return liste;
  });
  protected readonly effacer = signal(false);
  protected readonly textes = {
    cleEnregistree: $localize`:Exemple de champ, clé API masquée:•••••••••••• (enregistrée dans le coffre Windows)`,
    modelesDisponibles: $localize`Modèles disponibles pour votre clé.`,
    testerPourModeles: $localize`Cliquez sur « Tester la connexion » pour voir les modèles disponibles pour votre clé.`,
  };
  protected readonly envoi = signal(false);

  protected readonly form = new FormGroup({
    cleApi: new FormControl("", { nonNullable: true }),
    modele: new FormControl("gemini-2.5-flash", { nonNullable: true }),
    vitesse: new FormControl<VitesseSimulation>("normale", { nonNullable: true }),
  });

  constructor() {
    void this.charger();
  }

  protected aideCle(): string {
    if (this.effacer()) return $localize`La clé API sera supprimée du coffre Windows à l'enregistrement.`;
    if (this.lus()?.cleEnregistree) {
      return $localize`Laissez vide pour conserver la clé enregistrée, ou saisissez une nouvelle clé pour la remplacer.`;
    }
    return $localize`Créez une clé gratuite ou payante sur Google AI Studio (aistudio.google.com).`;
  }

  protected effacerCle(): void {
    this.effacer.set(true);
    this.form.controls.cleApi.setValue("");
    this.form.markAsDirty();
  }

  protected async enregistrer(): Promise<void> {
    effacerErreursServeur(this.form);
    this.envoi.set(true);
    try {
      const v = this.form.getRawValue();
      const maj = await this.service.enregistrerParametres({
        modele: v.modele,
        vitesse: v.vitesse,
        cleApi: v.cleApi.trim() || null,
        effacerCle: this.effacer(),
      });
      this.appliquer(maj);
      this.notifications.succes($localize`Réglages de Clippy enregistrés.`);
    } catch (e) {
      const err = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, err)) {
        this.notifications.erreur(err.message);
      }
    } finally {
      this.envoi.set(false);
    }
  }

  protected async tester(): Promise<void> {
    this.envoi.set(true);
    try {
      const v = this.form.getRawValue();
      const msg = await this.service.testerConnexion(v.modele, v.cleApi.trim() || undefined);
      this.notifications.succes(msg);
      // La clé fonctionne : les modèles qu'elle permet remplacent la liste de départ.
      const disponibles = await this.service.listerModeles(v.cleApi.trim() || undefined).catch(() => []);
      if (disponibles.length) this.modelesLus.set(disponibles);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty || this.effacer();
  }

  private async charger(): Promise<void> {
    const reg = await this.service.chargerParametres();
    this.appliquer(reg);
  }

  private appliquer(reg: ParametresClippy): void {
    this.lus.set(reg);
    this.effacer.set(false);
    this.form.reset({
      cleApi: "",
      modele: reg.modele,
      vitesse: reg.vitesse,
    });
  }
}
