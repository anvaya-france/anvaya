import { ChangeDetectionStrategy, Component, ElementRef, Injector, computed, inject, signal } from "@angular/core";
import { ReactiveFormsModule } from "@angular/forms";

import { ErreurApp, versErreurApp } from "../../../core/commande";
import { choisirFichierAOuvrir } from "../../../core/dialogues";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { IconComponent } from "../../../shared/icon.component";
import { allerALaPremiereErreur, appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";
import { creerFormulaireSociete, remplirSociete, versSociete } from "./formulaire-societe";
import {
  SocieteAssuranceComponent,
  SocieteCoordonneesComponent,
  SocieteFiscaliteComponent,
  SocieteIdentiteComponent,
} from "./sections-societe";

/** Préférences › Société : fiche de l'entreprise et mentions légales. */
@Component({
  selector: "app-param-societe",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    IconComponent,
    SectionFormulaireComponent,
    BarreActionsComponent,
    SocieteIdentiteComponent,
    SocieteCoordonneesComponent,
    SocieteAssuranceComponent,
    SocieteFiscaliteComponent,
  ],
  template: `
    @if (manquantes().length) {
      <div class="mb-6 rounded-xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" data-societe="manquantes">
        <p class="flex items-center gap-2 font-medium">
          <app-icon name="alert-circle" class="size-5 text-amber-600" />
          Mentions obligatoires manquantes sur vos devis et factures
        </p>
        <ul class="mt-2 flex flex-wrap gap-2 pl-7">
          @for (m of manquantes(); track m.champ) {
            <li>
              <button type="button" class="rounded-full bg-white px-3 py-1 ring-1 ring-amber-200 hover:ring-amber-400" (click)="aller(m.champ)">
                {{ m.libelle }}
              </button>
            </li>
          }
        </ul>
      </div>
    } @else if (charge()) {
      <div class="mb-6 flex items-center gap-2 rounded-xl border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-800" data-societe="complete">
        <app-icon name="check-circle" class="size-5 text-emerald-600" />
        Toutes les mentions obligatoires sont renseignées.
      </div>
    }

    <form [formGroup]="form" (ngSubmit)="enregistrer()" novalidate class="space-y-8">
      <app-section-formulaire titre="Identité" description="Nom, forme juridique et immatriculations.">
        <div class="card p-6"><app-societe-identite [form]="form" /></div>
      </app-section-formulaire>
      <app-section-formulaire titre="Coordonnées" description="Adresse du siège et moyens de contact.">
        <div class="card p-6"><app-societe-coordonnees [form]="form" /></div>
      </app-section-formulaire>
      <app-section-formulaire
        titre="Assurance, médiation et qualifications"
        description="L'assurance décennale ou RC Pro doit figurer sur les devis et factures du bâtiment ; les qualifications (RGE…) s'y impriment aussi."
      >
        <div class="card p-6"><app-societe-assurance [form]="form" /></div>
      </app-section-formulaire>
      <app-section-formulaire titre="TVA" description="Régime de TVA et option pour les débits.">
        <div class="card p-6"><app-societe-fiscalite [form]="form" /></div>
      </app-section-formulaire>
      <app-section-formulaire titre="Logo" description="Affiché sur vos documents et dans l'application. PNG, JPEG ou WebP, 1 Mo au plus.">
        <div class="card flex flex-wrap items-center gap-5 p-6">
          <div class="flex size-24 items-center justify-center overflow-hidden rounded-xl border border-dashed border-zinc-300 bg-zinc-50">
            @if (service.logo(); as logo) {
              <img [src]="logo" alt="Logo de l'entreprise" class="max-h-full max-w-full object-contain" data-societe="logo" />
            } @else {
              <app-icon name="building-2" class="size-8 text-zinc-300" />
            }
          </div>
          <div class="flex flex-wrap gap-2">
            <button type="button" class="btn btn-secondary" data-societe="choisir-logo" (click)="choisirLogo()">
              <app-icon name="upload" class="size-4" />
              {{ service.logo() ? "Changer le logo…" : "Choisir un logo…" }}
            </button>
            @if (service.logo()) {
              <button type="button" class="btn btn-secondary" (click)="supprimerLogo()">
                <app-icon name="trash" class="size-4" />
                Retirer
              </button>
            }
          </div>
        </div>
      </app-section-formulaire>

      <app-barre-actions>
        <button type="submit" class="btn btn-primary" [disabled]="envoi()">
          <app-icon name="check" class="size-4" />
          {{ envoi() ? "Enregistrement…" : "Enregistrer" }}
        </button>
      </app-barre-actions>
    </form>
  `,
})
export class SocieteComponent implements AvecModificationsNonEnregistrees {
  protected readonly service = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  private readonly hote = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly injector = inject(Injector);

  protected readonly form = creerFormulaireSociete();
  protected readonly envoi = signal(false);
  protected readonly charge = signal(false);
  protected readonly manquantes = computed(() => this.service.etat()?.mentionsManquantes ?? []);

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    try {
      remplirSociete(this.form, await this.service.lireSociete());
      if (!this.service.etat()) await this.service.chargerEssentiel();
      this.charge.set(true);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty;
  }

  protected aller(champ: string): void {
    const el = document.getElementById(champ);
    el?.scrollIntoView({ block: "center", behavior: "smooth" });
    el?.focus({ preventScroll: true });
  }

  protected async enregistrer(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) {
      allerALaPremiereErreur(this.hote.nativeElement, this.injector);
      return;
    }
    this.envoi.set(true);
    try {
      remplirSociete(this.form, await this.service.enregistrerSociete(versSociete(this.form)));
      this.notifications.succes("Les informations de l'entreprise sont enregistrées.");
    } catch (e) {
      const erreur = versErreurApp(e) as ErreurApp;
      if (appliquerErreurServeur(this.form, erreur)) allerALaPremiereErreur(this.hote.nativeElement, this.injector);
      else this.notifications.erreur(erreur.message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async choisirLogo(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: "Logo de l'entreprise",
      filtres: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    if (!chemin) return;
    try {
      await this.service.definirLogo(chemin);
      this.notifications.succes("Logo enregistré.");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimerLogo(): Promise<void> {
    await this.service.supprimerLogo();
  }
}
