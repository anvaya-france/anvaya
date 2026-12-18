import { ChangeDetectionStrategy, Component, ElementRef, afterNextRender, effect, inject, input, output, signal, viewChild } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { RouterLink } from "@angular/router";

import { versErreurApp } from "../../core/commande";
import {
  PreparationEnvoiPdp,
  RapportValidationPdp,
  ResultatAnnuairePdp,
  TransmissionPdp,
  classesBadgeEnvironnementPdp,
  libelleEnvironnementPdp,
  tailleFichier,
} from "../../core/pdp/pdp.model";
import { PdpService } from "../../core/pdp/pdp.service";
import { IconComponent } from "../icon.component";
import { NotificationService } from "../ui/notifications";

/**
 * Boîte de transmission électronique (Super PDP) d'une facture ou d'un avoir émis :
 * vérification annuaire français, pré-validation Factur-X EN 16931 et envoi direct du PDF figé.
 */
@Component({
  selector: "app-envoi-pdp",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule, RouterLink, IconComponent],
  template: `
    <dialog
      #dialogue
      class="m-auto w-[min(720px,95vw)] max-w-none rounded-xl border border-zinc-200 p-0 shadow-2xl outline-none backdrop:bg-zinc-950/50"
      aria-labelledby="envoi-pdp-titre"
      data-envoi-pdp
      (cancel)="$event.preventDefault(); fermer.emit()"
    >
      <div class="flex max-h-[90vh] flex-col">
        <header class="flex items-center gap-3 border-b border-zinc-200 px-5 py-4">
          <app-icon name="cloud-upload" class="size-5 text-brand-600" />
          <h2 id="envoi-pdp-titre" class="font-medium text-zinc-900" i18n>Envoyer via Super PDP</h2>
          @if (preparation()?.environnement; as env) {
            <span
              class="rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ring-inset"
              [class]="classesEnv(env)"
            >
              {{ libelleEnv(env) }}
            </span>
          }
          <button type="button" class="btn-icon ml-auto p-2" aria-label="Fermer" i18n-aria-label data-envoi-pdp="fermer" (click)="fermer.emit()">
            <app-icon name="x" class="size-5" />
          </button>
        </header>

        @if (preparation(); as p) {
          @if (!p.configure) {
            <div class="space-y-3 p-5 text-sm text-zinc-700" data-envoi-pdp="non-configure">
              <p i18n>La connexion à votre Plateforme Agréée (Super PDP) n'est pas encore configurée.</p>
              <p class="text-xs text-zinc-500" i18n>
                Renseignez votre <code>Client ID</code> et votre <code>Client Secret</code> Super PDP dans les préférences pour transmettre vos factures Factur-X.
              </p>
              <a routerLink="/parametres/pdp" class="btn btn-primary inline-flex" (click)="fermer.emit()" i18n>
                Configurer Super PDP (Préférences › Facture électronique)
              </a>
            </div>
          } @else {
            <div class="min-h-0 flex-1 space-y-4 overflow-y-auto p-5 text-sm">
              <!-- Résumé document & fichier Factur-X -->
              <div class="rounded-lg border border-zinc-200 bg-zinc-50/70 p-4">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <p class="font-medium text-zinc-900">{{ p.numero }} · {{ p.clientNom }}</p>
                    <p class="mt-0.5 text-xs text-zinc-600">
                      @if (p.adresseAcheteur) {
                        <ng-container i18n>Destinataire Peppol / PPF : <span class="font-mono font-medium text-zinc-900">{{ p.adresseAcheteur // i18n(ph="adresse") }}</span></ng-container>
                      } @else {
                        <span class="text-amber-700" i18n>SIRET client absent sur le document</span>
                      }
                      @if (p.societePdp) {
                        · <ng-container i18n>Émetteur PDP : <span class="font-medium text-zinc-800">{{ p.societePdp // i18n(ph="societe") }}</span></ng-container>
                      }
                    </p>
                  </div>
                  <span
                    class="inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ring-inset"
                    [class]="
                      p.facturxPresent
                        ? 'bg-emerald-50 text-emerald-800 ring-emerald-200'
                        : 'bg-rose-50 text-rose-800 ring-rose-200'
                    "
                  >
                    <app-icon name="file-check" class="size-3.5" />
                    @if (p.facturxPresent) {
                      <ng-container i18n>Factur-X EN 16931 figé</ng-container>
                    } @else {
                      <ng-container i18n>Factur-X absent</ng-container>
                    }
                  </span>
                </div>
                <p class="mt-2 flex items-center gap-1.5 text-xs text-zinc-500">
                  <app-icon name="file-text" class="size-3.5 text-zinc-400" />
                  <span>{{ p.fichierNom }}</span>
                  @if (p.fichierTaille > 0) {
                    <span>({{ taille(p.fichierTaille) }})</span>
                  }
                </p>
              </div>

              <!-- Avertissements -->
              @if (p.avertissements.length) {
                <div class="rounded-lg border border-amber-200 bg-amber-50 p-3.5 text-xs text-amber-900" role="note">
                  <ul class="list-disc space-y-1 pl-4">
                    @for (av of p.avertissements; track av) {
                      <li>{{ av }}</li>
                    }
                  </ul>
                </div>
              }

              <!-- Garde anti-doublon -->
              @if (p.dejaTransmis) {
                <div class="rounded-lg border border-amber-200 bg-amber-50/80 p-3.5 text-xs text-amber-950" data-envoi-pdp="doublon">
                  @if (p.derniereTransmission?.identifiantPdp; as idPdp) {
                    <p class="font-medium" i18n>
                      Ce document a déjà été transmis au PDP (ID Super PDP <span class="font-mono">#{{ idPdp // i18n(ph="identifiant") }}</span> ·
                      {{ p.derniereTransmission?.statutLibelle // i18n(ph="statut") }}).
                    </p>
                  } @else {
                    <p class="font-medium" i18n>Ce document a déjà été transmis au PDP.</p>
                  }
                  <label class="mt-2 flex cursor-pointer items-center gap-2">
                    <input type="checkbox" class="size-4 rounded border-amber-400" [(ngModel)]="forcerDoublon" name="forcerDoublon" />
                    <span i18n>Je confirme vouloir renvoyer ce document une nouvelle fois.</span>
                  </label>
                </div>
              }

              <!-- Contrôles préalables facultatifs -->
              <div class="flex flex-wrap gap-2">
                <button
                  type="button"
                  class="btn btn-secondary"
                  [disabled]="!p.clientSiren || verifAnnuaire() || envoi()"
                  data-envoi-pdp="verifier-annuaire"
                  (click)="verifierAnnuaire()"
                >
                  <app-icon name="search" class="size-4" />
                  @if (verifAnnuaire()) {
                    <ng-container i18n>Vérification annuaire…</ng-container>
                  } @else {
                    <ng-container i18n>Vérifier l'annuaire</ng-container>
                  }
                </button>
                <button
                  type="button"
                  class="btn btn-secondary"
                  [disabled]="!p.facturxPresent || validationEnCours() || envoi()"
                  data-envoi-pdp="valider"
                  (click)="validerFacturx()"
                >
                  <app-icon name="file-check" class="size-4" />
                  @if (validationEnCours()) {
                    <ng-container i18n>Validation Factur-X…</ng-container>
                  } @else {
                    <ng-container i18n>Valider avant envoi</ng-container>
                  }
                </button>
              </div>

              <!-- Résultat annuaire -->
              @if (annuaire(); as a) {
                <div
                  class="rounded-lg border p-3.5 text-xs"
                  [class]="a.actif ? 'border-emerald-200 bg-emerald-50 text-emerald-900' : 'border-amber-200 bg-amber-50 text-amber-900'"
                  data-envoi-pdp="resultat-annuaire"
                >
                  @if (a.actif) {
                    <p class="font-medium" i18n>Destinataire actif dans l'annuaire français ({{ a.siren // i18n(ph="siren") }}) :</p>
                    <ul class="mt-1.5 space-y-0.5">
                      @for (e of a.entrees; track e.identifiant) {
                        <li class="flex flex-wrap items-center gap-2">
                          <span class="font-mono font-medium">{{ e.identifiant }}</span>
                          @if (e.raisonSociale) {
                            <span>- {{ e.raisonSociale }}</span>
                          }
                          <span class="rounded-full px-1.5 py-0.5 text-[11px]" [class]="e.actif ? 'bg-emerald-100 text-emerald-800' : 'bg-zinc-200 text-zinc-700'">
                            @if (e.actif) {
                              <ng-container i18n="accord avec « adresse »|Adresse de l'annuaire">Actif</ng-container>
                            } @else {
                              <ng-container i18n="accord avec « adresse »|Adresse de l'annuaire">Inactif</ng-container>
                            }
                          </span>
                        </li>
                      }
                    </ul>
                  } @else if (a.trouve) {
                    <p class="font-medium" i18n>Entreprise trouvée dans l'annuaire ({{ a.siren // i18n(ph="siren") }}), mais aucune adresse n'est active.</p>
                  } @else {
                    <p class="font-medium" i18n>Aucune adresse trouvée dans l'annuaire français pour le SIREN {{ a.siren // i18n(ph="siren") }}.</p>
                    <p class="mt-0.5" i18n>L'envoi risque d'être refusé par le pré-contrôle si le destinataire n'est pas encore inscrit sur une plateforme.</p>
                  }
                </div>
              }

              <!-- Résultat pré-validation Schematron -->
              @if (validation(); as v) {
                <div
                  class="rounded-lg border p-3.5 text-xs"
                  [class]="v.valide ? 'border-emerald-200 bg-emerald-50 text-emerald-900' : 'border-rose-200 bg-rose-50 text-rose-900'"
                  data-envoi-pdp="resultat-validation"
                >
                  <div class="flex flex-wrap items-center justify-between gap-2">
                    @if (v.valide) {
                      <p class="font-medium" i18n>Factur-X conforme (validation Super PDP réussie)</p>
                    } @else {
                      <p class="font-medium" i18n>Anomalies détectées par le validateur Super PDP</p>
                    }
                    <span class="text-[11px] opacity-80" i18n
                      >{v.controlesEffectues, plural, one {{{ v.controlesEffectues // i18n(ph="nombre") }} contrôle · {{ v.dureeMs // i18n(ph="duree") }} ms} other {{{ v.controlesEffectues // i18n(ph="nombre") }} contrôles · {{ v.dureeMs // i18n(ph="duree") }} ms}}</span
                    >
                  </div>
                  @if (v.format || v.profil) {
                    <p class="mt-1 opacity-80"><ng-container i18n>Format : {{ v.format // i18n(ph="format") }}</ng-container> @if (v.profil) { · {{ v.profil }} }</p>
                  }
                  @if (v.erreur) {
                    <p class="mt-1 font-medium">{{ v.erreur }}</p>
                  }
                  @if (v.anomalies.length) {
                    <ul class="mt-2 list-disc space-y-1 pl-4">
                      @for (an of v.anomalies; track $index) {
                        <li>
                          @if (an.code) {
                            <span class="font-mono font-semibold">{{ an.code }}</span> :
                          }
                          {{ an.message }}
                          @if (an.validateur) {
                            <span class="opacity-70">({{ an.validateur }})</span>
                          }
                        </li>
                      }
                    </ul>
                  }
                </div>
              }

              <!-- Option pré-contrôle pour cet envoi -->
              <label class="flex cursor-pointer items-center gap-2 text-xs text-zinc-600">
                <input
                  type="checkbox"
                  class="size-3.5 rounded border-zinc-300"
                  [(ngModel)]="desactiverPrecontrole"
                  name="desactiverPrecontrole"
                />
                <span i18n>Désactiver le pré-contrôle annuaire pour cet envoi (<code>disable_pre_check</code>)</span>
              </label>
            </div>

            <footer class="flex justify-end gap-2 border-t border-zinc-200 px-5 py-4">
              <button type="button" class="btn btn-secondary" [disabled]="envoi()" (click)="fermer.emit()" i18n="bouton annuler|">Annuler</button>
              <button
                type="button"
                class="btn btn-primary"
                data-envoi-pdp="envoyer"
                [disabled]="!p.facturxPresent || envoi() || (p.dejaTransmis && !forcerDoublon)"
                (click)="transmettre()"
              >
                <app-icon name="send" class="size-4" />
                @if (envoi()) {
                  <ng-container i18n>Transmission…</ng-container>
                } @else {
                  <ng-container i18n>Transmettre à Super PDP</ng-container>
                }
              </button>
            </footer>
          }
        } @else {
          <p class="p-8 text-center text-sm text-zinc-500" i18n>Préparation de la transmission PDP…</p>
        }
      </div>
    </dialog>
  `,
})
export class EnvoiPdpComponent {
  private readonly service = inject(PdpService);
  private readonly notifications = inject(NotificationService);
  private readonly dialogue = viewChild.required<ElementRef<HTMLDialogElement>>("dialogue");

  readonly documentId = input.required<number>();
  readonly fermer = output<void>();
  readonly transmis = output<TransmissionPdp>();

  protected readonly preparation = signal<PreparationEnvoiPdp | null>(null);
  protected readonly annuaire = signal<ResultatAnnuairePdp | null>(null);
  protected readonly validation = signal<RapportValidationPdp | null>(null);
  protected readonly verifAnnuaire = signal(false);
  protected readonly validationEnCours = signal(false);
  protected readonly envoi = signal(false);

  protected forcerDoublon = false;
  protected desactiverPrecontrole = false;

  protected readonly libelleEnv = libelleEnvironnementPdp;
  protected readonly classesEnv = classesBadgeEnvironnementPdp;
  protected readonly taille = tailleFichier;

  constructor() {
    afterNextRender(() => this.dialogue().nativeElement.showModal());
    effect(() => void this.charger(this.documentId()));
  }

  private async charger(id: number): Promise<void> {
    try {
      const p = await this.service.preparerEnvoi(id);
      this.preparation.set(p);
      this.desactiverPrecontrole = p.desactiverPrecontrole;
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
      this.fermer.emit();
    }
  }

  protected async verifierAnnuaire(): Promise<void> {
    this.verifAnnuaire.set(true);
    try {
      this.annuaire.set(await this.service.verifierAnnuaire(this.documentId()));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.verifAnnuaire.set(false);
    }
  }

  protected async validerFacturx(): Promise<void> {
    this.validationEnCours.set(true);
    try {
      this.validation.set(await this.service.validerFacturx(this.documentId()));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.validationEnCours.set(false);
    }
  }

  protected async transmettre(): Promise<void> {
    this.envoi.set(true);
    try {
      const t = await this.service.envoyerDocument(this.documentId(), {
        forcerDoublon: this.forcerDoublon,
        desactiverPrecontrole: this.desactiverPrecontrole,
      });
      const statut = t.statutLibelle;
      this.notifications.succes(
        t.identifiantPdp
          ? $localize`Document transmis à Super PDP (#${t.identifiantPdp}:identifiant:) - ${statut}:statut:.`
          : $localize`Document transmis à Super PDP - ${statut}:statut:.`,
      );
      this.transmis.emit(t);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
