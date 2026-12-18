import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  Injector,
  computed,
  inject,
  signal,
} from "@angular/core";
import { takeUntilDestroyed, toSignal } from "@angular/core/rxjs-interop";
import {
  FormArray,
  FormControl,
  NonNullableFormBuilder,
  ReactiveFormsModule,
  Validators,
} from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import {
  Civilite,
  ClientDetail,
  ErreurApp,
  FORMES_JURIDIQUES,
  INFO_TYPE,
  SaisieClient,
  libelleFormeJuridique,
  TYPES_CLIENT,
  TYPES_COLLECTIVITE,
  TypeClient,
  estProfessionnel,
} from "../../../core/clients/client.model";
import { ClientsService, MESSAGE_HORS_TAURI } from "../../../core/clients/clients.service";
import {
  bicValidator,
  compacter,
  emailValidator,
  ibanValidator,
  rnaValidator,
  siretValidator,
  siretValide,
  tvaFr,
  tvaValidator,
} from "../../../core/clients/validators";
import { versErreurApp } from "../../../core/commande";
import { LANGUES, LangueDocument } from "../../../core/i18n/langue";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { CatalogueService } from "../../../core/catalogue/catalogue.service";
import { ReferentielsService } from "../../../core/tiers/referentiels.service";
import { LIBELLES_CHAMPS, TYPES_ADRESSE_CLIENT, nomCommercial } from "../../../core/tiers/tiers.model";
import { IconComponent } from "../../../shared/icon.component";
import { PageHeaderComponent } from "../../../shared/page-header.component";
import { EditeurRemisesComponent, RemiseForm, creerRemise, traduireRemise, versRemises } from "../../../shared/catalogue/editeur-remises";
import { EditeurAdressesComponent } from "../../../shared/tiers/editeur-adresses";
import { EditeurContactsComponent } from "../../../shared/tiers/editeur-contacts";
import {
  AdresseForm,
  ContactForm,
  creerAdresse,
  creerAdressePrincipale,
  creerContact,
  indexPrincipal,
  traducteurChemins,
  versAdressePrincipale,
  versAutresAdresses,
  versContacts,
} from "../../../shared/tiers/saisie-tiers";
import { AutocompletionAdresseDirective } from "../../../shared/ui/autocompletion-adresse";
import { ChampComponent } from "../../../shared/ui/champ";
import { ChoixCompteComponent } from "../../../shared/ui/choix-compte";
import { ConfirmationService } from "../../../shared/ui/confirmation";
import { allerALaPremiereErreur, appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";

/** Champs qui n'existent que pour certains types de client. */
type ChampVariable =
  | "civilite"
  | "nom"
  | "prenom"
  | "raisonSociale"
  | "formeJuridique"
  | "siret"
  | "tvaIntracom"
  | "rna"
  | "codeService"
  | "immatriculationCopro"
  | "syndic"
  | "contacts"
  | "contactPrincipal";

const PERSONNE_MORALE: readonly ChampVariable[] = ["raisonSociale", "siret", "contacts", "contactPrincipal"];

const CHAMPS_PAR_TYPE: Record<TypeClient, readonly ChampVariable[]> = {
  particulier: ["civilite", "nom", "prenom"],
  entreprise: [...PERSONNE_MORALE, "formeJuridique", "tvaIntracom"],
  collectivite: [...PERSONNE_MORALE, "formeJuridique", "codeService"],
  association: [...PERSONNE_MORALE, "rna", "tvaIntracom"],
  copropriete: [...PERSONNE_MORALE, "immatriculationCopro", "syndic"],
};

const CHAMPS_VARIABLES = [...new Set(Object.values(CHAMPS_PAR_TYPE).flat())];

/**
 * Ce qu'un changement de type ferait perdre à une fiche enregistrée : ses contacts et
 * les informations propres à l'ancien type (supprimées par le serveur).
 */
export function pertesChangementType(
  avant: Pick<ClientDetail, "type" | "contacts"> & Partial<Record<ChampVariable, unknown>>,
  nouveau: TypeClient,
): string[] {
  if (avant.type === nouveau) return [];
  const gardes = new Set(CHAMPS_PAR_TYPE[nouveau]);
  const pertes = CHAMPS_PAR_TYPE[avant.type]
    .filter((c) => !gardes.has(c) && c !== "contacts" && c !== "contactPrincipal" && c !== "nom" && c !== "raisonSociale")
    .filter((c) => avant[c] !== null && avant[c] !== undefined && avant[c] !== "")
    .map((c) => LIBELLES_CHAMPS[c] ?? c);
  if (avant.contacts.length && !gardes.has("contacts")) pertes.unshift(LIBELLES_CHAMPS["contacts"]);
  return pertes;
}

/** Fiche client : création (`/clients/nouveau`) et modification (`/clients/:id/modifier`). */
@Component({
  selector: "app-formulaire-client",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    RouterLink,
    IconComponent,
    PageHeaderComponent,
    ChampComponent,
    AutocompletionAdresseDirective,
    ChoixCompteComponent,
    SectionFormulaireComponent,
    BarreActionsComponent,
    EditeurAdressesComponent,
    EditeurContactsComponent,
    EditeurRemisesComponent,
  ],
  templateUrl: "./formulaire-client.component.html",
})
export class FormulaireClientComponent implements AvecModificationsNonEnregistrees {
  private readonly fb = inject(NonNullableFormBuilder);
  private readonly service = inject(ClientsService);
  private readonly parametres = inject(ParametresService);
  protected readonly referentiels = inject(ReferentielsService);
  private readonly catalogue = inject(CatalogueService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly injector = inject(Injector);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);

  /** Identifiant du client modifié ; `null` pour une création. */
  protected readonly id = Number(this.route.snapshot.paramMap.get("id")) || null;
  protected readonly retour = this.id ? `/clients/${this.id}` : "/clients";

  protected readonly types = TYPES_CLIENT;
  protected readonly formesJuridiques = FORMES_JURIDIQUES;
  protected readonly typesCollectivite = TYPES_COLLECTIVITE;
  protected readonly typesAdresse = TYPES_ADRESSE_CLIENT;
  protected readonly nomCommercial = nomCommercial;
  /** Langues des documents (sans la pseudo-langue de développement). */
  protected readonly langues = LANGUES;
  protected readonly horsTauri = this.service.disponible ? null : MESSAGE_HORS_TAURI;

  protected readonly form = this.fb.group({
    type: this.fb.control<TypeClient>("particulier"),

    civilite: this.fb.control<Civilite | "">(""),
    nom: ["", Validators.required],
    prenom: [""],

    raisonSociale: ["", Validators.required],
    formeJuridique: [""],
    siret: ["", siretValidator],
    tvaIntracom: ["", tvaValidator],
    rna: ["", rnaValidator],
    codeService: [""],
    immatriculationCopro: [""],
    syndic: [""],

    email: ["", emailValidator],
    telephone: [""],
    mobile: [""],
    siteWeb: [""],
    adresse: creerAdressePrincipale(),
    autresAdresses: new FormArray<AdresseForm>([]),

    contacts: new FormArray<ContactForm>([]),
    /** Index du contact principal dans `contacts`. */
    contactPrincipal: [0],

    tauxTvaId: new FormControl<number | null>(null),
    conditionPaiementId: new FormControl<number | null>(null),
    categorieComptableId: new FormControl<number | null>(null),
    tarifId: new FormControl<number | null>(null),
    commercialId: new FormControl<number | null>(null),
    /** Plafond en euros (envoyé en centimes). */
    encoursMax: new FormControl<number | null>(null, [Validators.min(0)]),
    langue: this.fb.control<LangueDocument>("fr"),

    compteCollectif: new FormControl<string | null>(null),
    iban: ["", ibanValidator],
    bic: ["", bicValidator],

    bloque: [false],
    motifBlocage: [""],
    alerte: [""],
    notes: [""],
    remises: new FormArray<RemiseForm>([]),
  });

  protected readonly type = toSignal(this.form.controls.type.valueChanges, {
    initialValue: this.form.controls.type.value,
  });
  protected readonly info = computed(() => INFO_TYPE[this.type()]);
  private readonly actifs = computed(() => new Set(CHAMPS_PAR_TYPE[this.type()]));

  private readonly siret = toSignal(this.form.controls.siret.valueChanges, { initialValue: "" });
  private readonly tva = toSignal(this.form.controls.tvaIntracom.valueChanges, { initialValue: "" });
  /** N° de TVA déduit d'un SIRET valide, proposé tant que le champ est vide. */
  protected readonly suggestionTva = computed(() => {
    if (!this.actif("tvaIntracom") || compacter(this.tva())) return null;
    const siret = compacter(this.siret());
    return siretValide(siret) ? tvaFr(siret.slice(0, 9)) : null;
  });
  protected readonly bloque = toSignal(this.form.controls.bloque.valueChanges, { initialValue: false });

  /** Fiche lue en base (modification). */
  protected readonly fiche = signal<ClientDetail | null>(null);
  protected readonly chargement = signal(this.id !== null);
  protected readonly envoi = signal(false);
  protected readonly erreurGlobale = signal<string | null>(null);
  private enregistre = false;
  private typePrecedent: TypeClient | null = null;

  // --- Listes de choix : éléments actifs, plus la valeur actuelle si elle a été désactivée.
  private readonly categorieId = toSignal(this.form.controls.categorieComptableId.valueChanges, { initialValue: null });

  protected readonly tauxTva = computed(() => {
    const actuel = this.fiche()?.tauxTvaId;
    return this.parametres.tauxTva().filter((t) => t.actif || t.id === actuel);
  });
  protected readonly conditions = computed(() => {
    const actuel = this.fiche()?.conditionPaiementId;
    return this.referentiels.conditions().filter((c) => c.actif || c.id === actuel);
  });
  protected readonly categories = computed(() => {
    const actuel = this.fiche()?.categorieComptableId;
    const pro = estProfessionnel(this.type());
    return this.referentiels
      .categories()
      .filter((c) => (c.actif || c.id === actuel) && (pro || !c.professionnelsSeulement));
  });
  protected readonly tarifs = computed(() => {
    const actuel = this.fiche()?.tarifId;
    return this.referentiels.tarifs().filter((t) => t.actif || t.id === actuel);
  });
  protected readonly commerciaux = computed(() => {
    const actuel = this.fiche()?.commercialId;
    return this.referentiels.commerciaux().filter((c) => c.actif || c.id === actuel);
  });
  /** Catégorie choisie qui impose un taux de TVA sur les ventes. */
  protected readonly categorieImposante = computed(() => {
    const id = this.categorieId();
    const categorie = this.referentiels.categories().find((c) => c.id === id);
    return categorie?.tauxTvaVenteId ? categorie : null;
  });

  // --- Textes qui dépendent du type de client ou de la fiche.
  protected readonly libelleRetour = computed(() =>
    this.id ? (this.fiche()?.nomAffiche ?? $localize`:Lien de retour vers la fiche:Client`) : $localize`Clients`,
  );
  protected readonly titre = this.id ? $localize`Modifier le client` : $localize`Nouveau client`;
  protected readonly sousTitre = computed(() => {
    const f = this.fiche();
    return f
      ? $localize`Code ${f.code}:code: · les champs marqués d'un * sont obligatoires.`
      : $localize`Les champs marqués d'un * sont obligatoires.`;
  });
  protected readonly placeholderNom = computed(() => {
    switch (this.type()) {
      case "copropriete":
        return $localize`Ex. Résidence Les Tilleuls`;
      case "collectivite":
        return $localize`Ex. Mairie de Saint-Genis-Laval`;
      default:
        return "";
    }
  });
  protected readonly libelleForme = computed(() =>
    this.type() === "collectivite" ? $localize`Type de collectivité` : $localize`Forme juridique`,
  );
  protected readonly libelleValeurForme = (valeur: string) => libelleFormeJuridique(valeur, this.type() === "collectivite");
  protected readonly aideSiret = computed(() => {
    const t = this.type();
    if (t === "collectivite") return $localize`Nécessaire pour facturer via Chorus Pro.`;
    return t !== "entreprise" ? $localize`Facultatif.` : null;
  });
  protected readonly aideTvaIntracom = computed(() =>
    !this.suggestionTva() && this.type() === "association" ? $localize`Seulement si l'association est assujettie à la TVA.` : null,
  );
  protected readonly aideTauxTva = computed(() => {
    const categorie = this.categorieImposante();
    if (categorie) return $localize`:accord avec « taux de TVA »|:Imposé par la catégorie « ${categorie.nom}:categorie: ».`;
    return this.info().tvaDefaut === 10
      ? $localize`10 % pour la rénovation d'un logement achevé depuis plus de 2 ans.`
      : $localize`20 % : taux normal.`;
  });
  protected readonly messagesPlafond = { min: $localize`Le plafond ne peut pas être négatif.` };

  constructor() {
    const c = this.form.controls;
    this.appliquerType(c.type.value);
    c.type.valueChanges.pipe(takeUntilDestroyed()).subscribe((t) => this.appliquerType(t));
    // Validations croisées : TVA ↔ SIRET.
    c.siret.valueChanges
      .pipe(takeUntilDestroyed())
      .subscribe(() => c.tvaIntracom.updateValueAndValidity({ emitEvent: false }));
    c.adresse.controls.pays.valueChanges
      .pipe(takeUntilDestroyed())
      .subscribe(() => c.adresse.controls.codePostal.updateValueAndValidity({ emitEvent: false }));
    c.categorieComptableId.valueChanges.pipe(takeUntilDestroyed()).subscribe(() => this.appliquerCategorie());
    void this.preparer();
  }

  /** Charge les listes de choix, puis la fiche (modification) ou les valeurs par défaut. */
  private async preparer(): Promise<void> {
    if (!this.service.disponible) {
      this.chargement.set(false);
      return;
    }
    try {
      await Promise.all([this.referentiels.charger(), this.parametres.chargerTaux(), this.catalogue.charger()]);
      if (this.id) {
        this.remplir(await this.service.lire(this.id));
      } else {
        const documents = await this.parametres.lireDocuments();
        this.form.controls.conditionPaiementId.setValue(documents.conditionClients ?? null);
        this.proposerTaux(this.form.controls.type.value);
        this.form.markAsPristine();
      }
    } catch (e) {
      this.erreurGlobale.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  private remplir(d: ClientDetail): void {
    this.fiche.set(d);
    this.typePrecedent = d.type;
    const c = this.form.controls;
    c.type.setValue(d.type);
    c.contacts.clear({ emitEvent: false });
    for (const ct of d.contacts) c.contacts.push(creerContact(ct), { emitEvent: false });
    if (this.actif("contacts") && c.contacts.length === 0) c.contacts.push(creerContact(), { emitEvent: false });
    c.autresAdresses.clear({ emitEvent: false });
    for (const a of d.autresAdresses) c.autresAdresses.push(creerAdresse(a), { emitEvent: false });
    c.remises.clear({ emitEvent: false });
    for (const r of d.remises) c.remises.push(creerRemise(r), { emitEvent: false });
    const t = (v: string | null) => v ?? "";
    this.form.patchValue({
      civilite: d.civilite ?? "",
      nom: t(d.nom),
      prenom: t(d.prenom),
      raisonSociale: t(d.raisonSociale),
      formeJuridique: t(d.formeJuridique),
      siret: t(d.siret),
      tvaIntracom: t(d.tvaIntracom),
      rna: t(d.rna),
      codeService: t(d.codeService),
      immatriculationCopro: t(d.immatriculationCopro),
      syndic: t(d.syndic),
      email: t(d.email),
      telephone: t(d.telephone),
      mobile: t(d.mobile),
      siteWeb: t(d.siteWeb),
      adresse: {
        ligne1: t(d.adresse?.ligne1 ?? null),
        ligne2: t(d.adresse?.ligne2 ?? null),
        codePostal: t(d.adresse?.codePostal ?? null),
        ville: t(d.adresse?.ville ?? null),
        pays: d.adresse?.pays ?? "France", // i18n-ignorer
      },
      contactPrincipal: indexPrincipal(d.contacts),
      tauxTvaId: d.tauxTvaId,
      conditionPaiementId: d.conditionPaiementId,
      categorieComptableId: d.categorieComptableId,
      tarifId: d.tarifId,
      commercialId: d.commercialId,
      encoursMax: d.encoursMax === null ? null : d.encoursMax / 100,
      langue: d.langue,
      compteCollectif: d.compteCollectif,
      iban: t(d.iban),
      bic: t(d.bic),
      bloque: d.bloque,
      motifBlocage: t(d.motifBlocage),
      alerte: t(d.alerte),
      notes: t(d.notes),
    });
    this.form.markAsPristine();
  }

  protected actif(champ: ChampVariable): boolean {
    return this.actifs().has(champ);
  }

  protected get contacts() {
    return this.form.controls.contacts;
  }

  /** Active les champs du type choisi ; les autres ne sont ni validés ni envoyés. */
  private appliquerType(t: TypeClient): void {
    const actifs = new Set(CHAMPS_PAR_TYPE[t]);
    for (const champ of CHAMPS_VARIABLES) {
      const control = this.form.get(champ)!;
      if (actifs.has(champ)) control.enable({ emitEvent: false });
      else control.disable({ emitEvent: false });
    }
    const c = this.form.controls;
    // Les choix de forme juridique diffèrent entre entreprise et collectivité.
    if (this.typePrecedent && this.typePrecedent !== t) c.formeJuridique.setValue("");
    // Les catégories réservées aux professionnels ne concernent pas un particulier.
    const categorie = this.referentiels.categories().find((k) => k.id === c.categorieComptableId.value);
    if (!estProfessionnel(t) && categorie?.professionnelsSeulement) c.categorieComptableId.setValue(null);
    if (!this.id) this.proposerTaux(t);
    if (actifs.has("contacts") && this.contacts.length === 0) this.contacts.push(creerContact());
    this.typePrecedent = t;
    this.erreurGlobale.set(null);
  }

  /** Taux proposé selon le type (10 % pour les logements), tant que l'utilisateur n'a pas choisi. */
  private proposerTaux(t: TypeClient): void {
    const c = this.form.controls.tauxTvaId;
    if (c.dirty || this.categorieImposante()) return;
    const actifs = this.parametres.tauxActifs();
    const voulu = INFO_TYPE[t].tvaDefaut * 100;
    const taux = actifs.find((x) => x.taux === voulu) ?? actifs.find((x) => x.parDefaut);
    if (taux) c.setValue(taux.id);
  }

  /** Une catégorie peut imposer son taux de vente (autoliquidation, export…). */
  private appliquerCategorie(): void {
    const c = this.form.controls.tauxTvaId;
    const categorie = this.categorieImposante();
    if (categorie) {
      c.setValue(categorie.tauxTvaVenteId);
      c.disable({ emitEvent: false });
    } else if (c.disabled) {
      c.enable({ emitEvent: false });
      if (!this.id) {
        c.markAsPristine();
        this.proposerTaux(this.form.controls.type.value);
      }
    }
  }

  protected utiliserSuggestionTva(tva: string): void {
    this.form.controls.tvaIntracom.setValue(tva);
    this.form.controls.tvaIntracom.markAsDirty();
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty && !this.enregistre;
  }

  protected async enregistrer(): Promise<void> {
    this.erreurGlobale.set(null);
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) {
      allerALaPremiereErreur(this.host.nativeElement, this.injector);
      return;
    }
    const fiche = this.fiche();
    if (fiche) {
      const pertes = pertesChangementType(fiche, this.form.controls.type.value);
      if (pertes.length) {
        const ok = await this.confirmation.confirmer({
          titre: $localize`Changer le type de ce client ?`,
          message: $localize`Ces informations ne concernent pas un client « ${INFO_TYPE[this.form.controls.type.value].label}:type: » et seront supprimées : ${pertes.join(", ")}:champs:.`,
          libelleConfirmer: $localize`Changer le type`,
          danger: true,
        });
        if (!ok) return;
      }
    }

    const { client, index } = this.construire();
    this.envoi.set(true);
    try {
      if (this.id) {
        const apres = await this.service.modifier(this.id, client);
        this.enregistre = true;
        this.notifications.succes($localize`:accord avec « client »|:« ${apres.nomAffiche}:nom: » a été mis à jour.`);
        await this.router.navigateByUrl(`/clients/${this.id}`);
      } else {
        const cree = await this.service.creer(client);
        this.enregistre = true;
        this.notifications.succes($localize`« ${cree.nomAffiche}:nom: » a été ajouté à vos clients (${cree.code}:code:).`);
        await this.router.navigateByUrl("/clients");
      }
    } catch (e) {
      const erreur = e as ErreurApp;
      const tiers = traducteurChemins(index);
      const remises = this.form.controls.remises.getRawValue();
      const traduire = (chemin: string) => traduireRemise(chemin, index.remises, remises) ?? tiers(chemin);
      if (appliquerErreurServeur(this.form, erreur, traduire)) {
        allerALaPremiereErreur(this.host.nativeElement, this.injector);
      } else {
        this.erreurGlobale.set(erreur.message);
      }
    } finally {
      this.envoi.set(false);
    }
  }

  /** Données à envoyer ; `index` garde la position des lignes envoyées dans le formulaire. */
  private construire(): { client: SaisieClient; index: { contacts: number[]; autresAdresses: number[]; remises: number[] } } {
    const v = this.form.getRawValue();
    const texte = (s: string) => s.trim() || null;
    const si = (champ: ChampVariable, s: string) => (this.actif(champ) ? texte(s) : null);
    const contacts = this.actif("contacts") ? versContacts(v.contacts, v.contactPrincipal) : { contacts: [], index: [] };
    const autres = versAutresAdresses(v.autresAdresses);
    const remises = versRemises(v.remises);

    return {
      index: { contacts: contacts.index, autresAdresses: autres.index, remises: remises.index },
      client: {
        type: v.type,
        civilite: this.actif("civilite") ? v.civilite || null : null,
        nom: si("nom", v.nom),
        prenom: si("prenom", v.prenom),
        raisonSociale: si("raisonSociale", v.raisonSociale),
        formeJuridique: si("formeJuridique", v.formeJuridique),
        siret: si("siret", v.siret),
        tvaIntracom: si("tvaIntracom", v.tvaIntracom),
        rna: si("rna", v.rna),
        codeService: si("codeService", v.codeService),
        immatriculationCopro: si("immatriculationCopro", v.immatriculationCopro),
        syndic: si("syndic", v.syndic),
        email: texte(v.email),
        telephone: texte(v.telephone),
        mobile: texte(v.mobile),
        siteWeb: texte(v.siteWeb),
        adresse: versAdressePrincipale(v.adresse),
        autresAdresses: autres.adresses,
        contacts: contacts.contacts,
        tauxTvaId: v.tauxTvaId,
        conditionPaiementId: v.conditionPaiementId,
        categorieComptableId: v.categorieComptableId,
        tarifId: v.tarifId,
        commercialId: v.commercialId,
        encoursMax: v.encoursMax === null ? null : Math.round(v.encoursMax * 100),
        langue: v.langue,
        compteCollectif: v.compteCollectif?.trim() || null,
        iban: texte(v.iban),
        bic: texte(v.bic),
        bloque: v.bloque,
        motifBlocage: v.bloque ? texte(v.motifBlocage) : null,
        alerte: texte(v.alerte),
        notes: texte(v.notes),
        remises: remises.remises,
      },
    };
  }
}
