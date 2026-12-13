import { DatePipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule } from "@angular/forms";

import { versErreurApp } from "../../../core/commande";
import {
  ParametresPdp,
  ResultatTestPdp,
  classesBadgeEnvironnementPdp,
  libelleEnvironnementPdp,
} from "../../../core/pdp/pdp.model";
import { PdpService } from "../../../core/pdp/pdp.service";
import { IconComponent } from "../../../shared/icon.component";
import { ChampComponent } from "../../../shared/ui/champ";
import { ConfirmationService } from "../../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";

/**
 * Préférences › Facture électronique (PDP) : connexion OAuth 2.1 `client_credentials` vers
 * Super PDP (Plateforme Agréée). Le `client_secret` est stocké exclusivement dans le
 * gestionnaire d'identifiants de Windows, jamais dans `anvaya.db`.
 */
@Component({
  selector: "app-param-pdp",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DatePipe,
    ReactiveFormsModule,
    IconComponent,
    ChampComponent,
    SectionFormulaireComponent,
    BarreActionsComponent,
  ],
  template: `
    <form [formGroup]="form" (ngSubmit)="enregistrer()" novalidate class="space-y-8" data-pdp="formulaire">
      <app-section-formulaire
        titre="Plateforme Agréée (Super PDP)"
        description="Transmettez directement vos factures et avoirs Factur-X EN 16931 sur le réseau de facturation électronique français et Peppol."
      >
        <div class="card divide-y divide-zinc-100">
          <!-- En-tête fournisseur & statut -->
          <div class="flex flex-wrap items-center justify-between gap-3 bg-zinc-50/70 px-6 py-4">
            <div class="flex items-center gap-2.5">
              <span class="flex size-8 items-center justify-center rounded-lg bg-brand-50 text-brand-700 ring-1 ring-brand-200/70">
                <app-icon name="cloud-upload" class="size-4" />
              </span>
              <div>
                <p class="text-sm font-semibold text-zinc-900">Super PDP (API v1.beta)</p>
                <p class="text-xs text-zinc-500">Authentification OAuth 2.1 · Client Credentials</p>
              </div>
            </div>
            <div class="flex flex-wrap items-center gap-2">
              @if (etat()?.societe; as s) {
                <span
                  class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ring-inset"
                  [class]="classesEnv(s.environnement)"
                  data-pdp="environnement"
                >
                  {{ libelleEnv(s.environnement) }}
                </span>
              }
              <span
                class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ring-inset"
                [class]="
                  etat()?.configure
                    ? 'bg-emerald-50 text-emerald-800 ring-emerald-200'
                    : 'bg-zinc-100 text-zinc-600 ring-zinc-200'
                "
                data-pdp="statut"
              >
                {{ etat()?.configure ? "Configuré" : "Non configuré" }}
              </span>
            </div>
          </div>

          <!-- Guide rapide Super PDP -->
          <div class="bg-sky-50/50 px-6 py-4 text-xs text-zinc-700">
            <p class="font-semibold text-zinc-900">Démarrage rapide (Bac à sable ou Production)</p>
            <ol class="mt-1.5 list-decimal space-y-1 pl-4 text-zinc-600">
              <li>Connectez-vous à votre espace Super PDP (<strong>superpdp.tech</strong>), puis ouvrez <strong>Applications › Nouvelle application</strong>.</li>
              <li>Choisissez l'entreprise concernée (bac à sable ou production) et copiez le <code>client_id</code> et le <code>client_secret</code> affichés une seule fois.</li>
              <li>Enregistrez-les ci-dessous puis cliquez sur <strong>Tester la connexion</strong> : anvaya détecte automatiquement s'il s'agit du bac à sable ou de la production.</li>
            </ol>
          </div>

          <!-- Identifiants -->
          <div class="grid gap-5 p-6 sm:grid-cols-6">
            <app-champ class="sm:col-span-6" libelle="Client ID Super PDP">
              <input
                id="pdp-client-id"
                class="input font-mono text-sm"
                formControlName="clientId"
                autocomplete="off"
                placeholder="ex. 4b9c1f2e-..."
                data-pdp="client-id"
              />
            </app-champ>

            <app-champ class="sm:col-span-6" libelle="Client Secret Super PDP">
              <div class="flex flex-wrap gap-2">
                <input
                  id="pdp-client-secret"
                  type="password"
                  class="input min-w-0 flex-1 font-mono text-sm"
                  formControlName="clientSecret"
                  autocomplete="new-password"
                  [placeholder]="
                    etat()?.secretEnregistre
                      ? '•••••••••••• (enregistré dans le coffre Windows - laisser vide pour conserver)'
                      : 'Collez votre Client Secret'
                  "
                  data-pdp="client-secret"
                />
                @if (etat()?.secretEnregistre) {
                  <button
                    type="button"
                    class="btn btn-secondary text-rose-700"
                    [disabled]="envoi()"
                    data-pdp="effacer-secret"
                    (click)="effacerSecret()"
                  >
                    <app-icon name="trash" class="size-4" />
                    Effacer
                  </button>
                }
              </div>
              <p class="mt-1.5 flex items-center gap-1.5 text-xs text-zinc-500">
                <app-icon name="lock" class="size-3.5 text-zinc-400" />
                Stocké uniquement dans le Gestionnaire d'identifiants de Windows, jamais dans la base ni les sauvegardes.
              </p>
            </app-champ>

            <div class="sm:col-span-6">
              <label class="flex cursor-pointer items-start gap-2.5 text-sm text-zinc-700">
                <input
                  type="checkbox"
                  class="mt-0.5 size-4 rounded border-zinc-300 text-brand-600 focus:ring-brand-500"
                  formControlName="desactiverPrecontrole"
                  data-pdp="desactiver-precontrole"
                />
                <span>
                  <span class="font-medium text-zinc-900">Désactiver le pré-contrôle annuaire synchrone à l'envoi</span>
                  <span class="block text-xs text-zinc-500">
                    Décoché par défaut (recommandé). Cocher uniquement pour certains essais en bac à sable lorsque l'adresse du destinataire n'est pas encore inscrite dans l'annuaire Peppol.
                  </span>
                </span>
              </label>
            </div>
          </div>

          <!-- Carte société vérifiée / résultat du test -->
          @if (etat()?.societe; as s) {
            <div class="space-y-3 bg-zinc-50/50 px-6 py-4 text-sm" data-pdp="societe">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="flex items-center gap-2 font-medium text-zinc-900">
                  <app-icon name="building-2" class="size-4 text-zinc-500" />
                  <span>{{ s.nomLegal }}</span>
                  @if (s.nomCommercial && s.nomCommercial !== s.nomLegal) {
                    <span class="text-zinc-500">({{ s.nomCommercial }})</span>
                  }
                </div>
                <span class="text-xs text-zinc-500">Vérifié le {{ s.verifieLe | date: "d MMM y, HH:mm" }}</span>
              </div>
              <p class="text-xs text-zinc-600">
                SIREN Super PDP : <span class="font-mono font-medium text-zinc-900">{{ s.siren }}</span>
                · Environnement : <strong class="text-zinc-900">{{ libelleEnv(s.environnement) }}</strong>
                @if (etat()?.sirenLocal; as local) {
                  · SIREN anvaya : <span class="font-mono font-medium text-zinc-900">{{ local }}</span>
                }
              </p>
              @if (avertissementSiren(); as av) {
                <div class="flex items-start gap-2 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-900" role="note">
                  <app-icon name="alert-circle" class="mt-0.5 size-4 shrink-0 text-amber-600" />
                  <span>{{ av }}</span>
                </div>
              }
            </div>
          }
        </div>
      </app-section-formulaire>

      <app-barre-actions>
        <button
          type="button"
          class="btn btn-secondary"
          [disabled]="!etat()?.configure || testEnCours() || envoi()"
          data-pdp="tester"
          (click)="tester()"
        >
          <app-icon name="check-circle" class="size-4" />
          {{ testEnCours() ? "Test en cours…" : "Tester la connexion" }}
        </button>
        <button type="submit" class="btn btn-primary" [disabled]="envoi()" data-pdp="enregistrer">
          {{ envoi() ? "Enregistrement…" : "Enregistrer" }}
        </button>
      </app-barre-actions>
    </form>
  `,
})
export class PdpParamComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(PdpService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly etat = signal<ParametresPdp | null>(null);
  protected readonly envoi = signal(false);
  protected readonly testEnCours = signal(false);
  protected readonly dernierTest = signal<ResultatTestPdp | null>(null);

  protected readonly libelleEnv = libelleEnvironnementPdp;
  protected readonly classesEnv = classesBadgeEnvironnementPdp;

  protected readonly form = new FormGroup({
    clientId: new FormControl("", { nonNullable: true }),
    clientSecret: new FormControl("", { nonNullable: true }),
    desactiverPrecontrole: new FormControl(false, { nonNullable: true }),
  });

  constructor() {
    void this.charger();
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty;
  }

  protected avertissementSiren(): string | null {
    const test = this.dernierTest();
    if (test?.avertissement) return test.avertissement;
    const e = this.etat();
    if (!e?.societe) return null;
    if (!e.sirenLocal) {
      return "Votre SIRET n'est pas encore renseigné dans Préférences › Société.";
    }
    if (e.sirenLocal !== e.societe.siren) {
      return `Le SIREN Super PDP (${e.societe.siren}) diffère du SIREN de votre société (${e.sirenLocal}). Normal en bac à sable avec une société fictive ; vérifiez avant la production.`;
    }
    return null;
  }

  private appliquer(p: ParametresPdp): void {
    this.etat.set(p);
    this.form.reset({
      clientId: p.clientId ?? "",
      clientSecret: "",
      desactiverPrecontrole: p.desactiverPrecontrole,
    });
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    try {
      this.appliquer(await this.service.lireParametres());
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async enregistrer(): Promise<void> {
    effacerErreursServeur(this.form);
    this.envoi.set(true);
    try {
      const v = this.form.getRawValue();
      const res = await this.service.enregistrerParametres({
        clientId: v.clientId.trim() || null,
        clientSecret: v.clientSecret.trim() ? v.clientSecret.trim() : null,
        desactiverPrecontrole: v.desactiverPrecontrole,
      });
      this.dernierTest.set(null);
      this.appliquer(res);
      this.notifications.succes("Réglages Super PDP enregistrés.");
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
    if (this.form.dirty) {
      await this.enregistrer();
      if (!this.etat()?.configure) return;
    }
    this.testEnCours.set(true);
    try {
      const res = await this.service.testerConnexion();
      this.dernierTest.set(res);
      this.appliquer(await this.service.lireParametres());
      this.notifications.succes(
        `Connexion Super PDP réussie (${res.societe.nomLegal} · ${libelleEnvironnementPdp(res.societe.environnement)}).`,
      );
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.testEnCours.set(false);
    }
  }

  protected async effacerSecret(): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Effacer le Client Secret Super PDP ?",
      message: "Le secret sera supprimé du Gestionnaire d'identifiants de Windows. Vous devrez en saisir un nouveau pour transmettre des factures.",
      libelleConfirmer: "Effacer le secret",
      danger: true,
    });
    if (!ok) return;
    this.envoi.set(true);
    try {
      this.dernierTest.set(null);
      this.appliquer(await this.service.effacerSecret());
      this.notifications.succes("Client Secret supprimé du coffre Windows.");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
