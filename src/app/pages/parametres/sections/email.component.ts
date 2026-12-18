import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormControl, FormGroup, FormsModule, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../../core/commande";
import { ModeEnvoiEmail, PREREGLAGES, ParametresEmail } from "../../../core/email/email.model";
import { EmailService } from "../../../core/email/email.service";
import { IconComponent } from "../../../shared/icon.component";
import { ChampComponent } from "../../../shared/ui/champ";
import { TexteMultilingueComponent } from "../../../shared/ui/texte-multilingue";
import { ConfirmationService } from "../../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";

/**
 * Préférences › Email : envoi via serveur SMTP classique ou via Microsoft Graph API
 * (Outlook / Microsoft 365 avec OAuth 2.0 PKCE). Les secrets (mot de passe SMTP ou jetons
 * Microsoft Graph) sont rangés dans le gestionnaire d'identifiants de Windows, jamais dans la base.
 */
@Component({
  selector: "app-param-email",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    FormsModule,
    ReactiveFormsModule,
    IconComponent,
    ChampComponent,
    TexteMultilingueComponent,
    SectionFormulaireComponent,
    BarreActionsComponent,
  ],
  template: `
    <form [formGroup]="form" (ngSubmit)="enregistrer()" novalidate class="space-y-8" data-email="formulaire">
      <app-section-formulaire
        titre="Serveur d'envoi"
        i18n-titre
        description="Choisissez un serveur SMTP classique ou connectez directement votre compte Outlook / Microsoft 365 via l'API Microsoft Graph."
        i18n-description
      >
        <div class="card divide-y divide-zinc-100">
          <!-- Sélecteur de méthode d'envoi -->
          <div class="flex flex-wrap items-center justify-between gap-3 bg-zinc-50/60 px-6 py-4">
            <span class="text-xs font-semibold tracking-wide text-zinc-500 uppercase" i18n>Méthode d'envoi</span>
            <div class="inline-flex rounded-lg border border-zinc-200 bg-white p-1" role="tablist" aria-label="Méthode d'envoi des emails" i18n-aria-label>
              <button
                type="button"
                role="tab"
                data-email-mode="smtp"
                [attr.aria-selected]="mode() === 'smtp'"
                class="rounded-md px-3 py-1.5 text-xs font-semibold transition-colors"
                [class]="mode() === 'smtp' ? 'bg-zinc-900 text-white shadow-2xs' : 'text-zinc-600 hover:text-zinc-900'"
                (click)="choisirMode('smtp')"
                i18n="Méthode d'envoi des emails"
              >
                Serveur SMTP
              </button>
              <button
                type="button"
                role="tab"
                data-email-mode="microsoft_graph"
                [attr.aria-selected]="mode() === 'microsoft_graph'"
                class="rounded-md px-3 py-1.5 text-xs font-semibold transition-colors"
                [class]="mode() === 'microsoft_graph' ? 'bg-blue-600 text-white shadow-2xs' : 'text-zinc-600 hover:text-zinc-900'"
                (click)="choisirMode('microsoft_graph')"
                i18n="Méthode d'envoi des emails"
              >
                Outlook / Microsoft 365 (Graph API)
              </button>
            </div>
          </div>

          @if (mode() === "smtp") {
            <div class="grid gap-5 p-6 sm:grid-cols-6">
              <app-champ class="sm:col-span-6" libelle="Messagerie" i18n-libelle="Fournisseur de messagerie (Gmail, OVH…)">
                <select id="email-prereglage" class="input" (change)="prereglage($any($event.target).value)">
                  <option value="" i18n="Fournisseur de messagerie">Autre (saisie manuelle)</option>
                  @for (p of prereglages; track p.nom) {
                    <option [value]="p.nom">{{ p.nom }}</option>
                  }
                </select>
              </app-champ>
              @if (conseil(); as c) {
                <div class="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-amber-200 bg-amber-50 px-3.5 py-2.5 text-xs text-amber-900 sm:col-span-6" role="note">
                  <span>{{ c }}</span>
                  @if (selectionOutlook()) {
                    <button
                      type="button"
                      class="shrink-0 rounded-md bg-blue-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-blue-700"
                      (click)="choisirMode('microsoft_graph')"
                      i18n
                    >
                      Utiliser Microsoft Graph
                    </button>
                  }
                </div>
              }
              <app-champ class="sm:col-span-3" libelle="Serveur" i18n-libelle="Serveur SMTP" aide="Ex. smtp.gmail.com, ssl0.ovh.net" i18n-aide>
                <input id="email-serveur" class="input" formControlName="serveur" autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-1" libelle="Port" i18n-libelle="Port réseau du serveur SMTP">
                <input id="email-port" type="number" class="input" formControlName="port" />
              </app-champ>
              <app-champ class="sm:col-span-2" libelle="Chiffrement" i18n-libelle>
                <select id="email-securite" class="input" formControlName="securite">
                  <option value="ssl">SSL / TLS (465)</option> <!-- i18n-ignorer : nom de protocole -->
                  <option value="starttls">STARTTLS (587)</option> <!-- i18n-ignorer : nom de protocole -->
                  <option value="aucune" i18n="Chiffrement SMTP">Aucun (serveur local)</option>
                </select>
              </app-champ>
              <app-champ class="sm:col-span-3" libelle="Identifiant" i18n-libelle="Identifiant du compte SMTP" aide="Souvent votre adresse email." i18n-aide>
                <input id="email-utilisateur" class="input" formControlName="utilisateur" autocomplete="off" />
              </app-champ>
              <app-champ class="sm:col-span-3" libelle="Mot de passe" i18n-libelle [aide]="aideMotDePasse()">
                <div class="flex gap-2">
                  <input
                    id="email-mot-de-passe"
                    type="password"
                    class="input"
                    formControlName="motDePasse"
                    autocomplete="new-password"
                    [placeholder]="lus()?.motDePasseEnregistre && !effacer() ? textes.motDePasseEnregistre : ''"
                  />
                  @if (lus()?.motDePasseEnregistre && !effacer()) {
                    <button type="button" class="btn btn-secondary whitespace-nowrap" data-email="effacer-mot-de-passe" (click)="effacerMotDePasse()" i18n="Bouton, supprime le mot de passe enregistré">Supprimer</button>
                  }
                </div>
              </app-champ>
            </div>
          } @else {
            <!-- Mode Outlook / Microsoft 365 via Microsoft Graph API -->
            <div class="divide-y divide-zinc-100" data-email="msgraph">
              @if (lus()?.microsoftGraph; as mg) {
                @if (mg.connecte) {
                  <div class="flex flex-wrap items-start justify-between gap-4 p-6">
                    <div class="min-w-0 space-y-1">
                      <div class="flex flex-wrap items-center gap-2">
                        <span class="inline-flex items-center gap-1.5 rounded-full bg-emerald-50 px-2.5 py-0.5 text-xs font-semibold text-emerald-700">
                          <span class="size-1.5 rounded-full bg-emerald-500"></span>
                          <ng-container i18n>Compte Outlook connecté</ng-container>
                        </span>
                        <span class="text-xs text-zinc-500" i18n="Identifiant du locataire Microsoft Entra ID">Tenant : <code class="font-mono text-zinc-700">{{ mg.tenantId // i18n(ph="tenant") }}</code></span>
                      </div>
                      <p class="text-sm font-semibold text-zinc-900">
                        @if (mg.compteNom || mg.compteEmail) {
                          {{ mg.compteNom || mg.compteEmail }}
                        } @else {
                          <ng-container i18n>Compte Microsoft</ng-container>
                        }
                        @if (mg.compteNom && mg.compteEmail) {
                          <span class="font-normal text-zinc-500">({{ mg.compteEmail }})</span>
                        }
                      </p>
                      <p class="text-xs text-zinc-500" i18n="« Éléments envoyés » est le dossier d'Outlook ; Mail.Send est un nom de permission">
                        Envoi via l'API Microsoft Graph (<code>Mail.Send</code>) · Copie automatique dans « Éléments envoyés » · Jetons stockés dans le coffre Windows.
                      </p>
                    </div>
                    <button
                      type="button"
                      class="btn btn-secondary text-rose-700 hover:bg-rose-50"
                      [disabled]="graphOccupe() || envoi()"
                      (click)="deconnecterOutlook()"
                      i18n="Bouton, déconnecte le compte Outlook"
                    >
                      Déconnecter
                    </button>
                  </div>
                } @else {
                  <div class="flex flex-wrap items-center justify-between gap-4 p-6">
                    <div class="flex items-start gap-3">
                      <span class="flex size-10 shrink-0 items-center justify-center rounded-xl bg-blue-50 text-blue-600">
                        <app-icon name="mail" class="size-5" />
                      </span>
                      <div class="space-y-1">
                        <p class="text-sm font-semibold text-zinc-900" i18n>Connecter Outlook / Microsoft 365</p>
                        <p class="max-w-xl text-xs leading-relaxed text-zinc-500" i18n="Mail.Send et User.Read sont des noms de permissions">
                          Authentification OAuth 2.0 PKCE directe (sans mot de passe SMTP, sans serveur intermédiaire).
                          anvaya demande uniquement les permissions <code class="rounded bg-zinc-100 px-1 py-0.5 font-mono text-[11px] text-zinc-700">Mail.Send</code> et
                          <code class="rounded bg-zinc-100 px-1 py-0.5 font-mono text-[11px] text-zinc-700">User.Read</code> (jamais d'accès à votre boîte de réception).
                        </p>
                        @if (mg.clientIdMasque) {
                          <p class="text-xs text-zinc-500" i18n="Application ID et Tenant sont des termes de Microsoft Entra ID">
                            Application ID prêt : <span class="font-mono text-zinc-700">{{ mg.clientIdMasque // i18n(ph="applicationId") }}</span>
                            · Tenant : <span class="font-mono text-zinc-700">{{ mg.tenantId // i18n(ph="tenant") }}</span>
                          </p>
                        }
                      </div>
                    </div>
                    <button
                      type="button"
                      class="btn bg-blue-600 text-white shadow-xs hover:bg-blue-700"
                      data-email="msgraph-connecter"
                      [disabled]="!mg.configure || graphOccupe() || envoi()"
                      (click)="connecterOutlook()"
                    >
                      <app-icon name="external-link" class="size-4" />
                      @if (graphOccupe()) {
                        <ng-container i18n>Connexion dans le navigateur…</ng-container>
                      } @else {
                        <ng-container i18n>Connecter avec Microsoft</ng-container>
                      }
                    </button>
                  </div>
                }

                <!-- Configuration Microsoft Entra ID (Application ID / Tenant) -->
                <details class="p-6" [open]="!mg.configure">
                  <summary class="cursor-pointer text-xs font-semibold tracking-wide text-zinc-600 uppercase select-none hover:text-zinc-900" i18n>
                    Configuration Microsoft Entra ID (Application ID · sans secret client)
                  </summary>
                  <div class="mt-4 space-y-4">
                    <p class="text-xs leading-relaxed text-zinc-500" i18n="Les termes en gras et en italique reprennent les libellés du portail Microsoft Entra ID dans la langue de l'utilisateur">
                      Dans le portail <strong>Microsoft Entra ID / Azure</strong> › <em>Inscriptions d'applications</em> ›
                      <strong>Nouvelle inscription</strong> : ajoutez une plateforme <em>Application mobile et de bureau</em>
                      avec l'URI de redirection <code class="rounded bg-zinc-100 px-1 py-0.5 font-mono text-[11px] text-zinc-700">http://localhost</code>,
                      autorisez les permissions déléguées Microsoft Graph <code>Mail.Send</code> et <code>User.Read</code>,
                      puis collez l'<strong>ID d'application (client)</strong> ci-dessous.
                    </p>
                    <div class="grid gap-4 sm:grid-cols-3">
                      <div class="sm:col-span-2">
                        <label class="label" for="msgraph-client-id" i18n>ID d'application (client) Entra ID</label>
                        <input
                          id="msgraph-client-id"
                          type="text"
                          class="input font-mono text-xs"
                          autocomplete="off"
                          [placeholder]="'xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx'"
                          [ngModel]="msClientId()"
                          [ngModelOptions]="{ standalone: true }"
                          (ngModelChange)="msClientId.set($event)"
                        />
                      </div>
                      <div>
                        <label class="label" for="msgraph-tenant-id" i18n>Tenant ID (locataire)</label>
                        <input
                          id="msgraph-tenant-id"
                          type="text"
                          class="input font-mono text-xs"
                          autocomplete="off"
                          [placeholder]="'common'"
                          [ngModel]="msTenantId()"
                          [ngModelOptions]="{ standalone: true }"
                          (ngModelChange)="msTenantId.set($event)"
                        />
                        <p class="champ-aide" i18n="« common » est une valeur technique, à garder"><code>common</code> = comptes perso &amp; pro.</p>
                      </div>
                    </div>
                    <div class="flex flex-wrap gap-2">
                      <button
                        type="button"
                        class="btn btn-secondary"
                        [disabled]="graphOccupe() || !msClientId().trim()"
                        (click)="enregistrerConfigOutlook()"
                        i18n
                      >
                        Enregistrer l'Application ID
                      </button>
                      @if (mg.configure && !mg.utiliseClientIntegre) {
                        <button
                          type="button"
                          class="btn btn-secondary text-rose-700 hover:bg-rose-50"
                          [disabled]="graphOccupe()"
                          (click)="effacerConfigOutlook()"
                          i18n
                        >
                          Effacer la configuration
                        </button>
                      }
                    </div>
                  </div>
                </details>
              }
            </div>
          }
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Expéditeur"
        i18n-titre
        description="Ce que vos clients voient, et la signature ajoutée aux messages ({signature} dans les modèles)."
        i18n-description="{signature} est le nom d'une variable, à garder"
      >
        <div class="card grid gap-5 p-6 sm:grid-cols-6">
          <app-champ class="sm:col-span-3" libelle="Nom affiché" i18n-libelle="Nom de l'expéditeur" aide="Vide : le nom de votre entreprise." i18n-aide>
            <input id="email-expediteur-nom" class="input" formControlName="expediteurNom" />
          </app-champ>
          <app-champ
            class="sm:col-span-3"
            libelle="Adresse d'expédition"
            i18n-libelle
            [aide]="mode() === 'microsoft_graph' ? textes.adresseOutlook : null"
          >
            <input id="email-expediteur" type="email" class="input" formControlName="expediteurEmail" />
          </app-champ>
          <app-champ class="sm:col-span-3" libelle="Adresse de réponse" i18n-libelle aide="Facultatif : si les réponses doivent arriver ailleurs." i18n-aide>
            <input id="email-repondre" type="email" class="input" formControlName="repondreA" />
          </app-champ>
          <label class="flex items-center gap-2 self-end pb-2 text-sm text-zinc-700 sm:col-span-3">
            <input type="checkbox" class="size-4 accent-brand-600" formControlName="copieAMoi" />
            <ng-container i18n>M'envoyer une copie de chaque envoi</ng-container>
          </label>
          <app-champ class="sm:col-span-6" libelle="Signature" i18n-libelle aide="Peut utiliser les variables des modèles, ex. {entreprise}, {telephone}." i18n-aide="{entreprise} et {telephone} sont des noms de variables, à garder">
            <app-texte-multilingue table="parametres_email" [ligneId]="1" champ="signature" [controle]="form.controls.signature" multiligne [lignes]="4">
              <textarea id="email-signature" rows="4" class="input resize-y" formControlName="signature"></textarea>
            </app-texte-multilingue>
          </app-champ>
        </div>
      </app-section-formulaire>

      <app-barre-actions>
        <button type="button" class="btn btn-secondary" data-email="tester" [disabled]="envoi() || graphOccupe()" (click)="tester()">
          <app-icon name="send" class="size-4" />
          <ng-container i18n>Envoyer un email de test</ng-container>
        </button>
        <button type="submit" class="btn btn-primary" [disabled]="envoi() || graphOccupe()">
          <app-icon name="check" class="size-4" />
          <ng-container i18n>Enregistrer</ng-container>
        </button>
      </app-barre-actions>
    </form>
  `,
})
export class EmailComponent implements AvecModificationsNonEnregistrees {
  private readonly service = inject(EmailService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly lus = signal<ParametresEmail | null>(null);
  protected readonly mode = signal<ModeEnvoiEmail>("smtp");
  protected readonly effacer = signal(false);
  protected readonly envoi = signal(false);
  protected readonly graphOccupe = signal(false);
  protected readonly conseil = signal<string | null>(null);
  protected readonly selectionOutlook = signal(false);
  protected readonly prereglages = PREREGLAGES;

  protected readonly msClientId = signal("");
  protected readonly msTenantId = signal("common");
  protected readonly textes = {
    motDePasseEnregistre: $localize`:Exemple de champ, mot de passe masqué:•••••••• (enregistré)`,
    adresseOutlook: $localize`Fournie automatiquement par votre compte Outlook connecté.`,
  };

  protected readonly form = new FormGroup({
    serveur: new FormControl("", { nonNullable: true }),
    port: new FormControl(587, { nonNullable: true, validators: [Validators.min(1), Validators.max(65535)] }),
    securite: new FormControl<ParametresEmail["securite"]>("starttls", { nonNullable: true }),
    utilisateur: new FormControl("", { nonNullable: true }),
    motDePasse: new FormControl("", { nonNullable: true }),
    expediteurNom: new FormControl("", { nonNullable: true }),
    expediteurEmail: new FormControl("", { nonNullable: true }),
    repondreA: new FormControl("", { nonNullable: true }),
    copieAMoi: new FormControl(true, { nonNullable: true }),
    signature: new FormControl("", { nonNullable: true }),
  });

  constructor() {
    void this.charger();
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty;
  }

  protected aideMotDePasse(): string {
    return $localize`:accord avec « mot de passe »|:Rangé dans le gestionnaire d'identifiants de Windows, jamais dans les sauvegardes.`;
  }

  private remplir(p: ParametresEmail): void {
    this.lus.set(p);
    this.mode.set(p.modeEnvoi === "microsoft_graph" ? "microsoft_graph" : "smtp");
    this.msTenantId.set(p.microsoftGraph?.tenantId || "common");
    this.effacer.set(false);
    this.form.reset({
      serveur: p.serveur ?? "",
      port: p.port,
      securite: p.securite,
      utilisateur: p.utilisateur ?? "",
      motDePasse: "",
      expediteurNom: p.expediteurNom ?? "",
      expediteurEmail: p.expediteurEmail ?? "",
      repondreA: p.repondreA ?? "",
      copieAMoi: p.copieAMoi,
      signature: p.signature,
    });
  }

  private async charger(): Promise<void> {
    if (this.service.disponible) this.remplir(await this.service.lireParametres());
  }

  protected choisirMode(nouveau: ModeEnvoiEmail): void {
    if (this.mode() === nouveau) return;
    this.mode.set(nouveau);
    this.form.markAsDirty();
  }

  protected prereglage(nom: string): void {
    const p = this.prereglages.find((x) => x.nom === nom);
    this.conseil.set(p?.conseil ?? null);
    this.selectionOutlook.set(nom.includes("Outlook"));
    if (!p) return;
    this.form.patchValue({ serveur: p.serveur, port: p.port, securite: p.securite });
    this.form.markAsDirty();
  }

  protected effacerMotDePasse(): void {
    this.effacer.set(true);
    this.form.controls.motDePasse.setValue("");
    this.form.markAsDirty();
  }

  protected async enregistrerConfigOutlook(): Promise<void> {
    const clientId = this.msClientId().trim();
    if (!clientId) return;
    this.graphOccupe.set(true);
    try {
      const maj = await this.service.enregistrerConfigMicrosoftGraph({
        clientId,
        tenantId: this.msTenantId().trim() || "common",
      });
      this.msClientId.set("");
      this.remplir({ ...maj, modeEnvoi: "microsoft_graph" });
      this.notifications.succes($localize`Application ID Microsoft Entra ID enregistré.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.graphOccupe.set(false);
    }
  }

  protected async effacerConfigOutlook(): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Effacer la configuration Outlook ?`,
      message: $localize`L'Application ID et les jetons Outlook enregistrés dans le coffre Windows seront supprimés.`,
      libelleConfirmer: $localize`:Bouton, efface la configuration:Effacer`,
      danger: true,
    });
    if (!ok) return;
    this.graphOccupe.set(true);
    try {
      const maj = await this.service.enregistrerConfigMicrosoftGraph({ effacerConfig: true });
      this.remplir({ ...maj, modeEnvoi: "microsoft_graph" });
      this.notifications.succes($localize`Configuration Microsoft Graph effacée.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.graphOccupe.set(false);
    }
  }

  protected async connecterOutlook(): Promise<void> {
    this.graphOccupe.set(true);
    try {
      const maj = await this.service.connecterMicrosoftGraph();
      this.remplir(maj);
      const qui = maj.microsoftGraph.compteEmail || maj.microsoftGraph.compteNom;
      this.notifications.succes(
        qui ? $localize`Connecté à Outlook / Microsoft 365 (${qui}:compte:).` : $localize`Connecté à Outlook / Microsoft 365 (votre compte Outlook).`,
      );
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.graphOccupe.set(false);
    }
  }

  protected async deconnecterOutlook(): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Déconnecter Outlook / Microsoft 365 ?`,
      message: $localize`Les jetons d'accès seront retirés du coffre Windows.`,
      libelleConfirmer: $localize`:Bouton, déconnecte le compte Outlook:Déconnecter`,
    });
    if (!ok) return;
    this.graphOccupe.set(true);
    try {
      const maj = await this.service.deconnecterMicrosoftGraph();
      this.remplir(maj);
      this.notifications.succes($localize`Compte Outlook déconnecté.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.graphOccupe.set(false);
    }
  }

  /** Enregistre ; renvoie faux si les réglages sont refusés. */
  protected async enregistrer(): Promise<boolean> {
    this.form.markAllAsTouched();
    const lus = this.lus();
    effacerErreursServeur(this.form);
    if (this.form.invalid || !lus) return false;
    const { motDePasse, ...v } = this.form.getRawValue();
    const nouveau = motDePasse !== "" ? motDePasse : this.effacer() ? "" : null;
    this.envoi.set(true);
    try {
      this.remplir(
        await this.service.enregistrerParametres(
          {
            ...lus,
            ...v,
            modeEnvoi: this.mode(),
            serveur: v.serveur.trim() || null,
            utilisateur: v.utilisateur.trim() || null,
            expediteurNom: v.expediteurNom.trim() || null,
            expediteurEmail: v.expediteurEmail.trim() || null,
            repondreA: v.repondreA.trim() || null,
          },
          nouveau,
        ),
      );
      this.notifications.succes($localize`Réglages d'envoi enregistrés.`);
      return true;
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
      return false;
    } finally {
      this.envoi.set(false);
    }
  }

  protected async tester(): Promise<void> {
    if (this.form.dirty && !(await this.enregistrer())) return;
    this.envoi.set(true);
    try {
      const a = await this.service.tester();
      this.notifications.succes($localize`Email de test envoyé à ${a}:adresse:.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
