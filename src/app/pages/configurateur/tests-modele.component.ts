import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal, untracked } from "@angular/core";

import { versErreurApp } from "../../core/commande";
import { CasTest, ResultatCas } from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { montant } from "../../core/configurateur/configurateur.logique";
import { libelleStatutCas } from "../../core/configurateur/publication.logique";
import { selonNombre } from "../../core/i18n/pluriel";
import { IconComponent } from "../../shared/icon.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";

/**
 * Cas de test d'un modèle (onglet « Tests » de l'éditeur, étape U2) : des configurations de
 * référence et leur prix attendu, rejouées sur le brouillon ; un écart bloque la publication
 * tant que le modèle n'est pas corrigé ou que le nouveau prix n'est pas accepté.
 */
@Component({
  selector: "app-tests-modele",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent],
  template: `
    <div class="card p-5" data-modele="tests">
      <div class="flex flex-wrap items-start justify-between gap-4">
        <div class="max-w-2xl">
          <h2 class="text-base font-semibold text-zinc-900" i18n="Cas de test d'un modèle de configuration">Cas de test</h2>
          <p class="mt-1 text-sm text-zinc-600" i18n>
            Des configurations de référence et leur prix attendu. Ils sont rejoués sur ce que vous avez enregistré avant chaque publication : un prix différent la bloque.
            Ajoutez-en depuis l'onglet « Essayer ».
          </p>
        </div>
        <button type="button" class="btn btn-secondary" data-tests="lancer" [disabled]="!cas().length || calcul()" (click)="lancer()">
          <app-icon name="rotate-ccw" class="size-4" />
          @if (calcul()) {
            <ng-container i18n="Tests en cours de calcul">Calcul…</ng-container>
          } @else {
            <ng-container i18n>Lancer les tests</ng-container>
          }
        </button>
      </div>

      @if (!cas().length) {
        <p class="mt-4 text-sm text-zinc-500" data-tests="vide" i18n>Aucun cas de test pour l'instant.</p>
      } @else {
        @if (resume(); as r) {
          <p class="mt-4 text-sm font-medium" [class]="r.ok ? 'text-emerald-700' : 'text-red-700'" data-tests="resume">{{ r.texte }}</p>
        }
        <table class="data-table mt-3" data-tests="liste">
          <thead>
            <tr>
              <th i18n="Colonne, nom d'un cas de test">Cas</th>
              <th i18n="Colonne, article d'un cas de test">Article</th>
              <th class="text-right" i18n="Colonne, prix attendu d'un cas de test">Prix attendu</th>
              <th i18n="Colonne, résultat d'un cas de test">Résultat</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            @for (c of cas(); track c.id) {
              @let r = resultat(c.id);
              <tr [attr.data-cas]="c.nom">
                <td class="font-medium text-zinc-900">{{ c.nom }}</td>
                <td class="text-zinc-600">{{ c.articleDesignation }}</td>
                <td class="text-right tabular-nums" data-cas-attendu>{{ montant(c.prixAttendu) }}</td>
                <td [attr.data-cas-statut]="r?.statut ?? null">
                  @if (r) {
                    <span [class]="r.statut === 'ok' ? 'text-emerald-700' : 'text-red-700'">{{ libelleStatutCas(r.statut) }}</span>
                    @if (r.statut === "ecart" && r.prixObtenu !== null) {
                      <span class="ml-1 text-zinc-600 tabular-nums" i18n="Prix obtenu par un cas de test, après son résultat « Autre prix »">: {{ montant(r.prixObtenu) // i18n(ph="prix") }}</span>
                    }
                    @if (r.message) {
                      <span class="block text-xs text-zinc-500">{{ r.message }}</span>
                    }
                  } @else {
                    <span class="text-zinc-400">-</span>
                  }
                </td>
                <td class="text-right whitespace-nowrap">
                  @if (r?.statut === "ecart") {
                    <button type="button" class="mr-2 text-sm font-medium text-brand-700 hover:underline" data-action="accepter-prix-cas" (click)="accepter(c)">
                      <ng-container i18n="Bouton d'un cas de test qui ne donne pas son prix attendu">Accepter le nouveau prix</ng-container>
                    </button>
                  }
                  <button type="button" class="mr-2 text-sm text-zinc-600 hover:underline" data-tests="ouvrir" (click)="ouvrir.emit(c)" i18n="Bouton qui rouvre un cas de test dans l'onglet « Essayer »">Ouvrir dans Essayer</button>
                  <button type="button" class="btn-icon" data-action="supprimer-cas-test" [attr.aria-label]="textes.supprimer(c.nom)" (click)="supprimer(c)">
                    <app-icon name="trash" class="size-3.5 text-zinc-400" />
                  </button>
                </td>
              </tr>
            }
          </tbody>
        </table>
      }
    </div>
  `,
})
export class TestsModeleComponent {
  private readonly service = inject(ConfigurateurAdminService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  readonly modeleId = input.required<number>();
  /** Incrémenté par l'éditeur quand un cas est ajouté depuis « Essayer ». */
  readonly version = input(0);
  /** Rouvrir un cas dans l'onglet « Essayer ». */
  readonly ouvrir = output<CasTest>();
  /** Les cas ou leurs prix ont changé (l'état de la publication est à relire). */
  readonly change = output<void>();

  protected readonly cas = signal<CasTest[]>([]);
  protected readonly resultats = signal<ResultatCas[] | null>(null);
  protected readonly calcul = signal(false);
  protected readonly montant = montant;
  protected readonly libelleStatutCas = libelleStatutCas;
  protected readonly textes = {
    supprimer: (nom: string) => $localize`:Bouton qui supprime un cas de test:Supprimer le cas « ${nom}:cas: »`,
  };

  protected readonly resume = computed(() => {
    const r = this.resultats();
    if (!r) return null;
    // Un cas dont l'article a quitté le modèle ne bloque pas la publication (audit : le résumé
    // la disait bloquée).
    const ecarts = r.filter((x) => x.statut !== "ok" && x.statut !== "hors_modele").length;
    const hors = r.filter((x) => x.statut === "hors_modele").length;
    const total = r.length;
    // Phrase ajoutée après la première quand des cas visent un article sorti du modèle.
    const reste = hors
      ? " " +
        selonNombre(hors, {
          one: $localize`:Résumé des cas de test:${hors}:nombre: cas ne vise plus un article du modèle : à supprimer.`,
          other: $localize`:Résumé des cas de test:${hors}:nombre: cas ne visent plus un article du modèle : à supprimer.`,
        })
      : "";
    if (ecarts) {
      const texte = selonNombre(ecarts, {
        one: $localize`:Résumé des cas de test:${ecarts}:nombre: cas sur ${total}:total: ne donne pas le prix attendu : la publication est bloquée.`,
        other: $localize`:Résumé des cas de test:${ecarts}:nombre: cas sur ${total}:total: ne donnent pas le prix attendu : la publication est bloquée.`,
      });
      return { ok: false, texte: texte + reste };
    }
    if (hors) return { ok: false, texte: $localize`:Résumé des cas de test:Les autres cas donnent le prix attendu.` + reste };
    return {
      ok: true,
      texte: selonNombre(total, {
        one: $localize`:forme au singulier|Résumé des cas de test:Les ${total}:nombre: cas donnent le prix attendu.`,
        other: $localize`:forme au pluriel|Résumé des cas de test:Les ${total}:nombre: cas donnent le prix attendu.`,
      }),
    };
  });

  constructor() {
    effect(() => {
      this.modeleId();
      this.version();
      untracked(() => void this.charger());
    });
  }

  protected resultat(id: number): ResultatCas | null {
    return this.resultats()?.find((r) => r.casId === id) ?? null;
  }

  private async charger(): Promise<void> {
    try {
      this.cas.set(await this.service.listerCasTest(this.modeleId()));
      this.resultats.set(null);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async lancer(): Promise<void> {
    this.calcul.set(true);
    try {
      this.resultats.set(await this.service.lancerCasTest(this.modeleId()));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.calcul.set(false);
    }
  }

  protected async accepter(c: CasTest): Promise<void> {
    // Le nouveau prix devient la référence : il est confirmé (audit : un clic suffisait).
    // Le prix retenu est celui du brouillon aujourd'hui (le cas se rejoue ensuite à cette
    // date) : le dialogue ne promet pas le montant du rejeu, daté autrement (sixième audit).
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Cas de test qui ne donne pas son prix attendu:Accepter le nouveau prix ?`,
      message: $localize`:Cas de test qui ne donne pas son prix attendu:« ${c.nom}:cas: » attendra désormais le prix que donne le modèle aujourd'hui, au lieu de ${this.montant(c.prixAttendu)}:prix:.`,
      libelleConfirmer: $localize`:Bouton qui accepte le nouveau prix d'un cas de test:Accepter`,
    });
    if (!ok) return;
    try {
      const accepte = await this.service.accepterPrixCasTest(c.id);
      this.notifications.succes($localize`:Cas de test:Nouveau prix accepté pour « ${c.nom}:cas: » : ${this.montant(accepte.prixAttendu)}:prix:.`);
      this.cas.set(await this.service.listerCasTest(this.modeleId()));
      await this.lancer();
      this.change.emit();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(c: CasTest): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer ce cas de test ?`,
      message: $localize`:Cas de test:« ${c.nom}:cas: » ne sera plus rejoué avant les publications.`,
      libelleConfirmer: $localize`:Bouton qui confirme une suppression:Supprimer`,
    });
    if (!ok) return;
    try {
      await this.service.supprimerCasTest(c.id);
      this.cas.update((l) => l.filter((x) => x.id !== c.id));
      this.resultats.update((r) => r?.filter((x) => x.casId !== c.id) ?? null);
      this.change.emit();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
