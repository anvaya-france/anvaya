import { ChangeDetectionStrategy, Component, computed, inject, input, signal } from "@angular/core";

import { AjoutConfiguration, ConfigurationLigne, SousProduitCopie } from "../../core/configurateur/configurateur.model";
import { delaiLisible, ecartLisible, montant, nombreLisible, tailleLisible } from "../../core/configurateur/configurateur.logique";
import { ConfigurateurService } from "../../core/configurateur/configurateur.service";
import { versErreurApp } from "../../core/commande";
import { NotificationService } from "../ui/notifications";
import { Vue } from "../../core/configurateur/dessin";
import { DessinMenuiserieComponent } from "./dessin-menuiserie";
import { PhotoProduitComponent } from "./photo-produit";

/** Une ligne « libellé : réponses » d'une instance de sous-produit, sous-produits imbriqués compris. */
function lignesSousProduits(liste: SousProduitCopie[], prefixe = ""): { libelle: string; texte: string }[] {
  return liste.flatMap((sp) =>
    sp.instances.flatMap((inst) => {
      const libelle = prefixe ? `${prefixe} › ${inst.libelle}` : inst.libelle;
      const texte = inst.reponses.map((r) => r.texte ?? "").filter(Boolean).join(", ");
      return [...(texte ? [{ libelle, texte }] : []), ...lignesSousProduits(inst.sousProduits ?? [], libelle)];
    }),
  );
}

/**
 * Configuration d'une ligne de document, relue depuis sa copie seule (étape C7a) : texte,
 * réponses, sous-produits, prix, articles ajoutés, délai, dessin et nomenclature. Rien n'est
 * recalculé : c'est ce qui a été configuré, à la date de la copie.
 */
@Component({
  selector: "app-recapitulatif-configuration",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DessinMenuiserieComponent, PhotoProduitComponent],
  template: `
    @let c = configuration();
    <div class="grid items-start gap-6" [class]="c.dessin || c.photo ? 'lg:grid-cols-[minmax(0,1fr)_25rem]' : ''" data-recapitulatif-configuration>
      <div class="card space-y-5 p-6">
        <div>
          <p class="text-base font-medium text-zinc-900" data-recapitulatif="texte">{{ c.texte }}</p>
          @if (c.code) {
            <p class="mt-1 text-sm text-zinc-700" data-recapitulatif="code">Code : <span class="font-mono font-medium text-zinc-900">{{ c.code }}</span></p>
          }
          <p class="mt-1 text-xs text-zinc-500">Modèle « {{ c.modele.nom }} »{{ c.modele.version ? ", version " + c.modele.version.numero : "" }}, configuré le {{ dateLisible() }} ; cette copie ne change plus.</p>
        </div>
        <dl class="space-y-1 text-sm" data-recapitulatif="reponses">
          @for (r of c.reponses; track r.question) {
            @if (r.texte) {
              <div class="flex justify-between gap-3" [attr.data-recapitulatif-reponse]="r.question">
                <dt class="text-zinc-600">{{ r.libelle }}</dt>
                <dd class="text-right text-zinc-900">{{ r.texte }}</dd>
              </div>
            }
          }
          @for (s of sousProduits(); track $index) {
            <div class="flex justify-between gap-3">
              <dt class="text-zinc-600">{{ s.libelle }}</dt>
              <dd class="text-right text-zinc-900">{{ s.texte }}</dd>
            </div>
          }
        </dl>
        <div>
          <h3 class="mb-1 text-xs font-medium tracking-wide text-zinc-500 uppercase">Prix catalogue (pour une unité)</h3>
          <dl class="space-y-1 text-sm" data-recapitulatif="prix">
            @for (o of c.options; track $index) {
              <div class="flex justify-between gap-3">
                <dt class="text-zinc-600">{{ o.libelle }}</dt>
                <dd class="tabular-nums">{{ (o.montant >= 0 ? "+ " : "− ") + montant(abs(o.montant)) }}</dd>
              </div>
            }
            <div class="flex justify-between gap-3 border-t border-zinc-100 pt-1 font-medium">
              <dt>Prix du produit HT</dt>
              <dd class="tabular-nums" data-recapitulatif="prix-unitaire">{{ c.surDemande ? "Sur demande" : montant(c.prixUnitaire) }}</dd>
            </div>
            @if (c.ecoContribution) {
              <div class="flex justify-between gap-3 text-zinc-600">
                <dt>dont éco-contribution</dt>
                <dd class="tabular-nums">{{ montant(c.ecoContribution) }}</dd>
              </div>
            }
          </dl>
        </div>
        @if (c.ajouts.length) {
          <div>
            <h3 class="mb-1 text-xs font-medium tracking-wide text-zinc-500 uppercase">Ajouté en lignes séparées</h3>
            <ul class="space-y-0.5 text-sm text-zinc-700">
              @for (a of c.ajouts; track a.articleId) {
                <li [attr.data-recapitulatif-ajout]="a.code">{{ libelleAjout(a) }}</li>
              }
            </ul>
          </div>
        }
        @if (c.fichiers?.length) {
          <div>
            <h3 class="mb-1 text-xs font-medium tracking-wide text-zinc-500 uppercase">Fichiers joints</h3>
            <ul class="space-y-1 text-sm" data-recapitulatif="fichiers">
              @for (f of c.fichiers; track f.question) {
                <li class="flex flex-wrap items-baseline gap-x-3" [attr.data-recapitulatif-fichier]="f.question">
                  <span class="text-zinc-600">{{ f.libelle }} :</span>
                  <span class="text-zinc-900">{{ f.nom }}</span>
                  <span class="text-xs text-zinc-500">{{ tailleLisible(f.taille) }}</span>
                  <button type="button" class="text-xs font-medium text-brand-700 hover:underline" [attr.data-ouvrir-fichier]="f.question" (click)="ouvrir(f.fichier)">Ouvrir</button>
                  <button type="button" class="text-xs font-medium text-brand-700 hover:underline" [attr.data-enregistrer-fichier]="f.question" (click)="enregistrer(f.fichier, f.nom)">Enregistrer sous…</button>
                </li>
              }
            </ul>
          </div>
        }
        <p class="text-sm text-zinc-700" data-recapitulatif="delai">Délai : {{ delaiLisible(c.delaiJours) }}</p>
        @if (c.variantes?.length) {
          <div>
            <h3 class="mb-1 text-xs font-medium tracking-wide text-zinc-500 uppercase">Variantes proposées (hors du total, écart par unité)</h3>
            <ul class="space-y-1 text-sm" data-recapitulatif="variantes">
              @for (v of c.variantes; track $index) {
                <li [attr.data-recapitulatif-variante]="$index">
                  <span class="font-medium text-zinc-900">{{ v.nom }}</span>
                  <span class="text-zinc-600"> : {{ v.changements.join(", ") }}</span>
                  @if (v.possible) {
                    <span class="tabular-nums text-zinc-900">, {{ ecartTexte(v.ecartClient ?? v.ecartCatalogue ?? null) }}</span>
                  } @else {
                    <span class="block text-xs text-red-700">{{ v.motif }}</span>
                  }
                </li>
              }
            </ul>
          </div>
        }
        @if (!modeClient() && c.nomenclature.length) {
          <div>
            <h3 class="mb-1 text-xs font-medium tracking-wide text-zinc-500 uppercase">Articles (pour une unité)</h3>
            <table class="data-table" data-recapitulatif="nomenclature">
              <tbody>
                @for (l of c.nomenclature; track $index) {
                  <tr>
                    <td class="font-mono text-xs">{{ l.code }}</td>
                    <td>{{ l.designation }}</td>
                    <td class="text-right tabular-nums">{{ nombreLisible(l.quantite / 1000) }} {{ l.unite }}</td>
                    <td class="text-xs text-zinc-500">{{ l.origine }}</td>
                  </tr>
                }
              </tbody>
            </table>
          </div>
        }
      </div>
      @if (c.dessin; as d) {
        <div class="card p-4" data-recapitulatif="dessin">
          <div class="mb-2 flex justify-end">
            <div class="inline-flex rounded-lg bg-zinc-100 p-0.5 text-xs font-medium" role="group" aria-label="Vue">
              <button type="button" class="rounded-md px-2.5 py-1" [class]="vue() === 'interieur' ? 'bg-white text-zinc-900 shadow-sm' : 'text-zinc-500'" (click)="vue.set('interieur')">Intérieur</button>
              <button type="button" class="rounded-md px-2.5 py-1" [class]="vue() === 'exterieur' ? 'bg-white text-zinc-900 shadow-sm' : 'text-zinc-500'" (click)="vue.set('exterieur')">Extérieur</button>
            </div>
          </div>
          <app-dessin-menuiserie [dessin]="d" [vue]="vue()" />
        </div>
      } @else if (c.photo; as p) {
        <div class="card p-4" data-recapitulatif="photo">
          <app-photo-produit [media]="p" [texte]="c.article.designation" />
        </div>
      }
    </div>
  `,
})
export class RecapitulatifConfigurationComponent {
  private readonly service = inject(ConfigurateurService);
  private readonly notifications = inject(NotificationService);

  readonly configuration = input.required<ConfigurationLigne>();
  /** Masque la nomenclature. */
  readonly modeClient = input(false);

  protected readonly vue = signal<Vue>("interieur");
  protected readonly sousProduits = computed(() => lignesSousProduits(this.configuration().sousProduits ?? []));
  protected readonly dateLisible = computed(() => {
    const [a, m, j] = (this.configuration().date ?? "").split("-");
    return a && m && j ? `${j}/${m}/${a}` : "-";
  });

  protected readonly montant = montant;
  protected readonly delaiLisible = delaiLisible;
  /** Écart d'une variante pour une unité, au prix du client de la copie. */
  protected ecartTexte(ecart: number | null): string {
    if (ecart === null) return "prix sur demande";
    return ecart === 0 ? "même prix" : `${ecartLisible(ecart)} HT`;
  }
  protected readonly nombreLisible = nombreLisible;
  protected readonly abs = Math.abs;
  protected readonly tailleLisible = tailleLisible;

  protected async ouvrir(fichier: number): Promise<void> {
    try {
      await this.service.ouvrirFichier(fichier);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async enregistrer(fichier: number, nom: string): Promise<void> {
    try {
      if (await this.service.enregistrerFichierSous(fichier, nom)) this.notifications.succes("Fichier enregistré.");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected libelleAjout(a: AjoutConfiguration): string {
    return `${a.designation} : ${nombreLisible(a.quantite / 1000)} ${a.unite} par unité`;
  }
}
