import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { versErreurApp } from "../../core/commande";
import { ModeleResume } from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { ExempleDisponible, ProduitConfigurable } from "../../core/configurateur/configurateur.model";
import { ConfigurateurService } from "../../core/configurateur/configurateur.service";
import { choisirFichierAEnregistrer, choisirFichierAOuvrir, FiltreFichier } from "../../core/dialogues";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { selonNombre } from "../../core/i18n/pluriel";

const FILTRES: FiltreFichier[] = [{ name: $localize`:Filtre de la fenêtre de choix d'un fichier:Modèle du configurateur`, extensions: ["json"] }];

/** Éléments du bilan d'un export : « 1 question », « 3 articles » (0 et 1 au singulier en français). */
const nombreQuestions = (n: number) =>
  selonNombre(n, { one: $localize`:Bilan d'un export de modèle:${n}:nombre: question`, other: $localize`:Bilan d'un export de modèle:${n}:nombre: questions` });
const nombreArticles = (n: number) =>
  selonNombre(n, { one: $localize`:Bilan d'un export de modèle:${n}:nombre: article`, other: $localize`:Bilan d'un export de modèle:${n}:nombre: articles` });
const nombreImages = (n: number) =>
  selonNombre(n, { one: $localize`:Bilan d'un export de modèle:${n}:nombre: image`, other: $localize`:Bilan d'un export de modèle:${n}:nombre: images` });

/** Bibliothèque › Configurateur › Produits configurables (`/configurateur`, étape C6) ; partage des modèles (C6b-2). */
@Component({
  selector: "app-produits-configurables",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <app-page-header title="Produits configurables" i18n-title subtitle="Articles fabriqués sur mesure : questions par étapes, dessin, prix et délai calculés à chaque choix." i18n-subtitle>
      <a routerLink="/configurateur/modeles/nouveau" class="btn btn-primary" data-configurateur="nouveau-modele">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="modèle de configuration|Bouton qui crée un modèle de configuration">Nouveau modèle</ng-container>
      </a>
      <button type="button" class="btn btn-secondary" data-configurateur="importer" [disabled]="envoi()" (click)="importer()">
        <app-icon name="upload" class="size-4" />
        <ng-container i18n>Importer un modèle…</ng-container>
      </button>
      @if (exemplesAInstaller().length) {
        <details class="relative" data-configurateur="exemples">
          <summary class="btn btn-secondary cursor-pointer list-none">
            <app-icon name="plus" class="size-4" />
            <ng-container i18n="Menu qui ajoute un modèle d'exemple">Ajouter un exemple</ng-container>
            <app-icon name="chevron-down" class="size-4" />
          </summary>
          <div class="absolute right-0 z-20 mt-1 w-64 rounded-lg border border-zinc-200 bg-white p-1 shadow-lg">
            @for (x of exemplesAInstaller(); track x.exemple) {
              <button
                type="button"
                class="block w-full rounded-md px-3 py-2 text-left text-sm text-zinc-800 hover:bg-zinc-100"
                [attr.data-exemple]="x.exemple"
                [disabled]="envoi()"
                (click)="installerExemple(x)"
              >
                {{ x.nom }}
              </button>
            }
          </div>
        </details>
      }
    </app-page-header>

    @if (erreur(); as m) {
      <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ m }}</p>
      </div>
    }

    @if (produits().length) {
      <div class="card overflow-x-auto">
        <table class="data-table" data-configurateur="produits">
          <thead>
            <tr>
              <th i18n="Colonne de la liste des produits configurables">Article</th>
              <th i18n="Colonne de la liste des produits configurables, modèle de configuration">Modèle</th>
              <th i18n="Colonne de la liste des produits configurables, version publiée du modèle">Publication</th>
              <th class="text-right" i18n="Colonne, nombre d'étapes d'un modèle">Étapes</th>
              <th class="text-right" i18n="Colonne, nombre de questions d'un modèle">Questions</th>
              <th><span class="sr-only" i18n="Colonne des boutons d'une liste">Actions</span></th>
            </tr>
          </thead>
          <tbody>
            @for (p of produits(); track p.articleId) {
              <tr [attr.data-produit]="p.code">
                <td>
                  <a [routerLink]="['/bibliotheque', p.articleId]" class="font-medium text-zinc-900 hover:text-brand-700 hover:underline">{{ p.designation }}</a>
                  <span class="ml-1 font-mono text-xs text-zinc-400">{{ p.code }}</span>
                  @if (p.statut === "archive") {
                    <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs text-zinc-600" i18n="accord avec « article »|">Archivé</span>
                  }
                </td>
                <td>
                  {{ p.modeleNom }} <span class="font-mono text-xs text-zinc-400">{{ p.modeleCode }}</span>
                  @if (!p.modeleActif) {
                    <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs text-zinc-600" i18n="accord avec « modèle »|">Désactivé</span>
                  }
                </td>
                <td [attr.data-publication]="p.code" [class]="p.version === null ? 'text-zinc-500' : 'text-zinc-900'">
                  @if (p.version === null) {
                    <ng-container i18n="accord avec « modèle »|Modèle de configuration jamais publié">Jamais publié</ng-container>
                  } @else {
                    <ng-container i18n="Version publiée d'un modèle de configuration">Version {{ p.version // i18n(ph="numero") }}</ng-container>
                  }
                </td>
                <td class="text-right tabular-nums">{{ p.etapes }}</td>
                <td class="text-right tabular-nums">{{ p.questions }}</td>
                <td class="text-right">
                  <a class="btn btn-primary" [routerLink]="['/bibliotheque', p.articleId, 'configurer']" [attr.data-essayer]="p.code" i18n="Bouton qui essaie un produit configurable">Essayer</a>
                </td>
              </tr>
            }
          </tbody>
        </table>
      </div>
    } @else if (!chargement()) {
      <div class="card p-8 text-center text-sm text-zinc-500" data-configurateur="vide" i18n>
        Aucun produit configurable pour l'instant. Créez un modèle, puis choisissez-le dans « Modèle de configuration » de la fiche d'un
        article ; ou ajoutez l'exemple « Fenêtre bois sur mesure ».
      </div>
    }

    @if (modeles().length) {
      <h2 class="mt-8 mb-3 text-lg font-semibold text-zinc-900" i18n="modèle de configuration|Modèles de configuration">Modèles</h2>
      <div class="card overflow-x-auto">
        <table class="data-table" data-configurateur="modeles">
          <thead>
            <tr>
              <th i18n="Colonne de la liste des modèles de configuration">Modèle</th>
              <th class="text-right" i18n="Colonne, nombre d'étapes d'un modèle">Étapes</th>
              <th class="text-right" i18n="Colonne, nombre de questions d'un modèle">Questions</th>
              <th class="text-right" i18n="Colonne, nombre de règles d'un modèle">Règles</th>
              <th i18n="Colonne, articles qui utilisent un modèle">Articles</th>
              <th><span class="sr-only" i18n="Colonne des boutons d'une liste">Actions</span></th>
            </tr>
          </thead>
          <tbody>
            @for (m of modeles(); track m.id) {
              <tr [attr.data-modele]="m.code">
                <td>
                  <a [routerLink]="['/configurateur/modeles', m.id]" class="font-medium text-zinc-900 hover:text-brand-700 hover:underline">{{ m.nom }}</a>
                  <span class="ml-1 font-mono text-xs text-zinc-400">{{ m.code }}</span>
                  @if (!m.actif) {
                    <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs text-zinc-600" i18n="accord avec « modèle »|">Désactivé</span>
                  }
                  @if (m.parents.length) {
                    <span class="ml-1.5 text-xs text-zinc-500" i18n="Modèle utilisé comme sous-produit d'autres modèles">sous-produit de {{ m.parents.join(", ") // i18n(ph="modeles") }}</span>
                  }
                </td>
                <td class="text-right tabular-nums">{{ m.etapes }}</td>
                <td class="text-right tabular-nums">{{ m.questions }}</td>
                <td class="text-right tabular-nums">{{ m.regles }}</td>
                <td class="text-sm text-zinc-600">{{ nomsArticles(m) }}</td>
                <td class="text-right whitespace-nowrap">
                  <button type="button" class="btn btn-secondary" [attr.data-activer]="m.code" (click)="activer(m)">
                    @if (m.actif) {
                      <ng-container i18n="Bouton qui désactive un modèle">Désactiver</ng-container>
                    } @else {
                      <ng-container i18n="Bouton qui active un modèle">Activer</ng-container>
                    }
                  </button>
                  <button type="button" class="btn-icon ml-1" [attr.aria-label]="textes.dupliquer(m.nom)" title="Dupliquer" i18n-title="Bouton qui duplique un modèle" [attr.data-dupliquer]="m.code" [disabled]="envoi()" (click)="dupliquer(m)">
                    <app-icon name="copy" class="size-4" />
                  </button>
                  <button type="button" class="btn-icon" [attr.aria-label]="textes.exporter(m.nom)" title="Exporter…" i18n-title="Bouton qui exporte un modèle dans un fichier" [attr.data-exporter]="m.code" [disabled]="envoi()" (click)="exporter(m)">
                    <app-icon name="download" class="size-4" />
                  </button>
                  <button type="button" class="btn-icon" [attr.aria-label]="textes.supprimer(m.nom)" [attr.data-supprimer-modele]="m.code" (click)="supprimer(m)">
                    <app-icon name="trash" class="size-4" />
                  </button>
                </td>
              </tr>
            }
          </tbody>
        </table>
      </div>
    }
  `,
})
export class ProduitsConfigurablesComponent {
  private readonly service = inject(ConfigurateurService);
  private readonly notifications = inject(NotificationService);
  private readonly admin = inject(ConfigurateurAdminService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly router = inject(Router);
  protected readonly modeles = signal<ModeleResume[]>([]);

  protected readonly produits = signal<ProduitConfigurable[]>([]);
  protected readonly chargement = signal(true);
  protected readonly envoi = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly exemples = signal<ExempleDisponible[]>([]);
  protected readonly exemplesAInstaller = computed(() => this.exemples().filter((x) => !x.installe));
  protected readonly textes = {
    dupliquer: (nom: string) => $localize`:Bouton qui duplique un modèle:Dupliquer ${nom}:modele:`,
    exporter: (nom: string) => $localize`:Bouton qui exporte un modèle dans un fichier:Exporter ${nom}:modele:`,
    supprimer: (nom: string) => $localize`:Bouton qui supprime un modèle:Supprimer ${nom}:modele:`,
  };

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      this.produits.set(await this.service.lister());
      this.modeles.set(await this.admin.listerModeles());
      this.exemples.set(await this.service.listerExemples());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected nomsArticles(m: ModeleResume): string {
    return m.articles.map((a) => a.designation).join(", ") || "-";
  }

  protected async activer(m: ModeleResume): Promise<void> {
    try {
      await this.admin.activerModele(m.id, !m.actif);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(m: ModeleResume): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer le modèle « ${m.nom}:modele: » ?`,
      message: $localize`Ses étapes, ses emplacements et ses règles sont supprimés ; les questions restent dans le dictionnaire.`,
      libelleConfirmer: $localize`:Bouton qui confirme une suppression:Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.admin.supprimerModele(m.id);
      this.notifications.succes($localize`Modèle « ${m.nom}:modele: » supprimé.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  /** Copie du modèle (« … (copie) »), sans article ; elle s'ajoute à la liste. */
  protected async dupliquer(m: ModeleResume): Promise<void> {
    this.envoi.set(true);
    try {
      const copie = await this.admin.dupliquerModele(m.id);
      this.notifications.succes($localize`:Copie d'un modèle de configuration:Copie créée : « ${copie.nom}:modele: » (${copie.code}:code:).`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Le modèle, ses questions, ses sous-produits et ses articles dans un fichier JSON. */
  protected async exporter(m: ModeleResume): Promise<void> {
    const chemin = await choisirFichierAEnregistrer({ titre: $localize`:Titre de la fenêtre « Enregistrer sous »:Exporter le modèle « ${m.nom}:modele: »`, nomParDefaut: `${m.code}.json`, filtres: FILTRES });
    if (!chemin) return;
    this.envoi.set(true);
    try {
      const b = await this.admin.exporterModele(m.id, chemin);
      const questions = nombreQuestions(b.questions);
      const articles = nombreArticles(b.produits);
      if (b.images) {
        const images = nombreImages(b.images);
        this.notifications.succes(
          $localize`:Bilan d'un export de modèle:« ${m.nom}:modele: » exporté dans ${b.fichier}:fichier: : ${questions}:questions:, ${articles}:articles:, ${images}:images:.`,
        );
      } else {
        this.notifications.succes($localize`:Bilan d'un export de modèle:« ${m.nom}:modele: » exporté dans ${b.fichier}:fichier: : ${questions}:questions:, ${articles}:articles:.`);
      }
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Importe un fichier de modèle ; tout ou rien. Le modèle importé s'ouvre. */
  protected async importer(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({ titre: $localize`:Titre de la fenêtre de choix d'un fichier:Importer un modèle du configurateur`, filtres: FILTRES });
    if (!chemin) return;
    this.envoi.set(true);
    try {
      const b = await this.admin.importerModele(chemin);
      const questions = selonNombre(b.questionsCreees, {
        one: $localize`:Bilan d'un import de modèle:${b.questionsCreees}:nombre: question créée`,
        other: $localize`:Bilan d'un import de modèle:${b.questionsCreees}:nombre: questions créées`,
      });
      const articles = selonNombre(b.articlesCrees, {
        one: $localize`:Bilan d'un import de modèle:${b.articlesCrees}:nombre: article créé`,
        other: $localize`:Bilan d'un import de modèle:${b.articlesCrees}:nombre: articles créés`,
      });
      const repris = b.repris.length;
      let bilan = repris
        ? $localize`:Bilan d'un import de modèle ; les éléments repris existaient déjà dans la base:Modèle « ${b.modele}:modele: » importé : ${questions}:questions:, ${articles}:articles:, ${repris}:nombre: déjà là (repris).`
        : $localize`:Bilan d'un import de modèle:Modèle « ${b.modele}:modele: » importé : ${questions}:questions:, ${articles}:articles:.`;
      if (b.renommes.length) {
        const renommes = b.renommes.join(", ");
        bilan += " " + $localize`:Bilan d'un import de modèle, éléments renommés pour éviter un doublon:Renommé : ${renommes}:liste:.`;
      }
      this.notifications.succes(bilan);
      if (b.differences?.length) {
        const differences = b.differences.join(" ; ");
        this.notifications.info($localize`:Bilan d'un import de modèle:Repris tel quel dans cette base, différent du fichier : ${differences}:liste:.`);
      }
      await this.router.navigate(["/configurateur/modeles", b.modeleId]);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async installerExemple(x: ExempleDisponible): Promise<void> {
    this.envoi.set(true);
    try {
      await this.service.installerExemple(x.exemple);
      this.notifications.succes($localize`:Modèle d'exemple ajouté:Exemple « ${x.nom}:exemple: » ajouté.`);
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
