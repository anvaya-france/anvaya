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
import { ConfigurationLigne, SaisieConfiguration } from "../../core/configurateur/configurateur.model";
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
  accorder,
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

const LIBELLES_ADRESSE: Record<AdresseDocument["type"], string> = {
  principale: "Adresse principale",
  facturation: "Facturation",
  livraison: "Livraison / chantier",
  autre: "Autre adresse",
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

  protected readonly type = this.route.snapshot.data["type"] as TypeDocument;
  protected readonly info = INFO_TYPE_DOCUMENT[this.type];
  protected readonly id = Number(this.route.snapshot.paramMap.get("id")) || null;
  private readonly clientDemande = Number(this.route.snapshot.queryParamMap.get("client")) || null;
  private readonly depuis = Number(this.route.snapshot.queryParamMap.get("depuis")) || null;
  protected readonly horsTauri = this.ventes.disponible ? null : MESSAGE_HORS_TAURI;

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
    lignes: new FormArray<GroupeLigne>([]),
  });

  protected readonly fiche = signal<DocumentDetail | null>(null);
  /** Sous-lignes (éco-contribution, unités offertes, articles obligatoires) préparées au choix d'un
   *  article, et recalculées quand sa quantité change : partout sauf sur un avoir (étape C4b). */
  private readonly sousLignesPermises = this.type !== "avoir";
  /** Articles liés proposés : devis et commandes. */
  private readonly suggestionsPermises = this.type === "devis" || this.type === "commande_client";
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
  } | null>(null);
  protected readonly libellesAssociation = LIBELLES_TYPE_ASSOCIATION;
  /** Offres refusées pendant la saisie (« clé de la ligne:rattachement ») : pas reproposées. */
  private readonly refusees = new Set<string>();
  /** Dernière quantité vue de chaque ligne d'article, et recalculs en cours. */
  private readonly quantites = new Map<string, string>();
  private readonly derniersRecalculs = new Map<string, number>();
  private readonly recalculs = new Set<Promise<unknown>>();
  private jeton = 0;
  protected readonly infos = signal<InfosClientDocument | null>(null);
  protected readonly chargement = signal(true);
  protected readonly envoi = signal(false);
  protected readonly erreurGlobale = signal<string | null>(null);
  private pret = false;
  private enregistre = false;

  private readonly valeurs = toSignal(this.form.valueChanges, { initialValue: this.form.getRawValue() });

  /** Taux proposés : actifs, plus ceux déjà présents sur le document. */
  protected readonly optionsTva = computed<OptionTva[]>(() => {
    if (this.infos()?.franchise) return [{ id: null, taux: 0, libelle: "TVA non applicable" }];
    const utilises = new Set(this.fiche()?.lignes.map((l) => l.tauxTvaId) ?? []);
    return this.parametres
      .tauxTva()
      .filter((t) => t.actif || utilises.has(t.id))
      .map((t) => ({ id: t.id, taux: t.taux, libelle: t.libelle }));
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
      libelle: `${a.libelle ?? LIBELLES_ADRESSE[a.type]} — ${a.texte.split("\n").join(", ")}`,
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
      if (!v.dateValidite) liste.push("Date de validité du devis non précisée.");
      // Mentions des devis de travaux : seulement pour les travaux du bâtiment (étape G2).
      if (this.vocabulaire().travaux) {
        if (!v.dateDebutTravaux) liste.push("Date de début des travaux non précisée.");
        if (infos && !infos.adresses.length) liste.push("Le client n'a pas d'adresse : le lieu des travaux ne figurera pas sur le devis.");
        if (!(v.gestionDechets ?? "").trim()) liste.push("Gestion des déchets non précisée (modalités d'enlèvement, de tri et point de collecte).");
      }
    }
    return liste;
  });

  protected readonly estParticulier = computed(() => this.infos()?.type === "particulier");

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
    devis: "Les prix, la TVA et les mentions légales sont proposés à partir du client et de la bibliothèque.",
    commande_client: "Les prix et la TVA sont proposés à partir du client et de la bibliothèque.",
    bon_livraison: "Indiquez les quantités réellement livrées.",
    facture: "Une facture reste modifiable jusqu'à son émission ; elle reçoit alors son numéro définitif.",
    avoir: "Un avoir reprend des lignes de sa facture ; il reçoit son numéro à l'émission.",
  }[this.type];
  protected readonly libelleDate = this.type === "bon_livraison" ? "Date de livraison" : "Date";
  protected readonly libelleLieu = computed(() =>
    this.type === "bon_livraison" ? "Adresse de livraison" : this.vocabulaire().lieu,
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
          ? `Facturé ${qte(s.quantiteReference)} · déjà crédité ${qte(s.quantiteDeja)} · maximum ${qte(s.quantiteMax)}`
          : d.type === "avoir"
            ? `Facturé ${this.eurosFr(s.reference)} · déjà crédité ${this.eurosFr(s.montantDeja)} · maximum ${this.eurosFr(s.montantMax)}`
            : `Cdé ${qte(s.quantiteReference)} · facturé ${qte(s.quantiteDeja)} · maximum ${qte(s.quantiteMax)}`;
      carte.set(s.ligneId, { texte, articleFige: true, suppressionInterdite: false });
    }
    for (const s of d.suivi) {
      const ligne = d.lignes.find((l) => l.id === s.ligneId);
      if (!ligne || ligne.rattachement === "eco_contribution") continue;
      if (d.type === "bon_livraison") {
        carte.set(s.ligneId, { texte: texteSuivi(d.type, s, ligne.quantite, true), articleFige: true, suppressionInterdite: false });
      } else if (s.livrable || s.livre + s.enPreparation > 0) {
        const engagee = s.livre + s.enPreparation > 0;
        carte.set(s.ligneId, { texte: texteSuivi(d.type, s, ligne.quantite, false), articleFige: engagee, suppressionInterdite: engagee });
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

  private eurosFr(centimes: number): string {
    return eurosDe(centimes).toLocaleString("fr-FR", { style: "currency", currency: "EUR" });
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
    });
    const lignes = this.form.controls.lignes;
    lignes.clear();
    const groupes = versGroupesLignes(d.lignes, (l) =>
      tvaDeLigne(this.optionsTva(), l.tauxTvaId, "tauxTva" in l ? l.tauxTva : (this.tvaParId(l.tauxTvaId)?.taux ?? 0)),
    );
    for (const g of groupes) lignes.push(g);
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

  /** Lignes d'article dont la quantité a changé : unités offertes et articles obligatoires recalculés. */
  private surveillerQuantites(): void {
    if (!this.sousLignesPermises) return;
    const lignes = this.form.controls.lignes.controls;
    for (const l of lignes) {
      const m = l.controls.meta.value;
      if (l.controls.type.value !== "article" || m.rattachement || m.articleId === null) continue;
      const q = l.controls.quantite.value;
      const avant = this.quantites.get(m.cle);
      this.quantites.set(m.cle, q);
      if (avant === undefined || avant === q || this.indications().get(m.id ?? -1)?.articleFige) continue;
      const suit = lignes.some((x) => x.controls.meta.value.parent === m.cle && suitSaLigne(x.controls.meta.value.rattachement));
      if (this.offresActives || suit) void this.recalculer(l);
    }
  }

  /** Recalcule les sous-lignes d'une ligne pour sa nouvelle quantité (jamais son prix). */
  private async recalculer(ligne: GroupeLigne): Promise<void> {
    const m = ligne.controls.meta.value;
    const q = versUnites(ligne.controls.quantite.value, DECIMALES.quantite);
    if (m.articleId === null || q === null || q <= 0) return;
    const jeton = ++this.jeton;
    this.derniersRecalculs.set(m.cle, jeton);
    const v = this.form.getRawValue();
    const appel = this.ventes.preparerLignes({ clientId: v.clientId, tarifId: v.tarifId, date: v.date || null }, [
      { articleId: m.articleId, quantite: q, configuration: m.configuration?.saisie ?? null },
    ]);
    this.recalculs.add(appel);
    try {
      const [p] = await appel;
      const actuelle = versUnites(ligne.controls.quantite.value, DECIMALES.quantite);
      // Réponse dépassée (autre recalcul, article ou quantité changés) : ignorée.
      if (!p || this.derniersRecalculs.get(m.cle) !== jeton || ligne.controls.meta.value.articleId !== m.articleId || actuelle !== q) return;
      this.reconcilier(ligne, p);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.recalculs.delete(appel);
    }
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
      if (offert) offert.patchValue({ quantite, designation: offertPrepare.ligne.designation });
      else {
        lignes.insert(i + 1, groupesPrepares(offertPrepare, (x) => this.tvaPreparee(x), cle)[0]);
        this.notifications.info(`${ligne.controls.code.value} : ${offertPrepare.ligne.designation}.`);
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
        { clientId: v.clientId, tarifId: v.tarifId, date: v.date || null },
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
      });
      if (infos.type !== "particulier") this.form.controls.horsEtablissement.setValue(false);
      // Taux imposé (catégorie, franchise) ou taux du client : appliqué aux lignes déjà saisies.
      const cible = infos.franchise ? { id: null, taux: 0 } : this.tvaParId(infos.tauxImposeId ?? infos.tauxClientId);
      if (cible) {
        const aChanger = this.form.controls.lignes.controls.filter((l) => aUnMontant(l.controls.type.value) && !memeTva(l.controls.tva.value, cible));
        for (const l of aChanger) l.controls.tva.setValue(cible);
        if (aChanger.length) this.notifications.info("La TVA des lignes a été ajustée au taux de ce client.");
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
        { clientId: v.clientId, tarifId: v.tarifId, date: v.date || null },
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
      if (preparee.surDemande) this.notifications.info(`${l.code} : prix sur demande, indiquez le prix de la ligne.`);
      else if (preparee.originePrix !== "base") this.notifications.info(`${l.code} : ${preparee.libellePrix}.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  // --- Produits configurés (étape C7a) --------------------------------------------

  private ouvrirConfiguration(ligne: GroupeLigne, options: { nouvelle?: boolean; lectureSeule?: boolean } = {}): void {
    const m = ligne.controls.meta.value;
    if (m.articleId === null && !m.configuration) return;
    const quantite = versUnites(ligne.controls.quantite.value, DECIMALES.quantite);
    this.configuration.set({
      cle: m.cle,
      articleId: m.articleId ?? m.configuration!.article.id,
      designation: m.configuration?.article.designation ?? ligne.controls.designation.value,
      quantite: quantite && quantite > 0 ? quantite : 1000,
      saisie: m.configuration?.saisie ?? null,
      copie: m.configuration,
      lectureSeule: !!options.lectureSeule,
      nouvelle: !!options.nouvelle,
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
      const [p] = await this.ventes.preparerLignes({ clientId: v.clientId, tarifId: v.tarifId, date: v.date || null }, [
        { articleId: c.articleId, quantite: c.quantite, configuration: saisie },
      ]);
      if (!p || !this.form.controls.lignes.controls.includes(ligne)) return;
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
      if (p.surDemande) this.notifications.info(`${l.code} : prix sur demande, indiquez le prix de la ligne.`);
      else if (p.originePrix !== "base") this.notifications.info(`${l.code} : ${p.libellePrix}.`);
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
      lignes: versSaisieLignes(this.form.controls.lignes.getRawValue()),
    };
  }

  protected async enregistrer(): Promise<void> {
    this.erreurGlobale.set(null);
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) {
      if (this.form.controls.lignes.invalid) {
        this.erreurGlobale.set("Certaines lignes contiennent un nombre invalide (cellules encadrées en rouge).");
      }
      allerALaPremiereErreur(this.host.nativeElement, this.injector);
      return;
    }
    this.envoi.set(true);
    try {
      // Recalculs des sous-lignes en attente : terminés avant d'enregistrer.
      this.surveillerQuantites();
      await Promise.allSettled([...this.recalculs]);
      const saisie = this.construire();
      const d = this.id ? await this.ventes.modifier(this.id, saisie) : await this.ventes.creer(saisie);
      this.enregistre = true;
      const numero = `${this.info.libelle} ${d.numero ?? ""}`;
      this.notifications.succes(
        this.id ? `${numero} ${accorder(this.type, "mis")} à jour.` : `${numero} ${accorder(this.type, "enregistré")}.`,
      );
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
