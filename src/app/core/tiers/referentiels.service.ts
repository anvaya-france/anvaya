import { Injectable, computed, signal } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import { ConditionPaiement } from "../parametres/parametres.model";
import { CategorieComptable, Commercial, ContactResume, Tarif, TypeTiers } from "./tiers.model";

/**
 * Référentiels proposés dans les fiches clients et fournisseurs : catégories comptables,
 * tarifs, commerciaux et conditions de paiement. Chargés à la demande, gardés en signaux.
 */
@Injectable({ providedIn: "root" })
export class ReferentielsService {
  readonly disponible = baseDisponible;

  readonly categories = signal<CategorieComptable[]>([]);
  readonly tarifs = signal<Tarif[]>([]);
  readonly commerciaux = signal<Commercial[]>([]);
  readonly conditions = signal<ConditionPaiement[]>([]);

  readonly categoriesActives = computed(() => this.categories().filter((c) => c.actif));
  readonly tarifsActifs = computed(() => this.tarifs().filter((t) => t.actif));
  readonly commerciauxActifs = computed(() => this.commerciaux().filter((c) => c.actif));
  readonly conditionsActives = computed(() => this.conditions().filter((c) => c.actif));

  async charger(): Promise<void> {
    if (!this.disponible) return;
    await Promise.all([this.chargerCategories(), this.chargerTarifs(), this.chargerCommerciaux(), this.chargerConditions()]);
  }

  async chargerCategories(): Promise<void> {
    this.categories.set(await appeler<CategorieComptable[]>("lister_categories_comptables"));
  }
  async chargerTarifs(): Promise<void> {
    this.tarifs.set(await appeler<Tarif[]>("lister_tarifs"));
  }
  async chargerCommerciaux(): Promise<void> {
    this.commerciaux.set(await appeler<Commercial[]>("lister_commerciaux"));
  }
  async chargerConditions(): Promise<void> {
    this.conditions.set(await appeler<ConditionPaiement[]>("lister_conditions_paiement"));
  }

  async enregistrerCategorie(categorie: CategorieComptable): Promise<number> {
    const id = await appeler<number>("enregistrer_categorie_comptable", { categorie });
    await this.chargerCategories();
    return id;
  }
  async supprimerCategorie(id: number): Promise<void> {
    await appeler<void>("supprimer_categorie_comptable", { id });
    await this.chargerCategories();
  }

  async enregistrerTarif(tarif: Tarif): Promise<number> {
    const id = await appeler<number>("enregistrer_tarif", { tarif });
    await this.chargerTarifs();
    return id;
  }
  async supprimerTarif(id: number): Promise<void> {
    await appeler<void>("supprimer_tarif", { id });
    await this.chargerTarifs();
  }

  async enregistrerCommercial(commercial: Commercial): Promise<number> {
    const id = await appeler<number>("enregistrer_commercial", { commercial });
    await this.chargerCommerciaux();
    return id;
  }
  async supprimerCommercial(id: number): Promise<void> {
    await appeler<void>("supprimer_commercial", { id });
    await this.chargerCommerciaux();
  }

  listerContacts = (tiers: TypeTiers, inclureArchives = false) =>
    appeler<ContactResume[]>("lister_contacts", { tiers, inclureArchives });
}
