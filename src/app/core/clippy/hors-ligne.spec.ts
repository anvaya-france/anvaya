import { afterEach, describe, expect, it } from "vitest";

import { definirLangueCourante } from "../i18n/langue";
import { EtatEcran } from "./clippy.model";
import { GUIDES_LOCAUX, repondreHorsLigne } from "./hors-ligne";

const ECRAN_VIDE: EtatEcran = {
  route: "/tableau",
  titrePage: "Mon Tableau",
  texteResume: "",
  erreursVisibles: [],
  elements: [],
};

describe("repondreHorsLigne", () => {
  it("guide vers /parametres/pdp pour une question Super PDP", () => {
    const r = repondreHorsLigne("Comment envoyer une facture vers Super PDP ?", ECRAN_VIDE);
    expect(r.reponse).toContain("Super PDP");
    expect(r.plan?.actions[0].type).toBe("naviguer");
    expect(r.plan?.actions[0].route).toBe("/parametres/pdp");
    expect(r.plan?.continuerApres).toBe(false);
  });

  it("guide vers le suivi des factures et l'e-reporting (phase 12)", () => {
    const refus = repondreHorsLigne("Que faire d'une facture refusée par le client ?", ECRAN_VIDE);
    expect(refus.plan?.actions[0].route).toBe("/factures-a-transmettre");
    expect(refus.reponse).toContain("avoir d'annulation");
    const ereporting = repondreHorsLigne("Qu'est-ce que je dois déclarer en e-reporting ?", ECRAN_VIDE);
    expect(ereporting.plan?.actions[0].route).toBe("/e-reporting");
    expect(ereporting.reponse).toContain("jamais le nom d'un particulier");
    // Une question de réglage reste sur les préférences.
    expect(repondreHorsLigne("Comment vérifier mon adresse de réception ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/parametres/pdp");
  });

  it("guide vers les commandes fournisseurs (phase 7A)", () => {
    const r = repondreHorsLigne("Comment commander les fournitures de mon devis aux fournisseurs ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/commandes-fournisseurs");
    expect(r.reponse).toContain("Commander aux fournisseurs…");
    expect(repondreHorsLigne("Je veux faire une demande de prix", ECRAN_VIDE).plan?.actions[0].route).toBe("/commandes-fournisseurs");
    // Créer la fiche d'un fournisseur reste un autre guide.
    expect(repondreHorsLigne("Comment créer un fournisseur ?", ECRAN_VIDE).plan?.actions[0].route).not.toBe("/commandes-fournisseurs");
  });

  it("guide vers les éléments à recevoir (phase 7B)", () => {
    const r = repondreHorsLigne("Comment réceptionner une livraison partielle de mon fournisseur ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/elements-a-recevoir");
    expect(r.reponse).toContain("Valider la réception");
  });

  it("guide vers les factures fournisseurs (phase 7C)", () => {
    const r = repondreHorsLigne("Comment saisir une facture fournisseur de carburant ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/factures-fournisseurs");
    expect(r.reponse).toContain("Saisie rapide");
  });

  it("guide vers les factures reçues par la plateforme (phase 7E)", () => {
    const r = repondreHorsLigne("Comment refuser une facture reçue par la plateforme ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/factures-recues");
    expect(r.reponse).toContain("Mettre en litige");
    expect(repondreHorsLigne("Comment saisir une facture fournisseur de carburant ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/factures-fournisseurs");
  });

  it("guide vers les écritures comptables (phase 10)", () => {
    const r = repondreHorsLigne("Pourquoi la TVA sur encaissements passe par 44574 ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/ecritures");
    expect(r.reponse).toContain("provisoire");
    expect(repondreHorsLigne("Comment saisir une écriture comptable de frais bancaires ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/ecritures/nouvelle");
    expect(repondreHorsLigne("Où voir le grand livre et la balance générale ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/grand-livre");
    expect(repondreHorsLigne("Comment imprimer la balance âgée ?", ECRAN_VIDE).plan?.actions[0].route).not.toBe("/grand-livre");
    expect(repondreHorsLigne("Comment lettrer un compte client ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/lettrage");
    expect(repondreHorsLigne("Comment valider les écritures et verrouiller la période ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/validation-ecritures");
    expect(repondreHorsLigne("Comment importer un relevé bancaire OFX ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/rapprochement");
    expect(repondreHorsLigne("Comment produire le FEC pour mon comptable ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/exports-comptables");
  });

  it("guide vers les factures fournisseurs à payer (phase 7D)", () => {
    const r = repondreHorsLigne("Comment préparer un fichier de virement SEPA pour payer mes fournisseurs ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/factures-fournisseurs-a-payer");
    expect(r.reponse).toContain("pain.001");
  });

  it("guide vers /parametres/email pour Outlook Graph API", () => {
    const r = repondreHorsLigne("Comment connecter Outlook Microsoft 365 ?", ECRAN_VIDE);
    expect(r.reponse).toContain("Graph API");
    expect(r.plan?.actions[0].route).toBe("/parametres/email");
  });

  it("guide vers Paramètres › Sociétés pour une deuxième société", () => {
    for (const q of ["J'ai deux entreprises, comment les gérer ?", "Comment changer de société ?"]) {
      const r = repondreHorsLigne(q, ECRAN_VIDE);
      expect(r.reponse).toContain("une base par société");
      expect(r.plan?.actions[0].route).toBe("/societes");
    }
  });

  it("guide vers /sauvegarde pour Google Drive", () => {
    const r = repondreHorsLigne("Activer la sauvegarde Google Drive", ECRAN_VIDE);
    expect(r.reponse).toContain("Google Drive");
    expect(r.plan?.actions[0].route).toBe("/sauvegarde");
  });

  it("guide vers le relevé de compte pour l'envoyer ou une situation de compte", () => {
    for (const q of ["Comment envoyer un relevé de compte à un client ?", "Je veux la situation de compte de ce client"]) {
      const r = repondreHorsLigne(q, ECRAN_VIDE);
      expect(r.plan?.actions[0]).toMatchObject({ type: "naviguer", route: "/releve-client" });
    }
  });

  it("guide vers la correction d'un règlement, pas vers sa saisie", () => {
    for (const q of ["Comment corriger un règlement saisi avec un mauvais montant ?", "Comment supprimer un règlement ?", "J'ai fait une erreur de saisie sur un règlement"]) {
      expect(repondreHorsLigne(q, ECRAN_VIDE).plan?.actions[0].route, q).toBe("/encaissements");
    }
    expect(repondreHorsLigne("Comment enregistrer un règlement ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/encaissements/nouveau");
  });

  it("répond « où se trouve… ? » avec la place de l'écran dans le menu", () => {
    const r = repondreHorsLigne("Où sont les familles d'articles ?", ECRAN_VIDE);
    expect(r.reponse).toContain("Bibliothèque › Référentiel › Familles d'articles");
    expect(r.plan?.actions.map((a) => [a.type, a.route])).toEqual([
      ["montrer", "/structure/familles-articles"],
      ["naviguer", "/structure/familles-articles"],
    ]);

    const balance = repondreHorsLigne("Où est la balance âgée ?", ECRAN_VIDE);
    expect(balance.plan?.actions[0]).toMatchObject({ type: "montrer", route: "/balance-agee" });

    // Déjà sur l'écran : on montre seulement l'entrée du menu.
    const ici = repondreHorsLigne("Où sont les débiteurs ?", { ...ECRAN_VIDE, route: "/debiteurs" });
    expect(ici.plan?.actions.map((a) => a.type)).toEqual(["montrer"]);
    expect(ici.reponse).toContain("Vous y êtes");
  });

  it("répond « comment créer… ? » avec « + Nouveau »", () => {
    const r = repondreHorsLigne("Comment créer une remise de chèques ?", ECRAN_VIDE);
    expect(r.reponse).toContain("+ Nouveau › Remise de chèques");
    expect(r.plan?.actions[0]).toMatchObject({ type: "montrer", route: "/remises-cheques/nouvelle" });
  });

  it("diagnostique localement les erreurs visibles et surligne les champs invalides", () => {
    const ecranErreur: EtatEcran = {
      route: "/clients/nouveau",
      titrePage: "Nouveau client",
      texteResume: "",
      erreursVisibles: ["SIRET : 14 chiffres attendus."],
      elements: [
        {
          refId: "e4",
          balise: "input",
          typeChamp: "text",
          libelle: "SIRET",
          options: [],
          rempli: true,
          invalide: true,
          mutation: false,
          nature: "champ",
          desactive: false,
        },
      ],
    };
    const r = repondreHorsLigne("Pourquoi ça bloque ?", ecranErreur);
    expect(r.reponse).toContain("SIRET : 14 chiffres attendus.");
    expect(r.plan?.actions[0].type).toBe("surligner");
    expect(r.plan?.actions[0].refId).toBe("e4");
  });
});

describe("mots-clés des guides par langue", () => {
  afterEach(() => definirLangueCourante("fr"));

  /** L'anglais et l'espagnol n'ont pas encore leurs mots-clés (phase 5). */
  const sansMotsTraduits = GUIDES_LOCAUX.every((g) => !g.motsCles["en-GB"].length && !g.motsCles["es-ES"].length);

  it("chaque guide a ses mots-clés français et une liste par langue", () => {
    const ids = GUIDES_LOCAUX.map((g) => g.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const g of GUIDES_LOCAUX) {
      expect(g.motsCles.fr.length, g.id).toBeGreaterThan(0);
      expect(Array.isArray(g.motsCles["en-GB"]), g.id).toBe(true);
      expect(Array.isArray(g.motsCles["es-ES"]), g.id).toBe(true);
    }
  });

  it.runIf(sansMotsTraduits)("retombe sur les mots-clés français tant que la langue de l'interface n'en a pas", () => {
    for (const langue of ["en-GB", "es-ES", "qps"] as const) {
      const r = repondreHorsLigne("Comment préparer un fichier de virement SEPA pour payer mes fournisseurs ?", ECRAN_VIDE, langue);
      expect(r.plan?.actions[0].route, langue).toBe("/factures-fournisseurs-a-payer");
      expect(repondreHorsLigne("Comment créer une remise de chèques ?", ECRAN_VIDE, langue).plan?.actions[0], langue).toMatchObject({
        type: "montrer",
        route: "/remises-cheques/nouvelle",
      });
      const diag = repondreHorsLigne("Pourquoi ça bloque ?", { ...ECRAN_VIDE, erreursVisibles: ["SIRET : 14 chiffres attendus."] }, langue);
      expect(diag.reponse, langue).toContain("SIRET : 14 chiffres attendus.");
    }
  });

  it.runIf(sansMotsTraduits)("suit par défaut la langue de l'interface", () => {
    definirLangueCourante("es-ES");
    expect(repondreHorsLigne("Activer la sauvegarde Google Drive", ECRAN_VIDE).plan?.actions[0].route).toBe("/sauvegarde");
  });

  /** L'anglais et l'espagnol ont leurs mots-clés (phase 5). */
  const avecMotsTraduits = GUIDES_LOCAUX.every((g) => g.motsCles["en-GB"].length > 0 && g.motsCles["es-ES"].length > 0);

  /** Une question typique par guide, telle qu'un utilisateur la taperait dans sa langue. */
  const QUESTIONS: Record<"en-GB" | "es-ES", Record<string, string>> = {
    "en-GB": {
      pdp: "How do I send an invoice to Super PDP?",
      factures_a_transmettre: "What should I do with an invoice rejected by the platform?",
      e_reporting: "What do I need to report in e-reporting?",
      outlook_email: "How do I connect Outlook / Microsoft 365 (Graph API)?",
      gdrive_sauvegarde: "How do I turn on Google Drive backup?",
      societes: "How do I switch from one company to another?",
      acompte: "How do I invoice a 30% down payment?",
      situation: "How do I issue a progress invoice?",
      avoir: "How do I void an invoice?",
      reglement: "What should I do when a customer has paid a few cents short?",
      corriger_reglement: "I entered a payment with the wrong amount, how do I correct it?",
      conformite: "Is anvaya compliant with the French anti-fraud law?",
      relances: "How do I chase a late-paying customer?",
      releve: "How do I send a statement of account to a customer?",
      remise_cheques: "How do I deposit my cheques at the bank?",
      adresse_ban: "How does French address autocomplete work?",
      client: "Why is the SIRET important for Factur-X / PDP?",
      fournisseur: "How do I set up a supplier?",
      commande_fournisseur: "How do I convert a request for quote into a purchase order?",
      reception: "What should I do with a partial delivery?",
      facture_fournisseur: "How do I enter a fuel invoice with no detail?",
      factures_recues: "Should I decline the invoice or dispute it?",
      ecritures: "Why does VAT on services go through 44574?",
      saisie_ecriture: "How do I enter a miscellaneous journal entry?",
      etats_comptables: "How do I read the general ledger?",
      lettrage: "Why is an invoice already matched?",
      validation_ecritures: "What does locking the period mean?",
      rapprochement_bancaire: "How do I import a bank statement?",
      exports_comptables: "Which format should I choose for my accountant?",
      paiement_fournisseur: "How do I prepare a SEPA bank transfer?",
      devis: "How do I finalise a quote?",
      article: "How do I set the markup on a product?",
      fabdis: "How do I import an Excel price file?",
      configurateur: "How do I export or share a model as JSON?",
      societe_mentions: "How do I change my company details and logo?",
      modeles_email: "How do I change the email signature?",
      modeles_impression: "How do I change the PDF layout and colours?",
      formules: "How does rounding work in calculations?",
    },
    "es-ES": {
      pdp: "¿Cómo envío una factura a Super PDP?",
      factures_a_transmettre: "¿Qué hago con una factura rechazada por la plataforma?",
      e_reporting: "¿Qué tengo que declarar en el e-reporting?",
      outlook_email: "¿Cómo configuro un servidor SMTP?",
      gdrive_sauvegarde: "¿Cómo activo la copia de seguridad en Google Drive?",
      societes: "Tengo dos empresas, ¿cómo las gestiono?",
      acompte: "¿Cómo hago una factura de anticipo?",
      situation: "¿Cómo facturo una certificación de obra?",
      avoir: "¿Cómo hago una factura rectificativa?",
      reglement: "¿Cómo registro el cobro de esta factura?",
      corriger_reglement: "Registré un cobro con un importe equivocado, ¿cómo lo corrijo?",
      conformite: "¿Cumple anvaya la ley antifraude francesa?",
      relances: "¿Cómo reclamo el pago a un cliente moroso?",
      releve: "¿Cómo envío un extracto de cuenta a un cliente?",
      remise_cheques: "¿Cómo ingreso mis cheques en el banco?",
      adresse_ban: "¿Cómo funciona el autocompletado de direcciones?",
      client: "¿Cómo doy de alta un cliente profesional?",
      fournisseur: "¿Cómo doy de alta un proveedor?",
      commande_fournisseur: "¿Cómo convierto una solicitud de presupuesto en pedido?",
      reception: "¿Qué hago con una entrega parcial?",
      facture_fournisseur: "¿Cómo registro una factura de combustible?",
      factures_recues: "¿Debo rechazar la factura o ponerla en litigio?",
      ecritures: "¿Qué es un asiento provisional?",
      saisie_ecriture: "¿Cómo introduzco un asiento de operaciones diversas?",
      etats_comptables: "¿Cómo leo el libro mayor?",
      lettrage: "¿Por qué una factura ya está punteada?",
      validation_ecritures: "¿Qué significa bloquear el periodo?",
      rapprochement_bancaire: "¿Cómo importo un extracto bancario?",
      exports_comptables: "¿Qué formato elijo para mi asesor?",
      paiement_fournisseur: "¿Cómo preparo una transferencia SEPA?",
      devis: "¿Cómo finalizo un presupuesto?",
      article: "¿Cómo creo una partida con margen?",
      fabdis: "Importar una tarifa en Excel",
      configurateur: "¿Cómo pruebo un producto configurable a medida?",
      societe_mentions: "¿Cómo cambio los datos de mi empresa y el logo?",
      modeles_email: "¿Cómo cambio la firma del correo?",
      modeles_impression: "¿Cómo cambio el diseño del PDF y los colores?",
      formules: "¿Cómo funciona el redondeo en los cálculos?",
    },
  };

  for (const langue of ["en-GB", "es-ES"] as const) {
    it.runIf(avecMotsTraduits)(`trouve chaque guide d'après une question en ${langue}`, () => {
      expect(Object.keys(QUESTIONS[langue]).sort()).toEqual(GUIDES_LOCAUX.map((g) => g.id).sort());
      for (const guide of GUIDES_LOCAUX) {
        const question = QUESTIONS[langue][guide.id];
        const r = repondreHorsLigne(question, ECRAN_VIDE, langue);
        expect(r.reponse, `${guide.id} : ${question}`).toBe(guide.reponse);
        expect(r.plan?.actions[0].route, `${guide.id} : ${question}`).toBe(guide.route);
      }
    });
  }

  it.runIf(avecMotsTraduits)("diagnostique l'écran d'après une question en anglais ou en espagnol", () => {
    const ecranErreur: EtatEcran = { ...ECRAN_VIDE, erreursVisibles: ["SIRET : 14 chiffres attendus."] };
    for (const [langue, question] of [["en-GB", "Why is it blocked?"], ["es-ES", "¿Por qué no me deja guardar?"]] as const) {
      expect(repondreHorsLigne(question, ecranErreur, langue).reponse, langue).toContain("SIRET : 14 chiffres attendus.");
    }
  });

  it.runIf(avecMotsTraduits)("prend les mots de la langue de l'interface, et ceux du français pour la pseudo-langue", () => {
    definirLangueCourante("en-GB");
    expect(repondreHorsLigne("How do I turn on Google Drive backup?", ECRAN_VIDE).plan?.actions[0].route).toBe("/sauvegarde");
    definirLangueCourante("es-ES");
    expect(repondreHorsLigne("¿Cómo preparo una transferencia SEPA?", ECRAN_VIDE).plan?.actions[0].route).toBe("/factures-fournisseurs-a-payer");
    const pseudo = repondreHorsLigne("Comment préparer un fichier de virement SEPA pour payer mes fournisseurs ?", ECRAN_VIDE, "qps");
    expect(pseudo.plan?.actions[0].route).toBe("/factures-fournisseurs-a-payer");
  });
});
