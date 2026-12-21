import { ChangeDetectionStrategy, Component, ElementRef, Injector, computed, inject, signal } from "@angular/core";
import { takeUntilDestroyed, toSignal } from "@angular/core/rxjs-interop";
import { FormArray, FormControl, NonNullableFormBuilder, ReactiveFormsModule, Validators } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { FORMES_JURIDIQUES, libelleFormeJuridique } from "../../core/clients/client.model";
import {
  bicValidator,
  compacter,
  emailValidator,
  ibanValidator,
  siretValidator,
  siretValide,
  tvaFr,
  tvaValidator,
} from "../../core/clients/validators";
import { ErreurApp, MESSAGE_HORS_TAURI, versErreurApp } from "../../core/commande";
import { FournisseurDetail, SaisieFournisseur } from "../../core/fournisseurs/fournisseur.model";
import { LANGUES, LangueDocument } from "../../core/i18n/langue";
import { codePays, estPaysFrance, nomPays } from "../../core/pays/pays";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { ParametresService } from "../../core/parametres/parametres.service";
import { PdpService } from "../../core/pdp/pdp.service";
import { ReferentielsService } from "../../core/tiers/referentiels.service";
import { TYPES_ADRESSE_FOURNISSEUR } from "../../core/tiers/tiers.model";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { EditeurAdressesComponent } from "../../shared/tiers/editeur-adresses";
import { EditeurContactsComponent } from "../../shared/tiers/editeur-contacts";
import {
  EXEMPLE_FORME_ETRANGERE,
  aideIdentifiantNational,
  avertissementTvaAutrePays,
  exempleIdentifiantNational,
} from "../../shared/tiers/identite-pays";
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
} from "../../shared/tiers/saisie-tiers";
import { AutocompletionAdresseDirective } from "../../shared/ui/autocompletion-adresse";
import { ChampComponent } from "../../shared/ui/champ";
import { ChoixCompteComponent } from "../../shared/ui/choix-compte";
import { ChoixPaysComponent } from "../../shared/ui/choix-pays";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { allerALaPremiereErreur, appliquerErreurServeur, effacerErreursServeur } from "../../shared/ui/erreurs";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { BarreActionsComponent, SectionFormulaireComponent } from "../../shared/ui/mise-en-page";
import { NotificationService } from "../../shared/ui/notifications";

/** Fiche fournisseur : création (`/fournisseurs/nouveau`) et modification (`/fournisseurs/:id/modifier`). */
@Component({
  selector: "app-formulaire-fournisseur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ReactiveFormsModule,
    RouterLink,
    IconComponent,
    PageHeaderComponent,
    ChampComponent,
    ChoixPaysComponent,
    AutocompletionAdresseDirective,
    ChoixCompteComponent,
    SectionFormulaireComponent,
    BarreActionsComponent,
    EditeurAdressesComponent,
    EditeurContactsComponent,
  ],
  templateUrl: "./formulaire-fournisseur.component.html",
})
export class FormulaireFournisseurComponent implements AvecModificationsNonEnregistrees {
  private readonly fb = inject(NonNullableFormBuilder);
  private readonly service = inject(FournisseursService);
  private readonly parametres = inject(ParametresService);
  private readonly referentiels = inject(ReferentielsService);
  private readonly router = inject(Router);
  private readonly route = inject(ActivatedRoute);
  private readonly notifications = inject(NotificationService);
  private readonly injector = inject(Injector);
  private readonly host = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly pdp = inject(PdpService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly id = Number(this.route.snapshot.paramMap.get("id")) || null;
  /** « Créer le fournisseur » d'une facture reçue par la plateforme (7E) : fiche préremplie. */
  protected readonly factureRecue = this.id ? null : Number(this.route.snapshot.queryParamMap.get("factureRecue")) || null;
  protected readonly retour = this.id ? `/fournisseurs/${this.id}` : this.factureRecue ? `/factures-recues/${this.factureRecue}` : "/fournisseurs";
  protected readonly formesJuridiques = FORMES_JURIDIQUES;
  protected readonly libelleFormeJuridique = libelleFormeJuridique;
  protected readonly typesAdresse = TYPES_ADRESSE_FOURNISSEUR;
  /** Langues des documents (sans la pseudo-langue de développement). */
  protected readonly langues = LANGUES;
  protected readonly horsTauri = this.service.disponible ? null : MESSAGE_HORS_TAURI;
  protected readonly titre = this.id ? $localize`Modifier le fournisseur` : $localize`Nouveau fournisseur`;
  protected readonly champsObligatoires = $localize`Les champs marqués d'un * sont obligatoires.`;
  /** Sous-titre : le code du fournisseur, une fois créé. */
  protected readonly sousTitre = (code: string | undefined) =>
    code ? $localize`Code ${code}:code: · les champs marqués d'un * sont obligatoires.` : this.champsObligatoires;
  /** Lien de retour : la fiche (son nom) ou la liste. */
  protected readonly libelleRetour = (nom: string | undefined) =>
    this.id ? (nom ?? $localize`:Retour à la fiche du fournisseur:Fournisseur`) : $localize`:Retour à la liste des fournisseurs:Fournisseurs`;
  /** Condition de paiement ou catégorie comptable inactive : « (inactive) » après son nom. */
  protected readonly libelleCondition = (libelle: string, actif: boolean) =>
    actif ? libelle : $localize`:accord avec « condition de paiement »|Condition de paiement inactive:${libelle}:libelle: (inactive)`;
  protected readonly libelleCategorie = (nom: string, actif: boolean) =>
    actif ? nom : $localize`:accord avec « catégorie comptable »|Catégorie comptable inactive:${nom}:libelle: (inactive)`;
  protected readonly exempleTva = "FR00123456789";
  protected readonly attribueALEnregistrement = $localize`:Code du fournisseur pas encore attribué:Attribué à l'enregistrement`;

  protected readonly form = this.fb.group({
    /** Pays d'établissement (code ISO) : hors de France, ni SIRET ni liste française des formes. */
    pays: this.fb.control("FR", Validators.required),
    raisonSociale: ["", Validators.required],
    formeJuridique: [""],
    siret: ["", siretValidator],
    identifiantEntreprise: [""],
    tvaIntracom: ["", tvaValidator],
    email: ["", emailValidator],
    telephone: [""],
    mobile: [""],
    siteWeb: [""],
    adresse: creerAdressePrincipale(),
    autresAdresses: new FormArray<AdresseForm>([]),
    contacts: new FormArray<ContactForm>([creerContact()]),
    contactPrincipal: [0],
    conditionPaiementId: new FormControl<number | null>(null),
    categorieComptableId: new FormControl<number | null>(null),
    compteCollectif: new FormControl<string | null>(null),
    compteCharge: new FormControl<string | null>(null),
    iban: ["", ibanValidator],
    bic: ["", bicValidator],
    tvaSurDebits: [false],
    conditionsPort: [""],
    notreNumeroClient: [""],
    langue: this.fb.control<LangueDocument>("fr"),
    notes: [""],
  });

  protected readonly fiche = signal<FournisseurDetail | null>(null);
  protected readonly chargement = signal(this.id !== null);
  protected readonly envoi = signal(false);
  protected readonly erreurGlobale = signal<string | null>(null);
  private enregistre = false;

  private readonly siret = toSignal(this.form.controls.siret.valueChanges, { initialValue: "" });
  private readonly tva = toSignal(this.form.controls.tvaIntracom.valueChanges, { initialValue: "" });
  protected readonly pays = toSignal(this.form.controls.pays.valueChanges, { initialValue: this.form.controls.pays.value });
  protected readonly france = computed(() => estPaysFrance(this.pays()));
  protected readonly nomPays = computed(() => nomPays(this.pays()));
  protected readonly aideIdentifiant = computed(() => aideIdentifiantNational(this.pays()));
  protected readonly placeholderIdentifiant = computed(() => exempleIdentifiantNational(this.pays()));
  protected readonly avertissementTva = computed(() => avertissementTvaAutrePays(this.pays(), this.tva()));
  protected readonly exempleFormeEtrangere = EXEMPLE_FORME_ETRANGERE;
  protected readonly suggestionTva = computed(() => {
    if (!this.france() || compacter(this.tva())) return null;
    const siret = compacter(this.siret());
    return siretValide(siret) ? tvaFr(siret.slice(0, 9)) : null;
  });

  protected readonly conditions = computed(() => {
    const actuel = this.fiche()?.conditionPaiementId;
    return this.referentiels.conditions().filter((c) => c.actif || c.id === actuel);
  });
  protected readonly categories = computed(() => {
    const actuel = this.fiche()?.categorieComptableId;
    return this.referentiels.categories().filter((c) => c.actif || c.id === actuel);
  });

  constructor() {
    const c = this.form.controls;
    c.siret.valueChanges
      .pipe(takeUntilDestroyed())
      .subscribe(() => c.tvaIntracom.updateValueAndValidity({ emitEvent: false }));
    c.adresse.controls.pays.valueChanges
      .pipe(takeUntilDestroyed())
      .subscribe(() => c.adresse.controls.codePostal.updateValueAndValidity({ emitEvent: false }));
    // Le pays d'établissement est celui de l'adresse principale ; il décide des champs d'identité.
    this.appliquerPays();
    c.pays.valueChanges.pipe(takeUntilDestroyed()).subscribe((p) => {
      c.adresse.controls.pays.setValue(p || "FR");
      this.appliquerPays();
    });
    void this.preparer();
  }

  private async preparer(): Promise<void> {
    if (!this.service.disponible) {
      this.chargement.set(false);
      return;
    }
    try {
      await this.referentiels.charger();
      if (this.id) {
        this.remplir(await this.service.lire(this.id));
      } else {
        const documents = await this.parametres.lireDocuments();
        this.form.controls.conditionPaiementId.setValue(documents.conditionFournisseurs ?? null);
        if (this.factureRecue) await this.preremplir(this.factureRecue);
        this.form.markAsPristine();
      }
    } catch (e) {
      this.erreurGlobale.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  /** Hors de France, le SIRET laisse place au numéro du pays ; en France, la forme se choisit dans la liste. */
  private appliquerPays(): void {
    const c = this.form.controls;
    const france = estPaysFrance(c.pays.value);
    if (france) {
      c.siret.enable({ emitEvent: false });
      c.identifiantEntreprise.disable({ emitEvent: false });
      if (c.formeJuridique.value && !(FORMES_JURIDIQUES as readonly string[]).includes(c.formeJuridique.value)) c.formeJuridique.setValue("");
    } else {
      c.siret.disable({ emitEvent: false });
      c.identifiantEntreprise.enable({ emitEvent: false });
    }
  }

  private remplir(d: FournisseurDetail): void {
    this.fiche.set(d);
    const c = this.form.controls;
    c.pays.setValue(d.pays);
    c.contacts.clear({ emitEvent: false });
    for (const ct of d.contacts) c.contacts.push(creerContact(ct), { emitEvent: false });
    if (c.contacts.length === 0) c.contacts.push(creerContact(), { emitEvent: false });
    c.autresAdresses.clear({ emitEvent: false });
    for (const a of d.autresAdresses) c.autresAdresses.push(creerAdresse(a), { emitEvent: false });
    const t = (v: string | null) => v ?? "";
    this.form.patchValue({
      raisonSociale: d.raisonSociale,
      formeJuridique: t(d.formeJuridique),
      siret: t(d.siret),
      identifiantEntreprise: t(d.identifiantEntreprise),
      tvaIntracom: t(d.tvaIntracom),
      email: t(d.email),
      telephone: t(d.telephone),
      mobile: t(d.mobile),
      siteWeb: t(d.siteWeb),
      adresse: {
        ligne1: t(d.adresse?.ligne1 ?? null),
        ligne2: t(d.adresse?.ligne2 ?? null),
        codePostal: t(d.adresse?.codePostal ?? null),
        ville: t(d.adresse?.ville ?? null),
        pays: d.pays,
      },
      contactPrincipal: indexPrincipal(d.contacts),
      conditionPaiementId: d.conditionPaiementId,
      categorieComptableId: d.categorieComptableId,
      compteCollectif: d.compteCollectif,
      compteCharge: d.compteCharge,
      iban: t(d.iban),
      bic: t(d.bic),
      tvaSurDebits: d.tvaSurDebits,
      conditionsPort: t(d.conditionsPort),
      notreNumeroClient: t(d.notreNumeroClient),
      langue: d.langue,
      notes: t(d.notes),
    });
    this.form.markAsPristine();
  }

  /** Ce que la facture reçue dit du fournisseur : nom, SIRET, TVA, adresse, IBAN. */
  private async preremplir(factureRecue: number): Promise<void> {
    const p = await this.pdp.fournisseurPropose(factureRecue);
    const t = (v: string | null) => v ?? "";
    // Le pays d'abord : il active le SIRET ou le numéro d'identification étranger.
    if (p.adresse.pays) this.form.controls.pays.setValue(codePays(p.adresse.pays) ?? p.adresse.pays);
    this.form.patchValue({
      raisonSociale: p.raisonSociale,
      siret: t(p.siret),
      tvaIntracom: t(p.tvaIntracom),
      email: t(p.email),
      telephone: t(p.telephone),
      adresse: { ligne1: t(p.adresse.ligne1), ligne2: t(p.adresse.ligne2), codePostal: t(p.adresse.codePostal), ville: t(p.adresse.ville), pays: p.adresse.pays },
      iban: t(p.iban),
      bic: t(p.bic),
    });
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
    const france = estPaysFrance(this.form.controls.pays.value);
    const pertes = [
      fiche?.siret && !france ? "SIRET" : null, // i18n-ignorer : sigle
      fiche?.identifiantEntreprise && france ? $localize`N° d'identification de l'entreprise` : null,
    ].filter((x): x is string => !!x);
    if (pertes.length) {
      const ok = await this.confirmation.confirmer({
        titre: $localize`Changer le pays de ce fournisseur ?`,
        message: $localize`Ces informations ne s'appliquent pas à un fournisseur établi dans ce pays (${this.nomPays()}:pays:) et seront supprimées : ${pertes.join(", ")}:champs:.`,
        libelleConfirmer: $localize`Changer le pays`,
        danger: true,
      });
      if (!ok) return;
    }
    const v = this.form.getRawValue();
    const texte = (s: string) => s.trim() || null;
    const contacts = versContacts(v.contacts, v.contactPrincipal);
    const autres = versAutresAdresses(v.autresAdresses);
    const saisie: SaisieFournisseur = {
      pays: v.pays,
      raisonSociale: texte(v.raisonSociale),
      formeJuridique: texte(v.formeJuridique),
      siret: france ? texte(v.siret) : null,
      identifiantEntreprise: france ? null : texte(v.identifiantEntreprise),
      tvaIntracom: texte(v.tvaIntracom),
      email: texte(v.email),
      telephone: texte(v.telephone),
      mobile: texte(v.mobile),
      siteWeb: texte(v.siteWeb),
      adresse: versAdressePrincipale(v.adresse),
      autresAdresses: autres.adresses,
      contacts: contacts.contacts,
      conditionPaiementId: v.conditionPaiementId,
      categorieComptableId: v.categorieComptableId,
      compteCollectif: v.compteCollectif?.trim() || null,
      compteCharge: v.compteCharge?.trim() || null,
      iban: texte(v.iban),
      bic: texte(v.bic),
      tvaSurDebits: v.tvaSurDebits,
      conditionsPort: texte(v.conditionsPort),
      notreNumeroClient: texte(v.notreNumeroClient),
      notes: texte(v.notes),
      langue: v.langue,
    };
    this.envoi.set(true);
    try {
      if (this.id) {
        const apres = await this.service.modifier(this.id, saisie);
        this.enregistre = true;
        this.notifications.succes($localize`:accord avec « fournisseur »|Fournisseur modifié:« ${apres.raisonSociale}:nom: » a été mis à jour.`);
        await this.router.navigateByUrl(`/fournisseurs/${this.id}`);
      } else {
        const cree = await this.service.creer(saisie);
        this.enregistre = true;
        this.notifications.succes($localize`:accord avec « fournisseur »|Fournisseur créé:« ${cree.raisonSociale}:nom: » a été ajouté à vos fournisseurs (${cree.code}:code:).`);
        if (this.factureRecue) {
          // La facture reçue (et les autres de ce SIREN) se rattache au fournisseur créé.
          await this.pdp.lierFournisseurRecu(this.factureRecue, cree.id);
          await this.router.navigate(["/factures-recues", this.factureRecue]);
        } else {
          await this.router.navigateByUrl("/fournisseurs");
        }
      }
    } catch (e) {
      const erreur = e as ErreurApp;
      const traduire = traducteurChemins({ contacts: contacts.index, autresAdresses: autres.index });
      if (appliquerErreurServeur(this.form, erreur, traduire)) {
        allerALaPremiereErreur(this.host.nativeElement, this.injector);
      } else {
        this.erreurGlobale.set(erreur.message);
      }
    } finally {
      this.envoi.set(false);
    }
  }
}
