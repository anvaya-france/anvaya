import { ChangeDetectionStrategy, ChangeDetectorRef, Component, ElementRef, OnInit, afterNextRender, inject, input, output, signal, viewChild } from "@angular/core";
import { FormsModule } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import { EtatDestination, ResultatTestDestination, SaisieDestination, SauvegardeService } from "../../core/sauvegarde.service";
import { NotificationService } from "../ui/notifications";

/**
 * Ajouter ou modifier une destination hors site FTPS ou SFTP (Paramètres › Sauvegarde). « Tester la
 * connexion » montre l'empreinte du serveur, que l'utilisateur confirme à la première connexion ;
 * rien ne part vers un serveur dont l'empreinte n'a pas été confirmée. Docs : docs/sauvegarde.md.
 */
@Component({
  selector: "app-dialogue-destination",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule],
  template: `
    <dialog
      #dialogue
      class="m-auto w-full max-w-xl rounded-xl border border-zinc-200 p-0 shadow-2xl outline-none backdrop:bg-zinc-950/50 backdrop:backdrop-blur-sm"
      aria-labelledby="destination-titre"
      data-destination="dialogue"
      (cancel)="$event.preventDefault(); fermer.emit()"
    >
      <form (ngSubmit)="enregistrer()">
        <div class="max-h-[75vh] space-y-4 overflow-y-auto p-6">
          <h2 id="destination-titre" class="text-base font-semibold text-zinc-900">
            @if (existante()) {
              <ng-container i18n="Titre du dialogue de modification d'une destination hors site">Modifier la destination</ng-container>
            } @else {
              <ng-container i18n="Titre du dialogue d'ajout d'une destination hors site">Nouvelle destination</ng-container>
            }
          </h2>
          <div class="grid gap-4 sm:grid-cols-2">
            <label class="block sm:col-span-2">
              <span class="label" i18n="Champ, nom d'une destination hors site">Nom</span>
              <input class="input" name="nom" maxlength="60" data-destination="nom" placeholder="ex. Cabinet Durand" i18n-placeholder [(ngModel)]="s.nom" />
            </label>
            <label class="block">
              <span class="label" i18n="Champ, protocole de transfert">Protocole</span>
              <select class="input" name="protocole" data-destination="protocole" [(ngModel)]="s.protocole" (ngModelChange)="test.set(null)">
                <option value="sftp" i18n="Protocole SFTP">SFTP (SSH)</option>
                <option value="ftps" i18n="Protocole FTPS">FTPS (FTP sur TLS)</option>
              </select>
            </label>
            @if (s.protocole === "ftps") {
              <label class="block">
                <span class="label" i18n="Champ, mode TLS du FTPS">Mode</span>
                <select class="input" name="ftpsImplicite" [(ngModel)]="s.ftpsImplicite">
                  <option [ngValue]="false" i18n="FTPS explicite">Explicite (port 21)</option>
                  <option [ngValue]="true" i18n="FTPS implicite">Implicite (port 990)</option>
                </select>
              </label>
            } @else {
              <div></div>
            }
            <label class="block">
              <span class="label" i18n="Champ, adresse du serveur">Serveur</span>
              <!-- i18n-ignorer : exemple d'adresse de serveur -->
              <input class="input font-mono text-xs" name="hote" data-destination="hote" placeholder="sftp.cabinet-durand.fr" [(ngModel)]="s.hote" (ngModelChange)="test.set(null)" />
            </label>
            <label class="block">
              <span class="label" i18n="Champ, port du serveur">Port</span>
              <input class="input" name="port" type="number" min="1" max="65535" [placeholder]="portParDefaut()" [(ngModel)]="s.port" />
            </label>
            <label class="block">
              <span class="label" i18n="Champ, identifiant de connexion au serveur">Identifiant</span>
              <input class="input" name="utilisateur" autocomplete="off" data-destination="utilisateur" [(ngModel)]="s.utilisateur" />
            </label>
            <label class="block">
              <span class="label" i18n="Champ, mot de passe du serveur">Mot de passe</span>
              <input
                class="input"
                name="motDePasse"
                type="password"
                autocomplete="new-password"
                data-destination="mot-de-passe"
                [placeholder]="existante()?.motDePasseEnregistre ? placeholderInchange : ''"
                [(ngModel)]="s.motDePasse"
              />
            </label>
            @if (s.protocole === "sftp") {
              <div class="sm:col-span-2">
                <span class="label" i18n="Champ, clé privée SSH">Clé privée (facultatif, à la place du mot de passe)</span>
                <div class="flex flex-wrap items-center gap-2">
                  <span class="min-w-0 flex-1 truncate font-mono text-xs text-zinc-600">{{ s.clePrivee || "-" }}</span>
                  <button type="button" class="btn btn-secondary text-xs" (click)="choisirCle()" i18n="Bouton qui choisit le fichier de clé privée">Choisir…</button>
                  @if (s.clePrivee) {
                    <button type="button" class="btn btn-secondary text-xs" (click)="s.clePrivee = null" i18n="Bouton qui retire la clé privée">Retirer</button>
                  }
                </div>
                @if (s.clePrivee) {
                  <input
                    class="input mt-2"
                    name="phraseCle"
                    type="password"
                    autocomplete="off"
                    placeholder="Phrase de la clé (si elle en a une)"
                    i18n-placeholder
                    [(ngModel)]="s.phraseCle"
                  />
                }
              </div>
            }
            <label class="block sm:col-span-2">
              <span class="label" i18n="Champ, dossier sur le serveur">Dossier sur le serveur</span>
              <input class="input font-mono text-xs" name="dossier" data-destination="dossier" placeholder="/anvaya" [(ngModel)]="s.dossier" />
            </label>
          </div>

          <fieldset class="space-y-2">
            <legend class="label" i18n="Ce qui part vers la destination">Ce qui part</legend>
            <label class="flex items-start gap-2 text-sm text-zinc-700">
              <input type="checkbox" name="sauvegardes" class="mt-0.5" data-destination="sauvegardes" [disabled]="!phrasePresente()" [(ngModel)]="s.sauvegardes" />
              <span>
                <span class="block font-medium text-zinc-900" i18n="Case, sauvegardes envoyées vers la destination">Sauvegardes de la base (toujours chiffrées)</span>
                @if (!phrasePresente()) {
                  <span class="block text-xs text-amber-800" i18n="Phrase secrète des sauvegardes hors site absente">
                    Créez d'abord la phrase secrète des sauvegardes hors site : fermez ce dialogue, puis « Chiffrement avant envoi » dans la section Google Drive de cette page.
                  </span>
                }
              </span>
            </label>
            <label class="flex items-start gap-2 text-sm text-zinc-700">
              <input type="checkbox" name="archives" class="mt-0.5" data-destination="archives" [(ngModel)]="s.archives" />
              <span>
                <span class="block font-medium text-zinc-900" i18n="Case, archives fiscales envoyées vers la destination">Archives fiscales</span>
                <span class="block text-xs text-zinc-500" i18n="Aide de la case archives fiscales">Signées et vérifiables : elles partent telles quelles, par exemple vers le serveur de votre comptable.</span>
              </span>
            </label>
            @if (s.sauvegardes) {
              <label class="block max-w-48">
                <span class="label" i18n="Champ, nombre de sauvegardes gardées sur le serveur">Sauvegardes gardées</span>
                <input class="input" name="conserver" type="number" min="1" max="50" [(ngModel)]="s.conserver" />
              </label>
            }
          </fieldset>

          @if (test(); as t) {
            @if (t.empreinte && !t.connue) {
              <div class="space-y-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900" data-destination="empreinte">
                <p i18n="Première connexion à un serveur">Première connexion à ce serveur. Vérifiez cette empreinte auprès de votre comptable ou de votre hébergeur avant de continuer :</p>
                <p class="font-mono text-xs break-all">{{ t.empreinte }}</p>
                <label class="flex items-center gap-2">
                  <input type="checkbox" name="empreinteConfirmee" [(ngModel)]="empreinteConfirmee" />
                  <ng-container i18n="Case qui confirme l'empreinte du serveur">J'ai vérifié cette empreinte : c'est bien ce serveur.</ng-container>
                </label>
              </div>
            } @else {
              <p class="rounded-lg border border-emerald-200 bg-emerald-50 p-3 text-sm text-emerald-800" data-destination="test-ok" i18n="Test de connexion réussi">
                Connexion réussie : le dossier est accessible en écriture.
              </p>
            }
          }
          @if (erreur(); as message) {
            <p class="rounded-lg border border-rose-200 bg-rose-50 p-3 text-sm text-rose-800" role="alert" data-destination="erreur">{{ message }}</p>
          }
        </div>
        <div class="flex flex-wrap justify-end gap-3 rounded-b-xl border-t border-zinc-200 bg-zinc-50 px-6 py-4">
          <button type="button" class="btn btn-secondary mr-auto" data-action="tester-destination" [disabled]="occupe()" (click)="tester()">
            @if (occupe()) {
              <ng-container i18n="Test de connexion en cours">Test en cours…</ng-container>
            } @else {
              <ng-container i18n="Bouton qui teste la connexion au serveur">Tester la connexion</ng-container>
            }
          </button>
          <button type="button" class="btn btn-secondary" (click)="fermer.emit()" i18n="bouton annuler|">Annuler</button>
          <button type="submit" class="btn btn-primary" data-action="enregistrer-destination" [disabled]="occupe()" i18n="Bouton qui enregistre la destination">Enregistrer</button>
        </div>
      </form>
    </dialog>
  `,
})
export class DialogueDestinationComponent implements OnInit {
  private readonly service = inject(SauvegardeService);
  private readonly notifications = inject(NotificationService);
  private readonly cd = inject(ChangeDetectorRef);

  /** La destination à modifier ; `null` pour en ajouter une. */
  readonly existante = input<EtatDestination | null>(null);
  /** La phrase secrète des sauvegardes hors site existe (sinon, pas de sauvegardes). */
  readonly phrasePresente = input(false);
  readonly fermer = output<void>();
  readonly enregistree = output<EtatDestination>();

  protected readonly placeholderInchange = $localize`:Mot de passe déjà enregistré:(inchangé)`;
  protected readonly test = signal<ResultatTestDestination | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly occupe = signal(false);
  protected empreinteConfirmee = false;
  protected s: SaisieDestination = {
    nom: "",
    protocole: "sftp",
    hote: "",
    ftpsImplicite: false,
    utilisateur: "",
    dossier: "/anvaya",
    sauvegardes: false,
    archives: true,
    conserver: 10,
  };

  private readonly dialogue = viewChild.required<ElementRef<HTMLDialogElement>>("dialogue");

  constructor() {
    afterNextRender(() => {
      const d = this.dialogue().nativeElement;
      // Le DOM des tests n'a pas toujours `showModal`.
      if (typeof d.showModal === "function") d.showModal();
      else d.setAttribute("open", "");
    });
  }

  ngOnInit(): void {
    const e = this.existante();
    if (e) {
      this.s = {
        id: e.id,
        nom: e.nom,
        protocole: e.protocole,
        hote: e.hote,
        port: e.port,
        ftpsImplicite: e.ftpsImplicite,
        utilisateur: e.utilisateur,
        dossier: e.dossier || "/",
        sauvegardes: e.sauvegardes,
        archives: e.archives,
        conserver: e.conserver,
        clePrivee: e.clePrivee,
        empreinteServeur: e.empreinteServeur,
      };
    } else {
      this.s.sauvegardes = this.phrasePresente();
    }
  }

  protected portParDefaut(): string {
    if (this.s.protocole === "sftp") return "22";
    return this.s.ftpsImplicite ? "990" : "21";
  }

  protected async choisirCle(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({ titre: $localize`:Titre de la boîte de dialogue:Clé privée SSH (format OpenSSH)`, filtres: [] });
    if (chemin) {
      this.s.clePrivee = chemin;
      this.cd.markForCheck();
    }
  }

  private saisie(): SaisieDestination {
    return { ...this.s, port: this.s.port || null, conserver: this.s.conserver || null };
  }

  protected async tester(): Promise<void> {
    this.occupe.set(true);
    this.erreur.set(null);
    this.test.set(null);
    this.empreinteConfirmee = false;
    try {
      this.test.set(await this.service.testerDestination(this.saisie()));
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.occupe.set(false);
    }
  }

  protected async enregistrer(): Promise<void> {
    const t = this.test();
    const saisie = this.saisie();
    if (t?.empreinte && !t.connue) {
      if (!this.empreinteConfirmee) {
        this.erreur.set($localize`:Empreinte du serveur à confirmer:Cochez « J'ai vérifié cette empreinte », ou annulez.`);
        return;
      }
      saisie.empreinteServeur = t.empreinte;
    }
    this.occupe.set(true);
    this.erreur.set(null);
    try {
      const d = await this.service.enregistrerDestination(saisie);
      this.notifications.succes($localize`:Destination hors site enregistrée:Destination « ${d.nom}:nom: » enregistrée.`);
      this.enregistree.emit(d);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.occupe.set(false);
    }
  }
}
