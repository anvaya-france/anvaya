import { ChangeDetectionStrategy, Component, ElementRef, Injector, computed, inject, signal } from "@angular/core";
import { takeUntilDestroyed, toSignal } from "@angular/core/rxjs-interop";
import { debounceTime } from "rxjs";
import { FormArray, FormControl, NonNullableFormBuilder, ReactiveFormsModule, Validators } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { DECIMALES, RemiseGlobale, aUnMontant, depuisUnites, versUnites } from "../../core/calcul/calcul";
import { ArticleResume, AssociationArticle, LIBELLES_TYPE_ASSOCIATION } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { ClientsService } from "../../core/clients/clients.service";
import { ErreurApp, MESSAGE_HORS_TAURI, versErreurApp } from "../../core/commande";
import { AjoutConfiguration, ConfigurationLigne, SaisieConfiguration } from "../../core/configurateur/configurateur.model";
import { lireListeCodes } from "../../core/configurateur/configurateur.logique";
import { ConfigurateurService } from "../../core/configurateur/configurateur.service";
import { ParametresService } from "../../core/parametres/parametres.service";
import { ReferentielsService } from "../../core/tiers/referentiels.service";
import { groupesPrepares, quantitesDesLiens, texteSuivi, tvaDeLigne, versGroupesLignes, versSaisieLignes } from "../../core/ventes/lignes-vente";
import {
  AdresseDocument,
  DocumentDetail,
  INFO_TYPE_DOCUMENT,
  InfosClientDocument,
  LignePreparee,
  SaisieDocument,
  TypeDocument,
} from "../../core/ventes/ventes.model";
import { VentesService } from "../../core/ventes/ventes.service";
import { GrilleLignesComponent, IndicationLigne } from "../../shared/grille-lignes/grille-lignes.component";
import { ConfigurationLigneComponent } from "../../shared/configurateur/configuration-ligne";
import { GroupeLigne, OptionTva, RattachementLigne, TvaLigne, finDeGroupe, memeTva, nombreValidator, suitSaLigne } from "../../shared/grille-lignes/lignes";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ChampComponent } from "../../shared/ui/champ";
import { allerALaPremiereErreur, appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../shared/ui/mise-en-page";
import { NotificationService } from "../../shared/ui/notifications";
import { ChoixClientComponent } from "../../shared/ventes/choix-client";
import { TableauSituationComponent } from "../../shared/ventes/tableau-situation";
import { euros as eurosDe } from "../../core/calcul/calcul";
import { LANGUES, LangueDocument } from "../../core/i18n/langue";
import { formaterEuros, versDecimaleLocale } from "../../core/i18n/nombres";
import { selonNombre } from "../../core/i18n/pluriel";

const LIBELLES_ADRESSE: Record<AdresseDocument["type"], string> = {
  principale: $localize`:Type d'adresse:Adresse principale`,
  facturation: $localize`:Type d'adresse:Facturation`,
  livraison: $localize`:Type d'adresse:Livraison / chantier`,
  autre: $localize`:Type d'adresse:Autre adresse`,
};

const texte = (v: string | null | undefined) => {
  const t = (v ?? "").trim();
  return t ? t : null;
};

/**
 * Création et modification d'un document de vente (`/devis/nouveau`, `/devis/:id/modifier`).
 * Nouveau document : `?client=ID` choisit le client, `?depuis=ID` copie un document existant.
 */
@Component({
  selector: "app-editeur-document",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    RouterLink,
    IconComponent,
    PageHeaderComponent,
    ChampComponent,
    SectionFormulaireComponent,
    BarreActionsComponent,
    GrilleLignesComponent,
    ChoixClientComponent,
    TableauSituationComponent,
    ConfigurationLigneComponent,
  ],
  templateUrl: "./editeur-document.component.html",
})
export class EditeurDocumentComponent implements AvecModificationsNonEnregistrees {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly fb = inject(NonNullableFormBuilder);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly injector = inject(Injector);
  private readonly ventes = inject(VentesService);
  private readonly clients = inject(ClientsService);
  private readonly parametres = inject(ParametresService);
  private readonly referentiels = inject(ReferentielsService);
  private readonly notifications = inject(NotificationService);
  protected readonly catalogue = inject(CatalogueService);
  private readonly configurateur = inject(ConfigurateurService);

  protected readonly type = this.route.snapshot.data["type"] as TypeDocument;
  protected readonly info = INFO_TYPE_DOCUMENT[this.type];
  protected readonly id = Number(this.route.snapshot.paramMap.get("id")) || null;
  private readonly clientDemande = Number(this.route.snapshot.queryParamMap.get("client")) || null;
  private readonly depuis = Number(this.route.snapshot.queryParamMap.get("depuis")) || null;
  protected readonly horsTauri = this.ventes.disponible ? null : MESSAGE_HORS_TAURI;

  protected readonly textes = {
    clientVerrouille: $localize`Document lié à d'autres documents : le client ne change plus.`,
    montantHt: $localize`:Remise globale en montant:Montant HT (€)`,
    pourcentage: $localize`:Remise globale en pourcentage:Pourcentage`,
  };
  protected readonly messagesClient = { required: $localize`Choisissez un client.` };
  protected readonly descriptionDates =
    this.type === "bon_livraison" ? $localize`Date de la livraison.` : $localize`Dates, paiement et acompte.`;

  protected readonly form = this.fb.group({
    clientId: new FormControl<number | null>(null, Validators.required),
    date: ["", Validators.required],
    adresseFacturationId: new FormControl<number | null>(null),
    adresseChantierId: new FormControl<number | null>(null),
    contactId: new FormControl<number | null>(null),
    objet: [""],
    referenceClient: [""],
    commercialId: new FormControl<number | null>(null),
    tarifId: new FormControl<number | null>(null),
    conditionPaiementId: new FormControl<number | null>(null),
    dateValidite: [""],
    dateDebutTravaux: [""],
    dureeTravaux: [""],
    dateLivraison: [""],
    horsEtablissement: [false],
    gestionDechets: [""],
    acompte: ["", nombreValidator(DECIMALES.pourcentage, 0, 100)],
    /** Facture d'acompte : en pourcentage ou en montant TTC. */
    acompteMode: ["pourcentage" as "pourcentage" | "montant"],
    acompteMontant: ["", nombreValidator(DECIMALES.montant, 0)],
    retenue: ["", nombreValidator(DECIMALES.pourcentage, 0, 5)],
    dateEcheanceRetenue: [""],
    categorieOperation: [""],
    remiseType: ["aucune" as RemiseGlobale["type"]],
    remiseValeur: ["", nombreValidator(DECIMALES.pourcentage, 0)],
    introduction: [""],
    pied: [""],
    notesInternes: [""],
    /** Langue du document : celle du client, modifiable tant que le document l'est. */
    langue: this.fb.control<LangueDocument>("fr"),
    lignes: new FormArray<GroupeLigne>([]),
  });

  protected readonly fiche = signal<DocumentDetail | null>(null);
  /** Sous-lignes (éco-contribution, unités offertes, articles obligatoires) préparées au choix d'un
   *  article, et recalculées quand sa quantité change : partout sauf sur un avoir (étape C4b). */
  private readonly sousLignesPermises = this.type !== "avoir";
  /** Articles liés proposés : devis et commandes. */
  private readonly suggestionsPermises = this.type === "devis" || this.type === "commande_client";
  /** Codes de configuration tapés dans la cellule Code ou collés en liste (étape U5) : devis et commandes. */
  protected readonly codesPermis = this.type === "devis" || this.type === "commande_client";
  /** « Coller des codes » ouvert : le texte, ce qui a été refusé, envoi en cours. */
  protected readonly collage = signal<{ texte: string; refus: { texte: string; erreur: string }[]; envoi: boolean } | null>(null);
  /** Une règle « quantité offerte » est active : les unités offertes suivent la quantité. */
  private offresActives = false;
  /** Articles liés proposés après le choix d'un article. */
  protected readonly suggestions = signal<{ cle: string; designation: string; liste: AssociationArticle[] } | null>(null);
  /** Assistant de configuration ouvert sur une ligne (étape C7a) ; `nouvelle` : l'article vient
   *  d'être choisi (« Annuler » rend la ligne vide). */
  protected readonly configuration = signal<{
    cle: string;
    articleId: number;
    designation: string;
    quantite: number;
    saisie: SaisieConfiguration | null;
    copie: ConfigurationLigne | null;
    lectureSeule: boolean;
    nouvelle: boolean;
    /** Lecture d'un code : la ligne telle qu'elle était, rendue par « Annuler » (audit). */
    avant?: ReturnType<GroupeLigne["getRawValue"]>;
  } | null>(null);
  protected readonly libellesAssociation = LIBELLES_TYPE_ASSOCIATION;
  /** Offres refusées pendant la saisie (« clé de la ligne:rattachement ») : pas reproposées. */
  private readonly refusees = new Set<string>();
  /** Dernière quantité vue de chaque ligne d'article, et recalculs en cours. */
  private readonly quantites = new Map<string, string>();
  private readonly derniersRecalculs = new Map<string, number>();
  private readonly recalculs = new Set<Promise<unknown>>();
  private jeton = 0;
  /** Lignes configurées que le serveur refuse à leur quantité (clé → motif) : l'enregistrement
   *  attend qu'on les reconfigure ou qu'on change la quantité (audit). */
  private readonly configurationsRefusees = new Map<string, string>();
  /** Prix et remise posés par la configuration (clé → saisie) : une nouvelle quantité ne les
   *  remplace que s'ils n'ont pas été retouchés. */
  private readonly prixConfigures = new Map<string, { prix: string; remise: string }>();
  protected readonly infos = signal<InfosClientDocument | null>(null);
  protected readonly chargement = signal(true);
  protected readonly envoi = signal(false);
  protected readonly erreurGlobale = signal<string | null>(null);
  private pret = false;
  private enregistre = false;

  private readonly valeurs = toSignal(this.form.valueChanges, { initialValue: this.form.getRawValue() });

  /** Taux proposés : actifs, plus ceux déjà présents sur le document. */
  protected readonly optionsTva = computed<OptionTva[]>(() => {
    if (this.infos()?.franchise) return [{ id: null, taux: 0, libelle: $localize`TVA non applicable` }];
    const utilises = new Set(this.fiche()?.lignes.map((l) => l.tauxTvaId) ?? []);
    return this.parametres
      .tauxTva()
      .filter((t) => t.actif || utilises.has(t.id))
      .map((t) => ({ id: t.id, taux: t.taux, libelle: t.libelleAffiche || t.libelle }));
  });

  private tvaParId(id: number | null): TvaLigne | null {
    if (id === null) return null;
    const t = this.parametres.tauxTva().find((x) => x.id === id);
    return t ? { id: t.id, taux: t.taux } : null;
  }

  protected readonly tvaParDefaut = computed<TvaLigne>(() => {
    const infos = this.infos();
    if (infos?.franchise) return { id: null, taux: 0 };
    const defaut = this.parametres.tauxTva().find((t) => t.parDefaut);
    return this.tvaParId(infos?.tauxTvaId ?? null) ?? (defaut ? { id: defaut.id, taux: defaut.taux } : { id: null, taux: 2000 });
  });

  protected readonly tvaVerrouillee = computed(() => {
    const infos = this.infos();
    return !!infos && (infos.franchise || infos.tauxImposeId !== null);
  });

  protected readonly remiseGlobale = computed<RemiseGlobale>(() => {
    const v = this.valeurs();
    const decimales = v.remiseType === "montant" ? DECIMALES.montant : DECIMALES.pourcentage;
    const valeur = versUnites(v.remiseValeur ?? "", decimales) ?? 0;
    if (v.remiseType === "aucune" || valeur <= 0) return { type: "aucune" };
    return { type: v.remiseType === "montant" ? "montant" : "pourcentage", valeur };
  });

  protected readonly adresses = computed(() =>
    (this.infos()?.adresses ?? []).map((a) => ({
      id: a.id,
      libelle: `${a.libelle ?? LIBELLES_ADRESSE[a.type]} - ${a.texte.split("\n").join(", ")}`,
    })),
  );

  /** Valeurs proposées : actives, plus celles du document et du client (même désactivées). */
  private proposes<T extends { id: number | null; actif: boolean }>(liste: T[], document?: number | null, client?: number | null): T[] {
    return liste.filter((x) => x.actif || (x.id !== null && (x.id === document || x.id === client)));
  }
  protected readonly commerciaux = computed(() =>
    this.proposes(this.referentiels.commerciaux(), this.fiche()?.commercialId, this.infos()?.commercialId),
  );
  protected readonly tarifs = computed(() => this.proposes(this.referentiels.tarifs(), this.fiche()?.tarifId, this.infos()?.tarifId));
  protected readonly conditions = computed(() =>
    this.proposes(this.referentiels.conditions(), this.fiche()?.conditionPaiementId, this.infos()?.conditionPaiementId),
  );

  /** Points d'attention pendant la saisie (les mentions s'affichent sur le document enregistré). */
  protected readonly avertissements = computed(() => {
    const v = this.valeurs();
    const infos = this.infos();
    const liste: string[] = [];
    if (this.type === "devis") {
      if (!v.dateValidite) liste.push($localize`Date de validité du devis non précisée.`);
      // Mentions des devis de travaux : seulement pour les travaux du bâtiment (étape G2).
      if (this.vocabulaire().travaux) {
        if (!v.dateDebutTravaux) liste.push($localize`Date de début des travaux non précisée.`);
        if (infos && !infos.adresses.length) liste.push($localize`Le client n'a pas d'adresse : le lieu des travaux ne figurera pas sur le devis.`);
        if (!(v.gestionDechets ?? "").trim()) liste.push($localize`Gestion des déchets non précisée (modalités d'enlèvement, de tri et point de collecte).`);
      }
    }
    return liste;
  });

  protected readonly estParticulier = computed(() => this.infos()?.type === "particulier");
  /** Langues des documents (sans la pseudo-langue de développement). */
  protected readonly langues = LANGUES;
  /**
   * Le choix de la langue ne s'affiche que s'il sert : document ou client dans une autre langue
   * que le français. Tout en français, il chargerait l'écran pour rien.
   */
  protected readonly langueVisible = computed(() => (this.valeurs().langue ?? "fr") !== "fr" || (this.infos()?.langue ?? "fr") !== "fr");

  /** Vocabulaire de l'activité : chantier, livraison ou intervention (étape G2). */
  protected readonly vocabulaire = this.parametres.vocabulaire;
  /** Début et durée des travaux : travaux du bâtiment, ou déjà renseignés. */
  protected readonly avecTravaux = computed(() => this.vocabulaire().travaux || !!this.valeurs().dateDebutTravaux || !!this.valeurs().dureeTravaux);
  protected readonly avecDechets = computed(() => this.vocabulaire().travaux || !!(this.valeurs().gestionDechets ?? "").trim());
  protected readonly avecRetenue = computed(() => this.vocabulaire().travaux || this.retenueSaisie() > 0);

  /** Champs selon le type : devis, commande, bon de livraison. */
  protected readonly champs = {
    validite: this.type === "devis",
    travaux: this.type === "devis" || this.type === "commande_client",
    acompte: this.type === "devis" || this.type === "commande_client",
    livraisonPrevue: this.type === "commande_client",
    dateExecution: this.type === "facture",
    conditions: this.type !== "bon_livraison" && this.type !== "avoir",
    retenue: this.type === "devis" || this.type === "commande_client" || this.type === "facture",
    operation: this.type === "facture",
  };

  /** Comment se saisissent les lignes : grille, situation (avancement), acompte (formulaire), avoir d'annulation (figé). */
  protected readonly modeLignes = computed<"grille" | "situation" | "acompte" | "annulation">(() => {
    const d = this.fiche();
    if (!d) return "grille";
    if (d.type === "facture" && d.nature === "acompte") return "acompte";
    if (d.type === "facture" && d.lignes.some((l) => l.avancement !== null)) return "situation";
    if (d.type === "avoir" && d.natureAvoir === "annulation") return "annulation";
    return "grille";
  });
  protected readonly retenueSaisie = computed(() => versUnites(this.valeurs().retenue || "0", DECIMALES.pourcentage) ?? 0);
  protected readonly sousTitre = {
    devis: $localize`Les prix, la TVA et les mentions légales sont proposés à partir du client et de la bibliothèque.`,
    commande_client: $localize`Les prix et la TVA sont proposés à partir du client et de la bibliothèque.`,
    bon_livraison: $localize`Indiquez les quantités réellement livrées.`,
    facture: $localize`Une facture reste modifiable jusqu'à son émission ; elle reçoit alors son numéro définitif.`,
    avoir: $localize`:avoir (document)|Sous-titre de l'éditeur d'avoir:Un avoir reprend des lignes de sa facture ; il reçoit son numéro à l'émission.`,
  }[this.type];
  protected readonly libelleDate = this.type === "bon_livraison" ? $localize`Date de livraison` : $localize`:Date d'un document:Date`;
  protected readonly libelleLieu = computed(() =>
    this.type === "bon_livraison" ? $localize`Adresse de livraison` : this.vocabulaire().lieu,
  );
  protected readonly titreSectionClient = computed(() =>
    this.type === "bon_livraison" ? $localize`Client et livraison` : this.vocabulaire().sectionClient,
  );
  /** Lien de retour : « Devis D-1 » en modification, « Devis » (la liste) sinon. */
  protected readonly libelleRetour = computed(() =>
    this.id ? $localize`:Lien de retour, type et numéro du document:${this.info.libelle}:document: ${this.fiche()?.numero ?? ""}:numero:` : this.info.pluriel,
  );
  /** « Modifier le devis D-1 », ou « Nouveau devis ». */
  protected readonly titrePage = computed(() =>
    this.id ? $localize`:Titre de page, action et numéro du document:${this.info.modifier}:action: ${this.fiche()?.numero ?? ""}:numero:` : this.info.nouveau,
  );

  /** Document lié à d'autres (devis d'origine, livraisons…) : le client ne change plus. */
  protected readonly clientVerrouille = computed(() => (this.fiche()?.liens.length ?? 0) > 0);

  /** Suivi des livraisons sous chaque ligne enregistrée (commande, bon de livraison). */
  protected readonly indications = computed(() => {
    const d = this.fiche();
    const carte = new Map<number, IndicationLigne>();
    if (!d) return carte;
    const qte = (q: number) => depuisUnites(q, DECIMALES.quantite);
    for (const s of d.facturation) {
      const ligne = d.lignes.find((l) => l.id === s.ligneId);
      // L'éco-contribution suit sa ligne : rien à indiquer sous elle.
      if (!ligne || ligne.rattachement === "eco_contribution") continue;
      const texte =
        d.type === "avoir" && s.reference === 0 && s.quantiteReference > 0
          ? $localize`:Suivi d'une ligne d'avoir, en quantités:Facturé ${qte(s.quantiteReference)}:facture: · déjà crédité ${qte(s.quantiteDeja)}:credite: · maximum ${qte(s.quantiteMax)}:maximum:`
          : d.type === "avoir"
            ? $localize`:Suivi d'une ligne d'avoir, en montants:Facturé ${this.eurosFr(s.reference)}:facture: · déjà crédité ${this.eurosFr(s.montantDeja)}:credite: · maximum ${this.eurosFr(s.montantMax)}:maximum:`
            : $localize`:Suivi d'une ligne de facture, quantité commandée, facturée, maximum:Cdé ${qte(s.quantiteReference)}:commande: · facturé ${qte(s.quantiteDeja)}:facture: · maximum ${qte(s.quantiteMax)}:maximum:`;
      carte.set(s.ligneId, { texte, articleFige: true, suppressionInterdite: false });
    }
    for (const s of d.suivi) {
      const ligne = d.lignes.find((l) => l.id === s.ligneId);
      if (!ligne || ligne.rattachement === "eco_contribution") continue;
      if (d.type === "bon_livraison") {
        carte.set(s.ligneId, { texte: texteSuivi(d.type, s, ligne.quantite, true), articleFige: true, suppressionInterdite: false });
      } else if (s.livrable || s.livre + s.enPreparation > 0 || s.facturee) {
        const engagee = s.livre + s.enPreparation > 0;
        // Facturée : la configuration est figée, comme le serveur l'exige (sixième audit :
        // « Configurer » échouait ensuite à l'enregistrement) ; la quantité reste suivie.
        carte.set(s.ligneId, {
          texte: texteSuivi(d.type, s, ligne.quantite, false),
          articleFige: engagee,
          suppressionInterdite: engagee,
          configurationFigee: !!s.facturee,
        });
      }
    }
    return carte;
  });

  /** Avoir : suivi des lignes (ligne facturée) pour l'éco-contribution reprise. */
  protected readonly suivisAvoir = computed(() => {
    const d = this.fiche();
    return d?.type === "avoir" ? new Map(d.facturation.map((s) => [s.ligneId, s])) : null;
  });

  /** Le groupe de cette ligne suit-il sa quantité (article obligatoire au prorata) ? Sur un bon de
   *  livraison ou une facture, une ligne reprise d'une commande se saisit (ce qui part vraiment). */
  private suitSaQuantite(ligne: GroupeLigne): boolean {
    if (this.type === "devis" || this.type === "commande_client") return true;
    const id = ligne.controls.meta.value.id;
    return this.type !== "avoir" && !(id !== null && this.indications().get(id)?.articleFige);
  }

  protected eurosFr(centimes: number): string {
    return formaterEuros(eurosDe(centimes));
  }

  /** Nom d'un contact proposé, « (principal) » pour le contact principal. */
  protected libelleContact(ct: { nom: string; principal: boolean }): string {
    return ct.principal ? $localize`:Contact principal du client:${ct.nom}:nom: (principal)` : ct.nom;
  }

  constructor() {
    this.form.controls.clientId.valueChanges.pipe(takeUntilDestroyed()).subscribe((id) => {
      if (this.pret && id !== null) void this.changerClient(id);
    });
    // Quantité d'une ligne changée : unités offertes et articles obligatoires recalculés.
    this.form.controls.lignes.valueChanges.pipe(debounceTime(400), takeUntilDestroyed()).subscribe(() => this.surveillerQuantites());
    void this.preparer();
  }

  private async preparer(): Promise<void> {
    if (!this.ventes.disponible) {
      this.chargement.set(false);
      return;
    }
    try {
      const [, , , , regles] = await Promise.all([
        this.clients.charger(),
        this.catalogue.charger(),
        this.parametres.chargerTaux(),
        this.referentiels.charger(),
        this.sousLignesPermises ? this.catalogue.listerRegles() : Promise.resolve([]),
      ]);
      this.offresActives = regles.some((r) => r.actif && r.action === "quantite_offerte");
      if (this.id) {
        const d = await this.ventes.lire(this.id);
        this.fiche.set(d);
        this.infos.set(await this.ventes.infosClient(d.clientId));
        this.remplir(d);
        if (this.clientVerrouille()) this.form.controls.clientId.disable();
      } else {
        const s = await this.ventes.preparer(this.type, this.clientDemande, this.depuis);
        if (s.clientId) this.infos.set(await this.ventes.infosClient(s.clientId));
        this.remplir(s);
      }
      this.form.markAsPristine();
    } catch (e) {
      this.erreurGlobale.set(versErreurApp(e).message);
    } finally {
      this.pret = true;
      this.chargement.set(false);
    }
  }

  private remplir(d: SaisieDocument | DocumentDetail): void {
    const remise = d.remiseGlobale;
    this.form.patchValue({
      clientId: d.clientId,
      date: d.date,
      adresseFacturationId: d.adresseFacturationId,
      adresseChantierId: d.adresseChantierId,
      contactId: d.contactId,
      objet: d.objet ?? "",
      referenceClient: d.referenceClient ?? "",
      commercialId: d.commercialId,
      tarifId: d.tarifId,
      conditionPaiementId: d.conditionPaiementId,
      dateValidite: d.dateValidite ?? "",
      dateDebutTravaux: d.dateDebutTravaux ?? "",
      dureeTravaux: d.dureeTravaux ?? "",
      dateLivraison: d.dateLivraison ?? "",
      horsEtablissement: d.horsEtablissement,
      retenue: d.retenuePourcent ? depuisUnites(d.retenuePourcent, DECIMALES.pourcentage) : "",
      dateEcheanceRetenue: d.dateEcheanceRetenue ?? "",
      categorieOperation: d.categorieOperation ?? "",
      acompteMode: d.acompteMontantTtc ? "montant" : "pourcentage",
      acompteMontant: d.acompteMontantTtc ? depuisUnites(d.acompteMontantTtc, DECIMALES.montant) : "",
      gestionDechets: d.gestionDechets ?? "",
      acompte: d.acomptePourcent ? depuisUnites(d.acomptePourcent, DECIMALES.pourcentage) : "",
      remiseType: remise.type,
      remiseValeur:
        remise.type === "aucune" ? "" : depuisUnites(remise.valeur, remise.type === "montant" ? DECIMALES.montant : DECIMALES.pourcentage),
      introduction: d.introduction ?? "",
      pied: d.pied ?? "",
      notesInternes: d.notesInternes ?? "",
      langue: d.langue ?? "fr",
    });
    const lignes = this.form.controls.lignes;
    lignes.clear();
    const groupes = versGroupesLignes(d.lignes, (l) =>
      tvaDeLigne(this.optionsTva(), l.tauxTvaId, "tauxTva" in l ? l.tauxTva : (this.tvaParId(l.tauxTvaId)?.taux ?? 0)),
    );
    for (const g of groupes) lignes.push(g);
    // Un prix configuré jamais retouché suit encore la quantité après réouverture (sixième
    // audit : seul le document ouvert s'en souvenait).
    this.prixConfigures.clear();
    for (const g of groupes) {
      const p = g.controls.meta.value.configuration?.prixLigne;
      if (!p) continue;
      const prix = depuisUnites(p.prixUnitaire, DECIMALES.prix);
      const remise = p.remise ? depuisUnites(p.remise, DECIMALES.pourcentage) : "";
      if (prix === g.controls.prixUnitaire.value && remise === g.controls.remise.value) this.retenirPrixConfigure(g);
    }
    quantitesDesLiens(groupes, (g) => this.suitSaQuantite(g));
    this.surveillerQuantites();
  }

  /** Taux d'une ligne préparée parmi les options de la grille. */
  private tvaPreparee(p: LignePreparee): TvaLigne {
    return tvaDeLigne(this.optionsTva(), p.ligne.tauxTvaId, p.tauxTva);
  }

  /** Remplace les sous-lignes d'une ligne par celles préparées par le serveur. */
  private remplacerSousLignes(ligne: GroupeLigne, preparee: LignePreparee): void {
    const lignes = this.form.controls.lignes;
    const i = lignes.controls.indexOf(ligne);
    if (i < 0) return;
    const fin = finDeGroupe(lignes.getRawValue(), i);
    for (let k = fin - 1; k > i; k--) lignes.removeAt(k, { emitEvent: false });
    const cle = ligne.controls.meta.value.cle;
    const sous = (preparee.sousLignes ?? [])
      .filter((s) => !this.refusees.has(`${cle}:${s.ligne.rattachement}`) || s.ligne.rattachement === "eco_contribution")
      .flatMap((s) => groupesPrepares(s, (p) => this.tvaPreparee(p), cle));
    sous.forEach((g, k) => lignes.insert(i + 1 + k, g, { emitEvent: k === sous.length - 1 }));
    quantitesDesLiens(lignes.controls, (g) => this.suitSaQuantite(g));
  }

  /** Sous-ligne retirée dans la grille : l'offre ne revient pas pendant cette saisie. */
  protected sousLigneRetiree(e: { parent: string; rattachement: RattachementLigne }): void {
    this.refusees.add(`${e.parent}:${e.rattachement}`);
  }

  /** Lignes d'article dont la quantité a changé : unités offertes et articles obligatoires
   *  recalculés ; une ligne configurée est toujours réévaluée (ses règles et ses prix peuvent
   *  lire la quantité). */
  private surveillerQuantites(): void {
    const lignes = this.form.controls.lignes.controls;
    for (const l of lignes) {
      const m = l.controls.meta.value;
      if (l.controls.type.value !== "article" || m.rattachement || m.articleId === null) continue;
      const configuree = !!m.configuration;
      // Plus configurée (autre article choisi) : un refus d'avant ne bloque plus rien.
      if (!configuree) this.configurationsRefusees.delete(m.cle);
      if (!this.sousLignesPermises && !configuree) continue;
      const q = l.controls.quantite.value;
      const avant = this.quantites.get(m.cle);
      this.quantites.set(m.cle, q);
      if (avant === undefined || avant === q || this.indications().get(m.id ?? -1)?.articleFige) continue;
      const suit = lignes.some((x) => x.controls.meta.value.parent === m.cle && suitSaLigne(x.controls.meta.value.rattachement));
      if (configuree || this.offresActives || suit) void this.recalculer(l);
    }
  }

  /** Retient le prix posé par la configuration d'une ligne (voir `prixConfigures`). */
  private retenirPrixConfigure(ligne: GroupeLigne): void {
    if (!ligne.controls.meta.value.configuration) return;
    this.prixConfigures.set(ligne.controls.meta.value.cle, { prix: ligne.controls.prixUnitaire.value, remise: ligne.controls.remise.value });
    this.configurationsRefusees.delete(ligne.controls.meta.value.cle);
  }

  /** Recalcule les sous-lignes d'une ligne pour sa nouvelle quantité (jamais son prix). */
  private async recalculer(ligne: GroupeLigne): Promise<void> {
    const m = ligne.controls.meta.value;
    const q = versUnites(ligne.controls.quantite.value, DECIMALES.quantite);
    if (m.articleId === null || q === null || q <= 0) return;
    const jeton = ++this.jeton;
    this.derniersRecalculs.set(m.cle, jeton);
    const v = this.form.getRawValue();
    const appel = this.ventes.preparerLignes({ clientId: v.clientId, tarifId: v.tarifId, date: v.date || null, langue: v.langue }, [
      { articleId: m.articleId, quantite: q, configuration: m.configuration?.saisie ?? null },
    ]);
    this.recalculs.add(appel);
    // Réponse dépassée (autre recalcul, article ou quantité changés) : ignorée.
    const depassee = () =>
      this.derniersRecalculs.get(m.cle) !== jeton ||
      ligne.controls.meta.value.articleId !== m.articleId ||
      versUnites(ligne.controls.quantite.value, DECIMALES.quantite) !== q ||
      !this.form.controls.lignes.controls.includes(ligne);
    try {
      const [p] = await appel;
      if (!p || depassee()) return;
      if (m.configuration) this.reconfigurer(ligne, p);
      else if (this.sousLignesPermises) this.reconcilier(ligne, p);
    } catch (e) {
      const erreur = versErreurApp(e);
      if (m.configuration && !depassee() && erreur.champ === "configuration") {
        // La configuration ne vaut pas pour cette quantité (une règle la bloque) : la ligne
        // garde son ancienne copie, et l'enregistrement attend.
        this.configurationsRefusees.set(m.cle, erreur.message);
        this.notifications.erreur(erreur.message);
      } else if (m.configuration && !depassee()) {
        // Modèle retiré ou désactivé : la ligne garde sa copie telle quelle (audit), sa
        // quantité change quand même.
        this.notifications.info($localize`${ligne.controls.code.value}:code: : ${erreur.message}:erreur: La ligne garde sa configuration.`);
      } else if (!depassee()) {
        this.notifications.erreur(erreur.message);
      }
    } finally {
      this.recalculs.delete(appel);
    }
  }

  /**
   * Ligne configurée réévaluée pour sa nouvelle quantité : nouvelle copie et nouveau coût ; le
   * texte et le prix suivent s'ils n'ont pas été retouchés (sinon une notification donne le
   * prix de la configuration) ; les articles ajoutés par les règles apparaissent ou partent.
   */
  private reconfigurer(ligne: GroupeLigne, p: LignePreparee): void {
    const m = ligne.controls.meta.value;
    const ancienne = m.configuration;
    const l = p.ligne;
    this.configurationsRefusees.delete(m.cle);
    const prix = depuisUnites(l.prixUnitaire, DECIMALES.prix);
    const remise = l.remise ? depuisUnites(l.remise, DECIMALES.pourcentage) : "";
    const pose = this.prixConfigures.get(m.cle);
    const prixIntact = !!pose && pose.prix === ligne.controls.prixUnitaire.value && pose.remise === ligne.controls.remise.value;
    const changement: Partial<ReturnType<GroupeLigne["getRawValue"]>> = {
      meta: { ...m, coutUnitaire: l.coutUnitaire, configuration: l.configuration ?? m.configuration },
    };
    if (ancienne && ligne.controls.designation.value === ancienne.texte) changement.designation = l.designation;
    if (ancienne && ligne.controls.description.value === ancienne.description.join("\n")) changement.description = l.description ?? "";
    const prixChange = prix !== ligne.controls.prixUnitaire.value || remise !== ligne.controls.remise.value;
    // Un prix posé par la configuration et jamais retouché suit, « sur demande » compris (il
    // ne garde pas l'ancien prix en silence, audit).
    if (prixIntact) {
      changement.prixUnitaire = prix;
      changement.remise = remise;
    }
    ligne.patchValue(changement);
    if (prixIntact) this.retenirPrixConfigure(ligne);
    const code = ligne.controls.code.value;
    if (p.surDemande) {
      this.notifications.info($localize`${code}:code: : prix sur demande pour cette quantité, indiquez le prix de la ligne.`);
    } else if (prixChange) {
      this.notifications.info(
        prixIntact
          ? $localize`${code}:code: : prix recalculé pour cette quantité (${prix}:prix: € HT).`
          : $localize`${code}:code: : pour cette quantité, la configuration donne ${prix}:prix: € HT (prix de la ligne gardé).`,
      );
    }
    for (const a of p.avertissements ?? []) this.notifications.info(a);
    if (this.sousLignesPermises) {
      this.reconcilier(ligne, p);
      this.reconcilierAjouts(ligne, p, ancienne?.ajouts ?? []);
    }
    this.form.controls.lignes.markAsDirty();
  }

  /** Articles ajoutés par les règles de la configuration : ceux qui n'y sont plus partent, les
   *  nouveaux s'ajoutent à la fin du groupe ; un article que l'ancienne configuration ajoutait
   *  déjà et qui n'est plus sous la ligne a été retiré à la main : il ne revient pas (les
   *  autres, si : audit). */
  private reconcilierAjouts(ligne: GroupeLigne, p: LignePreparee, avant: AjoutConfiguration[]): void {
    const lignes = this.form.controls.lignes;
    const cle = ligne.controls.meta.value.cle;
    const prepares = (p.sousLignes ?? []).filter((s) => s.ligne.rattachement === "ajout_configuration");
    const i = lignes.controls.indexOf(ligne);
    if (i < 0) return;
    const existants = lignes.controls
      .slice(i + 1, finDeGroupe(lignes.getRawValue(), i))
      .filter((x) => x.controls.meta.value.parent === cle && x.controls.meta.value.rattachement === "ajout_configuration");
    // Un article qui n'est plus ajouté part avec ses propres sous-lignes (son éco-contribution :
    // audit, elle restait facturée seule).
    for (const x of existants) {
      if (prepares.some((s) => s.ligne.articleId === x.controls.meta.value.articleId)) continue;
      const k = lignes.controls.indexOf(x);
      const fin = finDeGroupe(lignes.getRawValue(), k);
      for (let j = fin - 1; j >= k; j--) lignes.removeAt(j);
    }
    for (const s of prepares) {
      if (existants.some((x) => x.controls.meta.value.articleId === s.ligne.articleId)) continue;
      // Retiré à la main seulement s'il avait une quantité : une quantité par produit arrondie à
      // 0 (0,0004 h) ne faisait pas de sous-ligne avant (audit : il ne venait jamais).
      if (avant.some((a) => a.articleId === s.ligne.articleId && a.quantite > 0)) continue;
      const fin = finDeGroupe(lignes.getRawValue(), lignes.controls.indexOf(ligne));
      const groupes = groupesPrepares(s, (x) => this.tvaPreparee(x), cle);
      groupes.forEach((g, k) => lignes.insert(fin + k, g));
      this.notifications.info($localize`:accord avec « article »|Article ajouté par la configuration:${ligne.controls.code.value}:code: : ${s.ligne.designation}:designation: ajouté par la configuration.`);
    }
    quantitesDesLiens(lignes.controls, (g) => this.suitSaQuantite(g), new Set([cle]));
  }

  /** Unités offertes (ajoutées, changées, retirées) et quantités des articles obligatoires. */
  private reconcilier(ligne: GroupeLigne, p: LignePreparee): void {
    const lignes = this.form.controls.lignes;
    const i = lignes.controls.indexOf(ligne);
    if (i < 0) return;
    const cle = ligne.controls.meta.value.cle;
    const fin = finDeGroupe(lignes.getRawValue(), i);
    const sous = lignes.controls.slice(i + 1, fin).filter((x) => x.controls.meta.value.parent === cle);
    const offert = sous.find((x) => x.controls.meta.value.rattachement === "quantite_offerte");
    const offertPrepare = p.sousLignes?.find((s) => s.ligne.rattachement === "quantite_offerte");
    if (offertPrepare && !this.refusees.has(`${cle}:quantite_offerte`)) {
      const quantite = depuisUnites(offertPrepare.ligne.quantite, DECIMALES.quantite);
      // Le coût suit celui de sa ligne, comme en Rust (`rattachement::aligner`) : audit, il
      // gardait le premier coût.
      if (offert)
        offert.patchValue({
          quantite,
          designation: offertPrepare.ligne.designation,
          meta: { ...offert.controls.meta.value, coutUnitaire: ligne.controls.meta.value.coutUnitaire ?? offert.controls.meta.value.coutUnitaire },
        });
      else {
        lignes.insert(i + 1, groupesPrepares(offertPrepare, (x) => this.tvaPreparee(x), cle)[0]);
        this.notifications.info($localize`:Notification, code de la ligne et désignation des unités offertes:${ligne.controls.code.value}:code: : ${offertPrepare.ligne.designation}:designation:.`);
      }
    } else if (offert) {
      lignes.removeAt(lignes.controls.indexOf(offert));
    }
    // Articles obligatoires et ajoutés par la configuration : quantités du serveur.
    for (const s of p.sousLignes ?? []) {
      if (!suitSaLigne(s.ligne.rattachement)) continue;
      const existant = sous.find((x) => x.controls.meta.value.rattachement === s.ligne.rattachement && x.controls.meta.value.articleId === s.ligne.articleId);
      existant?.patchValue({ quantite: depuisUnites(s.ligne.quantite, DECIMALES.quantite) });
    }
    // Quantités du serveur : nouvelles références des articles obligatoires de cette ligne.
    quantitesDesLiens(lignes.controls, (g) => this.suitSaQuantite(g), new Set([cle]));
  }

  /** Article lié proposé : ajouté comme une ligne ordinaire après le groupe de sa ligne. */
  protected async ajouterSuggestion(cle: string, a: AssociationArticle): Promise<void> {
    const lignes = this.form.controls.lignes;
    const parent = lignes.controls.find((l) => l.controls.meta.value.cle === cle);
    const qParent = parent ? (versUnites(parent.controls.quantite.value, DECIMALES.quantite) ?? 1000) : 1000;
    const v = this.form.getRawValue();
    try {
      const [p] = await this.ventes.preparerLignes(
        { clientId: v.clientId, tarifId: v.tarifId, date: v.date || null, langue: v.langue },
        [{ articleId: a.articleId, quantite: Math.round((qParent * a.quantite) / 1000) }],
      );
      if (!p) return;
      const i = parent ? lignes.controls.indexOf(parent) : -1;
      const position = i >= 0 ? finDeGroupe(lignes.getRawValue(), i) : lignes.length;
      const groupes = groupesPrepares(p, (x) => this.tvaPreparee(x));
      groupes.forEach((g, k) => lignes.insert(position + k, g, { emitEvent: k === groupes.length - 1 }));
      quantitesDesLiens(lignes.controls, (g) => this.suitSaQuantite(g));
      lignes.markAsDirty();
      this.suggestions.update((s) => (s ? { ...s, liste: s.liste.filter((x) => x !== a) } : s));
      if (!this.suggestions()?.liste.length) this.suggestions.set(null);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  /** Nouveau client : adresses, contact, conditions et TVA proposés. */
  private async changerClient(clientId: number): Promise<void> {
    try {
      const infos = await this.ventes.infosClient(clientId);
      this.infos.set(infos);
      this.form.patchValue({
        adresseFacturationId: infos.adresseFacturationId,
        adresseChantierId: infos.adresseChantierId,
        contactId: infos.contactId,
        commercialId: infos.commercialId,
        tarifId: infos.tarifId,
        conditionPaiementId: infos.conditionPaiementId,
        langue: infos.langue,
      });
      if (infos.type !== "particulier") this.form.controls.horsEtablissement.setValue(false);
      // Taux imposé (catégorie, franchise) ou taux du client : appliqué aux lignes déjà saisies.
      const cible = infos.franchise ? { id: null, taux: 0 } : this.tvaParId(infos.tauxImposeId ?? infos.tauxClientId);
      if (cible) {
        const aChanger = this.form.controls.lignes.controls.filter((l) => aUnMontant(l.controls.type.value) && !memeTva(l.controls.tva.value, cible));
        for (const l of aChanger) l.controls.tva.setValue(cible);
        if (aChanger.length) this.notifications.info($localize`La TVA des lignes a été ajustée au taux de ce client.`);
      }
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  /** Article choisi dans la grille : meilleur prix pour ce client et règle de TVA. Un article
   *  configurable ouvre l'assistant (étape C7a). */
  protected async articleChoisi(evenement: { index: number; article: ArticleResume }): Promise<void> {
    const ligne = this.form.controls.lignes.at(evenement.index);
    if (evenement.article.configurable) {
      this.ouvrirConfiguration(ligne, { nouvelle: true });
      return;
    }
    const v = this.form.getRawValue();
    try {
      const [preparee] = await this.ventes.preparerLignes(
        { clientId: v.clientId, tarifId: v.tarifId, date: v.date || null, langue: v.langue },
        [{ articleId: evenement.article.id, quantite: versUnites(ligne.controls.quantite.value, DECIMALES.quantite) }],
      );
      if (!preparee || ligne.controls.meta.value.articleId !== evenement.article.id || !this.form.controls.lignes.controls.includes(ligne)) return;
      const l = preparee.ligne;
      ligne.patchValue({
        description: l.description ?? "",
        unite: l.unite ?? "",
        prixUnitaire: depuisUnites(l.prixUnitaire, DECIMALES.prix),
        remise: l.remise ? depuisUnites(l.remise, DECIMALES.pourcentage) : "",
        tva: tvaDeLigne(this.optionsTva(), l.tauxTvaId, preparee.tauxTva),
        meta: { ...ligne.controls.meta.value, nature: l.nature, coutUnitaire: l.coutUnitaire },
      });
      if (this.sousLignesPermises) {
        this.remplacerSousLignes(ligne, preparee);
        this.quantites.set(ligne.controls.meta.value.cle, ligne.controls.quantite.value);
        for (const a of preparee.avertissements ?? []) this.notifications.info(a);
      }
      if (this.suggestionsPermises) {
        this.suggestions.set(
          preparee.suggestions?.length ? { cle: ligne.controls.meta.value.cle, designation: l.designation, liste: preparee.suggestions } : null,
        );
      }
      if (preparee.surDemande) this.notifications.info($localize`${l.code}:code: : prix sur demande, indiquez le prix de la ligne.`);
      else if (preparee.originePrix !== "base") this.notifications.info($localize`:Notification, code de l'article et origine de son prix:${l.code}:code: : ${preparee.libellePrix}:prix:.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  // --- Produits configurés (étape C7a) --------------------------------------------

  /**
   * Un texte tapé dans la cellule Code, lu comme code de configuration (étape U5) : la ligne
   * prend l'article reconnu et l'assistant s'ouvre, rempli, sur son récapitulatif.
   */
  protected async codeSaisi(e: { index: number; texte: string }): Promise<void> {
    const ligne = this.form.controls.lignes.at(e.index);
    if (!ligne) return;
    const avant = ligne.getRawValue();
    try {
      const lu = await this.configurateur.lireCode(e.texte, null, this.form.controls.date.value || null);
      // La ligne a changé pendant la lecture (supprimée, autre texte tapé) : rien n'est écrasé.
      if (!this.form.controls.lignes.controls.includes(ligne) || ligne.controls.code.value !== avant.code) return;
      const a = this.catalogue.articles().find((x) => x.id === lu.articleId);
      ligne.patchValue({
        type: "article",
        code: lu.code,
        designation: lu.designation,
        unite: a?.unite ?? "",
        prixUnitaire: "",
        remise: "",
        meta: { ...ligne.controls.meta.value, articleId: lu.articleId, nature: a?.nature ?? null, coutUnitaire: null, configuration: null },
      });
      this.ouvrirConfiguration(ligne, { nouvelle: true, saisie: lu.saisie, avant });
    } catch (err) {
      this.notifications.erreur(versErreurApp(err).message);
    }
  }

  /**
   * « Coller des codes » (étape U5) : une ligne configurée par code lisible, à la fin du
   * document ; les codes refusés restent dans le champ avec leur raison.
   */
  protected async ajouterCodes(): Promise<void> {
    const c = this.collage();
    if (!c || c.envoi) return;
    const codes = lireListeCodes(c.texte);
    if (!codes.length) return;
    this.collage.set({ ...c, envoi: true });
    const v = this.form.getRawValue();
    try {
      const resultats = await this.ventes.preparerLignesCodes({ clientId: v.clientId, tarifId: v.tarifId, date: v.date || null, langue: v.langue }, codes);
      const lignes = this.form.controls.lignes;
      // Une dernière ligne vide (nouveau document) laisse sa place.
      const derniere = lignes.at(lignes.length - 1);
      if (derniere && resultats.some((r) => r.ligne) && !derniere.controls.code.value && !derniere.controls.designation.value && derniere.controls.type.value === "libre") {
        lignes.removeAt(lignes.length - 1);
      }
      for (const r of resultats) {
        if (!r.ligne) continue;
        const groupes = groupesPrepares(r.ligne, (x) => this.tvaPreparee(x));
        groupes.forEach((g, k) => lignes.push(g, { emitEvent: k === groupes.length - 1 }));
        if (groupes[0]) this.retenirPrixConfigure(groupes[0]);
        for (const a of r.ligne.avertissements ?? []) this.notifications.info(a);
        if (r.ligne.surDemande) this.notifications.info($localize`${r.ligne.ligne.code}:code: : prix sur demande, indiquez le prix de la ligne.`);
      }
      quantitesDesLiens(lignes.controls, (g) => this.suitSaQuantite(g));
      const ajoutees = resultats.filter((r) => r.ligne).length;
      if (ajoutees) lignes.markAsDirty();
      const refus = resultats.filter((r) => !r.ligne).map((r) => ({ texte: r.texte, erreur: r.erreur ?? "" }));
      const restants = codes.filter((_, k) => !resultats[k]?.ligne);
      if (!refus.length) {
        this.collage.set(null);
      } else {
        // La ligne telle que collée revient (audit : « 1200×1450 » revenait « 1450;1200 »).
        const texte = restants.map((x) => x.brut ?? (x.quantite !== null ? `${x.texte};${versDecimaleLocale(String(x.quantite / 1000))}` : x.texte)).join("\n");
        this.collage.set({ texte, refus, envoi: false });
      }
      if (ajoutees) {
        this.notifications.succes(
          selonNombre(ajoutees, {
            one: $localize`${ajoutees}:nombre: ligne configurée ajoutée.`,
            other: $localize`${ajoutees}:nombre: lignes configurées ajoutées.`,
          }),
        );
      }
    } catch (e) {
      this.collage.update((x) => (x ? { ...x, envoi: false } : x));
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  private ouvrirConfiguration(
    ligne: GroupeLigne,
    options: { nouvelle?: boolean; lectureSeule?: boolean; saisie?: SaisieConfiguration; avant?: ReturnType<GroupeLigne["getRawValue"]> } = {},
  ): void {
    const m = ligne.controls.meta.value;
    if (m.articleId === null && !m.configuration) return;
    const quantite = versUnites(ligne.controls.quantite.value, DECIMALES.quantite);
    this.configuration.set({
      cle: m.cle,
      articleId: m.articleId ?? m.configuration!.article.id,
      designation: m.configuration?.article.designation ?? ligne.controls.designation.value,
      quantite: quantite && quantite > 0 ? quantite : 1000,
      saisie: options.saisie ?? m.configuration?.saisie ?? null,
      copie: m.configuration,
      lectureSeule: !!options.lectureSeule,
      nouvelle: !!options.nouvelle,
      avant: options.avant,
    });
  }

  /** « Configurer » ou « Voir la configuration » d'une ligne de la grille. */
  protected configurerLigne(e: { index: number; lectureSeule: boolean }): void {
    const ligne = this.form.controls.lignes.at(e.index);
    if (ligne) this.ouvrirConfiguration(ligne, { lectureSeule: e.lectureSeule });
  }

  private ligneParCle(cle: string): GroupeLigne | undefined {
    return this.form.controls.lignes.controls.find((l) => l.controls.meta.value.cle === cle);
  }

  /** Fenêtre fermée sans appliquer : un article tout juste choisi est retiré de la ligne. */
  protected fermerConfiguration(): void {
    const c = this.configuration();
    this.configuration.set(null);
    const ligne = c?.nouvelle ? this.ligneParCle(c.cle) : undefined;
    if (!ligne) return;
    // Lecture d'un code : la ligne redevient ce qu'elle était (le code tapé compris).
    if (c?.avant) {
      ligne.patchValue(c.avant);
      return;
    }
    ligne.patchValue({
      type: "libre",
      code: "",
      designation: "",
      description: "",
      unite: "",
      prixUnitaire: "",
      remise: "",
      meta: { ...ligne.controls.meta.value, articleId: null, nature: null, coutUnitaire: null, configuration: null },
    });
  }

  /**
   * Configuration appliquée : le serveur prépare la ligne (texte, description, prix pour ce
   * client, TVA, copie de la configuration) et ses sous-lignes (éco-contribution, articles
   * ajoutés comme la pose, articles obligatoires) ; elles remplacent les précédentes.
   */
  protected async appliquerConfiguration(saisie: SaisieConfiguration): Promise<void> {
    const c = this.configuration();
    const ligne = c ? this.ligneParCle(c.cle) : undefined;
    if (!c || !ligne) return;
    const v = this.form.getRawValue();
    try {
      const [p] = await this.ventes.preparerLignes({ clientId: v.clientId, tarifId: v.tarifId, date: v.date || null, langue: v.langue }, [
        { articleId: c.articleId, quantite: c.quantite, configuration: saisie },
      ]);
      // Fenêtre fermée (« Annuler ») pendant l'attente : la ligne reste comme « Annuler » l'a laissée.
      if (!p || this.configuration() !== c || !this.form.controls.lignes.controls.includes(ligne)) return;
      const l = p.ligne;
      ligne.patchValue({
        type: "article",
        code: l.code ?? "",
        designation: l.designation,
        description: l.description ?? "",
        unite: l.unite ?? "",
        prixUnitaire: depuisUnites(l.prixUnitaire, DECIMALES.prix),
        remise: l.remise ? depuisUnites(l.remise, DECIMALES.pourcentage) : "",
        tva: tvaDeLigne(this.optionsTva(), l.tauxTvaId, p.tauxTva),
        meta: { ...ligne.controls.meta.value, articleId: l.articleId, nature: l.nature, coutUnitaire: l.coutUnitaire, configuration: l.configuration ?? null },
      });
      this.configuration.set(null);
      this.retenirPrixConfigure(ligne);
      // Une configuration appliquée reprend ses articles ajoutés, même retirés avant.
      this.refusees.delete(`${c.cle}:ajout_configuration`);
      if (this.sousLignesPermises) {
        this.remplacerSousLignes(ligne, p);
        this.quantites.set(c.cle, ligne.controls.quantite.value);
        for (const a of p.avertissements ?? []) this.notifications.info(a);
      }
      if (this.suggestionsPermises) {
        this.suggestions.set(p.suggestions?.length ? { cle: c.cle, designation: l.designation, liste: p.suggestions } : null);
      }
      this.form.controls.lignes.markAsDirty();
      if (p.surDemande) this.notifications.info($localize`${l.code}:code: : prix sur demande, indiquez le prix de la ligne.`);
      else if (p.originePrix !== "base") this.notifications.info($localize`:Notification, code de l'article et origine de son prix:${l.code}:code: : ${p.libellePrix}:prix:.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  modificationsNonEnregistrees(): boolean {
    return this.form.dirty && !this.enregistre;
  }

  private construire(): SaisieDocument {
    const v = this.form.getRawValue();
    return {
      type: this.type,
      clientId: v.clientId,
      date: v.date,
      adresseFacturationId: v.adresseFacturationId,
      adresseChantierId: v.adresseChantierId,
      contactId: v.contactId,
      objet: texte(v.objet),
      referenceClient: texte(v.referenceClient),
      commercialId: v.commercialId,
      tarifId: v.tarifId,
      conditionPaiementId: v.conditionPaiementId,
      dateValidite: v.dateValidite || null,
      dateDebutTravaux: v.dateDebutTravaux || null,
      dureeTravaux: texte(v.dureeTravaux),
      dateLivraison: v.dateLivraison || null,
      horsEtablissement: this.estParticulier() && v.horsEtablissement,
      retenuePourcent: versUnites(v.retenue || "0", DECIMALES.pourcentage) ?? 0,
      dateEcheanceRetenue: v.dateEcheanceRetenue || null,
      categorieOperation: v.categorieOperation || null,
      acompteMontantTtc: v.acompteMode === "montant" && v.acompteMontant.trim() ? versUnites(v.acompteMontant, DECIMALES.montant) : null,
      gestionDechets: texte(v.gestionDechets),
      acomptePourcent:
        v.acompte.trim() && !(this.modeLignes() === "acompte" && v.acompteMode === "montant") ? versUnites(v.acompte, DECIMALES.pourcentage) : null,
      remiseGlobale: this.remiseGlobale(),
      introduction: texte(v.introduction),
      pied: texte(v.pied),
      notesInternes: texte(v.notesInternes),
      langue: v.langue,
      lignes: versSaisieLignes(this.form.controls.lignes.getRawValue()),
    };
  }

  protected async enregistrer(): Promise<void> {
    this.erreurGlobale.set(null);
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) {
      if (this.form.controls.lignes.invalid) {
        this.erreurGlobale.set($localize`Certaines lignes contiennent un nombre invalide (cellules encadrées en rouge).`);
      }
      allerALaPremiereErreur(this.host.nativeElement, this.injector);
      return;
    }
    this.envoi.set(true);
    try {
      // Recalculs des sous-lignes en attente : terminés avant d'enregistrer.
      this.surveillerQuantites();
      await Promise.allSettled([...this.recalculs]);
      // Une ligne configurée refusée à sa quantité ne s'enregistre pas avec son ancienne copie.
      const refusee = this.form.controls.lignes.controls.find((l) => !!l.controls.meta.value.configuration && this.configurationsRefusees.has(l.controls.meta.value.cle));
      if (refusee) {
        const motif = this.configurationsRefusees.get(refusee.controls.meta.value.cle);
        this.erreurGlobale.set($localize`${motif}:motif: Reconfigurez la ligne « ${refusee.controls.code.value}:code: » ou changez sa quantité.`);
        return;
      }
      const saisie = this.construire();
      const d = this.id ? await this.ventes.modifier(this.id, saisie) : await this.ventes.creer(saisie);
      this.enregistre = true;
      const numero = d.numero ?? "";
      this.notifications.succes(this.id ? this.info.textes.misAJour(numero) : this.info.textes.enregistre(numero));
      await this.router.navigate([this.info.route, d.id]);
    } catch (e) {
      const erreur = e as ErreurApp;
      const champs: Record<string, string> = {
        acomptePourcent: "acompte",
        acompteMontantTtc: "acompteMontant",
        remiseGlobale: "remiseValeur",
        retenuePourcent: "retenue",
      };
      const traduire = (champ: string) => (champ.startsWith("lignes") || champ === "etat" ? "" : (champs[champ] ?? champ));
      if (appliquerErreurServeur(this.form, erreur, traduire)) {
        allerALaPremiereErreur(this.host.nativeElement, this.injector);
      } else {
        this.erreurGlobale.set(erreur.message);
      }
    } finally {
      this.envoi.set(false);
    }
  }

  protected retour(): string {
    return this.id ? `${this.info.route}/${this.id}` : this.info.route;
  }
}
