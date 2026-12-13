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
    title: titre("Bienvenue"),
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
        title: titre("Mon Tableau"),
        loadComponent: () => import("./pages/tableau/tableau.component").then((m) => m.TableauComponent),
      },
      {
        path: "clients/nouveau",
        title: titre("Nouveau client"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/clients/formulaire-client/formulaire-client.component").then((m) => m.FormulaireClientComponent),
      },
      {
        path: "clients/:id/modifier",
        title: titre("Modifier le client"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/clients/formulaire-client/formulaire-client.component").then((m) => m.FormulaireClientComponent),
      },
      {
        path: "clients/:id",
        title: titre("Fiche client"),
        loadComponent: () => import("./pages/clients/fiche-client/fiche-client.component").then((m) => m.FicheClientComponent),
      },
      {
        path: "clients",
        title: titre("Clients"),
        loadComponent: () => import("./pages/clients/clients.component").then((m) => m.ClientsComponent),
      },
      {
        path: "contacts",
        title: titre("Contacts"),
        data: { tiers: "client" },
        loadComponent: () => import("./pages/contacts/contacts.component").then((m) => m.ContactsComponent),
      },
      {
        path: "fournisseurs/nouveau",
        title: titre("Nouveau fournisseur"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/fournisseurs/formulaire-fournisseur.component").then((m) => m.FormulaireFournisseurComponent),
      },
      {
        path: "fournisseurs/:id/modifier",
        title: titre("Modifier le fournisseur"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/fournisseurs/formulaire-fournisseur.component").then((m) => m.FormulaireFournisseurComponent),
      },
      {
        path: "fournisseurs/:id",
        title: titre("Fiche fournisseur"),
        loadComponent: () => import("./pages/fournisseurs/fiche-fournisseur.component").then((m) => m.FicheFournisseurComponent),
      },
      {
        path: "fournisseurs",
        title: titre("Fournisseurs"),
        loadComponent: () => import("./pages/fournisseurs/fournisseurs.component").then((m) => m.FournisseursComponent),
      },
      {
        path: "contacts-fournisseurs",
        title: titre("Contacts fournisseurs"),
        data: { tiers: "fournisseur" },
        loadComponent: () => import("./pages/contacts/contacts.component").then((m) => m.ContactsComponent),
      },
      // Ventes : devis (étape 4A), puis commandes, livraisons, factures et avoirs.
      {
        path: "devis/nouveau",
        title: titre("Nouveau devis"),
        data: { type: "devis" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "devis/:id/modifier",
        title: titre("Modifier le devis"),
        data: { type: "devis" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "devis/:id",
        title: titre("Devis"),
        data: { type: "devis" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "devis",
        title: titre("Devis"),
        data: { type: "devis" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "commandes/nouveau",
        title: titre("Nouvelle commande"),
        data: { type: "commande_client" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "commandes/:id/modifier",
        title: titre("Modifier la commande"),
        data: { type: "commande_client" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "commandes/:id",
        title: titre("Commande"),
        data: { type: "commande_client" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "commandes",
        title: titre("Commandes"),
        data: { type: "commande_client" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "bons-livraison/nouveau/libre",
        title: titre("Nouveau bon de livraison"),
        data: { type: "bon_livraison" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "bons-livraison/nouveau",
        title: titre("Nouveau bon de livraison"),
        loadComponent: () => import("./pages/ventes/nouvelle-livraison.component").then((m) => m.NouvelleLivraisonComponent),
      },
      {
        path: "bons-livraison/:id/modifier",
        title: titre("Modifier le bon de livraison"),
        data: { type: "bon_livraison" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "bons-livraison/:id",
        title: titre("Bon de livraison"),
        data: { type: "bon_livraison" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "bons-livraison",
        title: titre("Bons de livraison"),
        data: { type: "bon_livraison" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "factures/nouveau/libre",
        title: titre("Nouvelle facture"),
        data: { type: "facture" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "factures/nouveau",
        title: titre("Nouvelle facture"),
        loadComponent: () => import("./pages/ventes/nouvelle-facture.component").then((m) => m.NouvelleFactureComponent),
      },
      {
        path: "factures/:id/modifier",
        title: titre("Modifier la facture"),
        data: { type: "facture" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "factures/:id",
        title: titre("Facture"),
        data: { type: "facture" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "factures",
        title: titre("Factures"),
        data: { type: "facture" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "factures-previsionnelles",
        title: titre("Factures prévisionnelles"),
        data: { type: "facture", previsionnelles: true },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "avoirs/nouveau",
        title: titre("Nouvel avoir"),
        loadComponent: () => import("./pages/ventes/nouvel-avoir.component").then((m) => m.NouvelAvoirComponent),
      },
      {
        path: "avoirs/:id/modifier",
        title: titre("Modifier l'avoir"),
        data: { type: "avoir" },
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () => import("./pages/ventes/editeur-document.component").then((m) => m.EditeurDocumentComponent),
      },
      {
        path: "avoirs/:id",
        title: titre("Avoir"),
        data: { type: "avoir" },
        loadComponent: () => import("./pages/ventes/fiche-document.component").then((m) => m.FicheDocumentComponent),
      },
      {
        path: "avoirs",
        title: titre("Avoirs"),
        data: { type: "avoir" },
        loadComponent: () => import("./pages/ventes/liste-documents.component").then((m) => m.ListeDocumentsComponent),
      },
      {
        path: "echeancier-commandes",
        title: titre("Échéancier de facturation"),
        loadComponent: () => import("./pages/ventes/echeancier-commandes.component").then((m) => m.EcheancierCommandesComponent),
      },
      {
        path: "encaissements/nouveau",
        title: titre("Enregistrer un règlement"),
        loadComponent: () => import("./pages/reglements/editeur-encaissement.component").then((m) => m.EditeurEncaissementComponent),
      },
      {
        path: "encaissements/:id",
        title: titre("Règlement"),
        loadComponent: () => import("./pages/reglements/editeur-encaissement.component").then((m) => m.EditeurEncaissementComponent),
      },
      {
        path: "encaissements",
        title: titre("Encaissements"),
        loadComponent: () => import("./pages/reglements/liste-encaissements.component").then((m) => m.ListeEncaissementsComponent),
      },
      {
        path: "relances/a-faire",
        title: titre("Relances à faire"),
        loadComponent: () => import("./pages/relances/relances-a-faire.component").then((m) => m.RelancesAFaireComponent),
      },
      {
        path: "relances",
        title: titre("Relances"),
        loadComponent: () => import("./pages/relances/liste-relances.component").then((m) => m.ListeRelancesComponent),
      },
      {
        path: "cheques",
        title: titre("Chèques des clients"),
        loadComponent: () => import("./pages/reglements/cheques.component").then((m) => m.ChequesComponent),
      },
      {
        path: "remises-cheques/nouvelle",
        title: titre("Nouvelle remise de chèques"),
        loadComponent: () => import("./pages/reglements/remise-cheques.component").then((m) => m.RemiseChequesComponent),
      },
      {
        path: "remises-cheques/:id",
        title: titre("Remise de chèques"),
        loadComponent: () => import("./pages/reglements/remise-cheques.component").then((m) => m.RemiseChequesComponent),
      },
      {
        path: "remises-cheques",
        title: titre("Remises de chèques"),
        loadComponent: () => import("./pages/reglements/liste-remises.component").then((m) => m.ListeRemisesComponent),
      },
      {
        path: "remboursements/a-faire",
        title: titre("Crédits à rembourser"),
        loadComponent: () => import("./pages/reglements/credits-a-rembourser.component").then((m) => m.CreditsARembourserComponent),
      },
      {
        path: "remboursements",
        title: titre("Remboursements"),
        loadComponent: () => import("./pages/reglements/remboursements.component").then((m) => m.RemboursementsComponent),
      },
      {
        path: "factures-non-payees",
        title: titre("Factures non payées"),
        loadComponent: () => import("./pages/reglements/factures-non-payees.component").then((m) => m.FacturesNonPayeesComponent),
      },
      {
        path: "releve-client",
        title: titre("Relevé de compte client"),
        loadComponent: () => import("./pages/reglements/releve-client.component").then((m) => m.ReleveClientComponent),
      },
      {
        path: "debiteurs",
        title: titre("Débiteurs"),
        loadComponent: () => import("./pages/reglements/debiteurs.component").then((m) => m.DebiteursComponent),
      },
      {
        path: "balance-agee",
        title: titre("Balance âgée"),
        loadComponent: () => import("./pages/reglements/balance-agee.component").then((m) => m.BalanceAgeeComponent),
      },
      {
        path: "elements-a-livrer",
        title: titre("Éléments en attente de livraison"),
        loadComponent: () => import("./pages/ventes/elements-a-livrer.component").then((m) => m.ElementsALivrerComponent),
      },
      {
        path: "bibliotheque/nouveau",
        title: titre("Nouvel article"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/bibliotheque/formulaire-article.component").then((m) => m.FormulaireArticleComponent),
      },
      {
        path: "bibliotheque/:id/configurer",
        title: titre("Configurer"),
        loadComponent: () =>
          import("./pages/configurateur/essai-configuration.component").then((m) => m.EssaiConfigurationComponent),
      },
      {
        path: "configurateur/modeles/nouveau",
        title: titre("Nouveau modèle de configuration"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/configurateur/modele-configurateur.component").then((m) => m.ModeleConfigurateurComponent),
      },
      {
        path: "configurateur/modeles/:id",
        title: titre("Modèle de configuration"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/configurateur/modele-configurateur.component").then((m) => m.ModeleConfigurateurComponent),
      },
      {
        path: "configurateur",
        title: titre("Produits configurables"),
        loadComponent: () =>
          import("./pages/configurateur/produits-configurables.component").then((m) => m.ProduitsConfigurablesComponent),
      },
      {
        path: "bibliotheque/:id/modifier",
        title: titre("Modifier l'article"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/bibliotheque/formulaire-article.component").then((m) => m.FormulaireArticleComponent),
      },
      {
        path: "bibliotheque/:id",
        title: titre("Fiche article"),
        loadComponent: () => import("./pages/bibliotheque/fiche-article.component").then((m) => m.FicheArticleComponent),
      },
      {
        path: "bibliotheque",
        title: titre("Bibliothèque"),
        loadComponent: () => import("./pages/bibliotheque/bibliotheque.component").then((m) => m.BibliothequeComponent),
      },
      {
        path: "tarifs-promotions",
        title: titre("Tarifs et promotions"),
        loadComponent: () =>
          import("./pages/bibliotheque/tarifs-promotions.component").then((m) => m.TarifsPromotionsComponent),
      },
      {
        path: "catalogues-fournisseurs/:id/import",
        title: titre("Importer un fichier de tarifs"),
        loadComponent: () =>
          import("./pages/catalogues-fournisseurs/import-catalogue.component").then((m) => m.ImportCatalogueComponent),
      },
      {
        path: "catalogues-fournisseurs/:id/articles/:articleId",
        title: titre("Article fournisseur"),
        loadComponent: () =>
          import("./pages/catalogues-fournisseurs/article-fournisseur.component").then((m) => m.ArticleFournisseurComponent),
      },
      {
        path: "catalogues-fournisseurs/:id",
        title: titre("Catalogue fournisseur"),
        loadComponent: () =>
          import("./pages/catalogues-fournisseurs/catalogue-fournisseur.component").then((m) => m.CatalogueFournisseurComponent),
      },
      {
        path: "catalogues-fournisseurs",
        title: titre("Catalogues fournisseurs"),
        loadComponent: () =>
          import("./pages/catalogues-fournisseurs/liste-catalogues.component").then((m) => m.ListeCataloguesComponent),
      },

      // Structure
      {
        path: "structure/categories-comptables",
        title: titre("Catégories comptables"),
        loadComponent: () =>
          import("./pages/structure/categories-comptables.component").then((m) => m.CategoriesComptablesComponent),
      },
      {
        path: "structure/modeles-email",
        title: titre("Modèles d'email"),
        loadComponent: () => import("./pages/structure/modeles-email.component").then((m) => m.ModelesEmailComponent),
      },
      {
        path: "structure/commerciaux",
        title: titre("Commerciaux"),
        loadComponent: () => import("./pages/structure/commerciaux.component").then((m) => m.CommerciauxComponent),
      },
      {
        path: "structure/familles-articles",
        title: titre("Familles d'articles"),
        loadComponent: () => import("./pages/structure/familles-articles.component").then((m) => m.FamillesArticlesComponent),
      },
      {
        path: "structure/unites",
        title: titre("Unités de vente"),
        loadComponent: () => import("./pages/structure/unites.component").then((m) => m.UnitesComponent),
      },
      {
        path: "structure/tarifs",
        title: titre("Tarifs"),
        loadComponent: () => import("./pages/structure/tarifs.component").then((m) => m.TarifsComponent),
      },
      {
        path: "structure/questions/nouvelle",
        title: titre("Nouvelle question du configurateur"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/structure/question-configurateur.component").then((m) => m.QuestionConfigurateurComponent),
      },
      {
        path: "structure/questions/:id",
        title: titre("Question du configurateur"),
        canDeactivate: [quitterSansEnregistrer],
        loadComponent: () =>
          import("./pages/structure/question-configurateur.component").then((m) => m.QuestionConfigurateurComponent),
      },
      {
        path: "structure/questions",
        title: titre("Questions du configurateur"),
        loadComponent: () =>
          import("./pages/structure/questions-configurateur.component").then((m) => m.QuestionsConfigurateurComponent),
      },
      {
        path: "structure/variables",
        title: titre("Variables du configurateur"),
        loadComponent: () =>
          import("./pages/structure/variables-configurateur.component").then((m) => m.VariablesConfigurateurComponent),
      },
      {
        path: "structure/proprietes",
        title: titre("Propriétés des articles"),
        loadComponent: () => import("./pages/structure/proprietes.component").then((m) => m.ProprietesComponent),
      },
      {
        path: "structure/eco-contributions",
        title: titre("Barème éco-contribution"),
        loadComponent: () => import("./pages/structure/eco-contributions.component").then((m) => m.EcoContributionsComponent),
      },
      {
        path: "structure/regles-prix",
        title: titre("Règles de prix et de devis"),
        loadComponent: () => import("./pages/structure/regles-prix.component").then((m) => m.ReglesPrixComponent),
      },
      {
        path: "structure/plan-comptable",
        title: titre("Plan comptable"),
        loadComponent: () => import("./pages/structure/plan-comptable.component").then((m) => m.PlanComptableComponent),
      },
      {
        path: "structure/journaux",
        title: titre("Journaux comptables"),
        loadComponent: () => import("./pages/structure/journaux.component").then((m) => m.JournauxComponent),
      },
      {
        path: "structure/banques",
        title: titre("Banques"),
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
            title: titre("Société"),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/societe/societe.component").then((m) => m.SocieteComponent),
          },
          {
            path: "exercice",
            title: titre("Exercice"),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/sections/exercice.component").then((m) => m.ExerciceComponent),
          },
          {
            path: "numerotation",
            title: titre("Numérotation"),
            loadComponent: () =>
              import("./pages/parametres/sections/numerotation.component").then((m) => m.NumerotationComponent),
          },
          {
            path: "tva",
            title: titre("TVA"),
            loadComponent: () => import("./pages/parametres/sections/tva.component").then((m) => m.TvaComponent),
          },
          {
            path: "reglements",
            title: titre("Règlements"),
            loadComponent: () =>
              import("./pages/parametres/sections/reglements.component").then((m) => m.ReglementsComponent),
          },
          {
            path: "relances",
            title: titre("Relances"),
            loadComponent: () => import("./pages/parametres/sections/relances.component").then((m) => m.RelancesParamComponent),
          },
          {
            path: "comptes",
            title: titre("Comptes par défaut"),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () =>
              import("./pages/parametres/sections/comptes-defaut.component").then((m) => m.ComptesDefautComponent),
          },
          {
            path: "documents",
            title: titre("Documents commerciaux"),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/sections/documents.component").then((m) => m.DocumentsComponent),
          },
          {
            path: "email",
            title: titre("Email"),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/sections/email.component").then((m) => m.EmailComponent),
          },
          {
            path: "pdp",
            title: titre("Facture électronique (PDP)"),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () => import("./pages/parametres/sections/pdp.component").then((m) => m.PdpParamComponent),
          },
          {
            path: "assistant",
            title: titre("Assistant (Clippy)"),
            canDeactivate: [quitterSansEnregistrer],
            loadComponent: () =>
              import("./pages/parametres/sections/assistant.component").then((m) => m.AssistantParamComponent),
          },
        ],
      },
      {
        path: "sauvegarde",
        title: titre("Sauvegarde"),
        loadComponent: () => import("./pages/sauvegarde/sauvegarde.component").then((m) => m.SauvegardeComponent),
      },

      // Aide
      {
        path: "aide/formules",
        title: titre("Formules de calcul"),
        loadComponent: () => import("./pages/aide/formules.component").then((m) => m.FormulesComponent),
      },
      {
        path: "aide/support",
        title: titre("Support"),
        loadComponent: () => import("./pages/aide/support.component").then((m) => m.SupportComponent),
      },
      {
        path: "a-propos",
        title: titre("Informations"),
        loadComponent: () => import("./pages/a-propos/a-propos.component").then((m) => m.AProposComponent),
      },

      // En test › Grille de lignes (développement seulement)
      {
        path: "dev/grille",
        title: titre("Grille de lignes"),
        canMatch: [() => isDevMode()],
        loadComponent: () => import("./pages/dev/grille-demo.component").then((m) => m.GrilleDemoComponent),
      },
    ],
  },
  { path: "**", redirectTo: "tableau" },
];
