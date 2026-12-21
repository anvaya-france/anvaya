import { ChangeDetectionStrategy, Component, ElementRef, effect, inject, signal, viewChild } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router } from "@angular/router";

import { NOM_APPLICATION } from "../../core/application";
import { MESSAGE_HORS_TAURI, baseDisponible, versErreurApp } from "../../core/commande";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import { afficherDansLeDossier } from "../../core/externe";
import { tailleLisible } from "../../core/sauvegarde.service";
import { InfoSociete, SocietesService } from "../../core/societes/societes.service";
import { texteCopie } from "../../core/societes/texte-copie";
import { initiales } from "../../core/utils";
import { CaseHorodatageComponent } from "../../shared/conformite/case-horodatage";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

/**
 * Paramètres › Sociétés (phase 14) : une base par société. Ouvrir une autre société, en créer une,
 * en ajouter une depuis une sauvegarde (venue d'un autre ordinateur), en retirer une de la liste.
 */
@Component({
  selector: "app-societes",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, FormsModule, IconComponent, PageHeaderComponent, CaseHorodatageComponent],
  template: `
    <app-page-header
      title="Sociétés"
      i18n-title="société de l'utilisateur|"
      subtitle="Une base par société : chacune a ses clients, ses documents, sa comptabilité, ses réglages et ses sauvegardes."
      i18n-subtitle
    >
      <button type="button" class="btn btn-secondary" data-societes="ajouter" data-action="ajouter-societe-sauvegarde" [disabled]="occupe() || !!horsTauri" (click)="ajouter()">
        <app-icon name="upload" class="size-4" />
        <ng-container i18n>Ajouter depuis une sauvegarde…</ng-container>
      </button>
      <button type="button" class="btn btn-primary" data-societes="creer" [disabled]="occupe() || !!horsTauri" (click)="ouvrirCreation()">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="société de l'utilisateur|">Nouvelle société…</ng-container>
      </button>
    </app-page-header>

    @if (horsTauri) {
      <div class="mb-6 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="note">
        <app-icon name="info" class="size-5 text-amber-600" />
        <p i18n>Mode navigateur : {{ horsTauri // i18n(ph="message") }}</p>
      </div>
    }

    <ul class="card divide-y divide-zinc-100" data-societes="liste" aria-label="Sociétés" i18n-aria-label="société de l'utilisateur|">
      @for (s of societes.liste(); track s.id) {
        <li class="flex flex-wrap items-center gap-4 p-5" [attr.data-societe-ligne]="s.id">
          @if (s.logo) {
            <img
              [src]="s.logo"
              alt=""
              class="size-10 shrink-0 rounded-full border bg-white object-contain p-0.5"
              [class]="s.ouverte ? 'border-zinc-900' : 'border-zinc-200'"
              data-societes="logo-ligne"
            />
          } @else {
            <span
              class="flex size-10 shrink-0 items-center justify-center rounded-full text-sm font-semibold"
              [class]="s.ouverte ? 'bg-zinc-900 text-white' : 'bg-zinc-100 text-zinc-600'"
            >
              {{ initiales(s.nom) || "?" }}
            </span>
          }
          <div class="min-w-0 flex-1">
            <p class="flex flex-wrap items-center gap-2">
              <span class="truncate font-medium text-zinc-900" data-societes="nom-ligne">{{ s.nom }}</span>
              @if (s.ouverte) {
                <span class="rounded-full bg-emerald-50 px-2 py-0.5 text-xs font-medium text-emerald-700 ring-1 ring-emerald-600/20" i18n="accord avec « société »|">Ouverte</span>
              }
              @if (s.introuvable) {
                <span class="rounded-full bg-rose-50 px-2 py-0.5 text-xs font-medium text-rose-700 ring-1 ring-rose-600/20" i18n="accord avec « société »|">Introuvable</span>
              }
            </p>
            <p class="mt-1 text-sm text-zinc-500">
              @if (s.siren) {
                <ng-container i18n>SIREN {{ s.siren // i18n(ph="siren") }}</ng-container> ·
              }
              @if (s.ouverteLe) {
                <ng-container i18n="accord avec « société »|">Ouverte le {{ s.ouverteLe | dateApp: "longueHeure" // i18n(ph="date") }}</ng-container>
              } @else {
                <ng-container i18n="accord avec « société »|">Jamais ouverte</ng-container>
              }
              @if (!s.introuvable) {
                · {{ tailleLisible(s.taille) }} ·
                @if (s.derniereSauvegarde; as d) {
                  <ng-container i18n>dernière sauvegarde le {{ d | dateApp: "longue" // i18n(ph="date") }}</ng-container>
                } @else {
                  <ng-container i18n>aucune sauvegarde</ng-container>
                }
              }
            </p>
            <p class="mt-0.5 truncate font-mono text-xs text-zinc-400" [title]="s.cheminBase">{{ s.cheminBase }}</p>
          </div>
          <div class="flex items-center gap-2">
            @if (!s.introuvable) {
              <button type="button" class="btn-icon p-2" aria-label="Afficher dans le dossier" i18n-aria-label (click)="afficherDansLeDossier(s.cheminBase)">
                <app-icon name="folder" class="size-4" />
              </button>
            }
            @if (!s.ouverte && !s.principale) {
              <button type="button" class="btn btn-secondary" data-action="retirer-societe" [attr.data-retirer]="s.id" [disabled]="occupe()" (click)="retirer(s)" i18n>
                Retirer…
              </button>
            }
            @if (!s.ouverte && !s.introuvable) {
              <button type="button" class="btn btn-primary" data-action="changer-societe" [attr.data-ouvrir]="s.id" [disabled]="occupe()" (click)="ouvrir(s)" i18n>
                Ouvrir
              </button>
            }
          </div>
        </li>
      }
    </ul>

    <p class="mt-4 max-w-3xl text-sm leading-relaxed text-zinc-500" i18n>
      Changer de société ferme celle qui est ouverte (avec une sauvegarde si elle a changé) et recharge {{ nom // i18n(ph="application") }}. Les mots de
      passe (e-mail, Super PDP, Google Drive) sont propres à chaque société ; la clé de Clippy est commune. Retirer une société
      met son dossier de côté sans rien supprimer : pour la remettre, « Ajouter depuis une sauvegarde… » avec le fichier
      anvaya.db de ce dossier.
    </p>

    <dialog
      #dialogue
      class="m-auto w-full max-w-md rounded-xl border border-zinc-200 p-0 shadow-2xl outline-none backdrop:bg-zinc-950/50 backdrop:backdrop-blur-sm"
      aria-labelledby="nouvelle-societe-titre"
      data-societes="dialogue"
      (cancel)="$event.preventDefault(); fermerCreation()"
    >
      <form (ngSubmit)="creer()">
        <div class="space-y-4 p-6">
          <h2 id="nouvelle-societe-titre" class="text-base font-semibold text-zinc-900" i18n="société de l'utilisateur|">Nouvelle société</h2>
          <div>
            <label for="nouvelle-societe-nom" class="label" i18n>Nom</label>
            <input
              #champNom
              id="nouvelle-societe-nom"
              name="nom"
              class="input"
              maxlength="100"
              autocomplete="off"
              [ngModel]="nomSaisi()"
              (ngModelChange)="nomSaisi.set($event); erreur.set(null)"
              [attr.aria-invalid]="!!erreur()"
            />
            @if (erreur(); as e) {
              <p class="mt-1.5 text-sm text-rose-600" role="alert">{{ e }}</p>
            }
          </div>
          <fieldset>
            <legend class="label" i18n>Partir de</legend>
            <div class="mt-1 space-y-3">
              <label class="flex items-start gap-2.5 text-sm">
                <input type="radio" name="depart" value="vide" class="mt-0.5" data-depart-societe="vide" [ngModel]="depart()" (ngModelChange)="depart.set($event)" />
                <span>
                  <span class="font-medium text-zinc-900" i18n>Une société vide</span>
                  <span class="block text-zinc-500" i18n>L'assistant de démarrage demandera son identité, son exercice et proposera un catalogue de départ.</span>
                </span>
              </label>
              <label class="flex items-start gap-2.5 text-sm">
                <input type="radio" name="depart" value="catalogue" class="mt-0.5" data-depart-societe="catalogue" [ngModel]="depart()" (ngModelChange)="depart.set($event)" />
                <span>
                  <span class="font-medium text-zinc-900" i18n>Le catalogue et les réglages de « {{ societes.active()?.nom // i18n(ph="societe") }} »</span>
                  <span class="block text-zinc-500" i18n>
                    Articles, ouvrages, produits configurables, catalogues fournisseurs et leurs fournisseurs, tarifs, règles de prix, TVA,
                    plan comptable, journaux, paiements, modèles d'email, relances, formats de numérotation. Ni clients, ni documents, ni
                    banques, ni comptabilité, ni connexions : l'assistant demandera son identité.
                  </span>
                </span>
              </label>
            </div>
          </fieldset>
          <label class="flex items-start gap-2 text-sm text-zinc-700">
            <input type="checkbox" name="essai" class="mt-0.5" data-societes="essai" [ngModel]="essai()" (ngModelChange)="essai.set($event)" />
            <span>
              <span class="block font-medium text-zinc-900" i18n="Case de la création d'une société">Société d'essai</span>
              <span class="block text-zinc-500" i18n="Aide de la case société d'essai">Pour vous former : ses pièces sont marquées comme des essais et rien ne part vers la plateforme de facturation électronique. Ce choix est définitif.</span>
            </span>
          </label>
          @if (!essai()) {
            <app-case-horodatage [actif]="horodatage()" (actifChange)="horodatage.set($event)" />
          }
          <label class="flex items-center gap-2 text-sm text-zinc-700">
            <input type="checkbox" name="ouvrir" [ngModel]="ouvrirApres()" (ngModelChange)="ouvrirApres.set($event)" />
            <ng-container i18n>Ouvrir maintenant</ng-container>
          </label>
        </div>
        <div class="flex justify-end gap-3 rounded-b-xl border-t border-zinc-200 bg-zinc-50 px-6 py-4">
          <button type="button" class="btn btn-secondary" (click)="fermerCreation()" i18n="bouton annuler|">Annuler</button>
          <button type="submit" class="btn btn-primary" data-societes="valider" data-action="creer-societe" [disabled]="occupe()">
            @if (occupe()) {
              <ng-container i18n>Création…</ng-container>
            } @else {
              <ng-container i18n>Créer</ng-container>
            }
          </button>
        </div>
      </form>
    </dialog>
  `,
})
export class SocietesComponent {
  protected readonly societes = inject(SocietesService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);

  protected readonly horsTauri = baseDisponible ? null : MESSAGE_HORS_TAURI;
  protected readonly nom = NOM_APPLICATION;
  protected readonly occupe = signal(false);
  protected readonly creation = signal(false);
  protected readonly nomSaisi = signal("");
  protected readonly ouvrirApres = signal(true);
  /** Société d'essai (« mode école », conformité anti-fraude) : définitif. */
  protected readonly essai = signal(false);
  /** Horodatage du journal chez un tiers : coché par défaut, jamais pour une société d'essai. */
  protected readonly horodatage = signal(true);
  /** Partir d'une société vide, ou du catalogue et des réglages de la société ouverte (étape 14B). */
  protected readonly depart = signal<"vide" | "catalogue">("vide");
  protected readonly erreur = signal<string | null>(null);
  protected readonly initiales = initiales;
  protected readonly tailleLisible = tailleLisible;
  protected readonly afficherDansLeDossier = afficherDansLeDossier;

  private readonly dialogue = viewChild.required<ElementRef<HTMLDialogElement>>("dialogue");
  private readonly champNom = viewChild.required<ElementRef<HTMLInputElement>>("champNom");

  constructor() {
    void this.charger();
    // « Nouvelle société… » du menu de la barre du haut : /societes?nouvelle=1.
    if (this.route.snapshot.queryParamMap.get("nouvelle")) {
      this.creation.set(true);
      void this.router.navigate([], { queryParams: {}, replaceUrl: true });
    }
    effect(() => {
      const d = this.dialogue().nativeElement;
      if (this.creation() && !d.open) {
        d.showModal();
        setTimeout(() => this.champNom().nativeElement.focus());
      } else if (!this.creation() && d.open) {
        d.close();
      }
    });
  }

  private async charger(): Promise<void> {
    if (!baseDisponible) return;
    try {
      await this.societes.lister();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected ouvrirCreation(): void {
    this.nomSaisi.set("");
    this.erreur.set(null);
    this.ouvrirApres.set(true);
    this.depart.set("vide");
    this.essai.set(false);
    this.horodatage.set(true);
    this.creation.set(true);
  }

  protected fermerCreation(): void {
    this.creation.set(false);
  }

  protected async creer(): Promise<void> {
    if (this.occupe()) return;
    this.occupe.set(true);
    try {
      const { societe, copie } = await this.societes.creer(this.nomSaisi(), this.depart() === "catalogue", this.essai(), !this.essai() && this.horodatage());
      const complement = copie ? texteCopie(copie) : "";
      // Ouverte aussitôt : l'application se recharge ; sinon (ou si l'on reste sur l'écran), ajoutée à la liste.
      if (this.ouvrirApres() && (await this.societes.changer(societe.id, complement))) return;
      this.creation.set(false);
      const message = $localize`:accord avec « société »|:« ${societe.nom}:nom: » ajoutée à la liste.`;
      this.notifications.succes(complement ? `${message} ${complement}` : message);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (erreur.champ === "nom") {
        this.erreur.set(erreur.message);
      } else {
        this.notifications.erreur(erreur.message);
      }
    } finally {
      this.occupe.set(false);
    }
  }

  protected async ouvrir(s: InfoSociete): Promise<void> {
    this.occupe.set(true);
    try {
      await this.societes.changer(s.id);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.occupe.set(false);
    }
  }

  protected async ajouter(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: $localize`Ajouter une société depuis une sauvegarde`,
      filtres: [{ name: $localize`Sauvegarde ${NOM_APPLICATION}:application:`, extensions: ["sqlite", "db"] }],
    });
    if (!chemin) return;
    this.occupe.set(true);
    try {
      const ajoutee = await this.societes.ajouterDepuisSauvegarde(chemin);
      this.notifications.succes($localize`:accord avec « société »|:« ${ajoutee.nom}:nom: » ajoutée à la liste.`, {
        libelle: $localize`Ouvrir`,
        executer: () => void this.ouvrir(ajoutee),
      });
      // Deux bases pour une même société : la conformité anti-fraude le note ; l'utilisateur le sait.
      if (ajoutee.memeSirenQue) {
        this.notifications.info(
          $localize`:accord avec « société »|Avertissement après l'ajout d'une sauvegarde:« ${ajoutee.nom}:nom: » a le même SIREN que « ${ajoutee.memeSirenQue}:autre: » : deux bases pour une même société. N'enregistrez des ventes et des règlements que dans l'une des deux.`,
        );
      }
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.occupe.set(false);
    }
  }

  protected async retirer(s: InfoSociete): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Retirer « ${s.nom}:nom: » de la liste ?`,
      message: $localize`:accord avec « société »|:Son dossier est mis de côté dans Societes\\Retirees, rien n'est supprimé. Pour la remettre : « Ajouter depuis une sauvegarde… » avec le fichier anvaya.db de ce dossier.`,
      libelleConfirmer: $localize`Retirer`,
      danger: true,
    });
    if (!ok) return;
    this.occupe.set(true);
    try {
      const destination = await this.societes.retirer(s.id);
      this.notifications.succes(
        destination
          ? $localize`:accord avec « société »|:« ${s.nom}:nom: » retirée : son dossier est mis de côté dans Societes\\Retirees.`
          : $localize`:accord avec « société »|:« ${s.nom}:nom: » retirée de la liste.`,
        destination ? { libelle: $localize`Afficher`, executer: () => void afficherDansLeDossier(destination) } : undefined,
      );
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.occupe.set(false);
    }
  }
}
