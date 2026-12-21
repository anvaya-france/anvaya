import { isDevMode } from "@angular/core";
import { Routes } from "@angular/router";

import { NOM_APPLICATION } from "./core/application";
import { assistantSiNecessaire } from "./core/parametres/garde-assistant";
import { ShellComponent } from "./layout/shell.component";
import { quitterSansEnregistrer } from "./shared/ui/garde-modifications";

const titre = (t: string) => `${t} · ${NOM_APPLICATION}`;

export const routes: Routes = [
  {
    // Assistant de démarrage, plein écran (hors du menu)
    path: "assistant",
    title: titre($localize`:Titre de la fenêtre:Bienvenue`),
    loadComponent: () => import("./pages/assistant/assistant.component").then((m) => m.AssistantComponent),
  },
  {
    path: "",
    component: ShellComponent,
    canActivateChild: [assistantSiNecessaire],
    children: [
      { path: "", pathMatch: "full", redirectTo: "tableau" },
      {
        path: "tableau",
        title: titre($localize`:Titre de la fenêtre:Mon Tableau`),
        loadComponent: () => import("./pages/tableau/tableau.component").then((m) => m.TableauComponent),
      },
      {
        path: "clients/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouveau client`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/clients/formulaire-client/formulaire-client.component").then((m) => m.FormulaireClientComponent),
      },
      {
        path: "clients/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier le client`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/clients/formulaire-client/formulaire-client.component").then((m) => m.FormulaireClientComponent),
      },
      {
        path: "clients/:id",
        title: titre($localize`:Titre de la fenêtre:Fiche client`),
        loadComponent: () => import("./pages/clients/fiche-client/fiche-client.component").then((m) => m.FicheClientComponent),
      },
      {
        path: "clients",
        title: titre($localize`:Titre de la fenêtre:Clients`),
        loadComponent: () => import("./pages/clients/clients.component").then((m) => m.ClientsComponent),
      },
      {
        path: "contacts",
        title: titre($localize`:Titre de la fenêtre:Contacts`),
        data: { tiers: "client" },
        loadComponent: () => import("./pages/contacts/contacts.component").then((m) => m.ContactsComponent),
      },
      {
        path: "fournisseurs/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouveau fournisseur`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/fournisseurs/formulaire-fournisseur.component").then((m) => m.FormulaireFournisseurComponent),
      },
      {
        path: "fournisseurs/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier le fournisseur`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/fournisseurs/formulaire-fournisseur.component").then((m) => m.FormulaireFournisseurComponent),
      },
      {
        path: "fournisseurs/:id",
        title: titre($localize`:Titre de la fenêtre:Fiche fournisseur`),
        loadComponent: () => import("./pages/fournisseurs/fiche-fournisseur.component").then((m) => m.FicheFournisseurComponent),
      },
      {
        path: "fournisseurs",
        title: titre($localize`:Titre de la fenêtre:Fournisseurs`),
        loadComponent: () => import("./pages/fournisseurs/fournisseurs.component").then((m) => m.FournisseursComponent),
      },
      {
        path: "contacts-fournisseurs",
        title: titre($localize`:Titre de la fenêtre:Contacts fournisseurs`),
        data: { tiers: "fournisseur" },
        loadComponent: () => import("./pages/contacts/contacts.component").then((m) => m.ContactsComponent),
      },
      // Ventes : devis (étape 4A), puis commandes, livraisons, factures et avoirs.
      {
        path: "devis/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouveau devis`),
        data: { type: "devis" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "devis/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier le devis`),
        data: { type: "devis" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "devis/:id",
        title: titre($localize`:forme au singulier|Titre de la fenêtre, un devis:Devis`),
        data: { type: "devis" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "devis",
        title: titre($localize`:forme au pluriel|Titre de la fenêtre, liste des devis:Devis`),
        data: { type: "devis" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "commandes/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouvelle commande`),
        data: { type: "commande_client" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "commandes/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier la commande`),
        data: { type: "commande_client" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "commandes/:id",
        title: titre($localize`:Titre de la fenêtre:Commande`),
        data: { type: "commande_client" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "commandes",
        title: titre($localize`:Titre de la fenêtre:Commandes`),
        data: { type: "commande_client" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "bons-livraison/nouveau/libre",
        title: titre($localize`:Titre de la fenêtre:Nouveau bon de livraison`),
        data: { type: "bon_livraison" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "bons-livraison/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouveau bon de livraison`),
        loadComponent: () => import("./pages/ventes/nouvelle-livraison.component").then((m) => m.NouvelleLivraisonComponent),
      },
      {
        path: "bons-livraison/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier le bon de livraison`),
        data: { type: "bon_livraison" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "bons-livraison/:id",
        title: titre($localize`:Titre de la fenêtre:Bon de livraison`),
        data: { type: "bon_livraison" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "bons-livraison",
        title: titre($localize`:Titre de la fenêtre:Bons de livraison`),
        data: { type: "bon_livraison" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "factures/nouveau/libre",
        title: titre($localize`:Titre de la fenêtre:Nouvelle facture`),
        data: { type: "facture" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "factures/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouvelle facture`),
        loadComponent: () => import("./pages/ventes/nouvelle-facture.component").then((m) => m.NouvelleFactureComponent),
      },
      {
        path: "factures/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier la facture`),
        data: { type: "facture" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "factures/:id",
        title: titre($localize`:Titre de la fenêtre:Facture`),
        data: { type: "facture" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "factures",
        title: titre($localize`:Titre de la fenêtre:Factures`),
        data: { type: "facture" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "factures-previsionnelles",
        title: titre($localize`:Titre de la fenêtre:Factures prévisionnelles`),
        data: { type: "facture", previsionnelles: true },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "avoirs/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouvel avoir`),
        loadComponent: () => import("./pages/ventes/nouvel-avoir.component").then((m) => m.NouvelAvoirComponent),
      },
      {
        path: "avoirs/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier l'avoir`),
        data: { type: "avoir" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "avoirs/:id",
        title: titre($localize`:avoir (document)|Titre de la fenêtre:Avoir`),
        data: { type: "avoir" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "avoirs",
        title: titre($localize`:avoir (document)|Titre de la fenêtre:Avoirs`),
        data: { type: "avoir" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "echeancier-commandes",
        title: titre($localize`:Titre de la fenêtre:Échéancier de facturation`),
        loadComponent: () => import("./pages/ventes/echeancier-commandes.component").then((m) => m.EcheancierCommandesComponent),
      },
      {
        path: "encaissements/nouveau",
        title: titre($localize`:Titre de la fenêtre:Enregistrer un règlement`),
        loadComponent: () => import("./pages/reglements/editeur-encaissement.component").then((m) => m.EditeurEncaissementComponent),
      },
      {
        path: "encaissements/:id",
        title: titre($localize`:règlement client|Titre de la fenêtre:Règlement`),
        loadComponent: () => import("./pages/reglements/editeur-encaissement.component").then((m) => m.EditeurEncaissementComponent),
      },
      {
        path: "encaissements",
        title: titre($localize`:Titre de la fenêtre:Encaissements`),
        loadComponent: () => import("./pages/reglements/liste-encaissements.component").then((m) => m.ListeEncaissementsComponent),
      },
      {
        path: "relances/a-faire",
        title: titre($localize`:Titre de la fenêtre:Relances à faire`),
        loadComponent: () => import("./pages/relances/relances-a-faire.component").then((m) => m.RelancesAFaireComponent),
      },
      {
        path: "relances",
        title: titre($localize`:Titre de la fenêtre:Relances`),
        loadComponent: () => import("./pages/relances/liste-relances.component").then((m) => m.ListeRelancesComponent),
      },
      {
        path: "cheques",
        title: titre($localize`:Titre de la fenêtre:Chèques des clients`),
        loadComponent: () => import("./pages/reglements/cheques.component").then((m) => m.ChequesComponent),
      },
      {
        path: "remises-cheques/nouvelle",
        title: titre($localize`:Titre de la fenêtre:Nouvelle remise de chèques`),
        loadComponent: () => import("./pages/reglements/remise-cheques.component").then((m) => m.RemiseChequesComponent),
      },
      {
        path: "remises-cheques/:id",
        title: titre($localize`:Titre de la fenêtre:Remise de chèques`),
        loadComponent: () => import("./pages/reglements/remise-cheques.component").then((m) => m.RemiseChequesComponent),
      },
      {
        path: "remises-cheques",
        title: titre($localize`:Titre de la fenêtre:Remises de chèques`),
        loadComponent: () => import("./pages/reglements/liste-remises.component").then((m) => m.ListeRemisesComponent),
      },
      {
        path: "remboursements/a-faire",
        title: titre($localize`:Titre de la fenêtre:Crédits à rembourser`),
        loadComponent: () => import("./pages/reglements/credits-a-rembourser.component").then((m) => m.CreditsARembourserComponent),
      },
      {
        path: "remboursements",
        title: titre($localize`:Titre de la fenêtre:Remboursements`),
        loadComponent: () => import("./pages/reglements/remboursements.component").then((m) => m.RemboursementsComponent),
      },
      {
        path: "factures-non-payees",
        title: titre($localize`:Titre de la fenêtre:Factures non payées`),
        loadComponent: () => import("./pages/reglements/factures-non-payees.component").then((m) => m.FacturesNonPayeesComponent),
      },
      {
        path: "releve-client",
        title: titre($localize`:Titre de la fenêtre:Relevé de compte client`),
        loadComponent: () => import("./pages/reglements/releve-client.component").then((m) => m.ReleveClientComponent),
      },
      {
        path: "debiteurs",
        title: titre($localize`:Titre de la fenêtre:Débiteurs`),
        loadComponent: () => import("./pages/reglements/debiteurs.component").then((m) => m.DebiteursComponent),
      },
      {
        path: "balance-agee",
        title: titre($localize`:Titre de la fenêtre:Balance âgée`),
        loadComponent: () => import("./pages/reglements/balance-agee.component").then((m) => m.BalanceAgeeComponent),
      },
      {
        path: "e-reporting",
        title: titre($localize`:Titre de la fenêtre:E-reporting`),
        loadComponent: () => import("./pages/pdp/e-reporting.component").then((m) => m.EReportingComponent),
      },
      {
        path: "factures-a-transmettre",
        title: titre($localize`:Titre de la fenêtre:Factures à transmettre`),
        loadComponent: () => import("./pages/pdp/factures-a-transmettre.component").then((m) => m.FacturesATransmettreComponent),
      },
      // Achats (phase 7A) : demandes de prix et commandes fournisseurs.
      {
        path: "demandes-prix/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouvelle demande de prix`),
        data: { type: "demande_prix" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-achat.component").then((m) => m.EditeurAchatComponent),
      },
      {
        path: "demandes-prix/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier la demande de prix`),
        data: { type: "demande_prix" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-achat.component").then((m) => m.EditeurAchatComponent),
      },
      {
        path: "demandes-prix/:id",
        title: titre($localize`:Titre de la fenêtre:Demande de prix`),
        data: { type: "demande_prix" },
        loadComponent: () => import("./pages/achats/fiche-achat.component").then((m) => m.FicheAchatComponent),
      },
      {
        path: "demandes-prix",
        title: titre($localize`:Titre de la fenêtre:Demandes de prix`),
        data: { type: "demande_prix" },
        loadComponent: () => import("./pages/achats/liste-achats.component").then((m) => m.ListeAchatsComponent),
      },
      {
        path: "commandes-fournisseurs/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouvelle commande fournisseur`),
        data: { type: "commande_fournisseur" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-achat.component").then((m) => m.EditeurAchatComponent),
      },
      {
        path: "commandes-fournisseurs/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier la commande fournisseur`),
        data: { type: "commande_fournisseur" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-achat.component").then((m) => m.EditeurAchatComponent),
      },
      {
        path: "commandes-fournisseurs/:id",
        title: titre($localize`:Titre de la fenêtre:Commande fournisseur`),
        data: { type: "commande_fournisseur" },
        loadComponent: () => import("./pages/achats/fiche-achat.component").then((m) => m.FicheAchatComponent),
      },
      {
        path: "commandes-fournisseurs",
        title: titre($localize`:Titre de la fenêtre:Commandes fournisseurs`),
        data: { type: "commande_fournisseur" },
        loadComponent: () => import("./pages/achats/liste-achats.component").then((m) => m.ListeAchatsComponent),
      },
      // Réceptions et reste à recevoir (phase 7B).
      {
        path: "receptions/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouvelle réception`),
        data: { type: "bon_reception" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-achat.component").then((m) => m.EditeurAchatComponent),
      },
      {
        path: "receptions/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier la réception`),
        data: { type: "bon_reception" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-achat.component").then((m) => m.EditeurAchatComponent),
      },
      {
        path: "receptions/:id",
        title: titre($localize`:Titre de la fenêtre:Bon de réception`),
        data: { type: "bon_reception" },
        loadComponent: () => import("./pages/achats/fiche-achat.component").then((m) => m.FicheAchatComponent),
      },
      {
        path: "receptions",
        title: titre($localize`:Titre de la fenêtre:Réceptions`),
        data: { type: "bon_reception" },
        loadComponent: () => import("./pages/achats/liste-achats.component").then((m) => m.ListeAchatsComponent),
      },
      // Factures et avoirs fournisseurs (phase 7C).
      {
        path: "factures-fournisseurs/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouvelle facture fournisseur`),
        data: { type: "facture_fournisseur" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-facture-achat.component").then((m) => m.EditeurFactureAchatComponent),
      },
      {
        path: "factures-fournisseurs/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier la facture fournisseur`),
        data: { type: "facture_fournisseur" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-facture-achat.component").then((m) => m.EditeurFactureAchatComponent),
      },
      {
        path: "factures-fournisseurs/:id",
        title: titre($localize`:Titre de la fenêtre:Facture fournisseur`),
        data: { type: "facture_fournisseur" },
        loadComponent: () => import("./pages/achats/fiche-achat.component").then((m) => m.FicheAchatComponent),
      },
      {
        path: "factures-fournisseurs",
        title: titre($localize`:Titre de la fenêtre:Factures fournisseurs`),
        data: { type: "facture_fournisseur" },
        loadComponent: () => import("./pages/achats/liste-achats.component").then((m) => m.ListeAchatsComponent),
      },
      {
        path: "avoirs-fournisseurs/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouvel avoir fournisseur`),
        data: { type: "avoir_fournisseur" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-facture-achat.component").then((m) => m.EditeurFactureAchatComponent),
      },
      {
        path: "avoirs-fournisseurs/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier l'avoir fournisseur`),
        data: { type: "avoir_fournisseur" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/achats/editeur-facture-achat.component").then((m) => m.EditeurFactureAchatComponent),
      },
      {
        path: "avoirs-fournisseurs/:id",
        title: titre($localize`:Titre de la fenêtre:Avoir fournisseur`),
        data: { type: "avoir_fournisseur" },
        loadComponent: () => import("./pages/achats/fiche-achat.component").then((m) => m.FicheAchatComponent),
      },
      {
        path: "avoirs-fournisseurs",
        title: titre($localize`:Titre de la fenêtre:Avoirs fournisseurs`),
        data: { type: "avoir_fournisseur" },
        loadComponent: () => import("./pages/achats/liste-achats.component").then((m) => m.ListeAchatsComponent),
      },
      // Comptabilité (phase 10).
      {
        path: "ecritures/nouvelle",
        title: titre($localize`:Titre de la fenêtre:Nouvelle écriture comptable`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/compta/editeur-ecriture.component").then((m) => m.EditeurEcritureComponent),
      },
      {
        path: "ecritures/saisie",
        title: titre($localize`:Titre de la fenêtre:Saisie au kilomètre`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/compta/saisie-kilometre.component").then((m) => m.SaisieKilometreComponent),
      },
      {
        path: "ecritures/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier l'écriture`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/compta/editeur-ecriture.component").then((m) => m.EditeurEcritureComponent),
      },
      {
        path: "consultation-compte",
        title: titre($localize`:Titre de la fenêtre:Consultation de compte`),
        loadComponent: () => import("./pages/compta/consultation-compte.component").then((m) => m.ConsultationCompteComponent),
      },
      {
        path: "grand-livre",
        title: titre($localize`:Titre de la fenêtre:Grand livre`),
        loadComponent: () => import("./pages/compta/grand-livre.component").then((m) => m.GrandLivreComponent),
      },
      {
        path: "balance",
        title: titre($localize`:balance comptable|Titre de la fenêtre:Balance`),
        loadComponent: () => import("./pages/compta/balance.component").then((m) => m.BalanceComponent),
      },
      {
        path: "rapprochement",
        title: titre($localize`:Titre de la fenêtre:Rapprochement bancaire`),
        loadComponent: () => import("./pages/compta/rapprochement.component").then((m) => m.RapprochementComponent),
      },
      {
        path: "exports-comptables",
        title: titre($localize`:Titre de la fenêtre:Exports et imports comptables`),
        loadComponent: () => import("./pages/compta/echanges.component").then((m) => m.EchangesComptablesComponent),
      },
      {
        path: "lettrage",
        title: titre($localize`:Titre de la fenêtre:Lettrage`),
        loadComponent: () => import("./pages/compta/lettrage.component").then((m) => m.LettrageComponent),
      },
      {
        path: "validation-ecritures",
        title: titre($localize`:Titre de la fenêtre:Validation des écritures`),
        loadComponent: () => import("./pages/compta/validation.component").then((m) => m.ValidationComponent),
      },
      {
        path: "journaux-comptables",
        title: titre($localize`:journal comptable|Titre de la fenêtre:Journaux`),
        loadComponent: () => import("./pages/compta/journaux-comptables.component").then((m) => m.JournauxComptablesComponent),
      },
      {
        path: "ecritures/:id",
        title: titre($localize`:Titre de la fenêtre:Écriture comptable`),
        loadComponent: () => import("./pages/compta/fiche-ecriture.component").then((m) => m.FicheEcritureComponent),
      },
      {
        path: "ecritures",
        title: titre($localize`:Titre de la fenêtre:Écritures comptables`),
        loadComponent: () => import("./pages/compta/ecritures.component").then((m) => m.EcrituresComponent),
      },
      // Factures reçues par la plateforme (phase 7E).
      {
        path: "factures-recues/:id",
        title: titre($localize`:Titre de la fenêtre:Facture reçue`),
        loadComponent: () => import("./pages/achats/fiche-facture-recue.component").then((m) => m.FicheFactureRecueComponent),
      },
      {
        path: "factures-recues",
        title: titre($localize`:Titre de la fenêtre:Factures reçues`),
        loadComponent: () => import("./pages/achats/factures-recues.component").then((m) => m.FacturesRecuesComponent),
      },
      // Paiements fournisseurs et virements SEPA (phase 7D).
      {
        path: "factures-fournisseurs-a-payer",
        title: titre($localize`:Titre de la fenêtre:Factures fournisseurs à payer`),
        loadComponent: () => import("./pages/achats/factures-a-payer.component").then((m) => m.FacturesAPayerComponent),
      },
      {
        path: "paiements-fournisseurs/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouveau paiement fournisseur`),
        loadComponent: () => import("./pages/achats/paiement-fournisseur.component").then((m) => m.PaiementFournisseurComponent),
      },
      {
        path: "paiements-fournisseurs/:id",
        title: titre($localize`:Titre de la fenêtre:Paiement fournisseur`),
        loadComponent: () => import("./pages/achats/fiche-paiement-fournisseur.component").then((m) => m.FichePaiementFournisseurComponent),
      },
      {
        path: "paiements-fournisseurs",
        title: titre($localize`:Titre de la fenêtre:Paiements fournisseurs`),
        loadComponent: () => import("./pages/achats/paiements-fournisseurs.component").then((m) => m.PaiementsFournisseursComponent),
      },
      {
        path: "virements-sepa/:id",
        title: titre($localize`:Titre de la fenêtre:Virement SEPA`),
        loadComponent: () => import("./pages/achats/virements-sepa.component").then((m) => m.FicheVirementSepaComponent),
      },
      {
        path: "virements-sepa",
        title: titre($localize`:Titre de la fenêtre:Virements SEPA`),
        loadComponent: () => import("./pages/achats/virements-sepa.component").then((m) => m.VirementsSepaComponent),
      },
      {
        path: "elements-a-recevoir",
        title: titre($localize`:Titre de la fenêtre:Éléments à recevoir`),
        loadComponent: () => import("./pages/achats/elements-a-recevoir.component").then((m) => m.ElementsARecevoirComponent),
      },
      {
        path: "elements-a-livrer",
        title: titre($localize`:Titre de la fenêtre:Éléments en attente de livraison`),
        loadComponent: () => import("./pages/ventes/elements-a-livrer.component").then((m) => m.ElementsALivrerComponent),
      },
      {
        path: "bibliotheque/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouvel article`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/bibliotheque/formulaire-article.component").then((m) => m.FormulaireArticleComponent),
      },
      {
        path: "bibliotheque/:id/configurer",
        title: titre($localize`:Titre de la fenêtre:Configurer`),
        loadComponent: () =>
          import("./pages/configurateur/essai-configuration.component").then((m) => m.EssaiConfigurationComponent),
      },
      {
        path: "configurateur/modeles/nouveau",
        title: titre($localize`:Titre de la fenêtre:Nouveau modèle de configuration`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/configurateur/modele-configurateur.component").then((m) => m.ModeleConfigurateurComponent),
      },
      {
        path: "configurateur/modeles/:id",
        title: titre($localize`:Titre de la fenêtre:Modèle de configuration`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/configurateur/modele-configurateur.component").then((m) => m.ModeleConfigurateurComponent),
      },
      {
        path: "configurateur",
        title: titre($localize`:Titre de la fenêtre:Produits configurables`),
        loadComponent: () =>
          import("./pages/configurateur/produits-configurables.component").then((m) => m.ProduitsConfigurablesComponent),
      },
      {
        path: "bibliotheque/:id/modifier",
        title: titre($localize`:Titre de la fenêtre:Modifier l'article`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/bibliotheque/formulaire-article.component").then((m) => m.FormulaireArticleComponent),
      },
      {
        path: "bibliotheque/:id",
        title: titre($localize`:Titre de la fenêtre:Fiche article`),
        loadComponent: () => import("./pages/bibliotheque/fiche-article.component").then((m) => m.FicheArticleComponent),
      },
      {
        path: "bibliotheque",
        title: titre($localize`:Titre de la fenêtre:Bibliothèque`),
        loadComponent: () => import("./pages/bibliotheque/bibliotheque.component").then((m) => m.BibliothequeComponent),
      },
      {
        path: "operations-prix",
        title: titre($localize`:Titre de la fenêtre:Opérations sur les prix`),
        loadComponent: () => import("./pages/bibliotheque/operations-prix.component").then((m) => m.OperationsPrixComponent),
      },
      {
        path: "tarifs-promotions",
        title: titre($localize`:Titre de la fenêtre:Tarifs et promotions`),
        loadComponent: () =>
          import("./pages/bibliotheque/tarifs-promotions.component").then((m) => m.TarifsPromotionsComponent),
      },
      {
        path: "catalogues-fournisseurs/:id/import",
        title: titre($localize`:Titre de la fenêtre:Importer un fichier de tarifs`),
        loadComponent: () =>
          import("./pages/catalogues-fournisseurs/import-catalogue.component").then((m) => m.ImportCatalogueComponent),
      },
      {
        path: "catalogues-fournisseurs/:id/articles/:articleId",
        title: titre($localize`:Titre de la fenêtre:Article fournisseur`),
        loadComponent: () =>
          import("./pages/catalogues-fournisseurs/article-fournisseur.component").then((m) => m.ArticleFournisseurComponent),
      },
      {
        path: "catalogues-fournisseurs/:id",
        title: titre($localize`:Titre de la fenêtre:Catalogue fournisseur`),
        loadComponent: () =>
          import("./pages/catalogues-fournisseurs/catalogue-fournisseur.component").then((m) => m.CatalogueFournisseurComponent),
      },
      {
        path: "catalogues-fournisseurs",
        title: titre($localize`:Titre de la fenêtre:Catalogues fournisseurs`),
        loadComponent: () =>
          import("./pages/catalogues-fournisseurs/liste-catalogues.component").then((m) => m.ListeCataloguesComponent),
      },

      // Structure
      {
        path: "structure/categories-comptables",
        title: titre($localize`:Titre de la fenêtre:Catégories comptables`),
        loadComponent: () =>
          import("./pages/structure/categories-comptables.component").then((m) => m.CategoriesComptablesComponent),
      },
      {
        path: "structure/modeles-email",
        title: titre($localize`:Titre de la fenêtre:Modèles d'email`),
        loadComponent: () => import("./pages/structure/modeles-email.component").then((m) => m.ModelesEmailComponent),
      },
      {
        path: "structure/modeles-impression",
        title: titre($localize`:Titre de la fenêtre:Modèles d'impression`),
        data: { pleinEcran: true },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/structure/modeles-impression.component").then((m) => m.ModelesImpressionComponent),
      },
      {
        path: "structure/commerciaux",
        title: titre($localize`:Titre de la fenêtre:Commerciaux`),
        loadComponent: () => import("./pages/structure/commerciaux.component").then((m) => m.CommerciauxComponent),
      },
      {
        path: "structure/familles-articles",
        title: titre($localize`:Titre de la fenêtre:Familles d'articles`),
        loadComponent: () => import("./pages/structure/familles-articles.component").then((m) => m.FamillesArticlesComponent),
      },
      {
        path: "structure/unites",
        title: titre($localize`:Titre de la fenêtre:Unités de vente`),
        loadComponent: () => import("./pages/structure/unites.component").then((m) => m.UnitesComponent),
      },
      {
        path: "structure/tarifs",
        title: titre($localize`:Titre de la fenêtre:Tarifs`),
        loadComponent: () => import("./pages/structure/tarifs.component").then((m) => m.TarifsComponent),
      },
      {
        path: "structure/questions/nouvelle",
        title: titre($localize`:Titre de la fenêtre:Nouvelle question du configurateur`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/structure/question-configurateur.component").then((m) => m.QuestionConfigurateurComponent),
      },
      {
        path: "structure/questions/:id",
        title: titre($localize`:Titre de la fenêtre:Question du configurateur`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/structure/question-configurateur.component").then((m) => m.QuestionConfigurateurComponent),
      },
      {
        path: "structure/questions",
        title: titre($localize`:Titre de la fenêtre:Questions du configurateur`),
        loadComponent: () =>
          import("./pages/structure/questions-configurateur.component").then((m) => m.QuestionsConfigurateurComponent),
      },
      {
        path: "structure/variables",
        title: titre($localize`:Titre de la fenêtre:Variables du configurateur`),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/structure/variables-configurateur.component").then((m) => m.VariablesConfigurateurComponent),
      },
      {
        path: "structure/proprietes",
        title: titre($localize`:Titre de la fenêtre:Propriétés des articles`),
        loadComponent: () => import("./pages/structure/proprietes.component").then((m) => m.ProprietesComponent),
      },
      {
        path: "structure/eco-contributions",
        title: titre($localize`:Titre de la fenêtre:Barème éco-contribution`),
        loadComponent: () => import("./pages/structure/eco-contributions.component").then((m) => m.EcoContributionsComponent),
      },
      {
        path: "structure/regles-prix",
        title: titre($localize`:Titre de la fenêtre:Règles de prix et de devis`),
        loadComponent: () => import("./pages/structure/regles-prix.component").then((m) => m.ReglesPrixComponent),
      },
      {
        path: "structure/plan-comptable",
        title: titre($localize`:Titre de la fenêtre:Plan comptable`),
        loadComponent: () => import("./pages/structure/plan-comptable.component").then((m) => m.PlanComptableComponent),
      },
      {
        path: "structure/journaux",
        title: titre($localize`:Titre de la fenêtre:Journaux comptables`),
        loadComponent: () => import("./pages/structure/journaux.component").then((m) => m.JournauxComponent),
      },
      {
        path: "structure/banques",
        title: titre($localize`:Titre de la fenêtre:Banques`),
        loadComponent: () => import("./pages/structure/banques.component").then((m) => m.BanquesComponent),
      },

      // Fichier
      {
        path: "parametres",
        loadComponent: () => import("./pages/parametres/parametres.component").then((m) => m.ParametresComponent),
        children: [
          { path: "", pathMatch: "full", redirectTo: "societe" },
          {
            path: "societe",
            title: titre($localize`:Titre de la fenêtre:Société`),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/societe/societe.component").then((m) => m.SocieteComponent),
          },
          {
            path: "exercice",
            title: titre($localize`:Titre de la fenêtre:Exercice`),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/sections/exercice.component").then((m) => m.ExerciceComponent),
          },
          {
            path: "numerotation",
            title: titre($localize`:Titre de la fenêtre:Numérotation`),
            loadComponent: () =>
              import("./pages/parametres/sections/numerotation.component").then((m) => m.NumerotationComponent),
          },
          {
            path: "tva",
            title: titre($localize`:Titre de la fenêtre:TVA`),
            loadComponent: () => import("./pages/parametres/sections/tva.component").then((m) => m.TvaComponent),
          },
          {
            path: "reglements",
            title: titre($localize`:règlement client|Titre de la fenêtre:Règlements`),
            loadComponent: () =>
              import("./pages/parametres/sections/reglements.component").then((m) => m.ReglementsComponent),
          },
          {
            path: "relances",
            title: titre($localize`:Titre de la fenêtre:Relances`),
            loadComponent: () => import("./pages/parametres/sections/relances.component").then((m) => m.RelancesParamComponent),
          },
          {
            path: "comptes",
            title: titre($localize`:Titre de la fenêtre:Comptes par défaut`),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () =>
              import("./pages/parametres/sections/comptes-defaut.component").then((m) => m.ComptesDefautComponent),
          },
          {
            path: "comptabilite",
            title: titre($localize`:Titre de la fenêtre:Comptabilité`),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () =>
              import("./pages/parametres/sections/comptabilite.component").then((m) => m.ComptabiliteParamComponent),
          },
          {
            path: "documents",
            title: titre($localize`:Titre de la fenêtre:Documents commerciaux`),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/sections/documents.component").then((m) => m.DocumentsComponent),
          },
          {
            path: "email",
            title: titre($localize`:Titre de la fenêtre:Email`),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/sections/email.component").then((m) => m.EmailComponent),
          },
          {
            path: "pdp",
            title: titre($localize`:Titre de la fenêtre:Facture électronique (PDP)`),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/sections/pdp.component").then((m) => m.PdpParamComponent),
          },
          {
            path: "assistant",
            title: titre($localize`:Titre de la fenêtre:Assistant (Clippy)`),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () =>
              import("./pages/parametres/sections/assistant.component").then((m) => m.AssistantParamComponent),
          },
          {
            path: "langue",
            title: titre($localize`:Titre de la fenêtre:Langue`),
            loadComponent: () => import("./pages/parametres/sections/langue.component").then((m) => m.LangueParamComponent),
          },
        ],
      },
      {
        path: "sauvegarde",
        title: titre($localize`:Titre de la fenêtre:Sauvegarde`),
        loadComponent: () => import("./pages/sauvegarde/sauvegarde.component").then((m) => m.SauvegardeComponent),
      },
      {
        path: "societes",
        title: titre($localize`:Titre de la fenêtre:Sociétés`),
        loadComponent: () => import("./pages/societes/societes.component").then((m) => m.SocietesComponent),
      },

      // Aide
      {
        path: "aide/formules",
        title: titre($localize`:Titre de la fenêtre:Formules de calcul`),
        loadComponent: () => import("./pages/aide/formules.component").then((m) => m.FormulesComponent),
      },
      {
        path: "aide/support",
        title: titre($localize`:Titre de la fenêtre:Support`),
        loadComponent: () => import("./pages/aide/support.component").then((m) => m.SupportComponent),
      },
      {
        path: "a-propos",
        title: titre($localize`:Titre de la fenêtre:Informations`),
        loadComponent: () => import("./pages/a-propos/a-propos.component").then((m) => m.AProposComponent),
      },
      {
        path: "conformite",
        title: titre($localize`:Titre de la fenêtre:Conformité`),
        loadComponent: () => import("./pages/conformite/conformite.component").then((m) => m.ConformiteComponent),
      },

      // En test › Grille de lignes (développement seulement)
      {
        path: "dev/grille",
        title: titre($localize`:Titre de la fenêtre:Grille de lignes`),
        canMatch: [() => isDevMode()],
        loadComponent: () => import("./pages/dev/grille-demo.component").then((m) => m.GrilleDemoComponent),
      },
    ],
  },
  { path: "**", redirectTo: "tableau" },
];
