import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal, untracked } from "@angular/core";

import { versErreurApp } from "../../core/commande";
import { CasTest, ResultatCas } from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { montant } from "../../core/configurateur/configurateur.logique";
import { libelleStatutCas } from "../../core/configurateur/publication.logique";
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
          <h2 class="text-base font-semibold text-zinc-900">Cas de test</h2>
          <p class="mt-1 text-sm text-zinc-600">
            Des configurations de référence et leur prix attendu. Ils sont rejoués sur ce que vous avez enregistré avant chaque publication : un prix différent la bloque.
            Ajoutez-en depuis l'onglet « Essayer ».
          </p>
        </div>
        <button type="button" class="btn btn-secondary" data-tests="lancer" [disabled]="!cas().length || calcul()" (click)="lancer()">
          <app-icon name="rotate-ccw" class="size-4" />
          {{ calcul() ? "Calcul…" : "Lancer les tests" }}
        </button>
      </div>

      @if (!cas().length) {
        <p class="mt-4 text-sm text-zinc-500" data-tests="vide">Aucun cas de test pour l'instant.</p>
      } @else {
        @if (resume(); as r) {
          <p class="mt-4 text-sm font-medium" [class]="r.ok ? 'text-emerald-700' : 'text-red-700'" data-tests="resume">{{ r.texte }}</p>
        }
        <table class="data-table mt-3" data-tests="liste">
          <thead>
            <tr>
              <th>Cas</th>
              <th>Article</th>
              <th class="text-right">Prix attendu</th>
              <th>Résultat</th>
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
                      <span class="ml-1 text-zinc-600 tabular-nums">: {{ montant(r.prixObtenu) }}</span>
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
                      Accepter le nouveau prix
                    </button>
                  }
                  <button type="button" class="mr-2 text-sm text-zinc-600 hover:underline" data-tests="ouvrir" (click)="ouvrir.emit(c)">Ouvrir dans Essayer</button>
                  <button type="button" class="btn-icon" data-action="supprimer-cas-test" [attr.aria-label]="'Supprimer le cas « ' + c.nom + ' »'" (click)="supprimer(c)">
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

  protected readonly resume = computed(() => {
    const r = this.resultats();
    if (!r) return null;
    // Un cas dont l'article a quitté le modèle ne bloque pas la publication (audit : le résumé
    // la disait bloquée).
    const ecarts = r.filter((x) => x.statut !== "ok" && x.statut !== "hors_modele").length;
    const hors = r.filter((x) => x.statut === "hors_modele").length;
    const reste = hors ? ` ${hors} cas ne vise${hors > 1 ? "nt" : ""} plus un article du modèle : à supprimer.` : "";
    return ecarts
      ? { ok: false, texte: `${ecarts} cas sur ${r.length} ne donne${ecarts > 1 ? "nt" : ""} pas le prix attendu : la publication est bloquée.${reste}` }
      : { ok: !hors, texte: hors ? `Les autres cas donnent le prix attendu.${reste}` : `Les ${r.length} cas donnent le prix attendu.` };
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
      titre: "Accepter le nouveau prix ?",
      message: `« ${c.nom} » attendra désormais le prix que donne le modèle aujourd'hui, au lieu de ${this.montant(c.prixAttendu)}.`,
      libelleConfirmer: "Accepter",
    });
    if (!ok) return;
    try {
      const accepte = await this.service.accepterPrixCasTest(c.id);
      this.notifications.succes(`Nouveau prix accepté pour « ${c.nom} » : ${this.montant(accepte.prixAttendu)}.`);
      this.cas.set(await this.service.listerCasTest(this.modeleId()));
      await this.lancer();
      this.change.emit();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(c: CasTest): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Supprimer ce cas de test ?",
      message: `« ${c.nom} » ne sera plus rejoué avant les publications.`,
      libelleConfirmer: "Supprimer",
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
