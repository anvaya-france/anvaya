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
  imports: [DateAppPipe, FormsModule, IconComponent, PageHeaderComponent],
  template: `
    <app-page-header
      title="Sociétés"
      subtitle="Une base par société : chacune a ses clients, ses documents, sa comptabilité, ses réglages et ses sauvegardes."
    >
      <button type="button" class="btn btn-secondary" data-societes="ajouter" data-action="ajouter-societe-sauvegarde" [disabled]="occupe() || !!horsTauri" (click)="ajouter()">
        <app-icon name="upload" class="size-4" />
        Ajouter depuis une sauvegarde…
      </button>
      <button type="button" class="btn btn-primary" data-societes="creer" [disabled]="occupe() || !!horsTauri" (click)="ouvrirCreation()">
        <app-icon name="plus" class="size-4" />
        Nouvelle société…
      </button>
    </app-page-header>

    @if (horsTauri) {
      <div class="mb-6 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="note">
        <app-icon name="info" class="size-5 text-amber-600" />
        <p>Mode navigateur : {{ horsTauri }}</p>
      </div>
    }

    <ul class="card divide-y divide-zinc-100" data-societes="liste" aria-label="Sociétés">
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
                <span class="rounded-full bg-emerald-50 px-2 py-0.5 text-xs font-medium text-emerald-700 ring-1 ring-emerald-600/20">Ouverte</span>
              }
              @if (s.introuvable) {
                <span class="rounded-full bg-rose-50 px-2 py-0.5 text-xs font-medium text-rose-700 ring-1 ring-rose-600/20">Introuvable</span>
              }
            </p>
            <p class="mt-1 text-sm text-zinc-500">
              @if (s.siren) {
                SIREN {{ s.siren }} ·
              }
              @if (s.ouverteLe) {
                Ouverte le {{ s.ouverteLe | dateApp: "longueHeure" }}
              } @else {
                Jamais ouverte
              }
              @if (!s.introuvable) {
                · {{ tailleLisible(s.taille) }} ·
                @if (s.derniereSauvegarde; as d) {
                  dernière sauvegarde le {{ d | dateApp: "longue" }}
                } @else {
                  aucune sauvegarde
                }
              }
            </p>
            <p class="mt-0.5 truncate font-mono text-xs text-zinc-400" [title]="s.cheminBase">{{ s.cheminBase }}</p>
          </div>
          <div class="flex items-center gap-2">
            @if (!s.introuvable) {
              <button type="button" class="btn-icon p-2" aria-label="Afficher dans le dossier" (click)="afficherDansLeDossier(s.cheminBase)">
                <app-icon name="folder" class="size-4" />
              </button>
            }
            @if (!s.ouverte && !s.principale) {
              <button type="button" class="btn btn-secondary" data-action="retirer-societe" [attr.data-retirer]="s.id" [disabled]="occupe()" (click)="retirer(s)">
                Retirer…
              </button>
            }
            @if (!s.ouverte && !s.introuvable) {
              <button type="button" class="btn btn-primary" data-action="changer-societe" [attr.data-ouvrir]="s.id" [disabled]="occupe()" (click)="ouvrir(s)">
                Ouvrir
              </button>
            }
          </div>
        </li>
      }
    </ul>

    <p class="mt-4 max-w-3xl text-sm leading-relaxed text-zinc-500">
      Changer de société ferme celle qui est ouverte (avec une sauvegarde si elle a changé) et recharge {{ nom }}. Les mots de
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
          <h2 id="nouvelle-societe-titre" class="text-base font-semibold text-zinc-900">Nouvelle société</h2>
          <div>
            <label for="nouvelle-societe-nom" class="label">Nom</label>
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
            <legend class="label">Partir de</legend>
            <div class="mt-1 space-y-3">
              <label class="flex items-start gap-2.5 text-sm">
                <input type="radio" name="depart" value="vide" class="mt-0.5" data-depart-societe="vide" [ngModel]="depart()" (ngModelChange)="depart.set($event)" />
                <span>
                  <span class="font-medium text-zinc-900">Une société vide</span>
                  <span class="block text-zinc-500">L'assistant de démarrage demandera son identité, son exercice et proposera un catalogue de départ.</span>
                </span>
              </label>
              <label class="flex items-start gap-2.5 text-sm">
                <input type="radio" name="depart" value="catalogue" class="mt-0.5" data-depart-societe="catalogue" [ngModel]="depart()" (ngModelChange)="depart.set($event)" />
                <span>
                  <span class="font-medium text-zinc-900">Le catalogue et les réglages de « {{ societes.active()?.nom }} »</span>
                  <span class="block text-zinc-500">
                    Articles, ouvrages, produits configurables, catalogues fournisseurs et leurs fournisseurs, tarifs, règles de prix, TVA,
                    plan comptable, journaux, paiements, modèles d'email, relances, formats de numérotation. Ni clients, ni documents, ni
                    banques, ni comptabilité, ni connexions : l'assistant demandera son identité.
                  </span>
                </span>
              </label>
            </div>
          </fieldset>
          <label class="flex items-center gap-2 text-sm text-zinc-700">
            <input type="checkbox" name="ouvrir" [ngModel]="ouvrirApres()" (ngModelChange)="ouvrirApres.set($event)" />
            Ouvrir maintenant
          </label>
        </div>
        <div class="flex justify-end gap-3 rounded-b-xl border-t border-zinc-200 bg-zinc-50 px-6 py-4">
          <button type="button" class="btn btn-secondary" (click)="fermerCreation()">Annuler</button>
          <button type="submit" class="btn btn-primary" data-societes="valider" data-action="creer-societe" [disabled]="occupe()">
            {{ occupe() ? "Création…" : "Créer" }}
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
    this.creation.set(true);
  }

  protected fermerCreation(): void {
    this.creation.set(false);
  }

  protected async creer(): Promise<void> {
    if (this.occupe()) return;
    this.occupe.set(true);
    try {
      const { societe, copie } = await this.societes.creer(this.nomSaisi(), this.depart() === "catalogue");
      const complement = copie ? texteCopie(copie) : "";
      // Ouverte aussitôt : l'application se recharge ; sinon (ou si l'on reste sur l'écran), ajoutée à la liste.
      if (this.ouvrirApres() && (await this.societes.changer(societe.id, complement))) return;
      this.creation.set(false);
      this.notifications.succes(`« ${societe.nom} » ajoutée à la liste.${complement ? ` ${complement}` : ""}`);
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
      titre: "Ajouter une société depuis une sauvegarde",
      filtres: [{ name: `Sauvegarde ${NOM_APPLICATION}`, extensions: ["sqlite", "db"] }],
    });
    if (!chemin) return;
    this.occupe.set(true);
    try {
      const ajoutee = await this.societes.ajouterDepuisSauvegarde(chemin);
      this.notifications.succes(`« ${ajoutee.nom} » ajoutée à la liste.`, {
        libelle: "Ouvrir",
        executer: () => void this.ouvrir(ajoutee),
      });
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.occupe.set(false);
    }
  }

  protected async retirer(s: InfoSociete): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: `Retirer « ${s.nom} » de la liste ?`,
      message:
        "Son dossier est mis de côté dans Societes\\Retirees, rien n'est supprimé. Pour la remettre : « Ajouter depuis une sauvegarde… » avec le fichier anvaya.db de ce dossier.",
      libelleConfirmer: "Retirer",
      danger: true,
    });
    if (!ok) return;
    this.occupe.set(true);
    try {
      const destination = await this.societes.retirer(s.id);
      this.notifications.succes(
        destination ? `« ${s.nom} » retirée : son dossier est mis de côté dans Societes\\Retirees.` : `« ${s.nom} » retirée de la liste.`,
        destination ? { libelle: "Afficher", executer: () => void afficherDansLeDossier(destination) } : undefined,
      );
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.occupe.set(false);
    }
  }
}
